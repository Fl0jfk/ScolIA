//! Sécurité de nuit de l'internat (socle 41, palier I5) : présents de nuit en un geste, liste imprimée des présents
//! prévus, exercices d'évacuation et de confinement, rappels des exercices à faire, présents par zone pour le PPMS
//! (socle 14), fiche de nuit d'un interne.
//!
//! Règles appliquées ici (`docs/socles/41_INTERNAT.md` §5.5, §12.1, §19.8, §20) :
//! * **R-IT27** la liste des présents de nuit se produit en un geste, par bâtiment, horodatée ; chaque production est
//!   journalisée (`presents`) et publiée en compteurs seulement (`internat.presents_produits`) ;
//! * **R-IT28** les exercices de nuit sont tracés et rappelés ; l'export ne remplace pas le registre de sécurité ;
//! * **R-IT42** la liste des présents prévus s'imprime (PDF côté serveur), porte « à détruire le … » et aucun texte de
//!   santé (codes seuls) ;
//! * **R-IT30** portée vérifiée au serveur : un acteur à portée restreinte ne voit que ses élèves ;
//! * **R-IT38 / E7** chaque lecture sensible est journalisée ; un élève protégé n'est jamais nommé à un tiers (ligne sans
//!   nom, retrouvée par son lit) ;
//! * **R-IT6** aucune donnée de santé : « à l'infirmerie » renvoie au socle 34, le motif « santé » sort en « excusé »
//!   (M2), la fiche de nuit dit « consignes de santé non gérées dans ScolIA » (D-034, mode santé désactivé).
//!
//! L'état d'un élève sur la liste vient du **dernier fait de présence de la nuit**, tous appels confondus (valeur
//! courante = fait le plus récent à la réception, R-IT13) ; un appel « rassemblement » (I2) sert donc directement au
//! comptage d'une évacuation.
//!
//! Chaque fonction `*_a` reçoit l'instant (`maintenant`) : aucun test ne dépend de l'heure réelle.

use crate::finances::publier;
use crate::internat_cas::{libelle_statut, numeros_titulaires_tx};
use crate::internat_nuit::{
    conflit, db, evoque_la_sante, journaliser_lecture_eleves_tx, journaliser_lecture_tx,
    marques_courantes_tx, motif_public, nuit_a_tx, refus,
};
use crate::outbox::Causalite;
use crate::service::{EntDbError, PgEnt};
use crate::tenant_tx::TenantTx;
use chrono::{DateTime, Datelike, Duration, Months, NaiveDate, NaiveDateTime, Timelike, Utc};
use domain_eleve::DomainError;
use ent_auth::Action;
use ent_events::{types, AggregateKind};
use ent_types::internat_securite::*;
use serde_json::json;
use sqlx::PgConnection;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// Types d'exercice (§24).
pub const TYPES_EXERCICE: [&str; 3] = ["evacuation", "confinement", "alerte_reelle"];
/// Un exercice se saisit au plus tôt 30 jours après coup (D-069 : le registre se complète souvent le lendemain ou à la
/// fin du mois ; au-delà, la trace perd sa valeur), jamais dans le futur (5 minutes de tolérance d'horloge).
pub const EXERCICE_SAISIE_MAX_JOURS: i64 = 30;
const EXERCICE_FUTUR_TOLERE_MINUTES: i64 = 5;
/// Bornes de la durée d'un exercice (1 seconde à 4 heures), comme la contrainte de 710.
pub const DUREE_MAX_SECONDES: i32 = 14_400;
const OBSERVATIONS_MAX: usize = 2000;
/// Heures murales « de nuit » d'un exercice (D-069) : de 21 h à 7 h.
pub const NUIT_DEBUT_HEURE: u32 = 21;
pub const NUIT_FIN_HEURE: u32 = 7;
/// Premier rappel « exercice du mois de la rentrée » : 14 jours après la rentrée s'il n'est pas fait (D-069).
pub const RAPPEL_PREMIER_APRES_JOURS: i64 = 14;
/// Rappel « deux exercices de nuit dans l'année » : 5 mois après la rentrée s'ils ne sont pas faits (D-069).
pub const RAPPEL_DEUX_APRES_MOIS: u32 = 5;
/// Consigne de la fiche de nuit tant que le mode santé est désactivé (D-034, R-IT6, CIT-53).
pub const CONSIGNE_SANTE_NON_GEREE: &str =
    "Consignes de santé : non gérées dans ScolIA. Se référer au classeur de \
     l'infirmerie (consignes, trousses). En urgence : appeler le 15, puis le CPE d'astreinte.";

/// État d'un élève sur la liste des présents, depuis son statut dans l'attendu et son dernier pointage de la nuit.
/// `None` : l'élève n'a pas sa place sur la liste (non attendu et jamais vu cette nuit).
pub fn etat_present(statut: &str, derniere_marque: Option<&str>) -> Option<&'static str> {
    match (statut, derniere_marque) {
        // Vu dans les murs cette nuit, quel que soit l'attendu (retiré revenu, hébergé hors rythme).
        (_, Some("present" | "vu" | "non_attendu_present")) => Some("present"),
        ("retire", _) => Some("couvert"),
        ("non_attendu", _) => None,
        (_, Some("infirmerie")) => Some("infirmerie"),
        (_, Some("activite" | "retard" | "parti")) => Some("hors_internat"),
        // Attendu sans pointage, ou dernier pointage « absent » : à chercher.
        _ => Some("a_chercher"),
    }
}

/// Exercice « de nuit » : heure murale de l'établissement entre 21 h et 7 h (D-069).
pub fn est_de_nuit(local: NaiveDateTime) -> bool {
    let h = local.hour();
    !(NUIT_FIN_HEURE..NUIT_DEBUT_HEURE).contains(&h)
}

/// Échéance « dans le mois qui suit la rentrée » (§5.5) : la rentrée plus un mois civil.
pub fn echeance_premier_mois(rentree: NaiveDate) -> NaiveDate {
    rentree
        .checked_add_months(Months::new(1))
        .unwrap_or(rentree)
}

/// État d'une obligation : `fait`, `a_faire` (échéance non passée) ou `en_retard`.
pub fn etat_obligation(fait: bool, aujourdhui: NaiveDate, echeance: NaiveDate) -> &'static str {
    if fait {
        "fait"
    } else if aujourdhui > echeance {
        "en_retard"
    } else {
        "a_faire"
    }
}

/// Champ CSV : guillemets doublés, et un champ qui commence par `=`, `+`, `-`, `@` (formule de tableur) est préfixé d'une
/// apostrophe (injection de formule).
pub fn champ_csv(v: &str) -> String {
    let v = if v.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{v}")
    } else {
        v.to_string()
    };
    format!("\"{}\"", v.replace('"', "\"\""))
}

// ───────────────────────── Lecture commune des présents ─────────────────────────

#[derive(Debug, Clone)]
struct LignePresent {
    eleve_id: Uuid,
    nom: String,
    prenom: String,
    chambre_code: Option<String>,
    lit_numero: Option<i16>,
    statut: String,
    motif_code: Option<String>,
    zone_id: Option<Uuid>,
    zone_libelle: Option<String>,
    batiment_id: Option<Uuid>,
    batiment_libelle: Option<String>,
    marque: Option<String>,
    marque_a: Option<DateTime<Utc>>,
}

type LignePresentTuple = (
    Uuid,
    String,
    String,
    Option<String>,
    Option<i16>,
    String,
    Option<String>,
    Option<Uuid>,
    Option<String>,
    Option<Uuid>,
    Option<String>,
    Option<String>,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
);

/// Attendu de la nuit et dernier fait de présence de chaque élève (tous appels de la nuit), rangés par bâtiment, zone,
/// chambre et lit. Une seule requête (300 internes en bien moins de 2 s). Avec un filtre de bâtiment, les élèves **sans
/// chambre connue** sont gardés (M7) : l'interne d'une nuit couché dans une chambre libre doit figurer sur la liste du
/// responsable du bâtiment ; un calcul strict au bâtiment (attendus d'exercice) filtre sur `batiment_id`.
async fn lignes_presents_tx(
    conn: &mut PgConnection,
    etab: Uuid,
    nuit: NaiveDate,
    batiment: Option<Uuid>,
) -> Result<Vec<LignePresent>, EntDbError> {
    let rows: Vec<LignePresentTuple> = sqlx::query_as(
        "SELECT a.eleve_id, e.nom, e.prenom, c.code, l.numero, a.statut, a.motif_code, \
                z.id, z.libelle, bt.id, bt.libelle, f.marque, f.a, dep.le \
           FROM ent_internat_attendu_calcule($1, $2) a \
           JOIN ent_eleve e ON e.etablissement_id = $1 AND e.id = a.eleve_id \
           LEFT JOIN ent_internat_chambre c ON c.etablissement_id = $1 AND c.id = a.chambre_id \
           LEFT JOIN ent_internat_zone z ON z.etablissement_id = $1 AND z.id = c.zone_id \
           LEFT JOIN ent_batiment bt ON bt.etablissement_id = $1 AND bt.id = z.batiment_id \
           LEFT JOIN ent_internat_lit l ON l.etablissement_id = $1 AND l.id = a.lit_id \
           LEFT JOIN LATERAL ( \
                SELECT f.marque, f.a FROM ent_internat_presence_fait f \
                 WHERE f.etablissement_id = $1 AND f.nuit = $2 AND f.eleve_id = a.eleve_id \
                 ORDER BY f.recu_le DESC, f.cree_le DESC, f.id DESC LIMIT 1) f ON true \
           LEFT JOIN LATERAL ( \
                SELECT max(d.le) AS le FROM ( \
                    SELECT so.depart_effectif AS le FROM ent_internat_sortie so \
                     WHERE so.etablissement_id = $1 AND so.eleve_id = a.eleve_id \
                       AND so.statut IN ('partie', 'rentree') AND so.depart_effectif IS NOT NULL \
                       AND (so.retour_effectif IS NULL OR so.retour_effectif < so.depart_effectif) \
                    UNION ALL \
                    SELECT ab.depart_effectif FROM ent_internat_absence ab \
                     WHERE ab.etablissement_id = $1 AND ab.eleve_id = a.eleve_id \
                       AND ab.du_nuit <= $2 AND ab.au_nuit >= $2 AND ab.depart_effectif IS NOT NULL \
                    UNION ALL \
                    SELECT gp.parti_le FROM ent_internat_sortie_groupe_participant gp \
                     WHERE gp.etablissement_id = $1 AND gp.eleve_id = a.eleve_id \
                       AND gp.etat = 'parti' AND gp.parti_le IS NOT NULL \
                    UNION ALL \
                    SELECT r.cree_le FROM ent_internat_retrait r \
                     WHERE r.etablissement_id = $1 AND r.eleve_id = a.eleve_id AND r.annule_le IS NULL \
                       AND r.du_nuit <= $2 AND r.au_nuit >= $2) d) dep ON a.statut = 'retire' \
          WHERE ($3::uuid IS NULL OR z.batiment_id = $3 OR a.chambre_id IS NULL) \
          ORDER BY bt.libelle NULLS LAST, bt.id, z.ordre NULLS LAST, z.libelle NULLS LAST, z.id, \
                   c.code NULLS LAST, l.numero NULLS LAST, e.nom, e.prenom, a.eleve_id",
    )
    .bind(etab)
    .bind(nuit)
    .bind(batiment)
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?;
    Ok(rows
        .into_iter()
        .map(|t| {
            // Contre-revue E2 : un élève retiré de l'attendu dont le départ connu (sortie ou absence partie au portail,
            // départ d'une sortie de groupe, retrait posé dans la nuit) est **postérieur** à son dernier pointage
            // « présent » n'est plus dans les murs : le pointage ne compte plus, il est couvert. Un pointage postérieur
            // au départ (vrai « retiré revenu ») garde l'élève présent.
            let parti_apres = matches!((t.12, t.13), (Some(vu), Some(depart)) if depart > vu);
            let (marque, marque_a) = if parti_apres {
                (None, None)
            } else {
                (t.11, t.12)
            };
            LignePresent {
                eleve_id: t.0,
                nom: t.1,
                prenom: t.2,
                chambre_code: t.3,
                lit_numero: t.4,
                statut: t.5,
                motif_code: t.6,
                zone_id: t.7,
                zone_libelle: t.8,
                batiment_id: t.9,
                batiment_libelle: t.10,
                marque,
                marque_a,
            }
        })
        .collect())
}

#[derive(Default)]
struct Compteurs {
    presents: i32,
    a_chercher: i32,
    hors_internat: i32,
    infirmerie: i32,
    couverts: i32,
}

impl Compteurs {
    fn compter(&mut self, etat: &str) {
        match etat {
            "present" => self.presents += 1,
            "a_chercher" => self.a_chercher += 1,
            "hors_internat" => self.hors_internat += 1,
            "infirmerie" => self.infirmerie += 1,
            _ => self.couverts += 1,
        }
    }
}

/// Vérifie que le bâtiment existe dans l'établissement et héberge l'internat (au moins une zone).
async fn batiment_internat_tx(
    conn: &mut PgConnection,
    etab: Uuid,
    batiment: Uuid,
) -> Result<String, EntDbError> {
    let r: Option<(String, bool)> = sqlx::query_as(
        "SELECT b.libelle, EXISTS (SELECT 1 FROM ent_internat_zone z WHERE z.etablissement_id = b.etablissement_id \
                                   AND z.batiment_id = b.id) \
           FROM ent_batiment b WHERE b.etablissement_id = $1 AND b.id = $2",
    )
    .bind(etab)
    .bind(batiment)
    .fetch_optional(&mut *conn)
    .await
    .map_err(db)?;
    match r {
        None => Err(DomainError::NotFound.into()),
        Some((_, false)) => Err(refus("ce bâtiment n'héberge pas l'internat (aucune zone)")),
        Some((libelle, true)) => Ok(libelle),
    }
}

async fn heure_murale_tx(
    conn: &mut PgConnection,
    etab: Uuid,
    instant: DateTime<Utc>,
) -> Result<NaiveDateTime, EntDbError> {
    sqlx::query_scalar("SELECT $1::timestamptz AT TIME ZONE ent_internat_fuseau($2)")
        .bind(instant)
        .bind(etab)
        .fetch_one(&mut *conn)
        .await
        .map_err(db)
}

// ───────────────────────── Exercices : lecture commune ─────────────────────────

#[derive(sqlx::FromRow)]
struct ExerciceLigne {
    id: Uuid,
    batiment_id: Uuid,
    batiment_libelle: Option<String>,
    type_exercice: String,
    a: DateTime<Utc>,
    de_nuit: bool,
    duree_secondes: i32,
    attendus: Option<i32>,
    presents_comptes: Option<i32>,
    appel_id: Option<Uuid>,
    observations: Option<String>,
    saisi_par: Uuid,
    remplace_id: Option<Uuid>,
    motif_correction: Option<String>,
    remplace: bool,
    cree_le: DateTime<Utc>,
}

impl ExerciceLigne {
    fn dto(self) -> ExerciceDto {
        let ecart = match (self.attendus, self.presents_comptes) {
            // M1 : pas d'écrêtage ; un écart négatif signale un comptage incohérent et doit se voir au registre.
            (Some(a), Some(p)) => Some(a - p),
            _ => None,
        };
        ExerciceDto {
            id: self.id,
            batiment_id: self.batiment_id,
            batiment_libelle: self.batiment_libelle,
            type_exercice: self.type_exercice,
            a: self.a,
            de_nuit: self.de_nuit,
            duree_secondes: self.duree_secondes,
            attendus: self.attendus,
            presents_comptes: self.presents_comptes,
            ecart,
            appel_id: self.appel_id,
            observations: self.observations,
            saisi_par: self.saisi_par,
            remplace_id: self.remplace_id,
            motif_correction: self.motif_correction,
            remplace: self.remplace,
            cree_le: self.cree_le,
        }
    }
}

const SELECT_EXERCICE: &str = "SELECT x.id, x.batiment_id, b.libelle AS batiment_libelle, x.type AS type_exercice, x.a, \
        x.de_nuit, x.duree_secondes, x.attendus, x.presents_comptes, x.appel_id, x.observations, x.saisi_par, \
        x.remplace_id, x.motif_correction, \
        EXISTS (SELECT 1 FROM ent_internat_exercice r WHERE r.etablissement_id = x.etablissement_id \
                 AND r.remplace_id = x.id) AS remplace, x.cree_le \
   FROM ent_internat_exercice x \
   LEFT JOIN ent_batiment b ON b.etablissement_id = x.etablissement_id AND b.id = x.batiment_id";

/// Année scolaire qui contient le jour (l'année « courante » d'abord si deux se chevauchent).
async fn annee_du_jour_tx(
    conn: &mut PgConnection,
    etab: Uuid,
    jour: NaiveDate,
) -> Result<Option<(Uuid, NaiveDate, NaiveDate)>, EntDbError> {
    sqlx::query_as(
        "SELECT id, date_debut, date_fin FROM ent_annee_scolaire \
          WHERE etablissement_id = $1 AND date_debut <= $2 AND date_fin >= $2 \
          ORDER BY courante DESC, date_debut DESC, id LIMIT 1",
    )
    .bind(etab)
    .bind(jour)
    .fetch_optional(&mut *conn)
    .await
    .map_err(db)
}

/// Obligations de chaque bâtiment d'hébergement pour l'année du jour (vide sans année scolaire connue).
async fn exercices_a_faire_tx(
    conn: &mut PgConnection,
    etab: Uuid,
    maintenant: DateTime<Utc>,
) -> Result<Vec<ExercicesAFaireDto>, EntDbError> {
    let aujourdhui = heure_murale_tx(conn, etab, maintenant).await?.date();
    let Some((annee_id, rentree, fin)) = annee_du_jour_tx(conn, etab, aujourdhui).await? else {
        return Ok(Vec::new());
    };
    let echeance_premier = echeance_premier_mois(rentree);
    // Exercices d'ÉVACUATION de nuit effectifs (non remplacés) de l'année, par bâtiment ; la date compte en heure murale.
    // Une alerte réelle ou un confinement ne remplace pas l'exercice d'évacuation exigé (D-069).
    #[allow(clippy::type_complexity)]
    let rows: Vec<(Uuid, Option<String>, i64, bool)> = sqlx::query_as(
        "SELECT b.id, b.libelle, \
                count(x.id) FILTER (WHERE x.id IS NOT NULL), \
                COALESCE(bool_or((x.a AT TIME ZONE ent_internat_fuseau($1))::date <= $4), false) \
           FROM ent_batiment b \
           LEFT JOIN ent_internat_exercice x ON x.etablissement_id = b.etablissement_id AND x.batiment_id = b.id \
                AND x.type = 'evacuation' AND x.de_nuit \
                AND (x.a AT TIME ZONE ent_internat_fuseau($1))::date BETWEEN $2 AND $3 \
                AND NOT EXISTS (SELECT 1 FROM ent_internat_exercice r WHERE r.etablissement_id = x.etablissement_id \
                                 AND r.remplace_id = x.id) \
          WHERE b.etablissement_id = $1 \
            AND EXISTS (SELECT 1 FROM ent_internat_zone z WHERE z.etablissement_id = b.etablissement_id AND z.batiment_id = b.id) \
          GROUP BY b.id, b.libelle ORDER BY b.libelle, b.id",
    )
    .bind(etab)
    .bind(rentree)
    .bind(fin)
    .bind(echeance_premier)
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?;
    Ok(rows
        .into_iter()
        .map(
            |(batiment_id, libelle, n, premier_fait)| ExercicesAFaireDto {
                batiment_id,
                batiment_libelle: libelle,
                annee_id,
                rentree,
                premier_mois: etat_obligation(premier_fait, aujourdhui, echeance_premier)
                    .to_string(),
                echeance_premier_mois: echeance_premier,
                exercices_de_nuit: n as i32,
                deux_de_nuit: etat_obligation(n >= 2, aujourdhui, fin).to_string(),
                echeance_deux_de_nuit: fin,
            },
        )
        .collect())
}

// ───────────────────────── PDF des présents prévus ─────────────────────────

/// Contenu du PDF « présents prévus », **avant rendu** (les tests de la règle R-IT6 portent sur ces lignes : le PDF encode
/// son texte en identifiants de glyphes).
pub(crate) struct ContenuPdfPrevus {
    pub titre: String,
    pub intro: Vec<String>,
    pub entetes: Vec<&'static str>,
    /// (cellules, ligne en gras : en-tête de zone).
    pub lignes: Vec<(Vec<String>, bool)>,
    pub conclusion: String,
}

fn rendre_pdf_prevus(contenu: &ContenuPdfPrevus, nuit: NaiveDate, local: NaiveDateTime) -> Vec<u8> {
    use ent_pdf::{Align, Colonne, Document, Ligne, Meta, Tableau};
    let meta = Meta {
        titre: format!("Présents prévus — nuit du {nuit}"),
        auteur: "ScolIA".into(),
        creation: Some(ent_pdf::DateHeure {
            an: local.year() as u16,
            mois: local.month() as u8,
            jour: local.day() as u8,
            heure: local.hour() as u8,
            minute: local.minute() as u8,
            seconde: local.second() as u8,
        }),
    };
    let mut d =
        Document::new(meta).avec_pied("Document confidentiel — internat — à détruire après usage");
    d.titre(&contenu.titre);
    for p in &contenu.intro {
        d.paragraphe(p);
    }
    let colonnes = [
        (1.2, Align::Gauche),
        (0.6, Align::Centre),
        (3.4, Align::Gauche),
        (2.2, Align::Gauche),
    ];
    let mut t = Tableau::new(
        contenu
            .entetes
            .iter()
            .zip(colonnes)
            .map(|(nom, (largeur, align))| Colonne::new(nom, largeur, align))
            .collect(),
    );
    for (ligne, grasse) in &contenu.lignes {
        t.lignes.push(if *grasse {
            Ligne::grasse(ligne.clone())
        } else {
            Ligne::new(ligne.clone())
        });
    }
    d.tableau(&t);
    d.paragraphe(&contenu.conclusion);
    d.octets()
}

impl PgEnt {
    // ───────────────────────── Présents de nuit (INT-196) ─────────────────────────

    /// INT-196 : liste des présents de la nuit courante, en un geste, par bâtiment et par zone, avec l'heure du dernier
    /// pointage et les élèves couverts (pour ne pas les chercher). Journalisée (`presents`) ; événement en compteurs.
    pub async fn presents_nuit_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        batiment: Option<Uuid>,
        maintenant: DateTime<Utc>,
    ) -> Result<PresentsNuitDto, EntDbError> {
        let portee = self
            .nuit_portee(
                etab,
                actor,
                role,
                &[Action::InternatSecurite, Action::InternatAppel],
            )
            .await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        if let Some(b) = batiment {
            batiment_internat_tx(&mut tx, etab, b).await?;
        }
        let nuit = nuit_a_tx(&mut tx, etab, maintenant).await?;
        let mut lignes = lignes_presents_tx(&mut tx, etab, nuit, batiment).await?;
        // E1 : ce que la portée retire est compté par zone (compteur seul, ni nom ni identifiant) pour que la liste ne
        // paraisse jamais complète quand elle ne l'est pas. Les couverts (qu'on ne cherche pas) n'y entrent pas.
        let mut hors_portee: HashMap<(Option<Uuid>, Option<Uuid>), i32> = HashMap::new();
        if let Some(set) = &portee {
            for l in lignes.iter().filter(|l| !set.contains(&l.eleve_id)) {
                if matches!(etat_present(&l.statut, l.marque.as_deref()), Some(e) if e != "couvert")
                {
                    *hors_portee.entry((l.batiment_id, l.zone_id)).or_default() += 1;
                }
            }
            lignes.retain(|l| set.contains(&l.eleve_id));
        }
        let lignes: Vec<(LignePresent, &'static str)> = lignes
            .into_iter()
            .filter_map(|l| etat_present(&l.statut, l.marque.as_deref()).map(|e| (l, e)))
            .collect();
        let ids: Vec<Uuid> = lignes.iter().map(|(l, _)| l.eleve_id).collect();
        journaliser_lecture_eleves_tx(
            &mut tx, etab, actor, "presents", None, None, &ids, maintenant,
        )
        .await?;
        let mut total = Compteurs::default();
        for (_, e) in &lignes {
            total.compter(e);
        }
        publier(
            &mut tx,
            etab,
            types::INTERNAT_PRESENTS_PRODUITS,
            AggregateKind::Internat,
            batiment.unwrap_or(etab),
            None,
            json!({
                "nuit": nuit, "forme": "ecran", "batiment_id": batiment,
                "presents": total.presents, "a_chercher": total.a_chercher, "hors_internat": total.hors_internat,
                "infirmerie": total.infirmerie, "couverts": total.couverts,
            }),
            Some(actor),
            Causalite::default(),
        )
        .await?;
        tx.commit().await.map_err(db)?;
        let (proteges, caches) = self
            .masquer_proteges(etab, actor, role, &ids, "présents de nuit")
            .await?;
        let mut zones: Vec<ZonePresentsDto> = Vec::new();
        for (l, etat) in lignes {
            let ligne = PresentNuitDto {
                eleve_id: l.eleve_id,
                nom: (!caches.contains(&l.eleve_id)).then_some(l.nom),
                prenom: (!caches.contains(&l.eleve_id)).then_some(l.prenom),
                protege: proteges.contains(&l.eleve_id),
                chambre_code: l.chambre_code,
                lit_numero: l.lit_numero,
                etat: etat.to_string(),
                derniere_marque: l.marque,
                dernier_pointage_a: l.marque_a,
                motif_code: (etat == "couvert")
                    .then(|| l.motif_code.as_deref().map(|m| motif_public(m).to_string()))
                    .flatten(),
            };
            let meme_zone = zones
                .last()
                .is_some_and(|z| z.zone_id == l.zone_id && z.batiment_id == l.batiment_id);
            if !meme_zone {
                zones.push(ZonePresentsDto {
                    zone_id: l.zone_id,
                    zone_libelle: l.zone_libelle,
                    batiment_id: l.batiment_id,
                    batiment_libelle: l.batiment_libelle,
                    presents: 0,
                    a_chercher: 0,
                    hors_internat: 0,
                    infirmerie: 0,
                    couverts: 0,
                    hors_portee: hors_portee
                        .get(&(l.batiment_id, l.zone_id))
                        .copied()
                        .unwrap_or(0),
                    lignes: Vec::new(),
                });
            }
            if let Some(z) = zones.last_mut() {
                match etat {
                    "present" => z.presents += 1,
                    "a_chercher" => z.a_chercher += 1,
                    "hors_internat" => z.hors_internat += 1,
                    "infirmerie" => z.infirmerie += 1,
                    _ => z.couverts += 1,
                }
                z.lignes.push(ligne);
            }
        }
        Ok(PresentsNuitDto {
            nuit,
            produite_le: maintenant,
            batiment_id: batiment,
            presents: total.presents,
            a_chercher: total.a_chercher,
            hors_internat: total.hors_internat,
            infirmerie: total.infirmerie,
            couverts: total.couverts,
            hors_portee: hors_portee.values().sum(),
            portee_restreinte: portee.is_some(),
            zones,
        })
    }

    /// INT-199 : port du socle 14 (PPMS, évacuation, confinement) — présents, élèves à chercher et élèves à l'infirmerie
    /// par zone, **identifiants seulement** (aucun nom : le socle 14 résout lui-même ce qu'il peut montrer). Appel
    /// système, sans acteur ; la
    /// production est publiée en compteurs (`forme : ppms`).
    pub async fn presents_par_zone_ppms_a(
        &self,
        etab: Uuid,
        maintenant: DateTime<Utc>,
    ) -> Result<Vec<PresentsZonePpmsDto>, EntDbError> {
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let nuit = nuit_a_tx(&mut tx, etab, maintenant).await?;
        let lignes = lignes_presents_tx(&mut tx, etab, nuit, None).await?;
        let mut zones: Vec<PresentsZonePpmsDto> = Vec::new();
        let mut total = Compteurs::default();
        for l in lignes {
            let Some(etat) = etat_present(&l.statut, l.marque.as_deref()) else {
                continue;
            };
            total.compter(etat);
            // M4 : l'élève à l'infirmerie est dans l'établissement ; le PPMS doit le savoir (identifiant seul).
            if !matches!(etat, "present" | "a_chercher" | "infirmerie") {
                continue;
            }
            if !zones
                .last()
                .is_some_and(|z| z.zone_id == l.zone_id && z.batiment_id == l.batiment_id)
            {
                zones.push(PresentsZonePpmsDto {
                    zone_id: l.zone_id,
                    batiment_id: l.batiment_id,
                    presents: Vec::new(),
                    a_chercher: Vec::new(),
                    infirmerie: Vec::new(),
                });
            }
            if let Some(z) = zones.last_mut() {
                match etat {
                    "present" => z.presents.push(l.eleve_id),
                    "infirmerie" => z.infirmerie.push(l.eleve_id),
                    _ => z.a_chercher.push(l.eleve_id),
                }
            }
        }
        publier(
            &mut tx,
            etab,
            types::INTERNAT_PRESENTS_PRODUITS,
            AggregateKind::Internat,
            etab,
            None,
            json!({
                "nuit": nuit, "forme": "ppms", "batiment_id": null,
                "presents": total.presents, "a_chercher": total.a_chercher, "hors_internat": total.hors_internat,
                "infirmerie": total.infirmerie, "couverts": total.couverts,
            }),
            None,
            Causalite::default(),
        )
        .await?;
        tx.commit().await.map_err(db)?;
        Ok(zones)
    }

    /// INT-122, R-IT42 : PDF des présents **prévus** de la nuit (attendu calculé), par bâtiment, zone, chambre et lit, à
    /// imprimer pour la nuit (secours en cas de panne). Porte « à détruire le » lendemain ; aucun texte de santé (le motif
    /// « santé » sort en « Excusé ») ; un élève protégé est une ligne sans nom (« Élève protégé »), retrouvée par son lit.
    pub async fn pdf_presents_prevus_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        batiment: Option<Uuid>,
        maintenant: DateTime<Utc>,
    ) -> Result<Vec<u8>, EntDbError> {
        let (contenu, nuit, local) = self
            .contenu_presents_prevus_a(etab, actor, role, batiment, maintenant)
            .await?;
        Ok(rendre_pdf_prevus(&contenu, nuit, local))
    }

    pub(crate) async fn contenu_presents_prevus_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        batiment: Option<Uuid>,
        maintenant: DateTime<Utc>,
    ) -> Result<(ContenuPdfPrevus, NaiveDate, NaiveDateTime), EntDbError> {
        let portee = self
            .nuit_portee(
                etab,
                actor,
                role,
                &[Action::InternatSecurite, Action::InternatAppel],
            )
            .await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        if let Some(b) = batiment {
            batiment_internat_tx(&mut tx, etab, b).await?;
        }
        let nuit = nuit_a_tx(&mut tx, etab, maintenant).await?;
        let local = heure_murale_tx(&mut tx, etab, maintenant).await?;
        let mut lignes = lignes_presents_tx(&mut tx, etab, nuit, batiment).await?;
        lignes.retain(|l| l.statut != "non_attendu");
        // E1 : le papier dit combien d'internes du périmètre imprimé sont hors de la portée de l'imprimeur.
        let avant_portee = lignes.len();
        if let Some(set) = &portee {
            lignes.retain(|l| set.contains(&l.eleve_id));
        }
        let hors_portee = avant_portee - lignes.len();
        let ids: Vec<Uuid> = lignes.iter().map(|l| l.eleve_id).collect();
        journaliser_lecture_eleves_tx(
            &mut tx, etab, actor, "presents", None, None, &ids, maintenant,
        )
        .await?;
        let prevus = lignes.iter().filter(|l| l.statut != "retire").count() as i32;
        let couverts = lignes.len() as i32 - prevus;
        publier(
            &mut tx,
            etab,
            types::INTERNAT_PRESENTS_PRODUITS,
            AggregateKind::Internat,
            batiment.unwrap_or(etab),
            None,
            json!({
                "nuit": nuit, "forme": "pdf_prevus", "batiment_id": batiment,
                "presents": prevus, "a_chercher": 0, "hors_internat": 0, "infirmerie": 0, "couverts": couverts,
            }),
            Some(actor),
            Causalite::default(),
        )
        .await?;
        tx.commit().await.map_err(db)?;
        // M2 : le papier est lu par d'autres que l'imprimeur (AED, secours) et peut s'égarer (CIT-62) : **tout** élève
        // protégé y est masqué (premier ensemble rendu : les protégés), même si l'imprimeur, lui, voit les noms.
        let (caches, _) = self
            .masquer_proteges(etab, actor, role, &ids, "présents prévus (impression)")
            .await?;
        let detruire = nuit + Duration::days(1);
        let mut rangees = Vec::new();
        let mut zone_courante: Option<(Option<Uuid>, Option<Uuid>)> = None;
        for l in &lignes {
            if zone_courante != Some((l.batiment_id, l.zone_id)) {
                zone_courante = Some((l.batiment_id, l.zone_id));
                let libelle = match (&l.batiment_libelle, &l.zone_libelle) {
                    (Some(b), Some(z)) => format!("{b} — {z}"),
                    (Some(b), None) => b.clone(),
                    (None, Some(z)) => z.clone(),
                    (None, None) => "Sans chambre connue".to_string(),
                };
                rangees.push((
                    vec![libelle, String::new(), String::new(), String::new()],
                    true,
                ));
            }
            let nom = if caches.contains(&l.eleve_id) {
                "Élève protégé".to_string()
            } else {
                format!("{} {}", l.nom, l.prenom)
            };
            rangees.push((
                vec![
                    l.chambre_code.clone().unwrap_or_else(|| "—".into()),
                    l.lit_numero
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "—".into()),
                    nom,
                    libelle_statut(&l.statut, l.motif_code.as_deref().map(motif_public)),
                ],
                false,
            ));
        }
        let mut intro = vec![
            format!(
                "Imprimé le {} à {} : {prevus} interne(s) attendu(s), {couverts} excusé(s).",
                local.format("%d/%m/%Y"),
                local.format("%H:%M")
            ),
            format!(
                "À détruire le {} (liste de secours, sans donnée de santé).",
                detruire.format("%d/%m/%Y")
            ),
            // M5 : le papier est le seul support en panne de réseau ; il porte les numéros d'urgence et la conduite.
            "Urgence : 15 (SAMU), 18 (pompiers), 17 (police), 112. Prévenir ensuite le CPE d'astreinte et la direction."
                .to_string(),
        ];
        if portee.is_some() {
            intro.push(format!(
                "Liste limitée à votre portée : {hors_portee} interne(s) attendu(s) ou excusé(s) n'y figurent pas."
            ));
        }
        let contenu = ContenuPdfPrevus {
            titre: format!("Présents prévus — nuit du {}", nuit.format("%d/%m/%Y")),
            intro,
            entetes: vec!["Chambre", "Lit", "Élève", "Statut"],
            lignes: rangees,
            conclusion: "Liste établie à l'impression : la liste en ligne des présents de nuit fait foi dès que le réseau \
                         revient. En cas d'évacuation, pointer au point de rassemblement."
                .into(),
        };
        Ok((contenu, nuit, local))
    }

    // ───────────────────────── Exercices (INT-197, INT-198) ─────────────────────────

    /// INT-197 : enregistre un exercice d'évacuation ou de confinement (ou une alerte réelle) pour un bâtiment
    /// d'hébergement. « De nuit » se calcule sur l'heure murale (21 h à 7 h) ; les attendus d'un exercice de nuit viennent
    /// de l'attendu calculé du bâtiment ; les présents comptés viennent de l'appel « rassemblement » indiqué, sinon de la
    /// saisie. Correction en ajout seul : `remplace_id` + motif.
    pub async fn enregistrer_exercice_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        b: &ExerciceSaisieDto,
        maintenant: DateTime<Utc>,
    ) -> Result<ExerciceDto, EntDbError> {
        self.fin_exiger(etab, actor, role, Action::InternatSecurite)
            .await?;
        if !TYPES_EXERCICE.contains(&b.type_exercice.as_str()) {
            return Err(refus(
                "type d'exercice inconnu (evacuation, confinement, alerte_reelle)",
            ));
        }
        if b.a > maintenant + Duration::minutes(EXERCICE_FUTUR_TOLERE_MINUTES) {
            return Err(refus("un exercice ne se saisit jamais dans le futur"));
        }
        if b.a < maintenant - Duration::days(EXERCICE_SAISIE_MAX_JOURS) {
            return Err(refus("un exercice se saisit au plus tard 30 jours après"));
        }
        if !(1..=DUREE_MAX_SECONDES).contains(&b.duree_secondes) {
            return Err(refus("durée invalide (1 seconde à 4 heures)"));
        }
        if b.presents_comptes
            .is_some_and(|p| !(0..=10_000).contains(&p))
        {
            return Err(refus("nombre de présents comptés invalide"));
        }
        if b.appel_id.is_some() && b.presents_comptes.is_some() {
            return Err(refus(
                "les présents comptés viennent de l'appel de rassemblement : ne pas les saisir en plus",
            ));
        }
        let observations = b
            .observations
            .as_deref()
            .map(str::trim)
            .filter(|o| !o.is_empty())
            .map(str::to_string);
        if let Some(o) = &observations {
            if o.chars().count() > OBSERVATIONS_MAX {
                return Err(refus("observations trop longues (2000 caractères)"));
            }
            if evoque_la_sante(o) {
                return Err(refus(
                    "ces observations évoquent la santé : ne rien noter de médical (utiliser le mouvement du socle santé)",
                ));
            }
        }
        let motif = b
            .motif_correction
            .as_deref()
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_string);
        match (&b.remplace_id, &motif) {
            (Some(_), None) => return Err(refus("une correction porte un motif")),
            (None, Some(_)) => return Err(refus("un motif de correction sans ligne à remplacer")),
            (_, Some(m)) if m.chars().count() > 300 => {
                return Err(refus("motif de correction trop long (300 caractères)"))
            }
            _ => {}
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        batiment_internat_tx(&mut tx, etab, b.batiment_id).await?;
        if let Some(r) = b.remplace_id {
            let ancien: Option<(Uuid, bool)> = sqlx::query_as(
                "SELECT x.batiment_id, EXISTS (SELECT 1 FROM ent_internat_exercice y \
                         WHERE y.etablissement_id = x.etablissement_id AND y.remplace_id = x.id) \
                   FROM ent_internat_exercice x WHERE x.etablissement_id = $1 AND x.id = $2 FOR UPDATE",
            )
            .bind(etab)
            .bind(r)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            match ancien {
                None => return Err(DomainError::NotFound.into()),
                Some((_, true)) => {
                    return Err(conflit(
                        "cette ligne est déjà corrigée : corriger la dernière",
                    ))
                }
                Some((bat, false)) if bat != b.batiment_id => {
                    return Err(refus(
                        "une correction garde le bâtiment de la ligne corrigée",
                    ))
                }
                _ => {}
            }
        }
        let local = heure_murale_tx(&mut tx, etab, b.a).await?;
        let de_nuit = est_de_nuit(local);
        let nuit = nuit_a_tx(&mut tx, etab, b.a).await?;
        // M1 / M7 : élèves rattachés au bâtiment **strict** (les lignes sans chambre, gardées par le filtre de bâtiment
        // pour la liste des présents, n'appartiennent à aucun bâtiment ici) ; ils bornent le comptage du rassemblement
        // et donnent les attendus.
        let lignes_bat: Vec<LignePresent> =
            lignes_presents_tx(&mut tx, etab, nuit, Some(b.batiment_id))
                .await?
                .into_iter()
                .filter(|l| l.batiment_id == Some(b.batiment_id))
                .collect();
        let eleves_bat: HashSet<Uuid> = lignes_bat.iter().map(|l| l.eleve_id).collect();
        let presents_comptes = match b.appel_id {
            Some(appel) => Some(
                Self::presents_rassemblement_tx(
                    &mut tx,
                    etab,
                    appel,
                    b.batiment_id,
                    nuit,
                    &eleves_bat,
                )
                .await?,
            ),
            None => b.presents_comptes,
        };
        let attendus = if de_nuit {
            Some(
                lignes_bat
                    .iter()
                    .filter(|l| matches!(l.statut.as_str(), "attendu" | "ajoute"))
                    .count() as i32,
            )
        } else {
            None
        };
        let id = Uuid::new_v4();
        let ins = sqlx::query(
            "INSERT INTO ent_internat_exercice (id, etablissement_id, batiment_id, type, a, de_nuit, duree_secondes, \
               attendus, presents_comptes, appel_id, observations, saisi_par, remplace_id, motif_correction) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)",
        )
        .bind(id)
        .bind(etab)
        .bind(b.batiment_id)
        .bind(&b.type_exercice)
        .bind(b.a)
        .bind(de_nuit)
        .bind(b.duree_secondes)
        .bind(attendus)
        .bind(presents_comptes)
        .bind(b.appel_id)
        .bind(&observations)
        .bind(actor)
        .bind(b.remplace_id)
        .bind(&motif)
        .execute(&mut *tx)
        .await;
        if let Err(e) = ins {
            if matches!(&e, sqlx::Error::Database(d) if d.code().as_deref() == Some("23505")) {
                return Err(conflit(
                    "cette ligne est déjà corrigée : corriger la dernière",
                ));
            }
            return Err(db(e));
        }
        publier(
            &mut tx,
            etab,
            types::INTERNAT_EXERCICE_ENREGISTRE,
            AggregateKind::Internat,
            id,
            None,
            json!({
                "batiment_id": b.batiment_id, "type": b.type_exercice, "de_nuit": de_nuit,
                "attendus": attendus, "presents_comptes": presents_comptes,
                "correction": b.remplace_id.is_some(),
            }),
            Some(actor),
            Causalite::default(),
        )
        .await?;
        let ligne: ExerciceLigne = sqlx::query_as(&format!(
            "{SELECT_EXERCICE} WHERE x.etablissement_id = $1 AND x.id = $2"
        ))
        .bind(etab)
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(ligne.dto())
    }

    /// Présents comptés d'un appel « rassemblement » de la nuit dont le périmètre couvre le bâtiment : élèves **du
    /// bâtiment** (`eleves_batiment`) dont la marque courante est « présent », « vu » ou « non attendu, présent » (M1 : un
    /// rassemblement de tout l'internat ne se compte jamais contre les attendus d'un seul bâtiment).
    async fn presents_rassemblement_tx(
        conn: &mut PgConnection,
        etab: Uuid,
        appel: Uuid,
        batiment: Uuid,
        nuit: NaiveDate,
        eleves_batiment: &HashSet<Uuid>,
    ) -> Result<i32, EntDbError> {
        let a: Option<(String, NaiveDate, String, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
            "SELECT ap.type, ap.nuit, ap.perimetre, ap.batiment_id, z.batiment_id \
               FROM ent_internat_appel ap \
               LEFT JOIN ent_internat_zone z ON z.etablissement_id = ap.etablissement_id AND z.id = ap.zone_id \
              WHERE ap.etablissement_id = $1 AND ap.id = $2",
        )
        .bind(etab)
        .bind(appel)
        .fetch_optional(&mut *conn)
        .await
        .map_err(db)?;
        let Some((type_appel, nuit_appel, perimetre, bat_appel, bat_zone)) = a else {
            return Err(DomainError::NotFound.into());
        };
        if type_appel != "rassemblement" {
            return Err(refus(
                "les présents d'un exercice se comptent sur un appel « rassemblement »",
            ));
        }
        if nuit_appel != nuit {
            return Err(refus(
                "l'appel de rassemblement n'est pas de la nuit de l'exercice",
            ));
        }
        let couvre = match perimetre.as_str() {
            "internat" | "liste" => true,
            "batiment" => bat_appel == Some(batiment),
            "zone" => bat_zone == Some(batiment),
            _ => false,
        };
        if !couvre {
            return Err(refus("l'appel de rassemblement ne couvre pas ce bâtiment"));
        }
        let marques = marques_courantes_tx(conn, etab, appel).await?;
        // Une liste (groupe de chambres) ne couvre le bâtiment que si elle y contient au moins un élève.
        if perimetre == "liste" && !marques.keys().any(|e| eleves_batiment.contains(e)) {
            return Err(refus("l'appel de rassemblement ne couvre pas ce bâtiment"));
        }
        Ok(marques
            .iter()
            .filter(|(e, m)| {
                eleves_batiment.contains(*e)
                    && matches!(m.marque.as_str(), "present" | "vu" | "non_attendu_present")
            })
            .count() as i32)
    }

    /// Exercices de l'établissement (lignes corrigées comprises, marquées `remplace`), du plus récent au plus ancien,
    /// éventuellement bornés par des dates (heure murale).
    pub async fn lister_exercices_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        du: Option<NaiveDate>,
        au: Option<NaiveDate>,
    ) -> Result<Vec<ExerciceDto>, EntDbError> {
        self.nuit_portee(
            etab,
            actor,
            role,
            &[Action::InternatSecurite, Action::InternatLire],
        )
        .await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let lignes: Vec<ExerciceLigne> = sqlx::query_as(&format!(
            "{SELECT_EXERCICE} WHERE x.etablissement_id = $1 \
               AND ($2::date IS NULL OR (x.a AT TIME ZONE ent_internat_fuseau($1))::date >= $2) \
               AND ($3::date IS NULL OR (x.a AT TIME ZONE ent_internat_fuseau($1))::date <= $3) \
             ORDER BY x.a DESC, x.cree_le DESC, x.id"
        ))
        .bind(etab)
        .bind(du)
        .bind(au)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(lignes.into_iter().map(ExerciceLigne::dto).collect())
    }

    /// Export CSV des exercices effectifs (non remplacés) pour reporter au registre de sécurité. Le fichier le dit : il ne
    /// remplace pas le registre (R-IT28, CCH R. 123-51). Lecture journalisée (`registre`).
    pub async fn exercices_csv_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        du: Option<NaiveDate>,
        au: Option<NaiveDate>,
        maintenant: DateTime<Utc>,
    ) -> Result<String, EntDbError> {
        self.fin_exiger(etab, actor, role, Action::InternatSecurite)
            .await?;
        let lignes = self.lister_exercices_a(etab, actor, role, du, au).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        journaliser_lecture_tx(&mut tx, etab, actor, "registre", None, None, maintenant).await?;
        let mut locales = HashMap::new();
        for l in &lignes {
            locales.insert(l.id, heure_murale_tx(&mut tx, etab, l.a).await?);
        }
        tx.commit().await.map_err(db)?;
        let mut csv = String::from(
            "\"Trace ScolIA des exercices de l'internat : elle ne remplace pas le registre de sécurité (CCH R. 123-51).\"\n",
        );
        csv.push_str("date;heure;batiment;type;de_nuit;duree_min;attendus;presents_comptes;ecart;observations;corrige\n");
        for l in lignes.iter().filter(|l| !l.remplace) {
            let local = locales
                .get(&l.id)
                .copied()
                .unwrap_or_else(|| l.a.naive_utc());
            let champs = [
                local.format("%d/%m/%Y").to_string(),
                local.format("%H:%M").to_string(),
                l.batiment_libelle.clone().unwrap_or_default(),
                l.type_exercice.clone(),
                if l.de_nuit {
                    "oui".into()
                } else {
                    "non".into()
                },
                format!("{}", (l.duree_secondes + 59) / 60),
                l.attendus.map(|n| n.to_string()).unwrap_or_default(),
                l.presents_comptes
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
                l.ecart.map(|n| n.to_string()).unwrap_or_default(),
                l.observations.clone().unwrap_or_default(),
                if l.remplace_id.is_some() {
                    "oui".into()
                } else {
                    "non".into()
                },
            ];
            csv.push_str(
                &champs
                    .iter()
                    .map(|c| champ_csv(c))
                    .collect::<Vec<_>>()
                    .join(";"),
            );
            csv.push('\n');
        }
        Ok(csv)
    }

    /// INT-198 : obligations de l'année par bâtiment d'hébergement (exercice de nuit du mois de la rentrée, deux exercices
    /// de nuit dans l'année). Vide sans année scolaire couvrant le jour.
    pub async fn exercices_a_faire_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        maintenant: DateTime<Utc>,
    ) -> Result<Vec<ExercicesAFaireDto>, EntDbError> {
        self.nuit_portee(
            etab,
            actor,
            role,
            &[Action::InternatSecurite, Action::InternatLire],
        )
        .await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let r = exercices_a_faire_tx(&mut tx, etab, maintenant).await?;
        tx.commit().await.map_err(db)?;
        Ok(r)
    }

    /// Veille des exercices (tâche planifiée des sorties, chaque minute) : publie `internat.exercice_a_faire` **une fois**
    /// par bâtiment, année et motif quand l'obligation n'est pas remplie à la date de rappel (14 jours après la rentrée
    /// pour le premier exercice ; 5 mois après la rentrée pour les deux de nuit). Renvoie le nombre de rappels émis.
    pub(crate) async fn veille_exercices_a(
        &self,
        etab: Uuid,
        maintenant: DateTime<Utc>,
    ) -> Result<usize, EntDbError> {
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let etats = exercices_a_faire_tx(&mut tx, etab, maintenant).await?;
        let aujourdhui = heure_murale_tx(&mut tx, etab, maintenant).await?.date();
        let mut emis = 0;
        for e in etats {
            let mut motifs: Vec<(&str, NaiveDate)> = Vec::new();
            if e.premier_mois != "fait"
                && aujourdhui >= e.rentree + Duration::days(RAPPEL_PREMIER_APRES_JOURS)
            {
                motifs.push(("premier_mois", e.echeance_premier_mois));
            }
            let seuil_deux = e
                .rentree
                .checked_add_months(Months::new(RAPPEL_DEUX_APRES_MOIS))
                .unwrap_or(e.echeance_deux_de_nuit);
            if e.deux_de_nuit != "fait" && aujourdhui >= seuil_deux {
                motifs.push(("deux_de_nuit", e.echeance_deux_de_nuit));
            }
            for (motif, echeance) in motifs {
                let id: Option<Uuid> = sqlx::query_scalar(
                    "INSERT INTO ent_internat_exercice_rappel (id, etablissement_id, batiment_id, annee_id, motif, echeance, emis_le) \
                     VALUES ($1,$2,$3,$4,$5,$6,$7) \
                     ON CONFLICT (etablissement_id, batiment_id, annee_id, motif) DO NOTHING RETURNING id",
                )
                .bind(Uuid::new_v4())
                .bind(etab)
                .bind(e.batiment_id)
                .bind(e.annee_id)
                .bind(motif)
                .bind(echeance)
                .bind(maintenant)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db)?;
                if let Some(id) = id {
                    publier(
                        &mut tx,
                        etab,
                        types::INTERNAT_EXERCICE_A_FAIRE,
                        AggregateKind::Internat,
                        id,
                        None,
                        json!({
                            "batiment_id": e.batiment_id, "annee_id": e.annee_id, "motif": motif,
                            "echeance": echeance, "exercices_de_nuit": e.exercices_de_nuit,
                        }),
                        None,
                        Causalite::default(),
                    )
                    .await?;
                    emis += 1;
                }
            }
        }
        tx.commit().await.map_err(db)?;
        Ok(emis)
    }

    // ───────────────────────── Fiche de nuit (INT-127, INT-215) ─────────────────────────

    /// INT-127 / INT-215 : fiche de nuit d'un interne attendu ou hébergé cette nuit : chambre et lit, statut dans l'attendu,
    /// numéros des titulaires joignables (jamais d'adresse), personnes avec qui il ne sort pas (**sans motif**), et la
    /// consigne de santé du mode désactivé (D-034). Lecture journalisée (`fiche_nuit`) ; élève protégé sans nom.
    pub async fn fiche_nuit_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        eleve: Uuid,
        maintenant: DateTime<Utc>,
    ) -> Result<FicheNuitDto, EntDbError> {
        let portee = self
            .nuit_portee(
                etab,
                actor,
                role,
                &[
                    Action::InternatLire,
                    Action::InternatAppel,
                    Action::InternatSecurite,
                ],
            )
            .await?;
        if portee.as_ref().is_some_and(|s| !s.contains(&eleve)) {
            return Err(DomainError::NotFound.into());
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let nuit = nuit_a_tx(&mut tx, etab, maintenant).await?;
        #[allow(clippy::type_complexity)]
        let ligne: Option<(String, String, Option<String>, Option<i16>, Option<String>, Option<String>, String, Option<String>)> =
            sqlx::query_as(
                "SELECT e.nom, e.prenom, c.code, l.numero, z.libelle, bt.libelle, a.statut, a.motif_code \
                   FROM ent_internat_attendu_calcule($1, $2) a \
                   JOIN ent_eleve e ON e.etablissement_id = $1 AND e.id = a.eleve_id \
                   LEFT JOIN ent_internat_chambre c ON c.etablissement_id = $1 AND c.id = a.chambre_id \
                   LEFT JOIN ent_internat_zone z ON z.etablissement_id = $1 AND z.id = c.zone_id \
                   LEFT JOIN ent_batiment bt ON bt.etablissement_id = $1 AND bt.id = z.batiment_id \
                   LEFT JOIN ent_internat_lit l ON l.etablissement_id = $1 AND l.id = a.lit_id \
                  WHERE a.eleve_id = $3 LIMIT 1",
            )
            .bind(etab)
            .bind(nuit)
            .bind(eleve)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
        // Pas hébergé cette nuit : « absent » (rien n'est dit d'un élève qui n'est pas interne).
        let Some((nom, prenom, chambre, lit, zone, batiment, statut, motif)) = ligne else {
            return Err(DomainError::NotFound.into());
        };
        let (numeros, masques) = numeros_titulaires_tx(&mut tx, etab, eleve, nuit).await?;
        let interdits: Vec<(Option<Uuid>, String)> = sqlx::query_as(
            "SELECT DISTINCT i.personne_id, \
                    COALESCE(NULLIF(btrim(concat_ws(' ', p.prenom, p.nom)), ''), i.personne_libelle, 'Personne désignée') \
               FROM ent_eleve_interdiction i \
               LEFT JOIN ent_personne p ON p.etablissement_id = i.etablissement_id AND p.id = i.personne_id \
              WHERE i.etablissement_id = $1 AND i.eleve_id = $2 AND i.levee_le IS NULL \
                AND i.du <= ($3::date + 1) AND (i.au IS NULL OR i.au >= $3) \
                AND i.objet && ARRAY['remise', 'visite', 'contact_eleve']::text[] \
              ORDER BY 2, 1",
        )
        .bind(etab)
        .bind(eleve)
        .bind(nuit)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        journaliser_lecture_tx(
            &mut tx,
            etab,
            actor,
            "fiche_nuit",
            Some(eleve),
            None,
            maintenant,
        )
        .await?;
        tx.commit().await.map_err(db)?;
        let (proteges, caches): (HashSet<Uuid>, HashSet<Uuid>) = self
            .masquer_proteges(etab, actor, role, &[eleve], "fiche de nuit")
            .await?;
        let cache = caches.contains(&eleve);
        Ok(FicheNuitDto {
            eleve_id: eleve,
            nuit,
            nom: (!cache).then_some(nom),
            prenom: (!cache).then_some(prenom),
            protege: proteges.contains(&eleve),
            chambre_code: chambre,
            lit_numero: lit,
            zone_libelle: zone,
            batiment_libelle: batiment,
            statut_nuit: Some(statut),
            motif_code: motif.as_deref().map(|m| motif_public(m).to_string()),
            sante_geree: false,
            consigne_sante: CONSIGNE_SANTE_NON_GEREE.to_string(),
            contacts: numeros
                .into_iter()
                .map(|n| ContactNuitDto {
                    personne_id: n.personne_id,
                    libelle: n.libelle,
                    numero: n.numero,
                })
                .collect(),
            contacts_masques: masques,
            ne_pas_laisser_sortir_avec: interdits
                .into_iter()
                .map(|(personne_id, libelle)| InterditNuitDto {
                    personne_id,
                    libelle,
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn d(y: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, j).unwrap()
    }

    #[test]
    fn etat_suit_le_dernier_pointage_et_l_attendu() {
        assert_eq!(etat_present("attendu", None), Some("a_chercher"));
        assert_eq!(etat_present("attendu", Some("absent")), Some("a_chercher"));
        assert_eq!(etat_present("attendu", Some("present")), Some("present"));
        assert_eq!(etat_present("ajoute", Some("vu")), Some("present"));
        assert_eq!(
            etat_present("attendu", Some("parti")),
            Some("hors_internat")
        );
        assert_eq!(
            etat_present("attendu", Some("activite")),
            Some("hors_internat")
        );
        assert_eq!(
            etat_present("attendu", Some("retard")),
            Some("hors_internat")
        );
        assert_eq!(
            etat_present("attendu", Some("infirmerie")),
            Some("infirmerie")
        );
        assert_eq!(etat_present("retire", None), Some("couvert"));
        assert_eq!(
            etat_present("retire", Some("non_attendu_present")),
            Some("present")
        );
        assert_eq!(etat_present("non_attendu", None), None);
        assert_eq!(
            etat_present("non_attendu", Some("non_attendu_present")),
            Some("present")
        );
    }

    #[test]
    fn de_nuit_de_21_h_a_7_h() {
        let h = |hh: u32| d(2026, 10, 1).and_hms_opt(hh, 30, 0).unwrap();
        assert!(est_de_nuit(h(21)));
        assert!(est_de_nuit(h(23)));
        assert!(est_de_nuit(h(0)));
        assert!(est_de_nuit(h(6)));
        assert!(!est_de_nuit(h(7)));
        assert!(!est_de_nuit(h(20)));
        assert!(!est_de_nuit(h(14)));
    }

    #[test]
    fn echeances_et_etats() {
        assert_eq!(echeance_premier_mois(d(2026, 9, 1)), d(2026, 10, 1));
        assert_eq!(echeance_premier_mois(d(2027, 1, 31)), d(2027, 2, 28));
        assert_eq!(
            etat_obligation(true, d(2026, 12, 1), d(2026, 10, 1)),
            "fait"
        );
        assert_eq!(
            etat_obligation(false, d(2026, 10, 1), d(2026, 10, 1)),
            "a_faire"
        );
        assert_eq!(
            etat_obligation(false, d(2026, 10, 2), d(2026, 10, 1)),
            "en_retard"
        );
    }

    #[test]
    fn csv_neutralise_les_formules_et_les_guillemets() {
        assert_eq!(champ_csv("calme"), "\"calme\"");
        assert_eq!(champ_csv("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
        assert_eq!(champ_csv("-12"), "\"'-12\"");
        assert_eq!(champ_csv("@a"), "\"'@a\"");
    }
}
