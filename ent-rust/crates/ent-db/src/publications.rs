//! Publications de l'établissement (socle 17, lot AN1a) : brouillon, versions, critères d'audience, aperçu chiffré,
//! publication confirmée, retrait, fil du destinataire, lecture.
//!
//! * Le droit est `annonces.publier`, avec sa **portée** (PD-05) : un auteur limité à ses classes ou groupes ne vise
//!   que ses élèves, et un public hors périmètre est **refusé** (jamais réduit en silence).
//! * La publication se fait en deux temps (D8) : l'**aperçu** calcule l'audience et rend une empreinte ; la
//!   publication la **recalcule** et refuse tout écart (le public a pu changer entre-temps).
//! * L'audience résolue est écrite à la publication (`ent_pub_destinataire`) ; le fil du destinataire ne lit que ces
//!   lignes, plus, pour un responsable, le contrôle que le lien est encore **communicant** (PD-03).
//! * Notification : e-mail et push **neutres** (aucun texte, D27), le contenu reste dans l'ENT ; mise en file dans la
//!   transaction de la publication, aucun appel fournisseur dans la requête.
use std::collections::{BTreeMap, BTreeSet, HashSet};

use chrono::{DateTime, NaiveDate, Utc};
use domain_eleve::publication::{
    empreinte_diffusion, empreinte_version, lint_minimisation, plan_contenu, plan_creer_publication, valider_criteres, CreerPublication,
    CritereAudience, PublicVise, PublicationRefus, SensCritere, StatutPublication, TypeCritere,
    MOTIF_MAX,
};
use domain_eleve::DomainError;
use ent_auth::Action;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::notifications::{notifier_personne, EnvoiAPlanifier};
use crate::service::{EntDbError, PgEnt, RefusMetier};
use crate::tenant_tx::TenantTx;

/// Types d'événements de la brique.
pub mod types_pub {
    pub const PUBLICATION_PUBLIEE: &str = "publication.publiee";
    pub const PUBLICATION_RETIREE: &str = "publication.retiree";
}

fn refus(r: PublicationRefus) -> EntDbError {
    EntDbError::Refus(RefusMetier::Invalide, r.0)
}

fn introuvable() -> EntDbError {
    EntDbError::Domain(DomainError::NotFound)
}

#[derive(Debug, Clone, Serialize)]
pub struct RubriqueVue {
    pub id: Uuid,
    pub code: String,
    pub libelle: String,
    pub ordre: i16,
    pub actif: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicationVue {
    pub id: Uuid,
    pub nature: String,
    pub statut: String,
    pub rubrique: Option<String>,
    pub titre: String,
    pub chapeau: Option<String>,
    pub corps: String,
    pub public_vise: String,
    pub importance: String,
    pub justification_importance: Option<String>,
    pub affiche_jusqu_au: Option<NaiveDate>,
    pub soumise_le: Option<DateTime<Utc>>,
    pub programmee_le: Option<DateTime<Utc>>,
    pub epinglee_jusqu_au: Option<NaiveDate>,
    pub prise_connaissance_requise: bool,
    pub prise_connaissance_echeance: Option<NaiveDate>,
    pub validee_par_user_id: Option<Uuid>,
    /// Commentaire du valideur quand la publication a été renvoyée.
    pub renvoi_commentaire: Option<String>,
    pub version: i32,
    pub auteur_user_id: Uuid,
    pub criteres: Vec<CritereAudience>,
    pub cree_le: DateTime<Utc>,
    pub publiee_le: Option<DateTime<Utc>>,
    pub nb_destinataires: i64,
    pub nb_lues: i64,
}

/// Ce qui partirait si l'auteur confirme : chiffres et empreinte à renvoyer à la publication.
#[derive(Debug, Clone, Serialize)]
pub struct ApercuPublication {
    pub publication_id: Uuid,
    pub nb_eleves: usize,
    pub nb_destinataires: usize,
    pub nb_eleves_sans_destinataire: usize,
    pub empreinte: String,
    /// Une autre personne doit valider avant publication (tout l'établissement, ou plus de 200 personnes).
    pub validation_requise: bool,
    /// Invitations à relire (minimisation, ANN-135) : jamais bloquantes.
    pub avertissements: Vec<String>,
}

/// Pourquoi un élève est (ou n'est pas) dans l'audience (ANN-131) : un critère par ligne, sans motif de dossier.
#[derive(Debug, Clone, Serialize)]
pub struct RaisonAudience {
    pub sens: SensCritere,
    #[serde(rename = "type")]
    pub type_: TypeCritere,
    pub cible_id: Option<Uuid>,
    pub correspond: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExplicationAudience {
    pub eleve_id: Uuid,
    /// Inclus par au moins un critère et exclu par aucun.
    pub retenu: bool,
    pub raisons: Vec<RaisonAudience>,
    /// Personnes qui seraient informées pour cet élève (responsables joignables, compte).
    pub nb_destinataires: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConfirmationPublication {
    pub empreinte: String,
    pub nb_destinataires: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModifierPublication {
    pub titre: String,
    #[serde(default)]
    pub chapeau: Option<String>,
    pub corps: String,
    /// Remplace les critères quand elle est fournie.
    #[serde(default)]
    pub criteres: Option<Vec<CritereAudience>>,
    /// Remplace la période d'affichage (absente : elle est effacée).
    #[serde(default)]
    pub affiche_jusqu_au: Option<NaiveDate>,
}

/// Une publication telle que la voit son destinataire.
#[derive(Debug, Clone, Serialize)]
pub struct PublicationFil {
    pub id: Uuid,
    pub nature: String,
    pub importance: String,
    pub titre: String,
    pub chapeau: Option<String>,
    pub corps: String,
    pub publiee_le: Option<DateTime<Utc>>,
    pub eleve_id: Option<Uuid>,
    pub lue: bool,
    /// Corrigée après sa publication : `version` > 1 (l'historique se lit côté auteur).
    pub version: i32,
    /// L'auteur demande une prise de connaissance explicite (geste daté, distinct de la lecture).
    pub prise_connaissance_requise: bool,
    pub prise_connaissance_echeance: Option<NaiveDate>,
    pub pris_connaissance: bool,
    /// Épinglée : affichée en tête du fil jusqu'à sa date de fin.
    pub epinglee: bool,
}

struct Audience {
    eleves: Vec<Uuid>,
    destinataires: Vec<(Uuid, Option<Uuid>)>,
    /// Comptes d'élèves (pas de lien de responsable : pas de droit « lien » à l'envoi externe).
    comptes_eleves: BTreeSet<Uuid>,
    eleves_sans_destinataire: usize,
}

#[derive(sqlx::FromRow)]
struct LignePub {
    id: Uuid,
    nature: String,
    statut: String,
    rubrique: Option<String>,
    titre: String,
    chapeau: Option<String>,
    corps: String,
    public_vise: String,
    importance: String,
    justification_importance: Option<String>,
    affiche_jusqu_au: Option<NaiveDate>,
    soumise_le: Option<DateTime<Utc>>,
    programmee_le: Option<DateTime<Utc>>,
    epinglee_jusqu_au: Option<NaiveDate>,
    prise_connaissance_requise: bool,
    prise_connaissance_echeance: Option<NaiveDate>,
    validee_par_user_id: Option<Uuid>,
    renvoi_commentaire: Option<String>,
    version_courante: i32,
    auteur_user_id: Uuid,
    cree_le: DateTime<Utc>,
    publiee_le: Option<DateTime<Utc>>,
    nb_destinataires: i64,
    nb_lues: i64,
}

const SELECT_PUB: &str = "SELECT p.id, p.nature, p.statut, r.code AS rubrique, v.titre, v.chapeau, v.corps,
        p.public_vise, p.importance, p.justification_importance, p.affiche_jusqu_au, p.soumise_le, p.programmee_le, p.epinglee_jusqu_au, p.prise_connaissance_requise, p.prise_connaissance_echeance, p.validee_par_user_id, p.renvoi_commentaire, p.version_courante, p.auteur_user_id,
        p.cree_le, p.publiee_le,
        (SELECT count(*) FROM ent_pub_destinataire d WHERE d.etablissement_id = p.etablissement_id
            AND d.publication_id = p.id AND d.retire_le IS NULL) AS nb_destinataires,
        (SELECT count(*) FROM ent_pub_lecture l WHERE l.etablissement_id = p.etablissement_id
            AND l.publication_id = p.id) AS nb_lues
   FROM ent_pub_publication p
   JOIN ent_pub_version v ON v.etablissement_id = p.etablissement_id AND v.publication_id = p.id
                         AND v.numero = p.version_courante
   LEFT JOIN ent_pub_rubrique r ON r.etablissement_id = p.etablissement_id AND r.id = p.rubrique_id";

#[derive(sqlx::FromRow)]
struct LigneFil {
    id: Uuid,
    nature: String,
    importance: String,
    titre: String,
    chapeau: Option<String>,
    corps: String,
    publiee_le: Option<DateTime<Utc>>,
    eleve_id: Option<Uuid>,
    lue: bool,
    version: i32,
    prise_connaissance_requise: bool,
    prise_connaissance_echeance: Option<NaiveDate>,
    pris_connaissance: bool,
    epinglee: bool,
}

/// Lien « communicant » (PD-03) pour un responsable : sans lui, la ligne n'est pas lisible.
const CONDITION_LIEN: &str = "(d.eleve_id IS NULL OR $3 <> 'parent' OR EXISTS (
        SELECT 1 FROM ent_eleve_lien_communicant c
         WHERE c.etablissement_id = d.etablissement_id AND c.eleve_id = d.eleve_id AND c.user_id = d.user_id))";

fn vue_de(l: LignePub, criteres: Vec<CritereAudience>) -> PublicationVue {
    PublicationVue {
        id: l.id,
        nature: l.nature,
        statut: l.statut,
        rubrique: l.rubrique,
        titre: l.titre,
        chapeau: l.chapeau,
        corps: l.corps,
        public_vise: l.public_vise,
        importance: l.importance,
        justification_importance: l.justification_importance,
        affiche_jusqu_au: l.affiche_jusqu_au,
        soumise_le: l.soumise_le,
        programmee_le: l.programmee_le,
        epinglee_jusqu_au: l.epinglee_jusqu_au,
        prise_connaissance_requise: l.prise_connaissance_requise,
        prise_connaissance_echeance: l.prise_connaissance_echeance,
        validee_par_user_id: l.validee_par_user_id,
        renvoi_commentaire: l.renvoi_commentaire,
        version: l.version_courante,
        auteur_user_id: l.auteur_user_id,
        criteres,
        cree_le: l.cree_le,
        publiee_le: l.publiee_le,
        nb_destinataires: l.nb_destinataires,
        nb_lues: l.nb_lues,
    }
}

async fn criteres_de(
    conn: &mut sqlx::PgConnection,
    etab: Uuid,
    publication: Uuid,
) -> Result<Vec<CritereAudience>, EntDbError> {
    let rows: Vec<(String, String, Option<Uuid>, Option<Uuid>, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "SELECT sens, type, niveau_id, classe_id, groupe_id, eleve_id FROM ent_pub_audience_critere
          WHERE etablissement_id = $1 AND publication_id = $2 ORDER BY type, cree_le, id",
    )
    .bind(etab)
    .bind(publication)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(sens, type_, n, c, g, e)| {
            Some(CritereAudience {
                sens: SensCritere::parse(&sens)?,
                type_: TypeCritere::parse(&type_)?,
                cible_id: n.or(c).or(g).or(e),
            })
        })
        .collect())
}

async fn ecrire_criteres(
    conn: &mut sqlx::PgConnection,
    etab: Uuid,
    publication: Uuid,
    criteres: &[CritereAudience],
) -> Result<(), EntDbError> {
    sqlx::query("DELETE FROM ent_pub_audience_critere WHERE etablissement_id = $1 AND publication_id = $2")
        .bind(etab)
        .bind(publication)
        .execute(&mut *conn)
        .await?;
    for c in criteres {
        let (niveau, classe, groupe, eleve) = match c.type_ {
            TypeCritere::Niveau => (c.cible_id, None, None, None),
            TypeCritere::Classe => (None, c.cible_id, None, None),
            TypeCritere::Groupe => (None, None, c.cible_id, None),
            TypeCritere::Eleve => (None, None, None, c.cible_id),
            TypeCritere::Etablissement => (None, None, None, None),
        };
        sqlx::query(
            "INSERT INTO ent_pub_audience_critere (id, etablissement_id, publication_id, sens, type, niveau_id, classe_id, groupe_id, eleve_id)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
        )
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(publication)
        .bind(c.sens.as_str())
        .bind(c.type_.as_str())
        .bind(niveau)
        .bind(classe)
        .bind(groupe)
        .bind(eleve)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Les cibles existent dans l'établissement ; un auteur limité ne vise que des classes ou des groupes.
async fn verifier_criteres(
    conn: &mut sqlx::PgConnection,
    etab: Uuid,
    criteres: &[CritereAudience],
    limite: &Option<HashSet<Uuid>>,
) -> Result<(), EntDbError> {
    valider_criteres(criteres).map_err(refus)?;
    for c in criteres {
        let table = match c.type_ {
            TypeCritere::Etablissement => {
                if limite.is_some() {
                    return Err(EntDbError::Forbidden);
                }
                continue;
            }
            TypeCritere::Niveau => {
                if limite.is_some() {
                    return Err(EntDbError::Forbidden);
                }
                "ent_niveau"
            }
            TypeCritere::Classe => "ent_classe",
            TypeCritere::Groupe => "ent_groupe",
            TypeCritere::Eleve => "ent_eleve",
        };
        let (n,): (i64,) =
            sqlx::query_as(&format!("SELECT count(*) FROM {table} WHERE etablissement_id = $1 AND id = $2"))
                .bind(etab)
                .bind(c.cible_id)
                .fetch_one(&mut *conn)
                .await?;
        if n == 0 {
            return Err(EntDbError::SaisieInvalide("cible inconnue dans cet établissement"));
        }
    }
    Ok(())
}

async fn eleves_du_critere(
    conn: &mut sqlx::PgConnection,
    etab: Uuid,
    c: &CritereAudience,
    jour: NaiveDate,
) -> Result<BTreeSet<Uuid>, EntDbError> {
    if c.type_ == TypeCritere::Eleve {
        // Un élève choisi n'est visé que tant qu'il est dans l'établissement.
        let r: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM ent_eleve WHERE etablissement_id = $1 AND id = $2 AND (date_sortie IS NULL OR date_sortie > $3)",
        )
        .bind(etab)
        .bind(c.cible_id)
        .bind(jour)
        .fetch_optional(&mut *conn)
        .await?;
        return Ok(r.into_iter().map(|(i,)| i).collect());
    }
    let cibles: Vec<Uuid> = c.cible_id.into_iter().collect();
    crate::campagnes::eleves_de_audience(conn, etab, c.type_.as_str(), &cibles, jour).await
}

async fn eleves_des_criteres(
    conn: &mut sqlx::PgConnection,
    etab: Uuid,
    criteres: &[CritereAudience],
    sens: SensCritere,
    jour: NaiveDate,
) -> Result<BTreeSet<Uuid>, EntDbError> {
    let mut out = BTreeSet::new();
    for c in criteres.iter().filter(|c| c.sens == sens) {
        out.extend(eleves_du_critere(conn, etab, c, jour).await?);
    }
    Ok(out)
}

/// Audience résolue : élèves (inclusions − exclusions), puis comptes à informer. Hors périmètre de l'auteur : refus.
async fn resoudre_audience_pub(
    conn: &mut sqlx::PgConnection,
    etab: Uuid,
    criteres: &[CritereAudience],
    public: PublicVise,
    limite: &Option<HashSet<Uuid>>,
) -> Result<Audience, EntDbError> {
    let (jour,): (NaiveDate,) = sqlx::query_as("SELECT ent_aujourdhui_etab($1)").bind(etab).fetch_one(&mut *conn).await?;
    let inclus = eleves_des_criteres(conn, etab, criteres, SensCritere::Inclure, jour).await?;
    let exclus = eleves_des_criteres(conn, etab, criteres, SensCritere::Exclure, jour).await?;
    let eleves: Vec<Uuid> = inclus.difference(&exclus).copied().collect();
    if let Some(permis) = limite {
        if eleves.iter().any(|e| !permis.contains(e)) {
            return Err(EntDbError::Forbidden);
        }
    }
    let mut destinataires: BTreeSet<(Uuid, Option<Uuid>)> = BTreeSet::new();
    let mut comptes_eleves = BTreeSet::new();
    let mut avec_destinataire: HashSet<Uuid> = HashSet::new();
    if !eleves.is_empty() {
        if public.touche_responsables() {
            let rows: Vec<(Uuid, Uuid)> = sqlx::query_as(
                "SELECT DISTINCT l.user_id, l.eleve_id
                   FROM ent_eleve_lien_sollicitable l
                   JOIN ent_membership m ON m.user_id = l.user_id AND m.etablissement_id = l.etablissement_id
                  WHERE l.etablissement_id = $1 AND l.eleve_id = ANY($2)
                    AND l.user_id IS NOT NULL AND l.autorite_parentale AND m.role = 'parent'",
            )
            .bind(etab)
            .bind(&eleves)
            .fetch_all(&mut *conn)
            .await?;
            for (u, e) in rows {
                destinataires.insert((u, Some(e)));
                avec_destinataire.insert(e);
            }
        }
        // Un élève majeur reçoit en son nom même si le public visé est « responsables » (PD-07).
        let majeurs = if public.touche_eleves() {
            HashSet::new()
        } else {
            crate::documents_coffre::majeurs_parmi(conn, etab, &eleves, jour).await?
        };
        let cibles: Vec<Uuid> =
            if public.touche_eleves() { eleves.clone() } else { majeurs.into_iter().collect() };
        if !cibles.is_empty() {
            let rows: Vec<(Uuid, Uuid)> = sqlx::query_as(
                "SELECT user_id, eleve_id FROM ent_eleve_compte WHERE etablissement_id = $1 AND eleve_id = ANY($2)",
            )
            .bind(etab)
            .bind(&cibles)
            .fetch_all(&mut *conn)
            .await?;
            for (u, e) in rows {
                destinataires.insert((u, Some(e)));
                comptes_eleves.insert(u);
                avec_destinataire.insert(e);
            }
        }
    }
    let sans = eleves.iter().filter(|e| !avec_destinataire.contains(e)).count();
    Ok(Audience {
        eleves,
        destinataires: destinataires.into_iter().collect(),
        comptes_eleves,
        eleves_sans_destinataire: sans,
    })
}

async fn annee_courante(conn: &mut sqlx::PgConnection, etab: Uuid) -> Result<Uuid, EntDbError> {
    let (jour,): (NaiveDate,) = sqlx::query_as("SELECT ent_aujourdhui_etab($1)").bind(etab).fetch_one(&mut *conn).await?;
    let r: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM ent_annee_scolaire WHERE etablissement_id = $1
          ORDER BY (date_debut <= $2 AND date_fin >= $2) DESC, date_debut DESC LIMIT 1",
    )
    .bind(etab)
    .bind(jour)
    .fetch_optional(&mut *conn)
    .await?;
    r.map(|(i,)| i).ok_or(EntDbError::ConflitDossier("aucune année scolaire dans l'établissement"))
}

async fn journal_pub(
    conn: &mut sqlx::PgConnection,
    etab: Uuid,
    publication: Uuid,
    acte: &str,
    acteur: Uuid,
    motif: Option<&str>,
) -> Result<(), EntDbError> {
    sqlx::query(
        "INSERT INTO ent_pub_journal (id, etablissement_id, publication_id, acte, acteur_user_id, motif)
         VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(Uuid::new_v4())
    .bind(etab)
    .bind(publication)
    .bind(acte)
    .bind(acteur)
    .bind(motif)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Brouillon lisible par son seul auteur : (nature, public, version courante, empreinte de la version).
struct Brouillon {
    public: PublicVise,
    version: i32,
    empreinte: String,
    statut: String,
    auteur: Uuid,
    validee_empreinte: Option<String>,
}

async fn charger(
    conn: &mut sqlx::PgConnection,
    etab: Uuid,
    id: Uuid,
    verrou: bool,
) -> Result<Brouillon, EntDbError> {
    let sql = format!(
        "SELECT p.public_vise, p.version_courante, v.empreinte, p.statut, p.auteur_user_id, p.validee_empreinte
           FROM ent_pub_publication p
           JOIN ent_pub_version v ON v.etablissement_id = p.etablissement_id AND v.publication_id = p.id
                                 AND v.numero = p.version_courante
          WHERE p.etablissement_id = $1 AND p.id = $2{}",
        if verrou { " FOR UPDATE OF p" } else { "" }
    );
    let r: Option<(String, i32, String, String, Uuid, Option<String>)> =
        sqlx::query_as(&sql).bind(etab).bind(id).fetch_optional(&mut *conn).await?;
    let (public, version, empreinte, statut, auteur, validee_empreinte) = r.ok_or_else(introuvable)?;
    Ok(Brouillon {
        public: PublicVise::parse(&public).ok_or(EntDbError::ConflitDossier("public inconnu"))?,
        version,
        empreinte,
        statut,
        auteur,
        validee_empreinte,
    })
}

/// Écrit la diffusion : destinataires résolus, état publié, journal, événement et notifications neutres. Partagée par la
/// publication immédiate et par la publication programmée.
async fn diffuser(
    tx: &mut TenantTx<'_>,
    etab: Uuid,
    id: Uuid,
    acteur: Uuid,
    version: i32,
    a: &Audience,
) -> Result<(), EntDbError> {
    let nb_users: BTreeSet<Uuid> = a.destinataires.iter().map(|(u, _)| *u).collect();
        for (u, e) in &a.destinataires {
            sqlx::query(
                "INSERT INTO ent_pub_destinataire (id, etablissement_id, publication_id, user_id, eleve_id)
                 VALUES ($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
            )
            .bind(Uuid::new_v4())
            .bind(etab)
            .bind(id)
            .bind(u)
            .bind(e)
            .execute(&mut **tx)
            .await?;
        }
        sqlx::query(
            "UPDATE ent_pub_publication SET statut = 'publiee', publiee_le = now(), publiee_par_user_id = $3, modifie_le = now()
              WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(id)
        .bind(acteur)
        .execute(&mut **tx)
        .await?;
        journal_pub(tx, etab, id, "publiee", acteur, None).await?;
        let (titre,): (String,) = sqlx::query_as(
            "SELECT titre FROM ent_pub_version WHERE etablissement_id = $1 AND publication_id = $2 AND numero = $3",
        )
        .bind(etab)
        .bind(id)
        .bind(version)
        .fetch_one(&mut **tx)
        .await?;
        crate::accords_service::publier_evt(
            tx,
            etab,
            types_pub::PUBLICATION_PUBLIEE,
            id,
            None,
            acteur,
            serde_json::json!({ "publication_id": id, "destinataires": nb_users.len() }),
        )
        .await?;
        let maintenant = Utc::now();
        let mut vus: BTreeSet<Uuid> = BTreeSet::new();
        for (u, e) in &a.destinataires {
            if !vus.insert(*u) {
                continue;
            }
            let compte_eleve = a.comptes_eleves.contains(u);
            notifier_personne(
                tx,
                EnvoiAPlanifier {
                    etablissement_id: etab,
                    user_id: *u,
                    kind: "annonce",
                    titre: &titre,
                    corps: "Information de l'établissement, à lire dans l'ENT.",
                    eleve_id: *e,
                    notification_id: None,
                    source_type: "systeme",
                    source_id: id,
                    cle_dedup: format!("pub:{id}"),
                    droit_requis: if compte_eleve { None } else { Some("lien") },
                    regroupable: false,
                    canaux_voulus: &["email", "push"],
                },
                id,
                maintenant,
            )
            .await?;
        }
    Ok(())
}

/// Ce que doit réunir une diffusion (immédiate ou programmée) : au moins un destinataire, la validation exigée par le
/// seuil, l'empreinte validée si la publication a été validée, et l'empreinte que l'auteur a confirmée.
fn exiger_confirmation(
    b: &Brouillon,
    criteres: &[CritereAudience],
    a: &Audience,
    conf: &ConfirmationPublication,
) -> Result<(), EntDbError> {
    let nb_users: BTreeSet<Uuid> = a.destinataires.iter().map(|(u, _)| *u).collect();
    let empreinte = empreinte_diffusion(&b.empreinte, criteres, &a.destinataires);
    if a.destinataires.is_empty() {
        return Err(EntDbError::SaisieInvalide("aucun destinataire"));
    }
    if b.statut == "brouillon" && domain_eleve::publication::validation_requise(criteres, nb_users.len()) {
        return Err(EntDbError::Refus(
            RefusMetier::Conflit,
            "cette publication se valide d'abord par une autre personne : soumettez-la",
        ));
    }
    if b.statut == "validee" && b.validee_empreinte.as_deref() != Some(empreinte.as_str()) {
        return Err(EntDbError::Refus(
            RefusMetier::Conflit,
            "le texte ou les destinataires ont changé depuis la validation : à soumettre de nouveau",
        ));
    }
    if conf.empreinte != empreinte || conf.nb_destinataires != nb_users.len() {
        return Err(EntDbError::ConflitDossier(
            "les destinataires ou le texte ont changé depuis l'aperçu : refaire l'aperçu",
        ));
    }
    Ok(())
}

/// Minimisation (ANN-135) : mots et numéros qui n'ont rien à faire dans une information de masse, et nom d'un élève
/// de l'audience cité dans le texte.
async fn avertissements_de(
    conn: &mut sqlx::PgConnection,
    etab: Uuid,
    publication: Uuid,
    version: i32,
    eleves: &[Uuid],
) -> Result<Vec<String>, EntDbError> {
    let (titre, chapeau, corps): (String, Option<String>, String) = sqlx::query_as(
        "SELECT titre, chapeau, corps FROM ent_pub_version WHERE etablissement_id = $1 AND publication_id = $2 AND numero = $3",
    )
    .bind(etab)
    .bind(publication)
    .bind(version)
    .fetch_one(&mut *conn)
    .await?;
    let mut out: Vec<String> =
        lint_minimisation(&titre, chapeau.as_deref(), &corps).into_iter().map(String::from).collect();
    if !eleves.is_empty() {
        let tout = format!("{titre} {} {corps}", chapeau.unwrap_or_default()).to_lowercase();
        let noms: Vec<(String, String)> = sqlx::query_as(
            "SELECT lower(prenom), lower(nom) FROM ent_eleve WHERE etablissement_id = $1 AND id = ANY($2)",
        )
        .bind(etab)
        .bind(eleves)
        .fetch_all(&mut *conn)
        .await?;
        if noms.iter().any(|(p, n)| {
            p.chars().count() >= 3
                && n.chars().count() >= 3
                && (tout.contains(&format!("{p} {n}")) || tout.contains(&format!("{n} {p}")))
        }) {
            out.push("le nom d'un élève figure dans le texte : une information de masse ne nomme pas un élève".into());
        }
    }
    Ok(out)
}

impl PgEnt {
    async fn pub_vue(&self, etab: Uuid, id: Uuid) -> Result<PublicationVue, EntDbError> {
        let mut conn = TenantTx::begin(self.pool(), etab).await?;
        let l: Option<LignePub> = sqlx::query_as(&format!("{SELECT_PUB} WHERE p.etablissement_id = $1 AND p.id = $2"))
            .bind(etab)
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?;
        let l = l.ok_or_else(introuvable)?;
        let criteres = criteres_de(&mut conn, etab, id).await?;
        Ok(vue_de(l, criteres))
    }

    /// Une publication d'un auteur limité n'est visible que par lui ; un auteur établissement voit tout (hors brouillons
    /// d'autrui, PD-04).
    async fn pub_visible(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<(PublicationVue, Option<HashSet<Uuid>>), EntDbError> {
        let limite = self.limite_publieur(etab, user, role).await?;
        let v = self.pub_vue(etab, id).await?;
        if v.statut == "brouillon" && v.auteur_user_id != user {
            return Err(introuvable());
        }
        if limite.is_some() && v.auteur_user_id != user {
            return Err(introuvable());
        }
        Ok((v, limite))
    }

    // ───────────────────────────── Publications ─────────────────────────────

    pub async fn pub_creer_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        cmd: CreerPublication,
    ) -> Result<PublicationVue, EntDbError> {
        let limite = self.limite_publieur(etab, user, role).await?;
        let cmd = CreerPublication { etablissement_id: etab, auteur_user_id: user, ..cmd };
        let plan = plan_creer_publication(cmd).map_err(refus)?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        verifier_criteres(&mut tx, etab, &plan.criteres, &limite).await?;
        let rubrique: Option<Uuid> = match &plan.rubrique_code {
            None => None,
            Some(code) => {
                let r: Option<(Uuid,)> = sqlx::query_as(
                    "SELECT id FROM ent_pub_rubrique WHERE etablissement_id = $1 AND code = $2 AND actif",
                )
                .bind(etab)
                .bind(code)
                .fetch_optional(&mut *tx)
                .await?;
                Some(r.ok_or(EntDbError::SaisieInvalide("rubrique inconnue ou désactivée"))?.0)
            }
        };
        let annee = annee_courante(&mut tx, etab).await?;
        sqlx::query(
            "INSERT INTO ent_pub_publication
                (id, etablissement_id, nature, rubrique_id, trame_code, auteur_user_id, statut, public_vise, importance,
                 justification_importance, annee_scolaire_id, affiche_jusqu_au)
             VALUES ($1,$2,$3,$4,$5,$6,'brouillon',$7,$8,$9,$10,$11)",
        )
        .bind(plan.id)
        .bind(etab)
        .bind(plan.nature.as_str())
        .bind(rubrique)
        .bind(plan.trame_code)
        .bind(user)
        .bind(plan.public_vise.as_str())
        .bind(plan.importance.as_str())
        .bind(&plan.justification_importance)
        .bind(annee)
        .bind(plan.affiche_jusqu_au)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO ent_pub_version (id, etablissement_id, publication_id, numero, titre, chapeau, corps, empreinte, cree_par_user_id)
             VALUES ($1,$2,$3,1,$4,$5,$6,$7,$8)",
        )
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(plan.id)
        .bind(&plan.titre)
        .bind(&plan.chapeau)
        .bind(&plan.corps)
        .bind(&plan.empreinte)
        .bind(user)
        .execute(&mut *tx)
        .await?;
        ecrire_criteres(&mut tx, etab, plan.id, &plan.criteres).await?;
        journal_pub(&mut tx, etab, plan.id, "creee", user, None).await?;
        tx.commit().await?;
        self.pub_vue(etab, plan.id).await
    }

    pub async fn pub_modifier_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
        m: ModifierPublication,
    ) -> Result<PublicationVue, EntDbError> {
        let limite = self.limite_publieur(etab, user, role).await?;
        let (titre, chapeau, corps) = plan_contenu(&m.titre, m.chapeau.as_deref(), &m.corps).map_err(refus)?;
        domain_eleve::publication::valider_affichage(m.affiche_jusqu_au, domain_eleve::horloge::jour_paris())
            .map_err(refus)?;
        let empreinte = empreinte_version(&titre, chapeau.as_deref(), &corps);
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let b = charger(&mut tx, etab, id, true).await?;
        if b.auteur != user {
            return Err(introuvable());
        }
        if b.statut != "brouillon" && b.statut != "renvoyee" {
            return Err(EntDbError::ConflitDossier("seul un brouillon se modifie (une publication se retire)"));
        }
        if let Some(criteres) = &m.criteres {
            verifier_criteres(&mut tx, etab, criteres, &limite).await?;
            ecrire_criteres(&mut tx, etab, id, criteres).await?;
        }
        let numero = b.version + 1;
        sqlx::query(
            "INSERT INTO ent_pub_version (id, etablissement_id, publication_id, numero, titre, chapeau, corps, empreinte, cree_par_user_id)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
        )
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(id)
        .bind(numero)
        .bind(&titre)
        .bind(&chapeau)
        .bind(&corps)
        .bind(&empreinte)
        .bind(user)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE ent_pub_publication SET version_courante = $3, affiche_jusqu_au = $4, modifie_le = now(),
                    statut = CASE WHEN statut = 'renvoyee' THEN 'brouillon' ELSE statut END
              WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(id)
        .bind(numero)
        .bind(m.affiche_jusqu_au)
        .execute(&mut *tx)
        .await?;
        journal_pub(&mut tx, etab, id, "modifiee", user, None).await?;
        tx.commit().await?;
        self.pub_vue(etab, id).await
    }

    pub async fn pub_lire_une_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<PublicationVue, EntDbError> {
        Ok(self.pub_visible(etab, user, role, id).await?.0)
    }

    pub async fn pub_mes_publications_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
    ) -> Result<Vec<PublicationVue>, EntDbError> {
        let limite = self.limite_publieur(etab, user, role).await?;
        let mut conn = TenantTx::begin(self.pool(), etab).await?;
        let lignes: Vec<LignePub> = sqlx::query_as(&format!(
            "{SELECT_PUB} WHERE p.etablissement_id = $1
               AND (p.statut <> 'brouillon' OR p.auteur_user_id = $2)
               AND ($3::boolean = false OR p.auteur_user_id = $2)
             ORDER BY p.cree_le DESC LIMIT 200"
        ))
        .bind(etab)
        .bind(user)
        .bind(limite.is_some())
        .fetch_all(&mut *conn)
        .await?;
        let mut out = Vec::with_capacity(lignes.len());
        for l in lignes {
            let c = criteres_de(&mut conn, etab, l.id).await?;
            out.push(vue_de(l, c));
        }
        Ok(out)
    }

    async fn calculer_audience_pub(
        &self,
        etab: Uuid,
        limite: &Option<HashSet<Uuid>>,
        id: Uuid,
        public: PublicVise,
        conn: &mut sqlx::PgConnection,
    ) -> Result<(Audience, Vec<CritereAudience>), EntDbError> {
        let criteres = criteres_de(conn, etab, id).await?;
        verifier_criteres(conn, etab, &criteres, limite).await?;
        let audience = resoudre_audience_pub(conn, etab, &criteres, public, limite).await?;
        Ok((audience, criteres))
    }

    /// Aperçu : rien ne part. Rend les chiffres et l'empreinte que la publication devra reprendre.
    pub async fn pub_apercu_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<ApercuPublication, EntDbError> {
        let limite = self.limite_publieur(etab, user, role).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let b = charger(&mut tx, etab, id, false).await?;
        if b.auteur != user {
            return Err(introuvable());
        }
        if b.statut != "brouillon" && b.statut != "validee" {
            return Err(EntDbError::ConflitDossier("seul un brouillon ou une publication validée a un aperçu"));
        }
        let (a, criteres) = self.calculer_audience_pub(etab, &limite, id, b.public, &mut tx).await?;
        if a.destinataires.is_empty() {
            return Err(EntDbError::SaisieInvalide("aucun destinataire : la publication n'atteindrait personne"));
        }
        let empreinte = empreinte_diffusion(&b.empreinte, &criteres, &a.destinataires);
        let avertissements = avertissements_de(&mut tx, etab, id, b.version, &a.eleves).await?;
        if b.statut == "brouillon" {
            journal_pub(&mut tx, etab, id, "apercu", user, None).await?;
        }
        tx.commit().await?;
        let nb_users: BTreeSet<Uuid> = a.destinataires.iter().map(|(u, _)| *u).collect();
        // Déjà validée : il ne reste qu'à publier.
        let validation_requise =
            b.statut == "brouillon" && domain_eleve::publication::validation_requise(&criteres, nb_users.len());
        Ok(ApercuPublication {
            validation_requise,
            publication_id: id,
            nb_eleves: a.eleves.len(),
            nb_destinataires: nb_users.len(),
            nb_eleves_sans_destinataire: a.eleves_sans_destinataire,
            empreinte,
            avertissements,
        })
    }

    /// Publication confirmée : l'audience est **recalculée** ; tout écart avec l'aperçu confirmé est refusé.
    pub async fn pub_publier_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
        conf: ConfirmationPublication,
    ) -> Result<PublicationVue, EntDbError> {
        let limite = self.limite_publieur(etab, user, role).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let b = charger(&mut tx, etab, id, true).await?;
        if b.auteur != user {
            return Err(introuvable());
        }
        match b.statut.as_str() {
            "brouillon" | "validee" => {}
            "publiee" => return Err(EntDbError::ConflitDossier("publication déjà publiée")),
            _ => return Err(EntDbError::ConflitDossier("la publication n'est plus publiable")),
        }
        if !StatutPublication::Brouillon.peut_passer_a(StatutPublication::Publiee) {
            return Err(EntDbError::ConflitDossier("transition interdite"));
        }
        let (a, criteres) = self.calculer_audience_pub(etab, &limite, id, b.public, &mut tx).await?;
        exiger_confirmation(&b, &criteres, &a, &conf)?;
        diffuser(&mut tx, etab, id, user, b.version, &a).await?;
        tx.commit().await?;
        self.pub_vue(etab, id).await
    }

    /// Retrait : motif obligatoire ; ce qui n'est pas encore parti est annulé, les avis non lus disparaissent ;
    /// ce qui a été lu a été lu (dit à l'auteur). Un auteur limité ne retire que les siennes.
    pub async fn pub_retirer_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
        motif: &str,
    ) -> Result<PublicationVue, EntDbError> {
        let limite = self.limite_publieur(etab, user, role).await?;
        let motif = domain_eleve::publication::assainir_texte(motif, false).map_err(refus)?;
        if motif.is_empty() || motif.chars().count() > MOTIF_MAX {
            return Err(EntDbError::SaisieInvalide("motif du retrait : 1 à 300 caractères"));
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let b = charger(&mut tx, etab, id, true).await?;
        if limite.is_some() && b.auteur != user {
            return Err(introuvable());
        }
        if b.statut == "brouillon" && b.auteur != user {
            return Err(introuvable());
        }
        let cible = StatutPublication::Retiree;
        let actuel = StatutPublication::parse(&b.statut).ok_or(EntDbError::ConflitDossier("état inconnu"))?;
        if !actuel.peut_passer_a(cible) {
            return Err(EntDbError::ConflitDossier("la publication est déjà retirée ou n'est plus retirable"));
        }
        sqlx::query(
            "UPDATE ent_pub_publication
                SET statut = 'retiree', retiree_le = now(), retiree_par_user_id = $3, retrait_motif = $4, modifie_le = now()
              WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(id)
        .bind(user)
        .bind(&motif)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "DELETE FROM ent_notification
              WHERE etablissement_id = $1 AND lu_le IS NULL
                AND id IN (SELECT notification_id FROM ent_notification_envoi
                            WHERE etablissement_id = $1 AND source_type = 'systeme' AND source_id = $2
                              AND notification_id IS NOT NULL)",
        )
        .bind(etab)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE ent_notification_envoi SET statut = 'annule', traite_le = now()
              WHERE etablissement_id = $1 AND source_type = 'systeme' AND source_id = $2 AND statut = 'en_attente'",
        )
        .bind(etab)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        journal_pub(&mut tx, etab, id, "retiree", user, Some(&motif)).await?;
        if actuel == StatutPublication::Publiee {
            crate::accords_service::publier_evt(
                &mut tx,
                etab,
                types_pub::PUBLICATION_RETIREE,
                id,
                None,
                user,
                serde_json::json!({ "publication_id": id }),
            )
            .await?;
        }
        tx.commit().await?;
        self.pub_vue(etab, id).await
    }

    // ───────────────────────────── Côté destinataire ─────────────────────────────

    /// Fil du destinataire : ce qui lui a été adressé et reste publié, l'important d'abord.
    pub async fn pub_fil_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
    ) -> Result<Vec<PublicationFil>, EntDbError> {
        let mut conn = TenantTx::begin(self.pool(), etab).await?;
        let rows: Vec<LigneFil> = sqlx::query_as(&format!(
            "SELECT p.id, p.nature, p.importance, v.titre, v.chapeau, v.corps, p.publiee_le, d.eleve_id,
                    (l.user_id IS NOT NULL AND COALESCE(l.version_numero, 0) >= p.version_fond) AS lue,
                    p.version_courante AS version,
                    p.prise_connaissance_requise, p.prise_connaissance_echeance,
                    (l.pris_connaissance_le IS NOT NULL AND COALESCE(l.version_numero, 0) >= p.version_fond) AS pris_connaissance,
                    COALESCE(p.epinglee_jusqu_au >= ent_aujourdhui_etab(p.etablissement_id), false) AS epinglee
               FROM ent_pub_destinataire d
               JOIN ent_pub_publication p ON p.etablissement_id = d.etablissement_id AND p.id = d.publication_id
                                         AND p.statut = 'publiee'
               JOIN ent_pub_version v ON v.etablissement_id = p.etablissement_id AND v.publication_id = p.id
                                     AND v.numero = p.version_courante
               LEFT JOIN ent_pub_lecture l ON l.etablissement_id = p.etablissement_id AND l.publication_id = p.id
                                          AND l.user_id = d.user_id
              WHERE d.etablissement_id = $1 AND d.user_id = $2 AND d.retire_le IS NULL AND {CONDITION_LIEN}
                AND (p.affiche_jusqu_au IS NULL OR p.affiche_jusqu_au >= ent_aujourdhui_etab(p.etablissement_id))
              ORDER BY epinglee DESC, (p.importance = 'importante') DESC, p.publiee_le DESC, p.id
              LIMIT 300"
        ))
        .bind(etab)
        .bind(user)
        .bind(role)
        .fetch_all(&mut *conn)
        .await?;
        let mut vus = HashSet::new();
        Ok(rows
            .into_iter()
            .filter(|r| vus.insert(r.id))
            .map(|r| PublicationFil {
                id: r.id,
                nature: r.nature,
                importance: r.importance,
                titre: r.titre,
                chapeau: r.chapeau,
                corps: r.corps,
                publiee_le: r.publiee_le,
                eleve_id: r.eleve_id,
                lue: r.lue,
                version: r.version,
                prise_connaissance_requise: r.prise_connaissance_requise,
                prise_connaissance_echeance: r.prise_connaissance_echeance,
                pris_connaissance: r.pris_connaissance,
                epinglee: r.epinglee,
            })
            .collect())
    }

    /// Marque la publication lue (un jour, pas une heure) ; refusée si elle n'est pas adressée à ce compte.
    pub async fn pub_marquer_lue_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<(), EntDbError> {
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let ok: Option<(i32,)> = sqlx::query_as(&format!(
            "SELECT p.version_courante
               FROM ent_pub_destinataire d
               JOIN ent_pub_publication p ON p.etablissement_id = d.etablissement_id AND p.id = d.publication_id
                                         AND p.statut = 'publiee'
              WHERE d.etablissement_id = $1 AND d.user_id = $2 AND d.publication_id = $4 AND d.retire_le IS NULL
                AND {CONDITION_LIEN}
              LIMIT 1"
        ))
        .bind(etab)
        .bind(user)
        .bind(role)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        let (version,) = ok.ok_or_else(introuvable)?;
        sqlx::query(
            "INSERT INTO ent_pub_lecture (etablissement_id, publication_id, user_id, lu_le, version_numero)
             VALUES ($1,$2,$3, ent_aujourdhui_etab($1), $4)
             ON CONFLICT (etablissement_id, publication_id, user_id)
             DO UPDATE SET version_numero = EXCLUDED.version_numero, lu_le = EXCLUDED.lu_le",
        )
        .bind(etab)
        .bind(id)
        .bind(user)
        .bind(version)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

impl PgEnt {
    /// Droit de publier et portée de l'auteur : `None` = tout l'établissement, `Some(élèves)` = périmètre limité.
    pub(crate) async fn limite_publieur(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
    ) -> Result<Option<HashSet<Uuid>>, EntDbError> {
        self.exiger_action_quelconque(etab, user, role, Action::AnnoncesPublier).await?;
        self.eleves_autorises(etab, user, role, Action::AnnoncesPublier).await
    }

    pub async fn pub_rubriques_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
    ) -> Result<Vec<RubriqueVue>, EntDbError> {
        self.limite_publieur(etab, user, role).await?;
        let rows: Vec<(Uuid, String, String, i16, bool)> = sqlx::query_as(
            "SELECT id, code, libelle, ordre, actif FROM ent_pub_rubrique
              WHERE etablissement_id = $1 ORDER BY ordre, libelle",
        )
        .bind(etab)
        .fetch_all(&mut *TenantTx::begin(self.pool(), etab).await?)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, code, libelle, ordre, actif)| RubriqueVue { id, code, libelle, ordre, actif })
            .collect())
    }

    /// Crée une rubrique (liste courte, D-023) : réservé à qui publie pour tout l'établissement.
    pub async fn pub_rubrique_creer_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        code: &str,
        libelle: &str,
        ordre: i16,
    ) -> Result<RubriqueVue, EntDbError> {
        if self.limite_publieur(etab, user, role).await?.is_some() {
            return Err(EntDbError::Forbidden);
        }
        let code = code.trim().to_ascii_lowercase();
        let libelle = domain_eleve::publication::assainir_texte(libelle, false).map_err(refus)?;
        if libelle.is_empty() || libelle.chars().count() > 80 {
            return Err(EntDbError::SaisieInvalide("libellé de rubrique : 1 à 80 caractères"));
        }
        if code.len() < 2
            || code.len() > 40
            || !code.starts_with(|c: char| c.is_ascii_lowercase())
            || !code.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            return Err(EntDbError::SaisieInvalide("code de rubrique : minuscules, chiffres et _ (2 à 40)"));
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let (nb,): (i64,) = sqlx::query_as("SELECT count(*) FROM ent_pub_rubrique WHERE etablissement_id = $1")
            .bind(etab)
            .fetch_one(&mut *tx)
            .await?;
        if nb >= 20 {
            return Err(EntDbError::Refus(RefusMetier::Conflit, "liste de rubriques déjà longue (20 au plus)"));
        }
        sqlx::query(
            "INSERT INTO ent_pub_rubrique (id, etablissement_id, code, libelle, ordre)
             VALUES ($1,$2,$3,$4,$5) ON CONFLICT (etablissement_id, code) DO NOTHING",
        )
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(&code)
        .bind(&libelle)
        .bind(ordre)
        .execute(&mut *tx)
        .await?;
        let (id, libelle, ordre, actif): (Uuid, String, i16, bool) = sqlx::query_as(
            "SELECT id, libelle, ordre, actif FROM ent_pub_rubrique WHERE etablissement_id = $1 AND code = $2",
        )
        .bind(etab)
        .bind(&code)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(RubriqueVue { id, code, libelle, ordre, actif })
    }
}

impl PgEnt {
    /// Nouveau brouillon à partir d'une publication passée (ANN-132) : texte et critères repris, audience **recalculée** à
    /// l'aperçu, période d'affichage effacée. Les droits et la portée de l'auteur sont rejugés comme pour une création.
    pub async fn pub_dupliquer_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<PublicationVue, EntDbError> {
        let (v, _) = self.pub_visible(etab, user, role, id).await?;
        let cmd = CreerPublication {
            etablissement_id: etab,
            auteur_user_id: user,
            nature: v.nature,
            rubrique_code: v.rubrique,
            titre: v.titre,
            chapeau: v.chapeau,
            corps: v.corps,
            public_vise: v.public_vise,
            importance: v.importance,
            justification_importance: v.justification_importance,
            affiche_jusqu_au: None,
            criteres: v.criteres,
        };
        self.pub_creer_for_actor(etab, user, role, cmd).await
    }

    /// « Pourquoi cette personne est (ou n'est pas) dans l'audience » (ANN-131) : critère par critère, sans rien révéler
    /// du dossier de l'élève. Un auteur limité ne l'interroge que pour ses élèves.
    pub async fn pub_pourquoi_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
        eleve: Uuid,
    ) -> Result<ExplicationAudience, EntDbError> {
        let (v, limite) = self.pub_visible(etab, user, role, id).await?;
        if limite.as_ref().is_some_and(|p| !p.contains(&eleve)) {
            return Err(introuvable());
        }
        let public = PublicVise::parse(&v.public_vise).ok_or(EntDbError::ConflitDossier("public inconnu"))?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let (jour,): (NaiveDate,) =
            sqlx::query_as("SELECT ent_aujourdhui_etab($1)").bind(etab).fetch_one(&mut *tx).await?;
        let (mut inclus, mut exclu) = (false, false);
        let mut raisons = Vec::with_capacity(v.criteres.len());
        for c in &v.criteres {
            let correspond = eleves_du_critere(&mut tx, etab, c, jour).await?.contains(&eleve);
            match c.sens {
                SensCritere::Inclure => inclus |= correspond,
                SensCritere::Exclure => exclu |= correspond,
            }
            raisons.push(RaisonAudience { sens: c.sens, type_: c.type_, cible_id: c.cible_id, correspond });
        }
        let seul = [CritereAudience { sens: SensCritere::Inclure, type_: TypeCritere::Eleve, cible_id: Some(eleve) }];
        let a = resoudre_audience_pub(&mut tx, etab, &seul, public, &None).await?;
        let nb: BTreeSet<Uuid> = a.destinataires.iter().map(|(u, _)| *u).collect();
        Ok(ExplicationAudience { eleve_id: eleve, retenu: inclus && !exclu, raisons, nb_destinataires: nb.len() })
    }
}

// ───────────────────────────── Validation à quatre yeux (AN2a) ─────────────────────────────

impl PgEnt {
    /// Droit de valider : publier pour tout l'établissement (une autre personne que l'auteur).
    async fn exiger_valideur(&self, etab: Uuid, user: Uuid, role: &str) -> Result<(), EntDbError> {
        if self.limite_publieur(etab, user, role).await?.is_some() {
            return Err(EntDbError::Forbidden);
        }
        Ok(())
    }

    /// L'auteur demande la validation d'un brouillon (ou d'une publication renvoyée) : l'audience est résolue, une
    /// audience vide est refusée. Rien n'est diffusé.
    pub async fn pub_soumettre_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<PublicationVue, EntDbError> {
        let limite = self.limite_publieur(etab, user, role).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let b = charger(&mut tx, etab, id, true).await?;
        if b.auteur != user {
            return Err(introuvable());
        }
        let actuel = StatutPublication::parse(&b.statut).ok_or(EntDbError::ConflitDossier("état inconnu"))?;
        if !actuel.peut_passer_a(StatutPublication::Soumise) {
            return Err(EntDbError::ConflitDossier("seul un brouillon ou une publication renvoyée se soumet"));
        }
        let (a, _) = self.calculer_audience_pub(etab, &limite, id, b.public, &mut tx).await?;
        if a.destinataires.is_empty() {
            return Err(EntDbError::SaisieInvalide("aucun destinataire : la publication n'atteindrait personne"));
        }
        sqlx::query(
            "UPDATE ent_pub_publication SET statut = 'soumise', soumise_le = now(), modifie_le = now()
              WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        journal_pub(&mut tx, etab, id, "soumise", user, None).await?;
        tx.commit().await?;
        self.pub_vue(etab, id).await
    }

    /// File du valideur : publications soumises par d'autres.
    pub async fn pub_a_valider_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
    ) -> Result<Vec<PublicationVue>, EntDbError> {
        self.exiger_valideur(etab, user, role).await?;
        let mut conn = TenantTx::begin(self.pool(), etab).await?;
        let lignes: Vec<LignePub> = sqlx::query_as(&format!(
            "{SELECT_PUB} WHERE p.etablissement_id = $1 AND p.statut = 'soumise' AND p.auteur_user_id <> $2
             ORDER BY p.soumise_le, p.id LIMIT 200"
        ))
        .bind(etab)
        .bind(user)
        .fetch_all(&mut *conn)
        .await?;
        let mut out = Vec::with_capacity(lignes.len());
        for l in lignes {
            let c = criteres_de(&mut conn, etab, l.id).await?;
            out.push(vue_de(l, c));
        }
        Ok(out)
    }

    /// Charge une publication soumise pour le valideur ; refuse l'auteur (quatre yeux).
    async fn charger_pour_valideur(
        &self,
        tx: &mut TenantTx<'_>,
        etab: Uuid,
        user: Uuid,
        id: Uuid,
        verrou: bool,
    ) -> Result<Brouillon, EntDbError> {
        let b = charger(tx, etab, id, verrou).await?;
        if b.auteur == user {
            return Err(EntDbError::Refus(RefusMetier::Interdit, "l'auteur ne valide pas sa propre publication"));
        }
        if b.statut != "soumise" {
            return Err(EntDbError::ConflitDossier("la publication n'est pas en attente de validation"));
        }
        Ok(b)
    }

    /// Ce que le valideur voit : l'aperçu exact (chiffres et empreinte) de la publication soumise.
    pub async fn pub_apercu_validation_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<ApercuPublication, EntDbError> {
        self.exiger_valideur(etab, user, role).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let b = self.charger_pour_valideur(&mut tx, etab, user, id, false).await?;
        let (a, criteres) = self.calculer_audience_pub(etab, &None, id, b.public, &mut tx).await?;
        let empreinte = empreinte_diffusion(&b.empreinte, &criteres, &a.destinataires);
        let avertissements = avertissements_de(&mut tx, etab, id, b.version, &a.eleves).await?;
        let nb_users: BTreeSet<Uuid> = a.destinataires.iter().map(|(u, _)| *u).collect();
        Ok(ApercuPublication {
            publication_id: id,
            nb_eleves: a.eleves.len(),
            nb_destinataires: nb_users.len(),
            nb_eleves_sans_destinataire: a.eleves_sans_destinataire,
            empreinte,
            validation_requise: domain_eleve::publication::validation_requise(&criteres, nb_users.len()),
            avertissements,
        })
    }

    /// Validation : l'empreinte reprise est celle que le valideur a vue ; tout écart refuse.
    pub async fn pub_valider_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
        conf: ConfirmationPublication,
    ) -> Result<PublicationVue, EntDbError> {
        self.exiger_valideur(etab, user, role).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let b = self.charger_pour_valideur(&mut tx, etab, user, id, true).await?;
        let (a, criteres) = self.calculer_audience_pub(etab, &None, id, b.public, &mut tx).await?;
        let nb_users: BTreeSet<Uuid> = a.destinataires.iter().map(|(u, _)| *u).collect();
        let empreinte = empreinte_diffusion(&b.empreinte, &criteres, &a.destinataires);
        if a.destinataires.is_empty() {
            return Err(EntDbError::SaisieInvalide("aucun destinataire"));
        }
        if conf.empreinte != empreinte || conf.nb_destinataires != nb_users.len() {
            return Err(EntDbError::ConflitDossier(
                "les destinataires ou le texte ont changé depuis votre lecture : relisez l'aperçu",
            ));
        }
        sqlx::query(
            "UPDATE ent_pub_publication
                SET statut = 'validee', validee_par_user_id = $3, validee_le = now(), validee_empreinte = $4, modifie_le = now()
              WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(id)
        .bind(user)
        .bind(&empreinte)
        .execute(&mut *tx)
        .await?;
        journal_pub(&mut tx, etab, id, "validee", user, None).await?;
        tx.commit().await?;
        self.pub_vue(etab, id).await
    }

    /// Renvoi à l'auteur avec un commentaire obligatoire ; l'auteur corrige puis soumet de nouveau.
    pub async fn pub_renvoyer_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
        commentaire: &str,
    ) -> Result<PublicationVue, EntDbError> {
        self.exiger_valideur(etab, user, role).await?;
        let commentaire = domain_eleve::publication::assainir_texte(commentaire, false).map_err(refus)?;
        if commentaire.is_empty() || commentaire.chars().count() > MOTIF_MAX {
            return Err(EntDbError::SaisieInvalide("commentaire du renvoi : 1 à 300 caractères"));
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        self.charger_pour_valideur(&mut tx, etab, user, id, true).await?;
        sqlx::query(
            "UPDATE ent_pub_publication SET statut = 'renvoyee', renvoi_commentaire = $3, modifie_le = now()
              WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(id)
        .bind(&commentaire)
        .execute(&mut *tx)
        .await?;
        journal_pub(&mut tx, etab, id, "renvoyee", user, Some(&commentaire)).await?;
        tx.commit().await?;
        self.pub_vue(etab, id).await
    }
}

// ───────────────────────────── Programmation, épingle, expiration (AN2b) ─────────────────────────────

impl PgEnt {
    /// Programme la diffusion à une date et une heure, sur la confirmation de l'aperçu (mêmes garde-fous qu'une
    /// publication immédiate : validation au-dessus du seuil, empreinte confirmée). À l'heure dite l'audience est
    /// recalculée (`pub_programmees_tache`).
    pub async fn pub_programmer_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
        quand: DateTime<Utc>,
        conf: ConfirmationPublication,
    ) -> Result<PublicationVue, EntDbError> {
        let limite = self.limite_publieur(etab, user, role).await?;
        domain_eleve::publication::valider_programmation(quand, Utc::now()).map_err(refus)?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let b = charger(&mut tx, etab, id, true).await?;
        if b.auteur != user {
            return Err(introuvable());
        }
        if b.statut != "brouillon" && b.statut != "validee" {
            return Err(EntDbError::ConflitDossier("seul un brouillon ou une publication validée se programme"));
        }
        let (a, criteres) = self.calculer_audience_pub(etab, &limite, id, b.public, &mut tx).await?;
        exiger_confirmation(&b, &criteres, &a, &conf)?;
        let empreinte = empreinte_diffusion(&b.empreinte, &criteres, &a.destinataires);
        let nb: BTreeSet<Uuid> = a.destinataires.iter().map(|(u, _)| *u).collect();
        sqlx::query(
            "UPDATE ent_pub_publication
                SET statut = 'programmee', programmee_le = $3, programmee_empreinte = $4, programmee_nb = $5, modifie_le = now()
              WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(id)
        .bind(quand)
        .bind(&empreinte)
        .bind(nb.len() as i32)
        .execute(&mut *tx)
        .await?;
        journal_pub(&mut tx, etab, id, "programmee", user, None).await?;
        tx.commit().await?;
        self.pub_vue(etab, id).await
    }

    /// Annule une programmation : retour à l'état d'avant (validée si la validation porte encore sur cette audience).
    pub async fn pub_annuler_programmation_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<PublicationVue, EntDbError> {
        let limite = self.limite_publieur(etab, user, role).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let b = charger(&mut tx, etab, id, true).await?;
        if b.auteur != user && limite.is_some() {
            return Err(introuvable());
        }
        if b.statut != "programmee" {
            return Err(EntDbError::ConflitDossier("la publication n'est pas programmée"));
        }
        sqlx::query(
            "UPDATE ent_pub_publication
                SET statut = CASE WHEN validee_empreinte IS NOT NULL AND validee_empreinte = programmee_empreinte
                                  THEN 'validee' ELSE 'brouillon' END,
                    programmee_le = NULL, programmee_empreinte = NULL, programmee_nb = NULL, modifie_le = now()
              WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(id)
        .execute(&mut *tx)
        .await?;
        journal_pub(&mut tx, etab, id, "programmation_annulee", user, None).await?;
        tx.commit().await?;
        self.pub_vue(etab, id).await
    }

    /// Épingle une publication diffusée en tête du fil (2 au plus par public, 30 jours au plus).
    pub async fn pub_epingler_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
        jusqu_au: NaiveDate,
    ) -> Result<PublicationVue, EntDbError> {
        let limite = self.limite_publieur(etab, user, role).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let (aujourdhui,): (NaiveDate,) =
            sqlx::query_as("SELECT ent_aujourdhui_etab($1)").bind(etab).fetch_one(&mut *tx).await?;
        domain_eleve::publication::valider_epingle(jusqu_au, aujourdhui).map_err(refus)?;
        let b = charger(&mut tx, etab, id, true).await?;
        if b.auteur != user && limite.is_some() {
            return Err(introuvable());
        }
        if b.statut != "publiee" {
            return Err(EntDbError::ConflitDossier("seule une publication diffusée s'épingle"));
        }
        let (autres,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM ent_pub_publication
              WHERE etablissement_id = $1 AND public_vise = $2 AND statut = 'publiee' AND id <> $3
                AND epinglee_jusqu_au >= $4",
        )
        .bind(etab)
        .bind(b.public.as_str())
        .bind(id)
        .bind(aujourdhui)
        .fetch_one(&mut *tx)
        .await?;
        if autres >= domain_eleve::publication::EPINGLES_MAX {
            return Err(EntDbError::Refus(RefusMetier::Conflit, "deux publications épinglées au plus pour ce public"));
        }
        sqlx::query("UPDATE ent_pub_publication SET epinglee_jusqu_au = $3, modifie_le = now() WHERE etablissement_id = $1 AND id = $2")
            .bind(etab)
            .bind(id)
            .bind(jusqu_au)
            .execute(&mut *tx)
            .await?;
        journal_pub(&mut tx, etab, id, "epinglee", user, Some(&jusqu_au.to_string())).await?;
        tx.commit().await?;
        self.pub_vue(etab, id).await
    }

    pub async fn pub_desepingler_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<PublicationVue, EntDbError> {
        let limite = self.limite_publieur(etab, user, role).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let b = charger(&mut tx, etab, id, true).await?;
        if b.auteur != user && limite.is_some() {
            return Err(introuvable());
        }
        sqlx::query("UPDATE ent_pub_publication SET epinglee_jusqu_au = NULL, modifie_le = now() WHERE etablissement_id = $1 AND id = $2")
            .bind(etab)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        journal_pub(&mut tx, etab, id, "desepinglee", user, None).await?;
        tx.commit().await?;
        self.pub_vue(etab, id).await
    }

    /// Tâche planifiée : diffuse les publications dont l'heure est venue. Rejouable : une publication déjà diffusée n'est
    /// plus « programmée ». Renvoie le nombre de publications traitées (diffusées ou remises à confirmer).
    pub async fn pub_programmees_tache(&self) -> Result<usize, EntDbError> {
        let dues: Vec<(Uuid, Uuid)> = crate::tenant_tx::lire_par_etablissement(
            self.pool(),
            crate::tenant_tx::ContexteSysteme::JobPlanifie("publications_programmees"),
            "SELECT etablissement_id, id FROM ent_pub_publication WHERE statut = 'programmee' AND programmee_le <= now()",
        )
        .await?;
        let mut n = 0;
        for (etab, id) in dues {
            match self.pub_diffuser_programmee(etab, id).await {
                Ok(true) => n += 1,
                Ok(false) => {}
                Err(e) => tracing::warn!(error = %e, "publication programmée non traitée"),
            }
        }
        Ok(n)
    }

    /// Diffuse une publication programmée : audience recalculée avec les droits **actuels** de l'auteur. Écart de plus
    /// de 5 % (ou audience vide, ou droit perdu) : retour en brouillon avec explication, et l'auteur est prévenu.
    async fn pub_diffuser_programmee(&self, etab: Uuid, id: Uuid) -> Result<bool, EntDbError> {
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let b = charger(&mut tx, etab, id, true).await?;
        if b.statut != "programmee" {
            return Ok(false);
        }
        let (programmee_nb, titre): (Option<i32>, String) = sqlx::query_as(
            "SELECT p.programmee_nb, v.titre FROM ent_pub_publication p
               JOIN ent_pub_version v ON v.etablissement_id = p.etablissement_id AND v.publication_id = p.id
                                     AND v.numero = p.version_courante
              WHERE p.etablissement_id = $1 AND p.id = $2",
        )
        .bind(etab)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        let role: Option<(String,)> = sqlx::query_as(
            "SELECT role FROM ent_membership WHERE etablissement_id = $1 AND user_id = $2 ORDER BY role LIMIT 1",
        )
        .bind(etab)
        .bind(b.auteur)
        .fetch_optional(&mut *tx)
        .await?;
        let mut raison: Option<&'static str> = None;
        let mut audience = None;
        match role {
            None => raison = Some("l'auteur n'a plus de compte dans l'établissement"),
            Some((role,)) => match self.limite_publieur(etab, b.auteur, &role).await {
                Err(EntDbError::Forbidden) => raison = Some("l'auteur n'a plus le droit de publier"),
                Err(e) => return Err(e),
                Ok(limite) => match self.calculer_audience_pub(etab, &limite, id, b.public, &mut tx).await {
                    Err(EntDbError::Forbidden) => raison = Some("l'audience sort du périmètre de l'auteur"),
                    Err(e) => return Err(e),
                    Ok((a, _)) => {
                        let nb = a.destinataires.iter().map(|(u, _)| *u).collect::<BTreeSet<_>>().len();
                        if domain_eleve::publication::variation_acceptable(programmee_nb.unwrap_or(0) as usize, nb) {
                            audience = Some(a);
                        } else {
                            raison = Some("l'audience a varié de plus de 5 % depuis la confirmation");
                        }
                    }
                },
            },
        }
        match (audience, raison) {
            (Some(a), _) => {
                diffuser(&mut tx, etab, id, b.auteur, b.version, &a).await?;
            }
            (None, raison) => {
                let raison = raison.unwrap_or("audience introuvable");
                let commentaire = format!("Programmation suspendue : {raison}. Revoyez l'aperçu et reprogrammez.");
                sqlx::query(
                    "UPDATE ent_pub_publication
                        SET statut = 'brouillon', programmee_le = NULL, programmee_empreinte = NULL, programmee_nb = NULL,
                            validee_empreinte = NULL, renvoi_commentaire = $3, modifie_le = now()
                      WHERE etablissement_id = $1 AND id = $2",
                )
                .bind(etab)
                .bind(id)
                .bind(&commentaire)
                .execute(&mut *tx)
                .await?;
                journal_pub(&mut tx, etab, id, "reconfirmation", b.auteur, Some(&commentaire)).await?;
                notifier_personne(
                    &mut tx,
                    EnvoiAPlanifier {
                        etablissement_id: etab,
                        user_id: b.auteur,
                        kind: "annonce",
                        titre: &titre,
                        corps: "Une publication programmée attend votre confirmation.",
                        eleve_id: None,
                        notification_id: None,
                        source_type: "systeme",
                        source_id: id,
                        cle_dedup: format!("pub:reconfirmation:{id}"),
                        droit_requis: None,
                        regroupable: false,
                        canaux_voulus: &["email", "push"],
                    },
                    Uuid::new_v4(),
                    Utc::now(),
                )
                .await?;
            }
        }
        tx.commit().await?;
        Ok(true)
    }

    /// Tâche planifiée : une publication dont la date d'affichage est passée quitte le fil (état « expirée »). L'historique
    /// de la personne reste (ses destinataires et ses lectures ne sont pas touchés).
    pub async fn pub_expirer_tache(&self) -> Result<usize, EntDbError> {
        let etabs: Vec<(Uuid,)> = crate::tenant_tx::lire_par_etablissement(
            self.pool(),
            crate::tenant_tx::ContexteSysteme::JobPlanifie("publications_expiration"),
            "SELECT DISTINCT etablissement_id FROM ent_pub_publication
              WHERE statut = 'publiee' AND affiche_jusqu_au IS NOT NULL
                AND affiche_jusqu_au < ent_aujourdhui_etab(etablissement_id)",
        )
        .await?;
        let mut n = 0;
        for (etab,) in etabs {
            let mut tx = TenantTx::begin(self.pool(), etab).await?;
            let r = sqlx::query(
                "UPDATE ent_pub_publication SET statut = 'expiree', modifie_le = now()
                  WHERE etablissement_id = $1 AND statut = 'publiee' AND affiche_jusqu_au IS NOT NULL
                    AND affiche_jusqu_au < ent_aujourdhui_etab(etablissement_id)",
            )
            .bind(etab)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            n += r.rows_affected() as usize;
        }
        Ok(n)
    }
}

// ───────────────────────────── Corrections après publication (AN2c) ─────────────────────────────

/// Une version d'une publication, telle que la lit son auteur (l'ancienne reste lisible, barrée côté écran).
#[derive(Debug, Clone, Serialize)]
pub struct VersionVue {
    pub numero: i32,
    pub titre: String,
    pub chapeau: Option<String>,
    pub corps: String,
    pub type_correction: Option<String>,
    pub motif: Option<String>,
    pub cree_par_user_id: Uuid,
    pub cree_le: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CorrectionPublication {
    pub titre: String,
    #[serde(default)]
    pub chapeau: Option<String>,
    pub corps: String,
    /// `forme` ou `fond`.
    pub type_correction: String,
    pub motif: String,
}

impl PgEnt {
    /// Historique des versions, de la plus récente à la plus ancienne (auteur, ou publieur d'établissement).
    pub async fn pub_versions_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<Vec<VersionVue>, EntDbError> {
        self.pub_visible(etab, user, role, id).await?;
        let rows: Vec<(i32, String, Option<String>, String, Option<String>, Option<String>, Uuid, DateTime<Utc>)> =
            sqlx::query_as(
                "SELECT numero, titre, chapeau, corps, type_correction, motif, cree_par_user_id, cree_le
                   FROM ent_pub_version WHERE etablissement_id = $1 AND publication_id = $2 ORDER BY numero DESC",
            )
            .bind(etab)
            .bind(id)
            .fetch_all(&mut *TenantTx::begin(self.pool(), etab).await?)
            .await?;
        Ok(rows
            .into_iter()
            .map(|(numero, titre, chapeau, corps, type_correction, motif, cree_par_user_id, cree_le)| VersionVue {
                numero,
                titre,
                chapeau,
                corps,
                type_correction,
                motif,
                cree_par_user_id,
                cree_le,
            })
            .collect())
    }

    /// Correction d'une publication **déjà diffusée** : nouvelle version avec motif ; l'audience ne change pas.
    /// « Forme » : rien n'est renvoyé. « Fond » : la publication redevient « à lire » et le correctif est notifié aux seuls
    /// lecteurs et notifiés.
    pub async fn pub_corriger_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
        c: CorrectionPublication,
    ) -> Result<PublicationVue, EntDbError> {
        let limite = self.limite_publieur(etab, user, role).await?;
        let type_correction = domain_eleve::publication::TypeCorrection::parse(&c.type_correction)
            .ok_or(EntDbError::SaisieInvalide("type de correction : forme ou fond"))?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let b = charger(&mut tx, etab, id, true).await?;
        if b.auteur != user && limite.is_some() {
            return Err(introuvable());
        }
        if b.statut != "publiee" {
            return Err(EntDbError::ConflitDossier("seule une publication diffusée se corrige"));
        }
        let (titre, chapeau, corps, empreinte, motif) = domain_eleve::publication::plan_correction(
            &c.titre,
            c.chapeau.as_deref(),
            &c.corps,
            &c.motif,
            &b.empreinte,
        )
        .map_err(refus)?;
        let numero = b.version + 1;
        sqlx::query(
            "INSERT INTO ent_pub_version
                (id, etablissement_id, publication_id, numero, titre, chapeau, corps, empreinte, type_correction, motif, cree_par_user_id)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
        )
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(id)
        .bind(numero)
        .bind(&titre)
        .bind(&chapeau)
        .bind(&corps)
        .bind(&empreinte)
        .bind(type_correction.as_str())
        .bind(&motif)
        .bind(user)
        .execute(&mut *tx)
        .await?;
        let fond = type_correction == domain_eleve::publication::TypeCorrection::Fond;
        sqlx::query(
            "UPDATE ent_pub_publication
                SET version_courante = $3, version_fond = CASE WHEN $4 THEN $3 ELSE version_fond END, modifie_le = now()
              WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(id)
        .bind(numero)
        .bind(fond)
        .execute(&mut *tx)
        .await?;
        journal_pub(&mut tx, etab, id, "corrigee", user, Some(&format!("{} : {motif}", type_correction.as_str()))).await?;
        if fond {
            // Lecteurs et notifiés seulement : ceux qui n'ont rien vu n'ont rien à rectifier.
            let cibles: Vec<(Uuid, Option<Uuid>, bool)> = sqlx::query_as(
                "SELECT DISTINCT ON (d.user_id) d.user_id, d.eleve_id,
                        EXISTS (SELECT 1 FROM ent_membership m WHERE m.etablissement_id = d.etablissement_id
                                   AND m.user_id = d.user_id AND m.role = 'eleve') AS compte_eleve
                   FROM ent_pub_destinataire d
                  WHERE d.etablissement_id = $1 AND d.publication_id = $2 AND d.retire_le IS NULL
                    AND (d.user_id IN (SELECT l.user_id FROM ent_pub_lecture l
                                        WHERE l.etablissement_id = $1 AND l.publication_id = $2)
                         OR d.user_id IN (SELECT e.destinataire_user_id FROM ent_notification_envoi e
                                           WHERE e.etablissement_id = $1 AND e.source_type = 'systeme' AND e.source_id = $2
                                             AND e.statut IN ('envoye', 'simule')))
                  ORDER BY d.user_id, d.ajoute_le",
            )
            .bind(etab)
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
            let maintenant = Utc::now();
            for (u, e, compte_eleve) in cibles {
                notifier_personne(
                    &mut tx,
                    EnvoiAPlanifier {
                        etablissement_id: etab,
                        user_id: u,
                        kind: "annonce",
                        titre: &titre,
                        corps: "Une information de l'établissement a été corrigée : à relire dans l'ENT.",
                        eleve_id: e,
                        notification_id: None,
                        source_type: "systeme",
                        source_id: id,
                        cle_dedup: format!("pub:{id}:correctif:{numero}"),
                        droit_requis: if compte_eleve { None } else { Some("lien") },
                        regroupable: false,
                        canaux_voulus: &["email", "push"],
                    },
                    Uuid::new_v4(),
                    maintenant,
                )
                .await?;
            }
        }
        tx.commit().await?;
        self.pub_vue(etab, id).await
    }
}

// ───────────────────────────── Suivi, relances, prise de connaissance (AN3) ─────────────────────────────

/// Relances : au plus 2 par publication (S17-06), séparées d'au moins un jour.
pub const RELANCES_MAX: i16 = 2;

#[derive(Debug, Clone, Serialize)]
pub struct NonLecteur {
    pub eleve_id: Uuid,
    pub prenom: String,
    pub nom: String,
    pub classe: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SuiviClasse {
    pub classe: String,
    pub eleves: i64,
    pub touches: i64,
    pub pleinement: i64,
}

/// Suivi d'une publication : par élève, « touché » = au moins un titulaire a lu, « pleinement » = tous ont lu. Rien
/// d'autre que la lecture (jour) et la prise de connaissance : ni durée, ni appareil, ni nombre d'ouvertures.
#[derive(Debug, Clone, Serialize)]
pub struct SuiviPublication {
    pub publication_id: Uuid,
    pub nb_eleves: i64,
    pub touches: i64,
    pub pleinement: i64,
    pub non_touches: i64,
    pub nb_destinataires: i64,
    pub nb_lues: i64,
    /// `Some` seulement si l'auteur a demandé une prise de connaissance.
    pub nb_prises_de_connaissance: Option<i64>,
    pub par_classe: Vec<SuiviClasse>,
    /// Noms des élèves non touchés (200 au plus) : l'auteur connaît déjà son audience.
    pub non_lecteurs: Vec<NonLecteur>,
    pub relances_faites: i16,
    pub relance_possible: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApercuRelance {
    pub publication_id: Uuid,
    pub numero: i16,
    pub nb_destinataires: usize,
    pub empreinte: String,
}

/// Qui relancer : les destinataires qui n'ont pas lu la version courante, **encore joignables** (lien communicant et
/// « ne pas solliciter » rejugés maintenant, pas à la publication). Un compte par personne.
async fn a_relancer(
    conn: &mut sqlx::PgConnection,
    etab: Uuid,
    id: Uuid,
) -> Result<Vec<(Uuid, Option<Uuid>, bool)>, EntDbError> {
    Ok(sqlx::query_as(
        "SELECT DISTINCT ON (d.user_id) d.user_id, d.eleve_id,
                EXISTS (SELECT 1 FROM ent_membership m WHERE m.etablissement_id = d.etablissement_id
                           AND m.user_id = d.user_id AND m.role = 'eleve') AS compte_eleve
           FROM ent_pub_destinataire d
           JOIN ent_pub_publication p ON p.etablissement_id = d.etablissement_id AND p.id = d.publication_id
           LEFT JOIN ent_pub_lecture l ON l.etablissement_id = d.etablissement_id AND l.publication_id = d.publication_id
                                      AND l.user_id = d.user_id
          WHERE d.etablissement_id = $1 AND d.publication_id = $2 AND d.retire_le IS NULL
            AND NOT (l.user_id IS NOT NULL AND COALESCE(l.version_numero, 0) >= p.version_fond)
            AND (EXISTS (SELECT 1 FROM ent_membership m WHERE m.etablissement_id = d.etablissement_id
                            AND m.user_id = d.user_id AND m.role = 'eleve')
                 OR EXISTS (SELECT 1 FROM ent_eleve_lien_sollicitable c
                             WHERE c.etablissement_id = d.etablissement_id AND c.eleve_id = d.eleve_id
                               AND c.user_id = d.user_id))
          ORDER BY d.user_id, d.ajoute_le",
    )
    .bind(etab)
    .bind(id)
    .fetch_all(&mut *conn)
    .await?)
}

impl PgEnt {
    /// L'auteur (ou un publieur d'établissement) demande, ou retire, la prise de connaissance explicite d'un brouillon.
    pub async fn pub_prise_de_connaissance_exiger_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
        requise: bool,
        echeance: Option<NaiveDate>,
    ) -> Result<PublicationVue, EntDbError> {
        self.limite_publieur(etab, user, role).await?;
        if !requise && echeance.is_some() {
            return Err(EntDbError::SaisieInvalide(
                "une échéance n'a de sens que si la prise de connaissance est demandée",
            ));
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let b = charger(&mut tx, etab, id, true).await?;
        if b.auteur != user {
            return Err(introuvable());
        }
        if b.statut != "brouillon" && b.statut != "renvoyee" {
            return Err(EntDbError::ConflitDossier(
                "la prise de connaissance se demande avant la publication",
            ));
        }
        if let Some(e) = echeance {
            let (aujourdhui,): (NaiveDate,) = sqlx::query_as("SELECT ent_aujourdhui_etab($1)")
                .bind(etab)
                .fetch_one(&mut *tx)
                .await?;
            if e < aujourdhui {
                return Err(EntDbError::SaisieInvalide("l'échéance est déjà passée"));
            }
        }
        sqlx::query(
            "UPDATE ent_pub_publication
                SET prise_connaissance_requise = $3, prise_connaissance_echeance = $4, modifie_le = now(),
                    statut = CASE WHEN statut = 'renvoyee' THEN 'brouillon' ELSE statut END
              WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(id)
        .bind(requise)
        .bind(echeance)
        .execute(&mut *tx)
        .await?;
        journal_pub(
            &mut tx,
            etab,
            id,
            "modifiee",
            user,
            Some("prise de connaissance"),
        )
        .await?;
        tx.commit().await?;
        self.pub_vue(etab, id).await
    }

    /// Geste explicite du destinataire : « j'ai pris connaissance » de la version courante (vaut lecture). Seulement si
    /// l'auteur l'a demandée.
    pub async fn pub_prendre_connaissance_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<(), EntDbError> {
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let ok: Option<(i32, bool)> = sqlx::query_as(&format!(
            "SELECT p.version_courante, p.prise_connaissance_requise
               FROM ent_pub_destinataire d
               JOIN ent_pub_publication p ON p.etablissement_id = d.etablissement_id AND p.id = d.publication_id
                                         AND p.statut = 'publiee'
              WHERE d.etablissement_id = $1 AND d.user_id = $2 AND d.publication_id = $4 AND d.retire_le IS NULL
                AND {CONDITION_LIEN}
              LIMIT 1"
        ))
        .bind(etab)
        .bind(user)
        .bind(role)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        let (version, requise) = ok.ok_or_else(introuvable)?;
        if !requise {
            return Err(EntDbError::ConflitDossier(
                "cette publication ne demande pas de prise de connaissance",
            ));
        }
        sqlx::query(
            "INSERT INTO ent_pub_lecture (etablissement_id, publication_id, user_id, lu_le, version_numero, pris_connaissance_le)
             VALUES ($1,$2,$3, ent_aujourdhui_etab($1), $4, now())
             ON CONFLICT (etablissement_id, publication_id, user_id)
             DO UPDATE SET version_numero = EXCLUDED.version_numero, lu_le = EXCLUDED.lu_le,
                           pris_connaissance_le = EXCLUDED.pris_connaissance_le",
        )
        .bind(etab)
        .bind(id)
        .bind(user)
        .bind(version)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Suivi de lecture d'une publication diffusée (auteur, ou publieur d'établissement).
    pub async fn pub_suivi_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<SuiviPublication, EntDbError> {
        let (v, _) = self.pub_visible(etab, user, role, id).await?;
        if v.statut != "publiee" && v.statut != "expiree" && v.statut != "retiree" {
            return Err(EntDbError::ConflitDossier(
                "pas de suivi avant la diffusion",
            ));
        }
        let mut conn = TenantTx::begin(self.pool(), etab).await?;
        let lignes: Vec<(Uuid, String, String, Option<String>, bool, bool)> = sqlx::query_as(
            "WITH d AS (
                SELECT d.eleve_id, d.user_id,
                       (l.user_id IS NOT NULL AND COALESCE(l.version_numero, 0) >= p.version_fond) AS lu
                  FROM ent_pub_destinataire d
                  JOIN ent_pub_publication p ON p.etablissement_id = d.etablissement_id AND p.id = d.publication_id
                  LEFT JOIN ent_pub_lecture l ON l.etablissement_id = d.etablissement_id
                                             AND l.publication_id = d.publication_id AND l.user_id = d.user_id
                 WHERE d.etablissement_id = $1 AND d.publication_id = $2 AND d.retire_le IS NULL AND d.eleve_id IS NOT NULL),
             e AS (SELECT eleve_id, bool_or(lu) AS touche, bool_and(lu) AS plein FROM d GROUP BY eleve_id)
             SELECT e.eleve_id, el.prenom, el.nom,
                    (SELECT c.libelle FROM ent_affectation a JOIN ent_classe c ON c.etablissement_id = a.etablissement_id AND c.id = a.classe_id
                      WHERE a.etablissement_id = $1 AND a.eleve_id = e.eleve_id AND a.classe_id IS NOT NULL
                        AND a.date_debut <= ent_aujourdhui_etab($1) AND (a.date_fin IS NULL OR a.date_fin >= ent_aujourdhui_etab($1))
                      ORDER BY a.date_debut DESC LIMIT 1) AS classe,
                    e.touche, e.plein
               FROM e JOIN ent_eleve el ON el.etablissement_id = $1 AND el.id = e.eleve_id
              ORDER BY classe NULLS LAST, el.nom, el.prenom",
        )
        .bind(etab)
        .bind(id)
        .fetch_all(&mut *conn)
        .await?;
        let mut par_classe: BTreeMap<String, SuiviClasse> = BTreeMap::new();
        let (mut touches, mut pleinement) = (0i64, 0i64);
        let mut non_lecteurs = Vec::new();
        for (eleve_id, prenom, nom, classe, touche, plein) in &lignes {
            touches += i64::from(*touche);
            pleinement += i64::from(*plein);
            let cl = classe.clone().unwrap_or_else(|| "Sans classe".into());
            let e = par_classe.entry(cl.clone()).or_insert(SuiviClasse {
                classe: cl,
                eleves: 0,
                touches: 0,
                pleinement: 0,
            });
            e.eleves += 1;
            e.touches += i64::from(*touche);
            e.pleinement += i64::from(*plein);
            if !touche && non_lecteurs.len() < 200 {
                non_lecteurs.push(NonLecteur {
                    eleve_id: *eleve_id,
                    prenom: prenom.clone(),
                    nom: nom.clone(),
                    classe: classe.clone(),
                });
            }
        }
        let nb_prises: Option<i64> = if v.prise_connaissance_requise {
            let (n,): (i64,) = sqlx::query_as(
                "SELECT count(*) FROM ent_pub_lecture l JOIN ent_pub_publication p
                   ON p.etablissement_id = l.etablissement_id AND p.id = l.publication_id
                  WHERE l.etablissement_id = $1 AND l.publication_id = $2 AND l.pris_connaissance_le IS NOT NULL
                    AND COALESCE(l.version_numero, 0) >= p.version_fond",
            )
            .bind(etab)
            .bind(id)
            .fetch_one(&mut *conn)
            .await?;
            Some(n)
        } else {
            None
        };
        let (faites, derniere): (i64, Option<DateTime<Utc>>) = sqlx::query_as(
            "SELECT count(*), max(cree_le) FROM ent_pub_relance WHERE etablissement_id = $1 AND publication_id = $2",
        )
        .bind(etab)
        .bind(id)
        .fetch_one(&mut *conn)
        .await?;
        let possible_apres = derniere
            .or(v.publiee_le)
            .map(|t| t + chrono::Duration::days(1));
        let relance_possible = v.statut == "publiee"
            && (faites as i16) < RELANCES_MAX
            && possible_apres.is_none_or(|t| t <= Utc::now());
        Ok(SuiviPublication {
            publication_id: id,
            nb_eleves: lignes.len() as i64,
            touches,
            pleinement,
            non_touches: lignes.len() as i64 - touches,
            nb_destinataires: v.nb_destinataires,
            nb_lues: v.nb_lues,
            nb_prises_de_connaissance: nb_prises,
            par_classe: par_classe.into_values().collect(),
            non_lecteurs,
            relances_faites: faites as i16,
            relance_possible,
        })
    }

    /// Aperçu d'une relance : les seuls non-lecteurs encore joignables ; rien ne part.
    pub async fn pub_relance_apercu_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<ApercuRelance, EntDbError> {
        let (v, _) = self.pub_visible(etab, user, role, id).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let (numero, cibles) = self.preparer_relance(&mut tx, etab, id, &v).await?;
        Ok(ApercuRelance {
            publication_id: id,
            numero,
            nb_destinataires: cibles.len(),
            empreinte: empreinte_relance(id, numero, &cibles),
        })
    }

    async fn preparer_relance(
        &self,
        tx: &mut TenantTx<'_>,
        etab: Uuid,
        id: Uuid,
        v: &PublicationVue,
    ) -> Result<(i16, Vec<(Uuid, Option<Uuid>, bool)>), EntDbError> {
        if v.statut != "publiee" {
            return Err(EntDbError::ConflitDossier(
                "seule une publication diffusée se relance",
            ));
        }
        let (faites, derniere): (i64, Option<DateTime<Utc>>) = sqlx::query_as(
            "SELECT count(*), max(cree_le) FROM ent_pub_relance WHERE etablissement_id = $1 AND publication_id = $2",
        )
        .bind(etab)
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
        if faites as i16 >= RELANCES_MAX {
            return Err(EntDbError::Refus(
                RefusMetier::Conflit,
                "deux relances au plus par publication",
            ));
        }
        let depuis = derniere.or(v.publiee_le).unwrap_or_else(Utc::now);
        if depuis + chrono::Duration::days(1) > Utc::now() {
            return Err(EntDbError::Refus(
                RefusMetier::Conflit,
                "une relance se fait un jour au moins après la diffusion ou la relance précédente",
            ));
        }
        let cibles = a_relancer(tx, etab, id).await?;
        if cibles.is_empty() {
            return Err(EntDbError::SaisieInvalide(
                "personne à relancer : tous les destinataires joignables ont lu",
            ));
        }
        Ok((faites as i16 + 1, cibles))
    }

    /// Relance confirmée : l'audience est recalculée, tout écart avec l'aperçu est refusé.
    pub async fn pub_relancer_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
        conf: ConfirmationPublication,
    ) -> Result<SuiviPublication, EntDbError> {
        let (v, _) = self.pub_visible(etab, user, role, id).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        // Verrou : deux relances simultanées se sérialisent.
        charger(&mut tx, etab, id, true).await?;
        let (numero, cibles) = self.preparer_relance(&mut tx, etab, id, &v).await?;
        if conf.empreinte != empreinte_relance(id, numero, &cibles)
            || conf.nb_destinataires != cibles.len()
        {
            return Err(EntDbError::ConflitDossier(
                "les destinataires de la relance ont changé : refaire l'aperçu",
            ));
        }
        sqlx::query(
            "INSERT INTO ent_pub_relance (id, etablissement_id, publication_id, numero, nb_destinataires, cree_par_user_id)
             VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(id)
        .bind(numero)
        .bind(cibles.len() as i32)
        .bind(user)
        .execute(&mut *tx)
        .await?;
        let maintenant = Utc::now();
        for (u, e, compte_eleve) in &cibles {
            notifier_personne(
                &mut tx,
                EnvoiAPlanifier {
                    etablissement_id: etab,
                    user_id: *u,
                    kind: "annonce",
                    titre: &v.titre,
                    corps: "Rappel : une information de l'établissement vous attend dans l'ENT.",
                    eleve_id: *e,
                    notification_id: None,
                    source_type: "systeme",
                    source_id: id,
                    cle_dedup: format!("pub:{id}:relance:{numero}"),
                    droit_requis: if *compte_eleve { None } else { Some("lien") },
                    regroupable: false,
                    canaux_voulus: &["email", "push"],
                },
                Uuid::new_v4(),
                maintenant,
            )
            .await?;
        }
        journal_pub(
            &mut tx,
            etab,
            id,
            "relancee",
            user,
            Some(&format!("relance {numero} : {} personne(s)", cibles.len())),
        )
        .await?;
        tx.commit().await?;
        self.pub_suivi_for_actor(etab, user, role, id).await
    }
}

fn empreinte_relance(id: Uuid, numero: i16, cibles: &[(Uuid, Option<Uuid>, bool)]) -> String {
    let mut u: Vec<String> = cibles.iter().map(|(u, _, _)| u.to_string()).collect();
    u.sort();
    crate::campagnes::sha256_hex(&format!("relance|{id}|{numero}|{}", u.join(",")))
}

// ───────────────────────────── Campagnes à réponse attendue (AN4a) ─────────────────────────────

/// Attentes par publication (§12.1) : au-delà, la campagne devient illisible pour une famille.
pub const ATTENTES_MAX: i64 = 5;
/// Prolongations d'une même attente (tracées).
pub const PROLONGATIONS_MAX: i16 = 5;

#[derive(Debug, Clone, Serialize)]
pub struct AttenteClasse {
    pub classe: String,
    pub cibles: i64,
    pub repondu: i64,
}

/// Une attente et son état. Le 17 ne lit que « répondu / pas répondu » : jamais le contenu d'une réponse (socle 18).
#[derive(Debug, Clone, Serialize)]
pub struct AttenteVue {
    pub id: Uuid,
    pub publication_id: Uuid,
    pub type_attente: String,
    pub formulaire_id: Uuid,
    pub libelle: String,
    pub echeance: DateTime<Utc>,
    pub prolongations: i16,
    pub cloturee_le: Option<DateTime<Utc>>,
    pub ouverte: bool,
    pub nb_cibles: i64,
    pub nb_repondu: i64,
    pub nb_non_repondu: i64,
    pub par_classe: Vec<AttenteClasse>,
    /// Élèves sans réponse (200 au plus).
    pub non_repondants: Vec<NonLecteur>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NouvelleAttente {
    pub formulaire_id: Uuid,
    pub libelle: String,
    pub echeance: DateTime<Utc>,
}

/// Une ligne de l'export « à jour / pas à jour » : sans contenu de réponse.
#[derive(Debug, Clone, Serialize)]
pub struct LigneExportAttente {
    pub eleve_id: Uuid,
    pub prenom: String,
    pub nom: String,
    pub classe: Option<String>,
    pub a_jour: bool,
}

type LigneEtat = (Uuid, String, String, Option<String>, bool);

async fn etats_formulaire(
    conn: &mut sqlx::PgConnection,
    etab: Uuid,
    formulaire: Uuid,
) -> Result<Vec<LigneEtat>, EntDbError> {
    Ok(sqlx::query_as(
        "SELECT el.id, el.prenom, el.nom,
                (SELECT c2.libelle FROM ent_affectation a JOIN ent_classe c2 ON c2.etablissement_id = a.etablissement_id AND c2.id = a.classe_id
                  WHERE a.etablissement_id = $1 AND a.eleve_id = el.id AND a.classe_id IS NOT NULL
                    AND a.date_debut <= ent_aujourdhui_etab($1) AND (a.date_fin IS NULL OR a.date_fin >= ent_aujourdhui_etab($1))
                  ORDER BY a.date_debut DESC LIMIT 1) AS classe,
                EXISTS (SELECT 1 FROM ent_frm_soumission s
                         WHERE s.etablissement_id = $1 AND s.formulaire_id = $2 AND s.eleve_id = el.id AND s.statut = 'envoyee')
           FROM ent_frm_cible c JOIN ent_eleve el ON el.etablissement_id = c.etablissement_id AND el.id = c.eleve_id
          WHERE c.etablissement_id = $1 AND c.formulaire_id = $2 AND c.retire_le IS NULL
          ORDER BY classe NULLS LAST, el.nom, el.prenom",
    )
    .bind(etab)
    .bind(formulaire)
    .fetch_all(&mut *conn)
    .await?)
}

type LigneAttente = (Uuid, Uuid, String, Uuid, String, DateTime<Utc>, i16, Option<DateTime<Utc>>);

const COLONNES_ATTENTE: &str =
    "id, publication_id, type_attente, formulaire_id, libelle, echeance, prolongations, cloturee_le";

async fn attente_vue(conn: &mut sqlx::PgConnection, etab: Uuid, a: LigneAttente) -> Result<AttenteVue, EntDbError> {
    let (id, publication_id, type_attente, formulaire_id, libelle, echeance, prolongations, cloturee_le) = a;
    let lignes = etats_formulaire(conn, etab, formulaire_id).await?;
    let mut par_classe: BTreeMap<String, AttenteClasse> = BTreeMap::new();
    let (mut repondu, mut non_repondants) = (0i64, Vec::new());
    for (eleve_id, prenom, nom, classe, ok) in &lignes {
        repondu += i64::from(*ok);
        let cl = classe.clone().unwrap_or_else(|| "Sans classe".into());
        let e = par_classe.entry(cl.clone()).or_insert(AttenteClasse { classe: cl, cibles: 0, repondu: 0 });
        e.cibles += 1;
        e.repondu += i64::from(*ok);
        if !ok && non_repondants.len() < 200 {
            non_repondants.push(NonLecteur { eleve_id: *eleve_id, prenom: prenom.clone(), nom: nom.clone(), classe: classe.clone() });
        }
    }
    let nb = lignes.len() as i64;
    Ok(AttenteVue {
        id,
        publication_id,
        type_attente,
        formulaire_id,
        libelle,
        echeance,
        prolongations,
        cloturee_le,
        ouverte: cloturee_le.is_none(),
        nb_cibles: nb,
        nb_repondu: repondu,
        nb_non_repondu: nb - repondu,
        par_classe: par_classe.into_values().collect(),
        non_repondants,
    })
}

/// Jalon de relance applicable : le plus proche des J-7, J-3, J-1 dont l'échéance est entrée dans la fenêtre.
pub fn jalon_relance(reste: chrono::Duration) -> Option<i16> {
    if reste <= chrono::Duration::zero() {
        return None;
    }
    [1i16, 3, 7].into_iter().find(|j| reste <= chrono::Duration::days(i64::from(*j)))
}

/// Qui relancer : le répondant de chaque cible sans réponse (parents titulaires joignables, ou l'élève qui décide seul).
async fn repondants_a_relancer(
    conn: &mut sqlx::PgConnection,
    etab: Uuid,
    formulaire: Uuid,
) -> Result<Vec<(Uuid, Option<Uuid>, bool)>, EntDbError> {
    Ok(sqlx::query_as(
        "SELECT DISTINCT ON (u.user_id) u.user_id, u.eleve_id, u.compte_eleve FROM (
            SELECT l.user_id, c.eleve_id, false AS compte_eleve
              FROM ent_frm_cible c
              JOIN ent_frm_formulaire f ON f.etablissement_id = c.etablissement_id AND f.id = c.formulaire_id
              JOIN ent_eleve_lien_sollicitable l ON l.etablissement_id = c.etablissement_id AND l.eleve_id = c.eleve_id
                                                AND l.autorite_parentale
             WHERE c.etablissement_id = $1 AND c.formulaire_id = $2 AND c.retire_le IS NULL
               AND f.unite <> 'eleve_lui_meme' AND NOT ent_eleve_decide_seul(c.etablissement_id, c.eleve_id)
               AND NOT EXISTS (SELECT 1 FROM ent_frm_soumission s WHERE s.etablissement_id = c.etablissement_id
                                  AND s.formulaire_id = c.formulaire_id AND s.eleve_id = c.eleve_id AND s.statut = 'envoyee')
            UNION ALL
            SELECT k.user_id, c.eleve_id, true
              FROM ent_frm_cible c
              JOIN ent_frm_formulaire f ON f.etablissement_id = c.etablissement_id AND f.id = c.formulaire_id
              JOIN ent_eleve_compte k ON k.etablissement_id = c.etablissement_id AND k.eleve_id = c.eleve_id
             WHERE c.etablissement_id = $1 AND c.formulaire_id = $2 AND c.retire_le IS NULL
               AND (f.unite = 'eleve_lui_meme' OR ent_eleve_decide_seul(c.etablissement_id, c.eleve_id))
               AND NOT EXISTS (SELECT 1 FROM ent_frm_soumission s WHERE s.etablissement_id = c.etablissement_id
                                  AND s.formulaire_id = c.formulaire_id AND s.eleve_id = c.eleve_id AND s.statut = 'envoyee')
         ) u ORDER BY u.user_id, u.eleve_id",
    )
    .bind(etab)
    .bind(formulaire)
    .fetch_all(&mut *conn)
    .await?)
}

impl PgEnt {
    async fn attente_chargee(
        &self,
        tx: &mut TenantTx<'_>,
        etab: Uuid,
        user: Uuid,
        role: &str,
        attente: Uuid,
        verrou: bool,
    ) -> Result<(LigneAttente, PublicationVue), EntDbError> {
        let a: Option<LigneAttente> = sqlx::query_as(&format!(
            "SELECT {COLONNES_ATTENTE} FROM ent_pub_attente WHERE etablissement_id = $1 AND id = $2{}",
            if verrou { " FOR UPDATE" } else { "" }
        ))
        .bind(etab)
        .bind(attente)
        .fetch_optional(&mut **tx)
        .await?;
        let a = a.ok_or_else(introuvable)?;
        let (v, _) = self.pub_visible(etab, user, role, a.1).await?;
        Ok((a, v))
    }

    /// Ajoute une attente « formulaire » à une publication (brouillon ou déjà diffusée). Le formulaire doit être publié :
    /// la cible et l'unité de réponse sont celles du formulaire (le 17 n'invente pas l'unité).
    pub async fn pub_attente_ajouter_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
        n: NouvelleAttente,
    ) -> Result<AttenteVue, EntDbError> {
        let (v, _) = self.pub_visible(etab, user, role, id).await?;
        if matches!(v.statut.as_str(), "retiree" | "expiree") {
            return Err(EntDbError::ConflitDossier("publication retirée ou expirée : plus d'attente à ajouter"));
        }
        let libelle = n.libelle.trim().to_string();
        if libelle.is_empty() || libelle.chars().count() > 200 {
            return Err(EntDbError::SaisieInvalide("libellé de l'attente : 1 à 200 caractères"));
        }
        if n.echeance <= Utc::now() {
            return Err(EntDbError::SaisieInvalide("l'échéance doit être dans le futur"));
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        charger(&mut tx, etab, id, true).await?;
        let ok: Option<(String,)> = sqlx::query_as(
            "SELECT statut FROM ent_frm_formulaire WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(n.formulaire_id)
        .fetch_optional(&mut *tx)
        .await?;
        if ok.is_none_or(|(s,)| s != "publie") {
            return Err(EntDbError::SaisieInvalide("le formulaire doit exister et être publié"));
        }
        let (deja,): (i64,) = sqlx::query_as(
            "SELECT count(*) FROM ent_pub_attente WHERE etablissement_id = $1 AND publication_id = $2",
        )
        .bind(etab)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if deja >= ATTENTES_MAX {
            return Err(EntDbError::Refus(RefusMetier::Conflit, "cinq attentes au plus par publication"));
        }
        let aid = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO ent_pub_attente (id, etablissement_id, publication_id, type_attente, formulaire_id, libelle, echeance, cree_par_user_id)
             VALUES ($1,$2,$3,'formulaire',$4,$5,$6,$7)
             ON CONFLICT (etablissement_id, publication_id, formulaire_id) DO NOTHING",
        )
        .bind(aid)
        .bind(etab)
        .bind(id)
        .bind(n.formulaire_id)
        .bind(&libelle)
        .bind(n.echeance)
        .bind(user)
        .execute(&mut *tx)
        .await?;
        let a: LigneAttente = sqlx::query_as(&format!(
            "SELECT {COLONNES_ATTENTE} FROM ent_pub_attente WHERE etablissement_id = $1 AND publication_id = $2 AND formulaire_id = $3"
        ))
        .bind(etab)
        .bind(id)
        .bind(n.formulaire_id)
        .fetch_one(&mut *tx)
        .await?;
        if a.0 != aid {
            return Err(EntDbError::Refus(RefusMetier::Conflit, "ce formulaire est déjà une attente de cette publication"));
        }
        journal_pub(&mut tx, etab, id, "attente_ajoutee", user, Some(&libelle)).await?;
        let vue = attente_vue(&mut tx, etab, a).await?;
        tx.commit().await?;
        Ok(vue)
    }

    /// Les attentes d'une publication et leur état.
    pub async fn pub_attentes_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        id: Uuid,
    ) -> Result<Vec<AttenteVue>, EntDbError> {
        self.pub_visible(etab, user, role, id).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let l: Vec<LigneAttente> = sqlx::query_as(&format!(
            "SELECT {COLONNES_ATTENTE} FROM ent_pub_attente WHERE etablissement_id = $1 AND publication_id = $2 ORDER BY echeance, cree_le"
        ))
        .bind(etab)
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        let mut out = Vec::new();
        for a in l {
            out.push(attente_vue(&mut tx, etab, a).await?);
        }
        Ok(out)
    }

    /// Prolonge une attente ouverte (échéance repoussée, motif obligatoire, tracé ; 5 prolongations au plus).
    pub async fn pub_attente_prolonger_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        attente: Uuid,
        nouvelle: DateTime<Utc>,
        motif: &str,
    ) -> Result<AttenteVue, EntDbError> {
        let motif = motif.trim();
        if motif.is_empty() || motif.chars().count() > 500 {
            return Err(EntDbError::SaisieInvalide("motif de prolongation : 1 à 500 caractères"));
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let (a, _) = self.attente_chargee(&mut tx, etab, user, role, attente, true).await?;
        if a.7.is_some() {
            return Err(EntDbError::ConflitDossier("attente clôturée : on ne la prolonge plus"));
        }
        if nouvelle <= a.5 {
            return Err(EntDbError::SaisieInvalide("la nouvelle échéance doit être postérieure à l'ancienne"));
        }
        if a.6 >= PROLONGATIONS_MAX {
            return Err(EntDbError::Refus(RefusMetier::Conflit, "cinq prolongations au plus"));
        }
        sqlx::query("UPDATE ent_pub_attente SET echeance = $3, prolongations = prolongations + 1 WHERE etablissement_id = $1 AND id = $2")
            .bind(etab)
            .bind(attente)
            .bind(nouvelle)
            .execute(&mut *tx)
            .await?;
        journal_pub(&mut tx, etab, a.1, "attente_prolongee", user, Some(&format!("{} : {motif}", a.4))).await?;
        let a2: LigneAttente = sqlx::query_as(&format!(
            "SELECT {COLONNES_ATTENTE} FROM ent_pub_attente WHERE etablissement_id = $1 AND id = $2"
        ))
        .bind(etab)
        .bind(attente)
        .fetch_one(&mut *tx)
        .await?;
        let vue = attente_vue(&mut tx, etab, a2).await?;
        tx.commit().await?;
        Ok(vue)
    }

    /// Clôture une attente : plus de relance, état figé dans le suivi.
    pub async fn pub_attente_cloturer_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        attente: Uuid,
    ) -> Result<AttenteVue, EntDbError> {
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let (a, _) = self.attente_chargee(&mut tx, etab, user, role, attente, true).await?;
        if a.7.is_some() {
            return Err(EntDbError::ConflitDossier("attente déjà clôturée"));
        }
        sqlx::query("UPDATE ent_pub_attente SET cloturee_le = now() WHERE etablissement_id = $1 AND id = $2")
            .bind(etab)
            .bind(attente)
            .execute(&mut *tx)
            .await?;
        journal_pub(&mut tx, etab, a.1, "attente_cloturee", user, Some(&a.4)).await?;
        let a2: LigneAttente = sqlx::query_as(&format!(
            "SELECT {COLONNES_ATTENTE} FROM ent_pub_attente WHERE etablissement_id = $1 AND id = $2"
        ))
        .bind(etab)
        .bind(attente)
        .fetch_one(&mut *tx)
        .await?;
        let vue = attente_vue(&mut tx, etab, a2).await?;
        tx.commit().await?;
        Ok(vue)
    }

    /// Export « à jour / pas à jour » par élève et par classe, sans contenu de réponse ; journalisé.
    pub async fn pub_attente_export_for_actor(
        &self,
        etab: Uuid,
        user: Uuid,
        role: &str,
        attente: Uuid,
    ) -> Result<Vec<LigneExportAttente>, EntDbError> {
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let (a, _) = self.attente_chargee(&mut tx, etab, user, role, attente, false).await?;
        let lignes = etats_formulaire(&mut tx, etab, a.3).await?;
        journal_pub(&mut tx, etab, a.1, "suivi_exporte", user, Some(&format!("{} : {} lignes", a.4, lignes.len()))).await?;
        tx.commit().await?;
        Ok(lignes
            .into_iter()
            .map(|(eleve_id, prenom, nom, classe, a_jour)| LigneExportAttente { eleve_id, prenom, nom, classe, a_jour })
            .collect())
    }

    /// Tâche planifiée : relance des seuls non-répondants à J-7, J-3 et J-1 de l'échéance (un jalon une seule fois,
    /// publications diffusées, attentes ouvertes). Les personnes « à ne pas solliciter » sont exclues ; la plage calme
    /// est celle du socle 8. Retourne le nombre de personnes notifiées.
    pub async fn pub_relances_attentes_tache(&self) -> Result<usize, EntDbError> {
        let etabs: Vec<(Uuid,)> = crate::tenant_tx::lire_par_etablissement(
            self.pool(),
            crate::tenant_tx::ContexteSysteme::JobPlanifie("publications_relances_attentes"),
            "SELECT DISTINCT etablissement_id FROM ent_pub_attente
              WHERE cloturee_le IS NULL AND echeance > now() AND echeance <= now() + interval '7 days'",
        )
        .await?;
        let mut notifies = 0;
        for (etab,) in etabs {
            let mut tx = TenantTx::begin(self.pool(), etab).await?;
            let dues: Vec<(Uuid, Uuid, Uuid, String, DateTime<Utc>)> = sqlx::query_as(
                "SELECT a.id, a.publication_id, a.formulaire_id, v.titre, a.echeance
                   FROM ent_pub_attente a
                   JOIN ent_pub_publication p ON p.etablissement_id = a.etablissement_id AND p.id = a.publication_id
                                             AND p.statut = 'publiee'
                   JOIN ent_pub_version v ON v.etablissement_id = p.etablissement_id AND v.publication_id = p.id
                                         AND v.numero = p.version_courante
                  WHERE a.etablissement_id = $1 AND a.cloturee_le IS NULL AND a.echeance > now()
                    AND a.echeance <= now() + interval '7 days'
                  ORDER BY a.echeance FOR UPDATE OF a",
            )
            .bind(etab)
            .fetch_all(&mut *tx)
            .await?;
            let maintenant = Utc::now();
            for (aid, pid, fid, titre, echeance) in dues {
                let Some(jalon) = jalon_relance(echeance - maintenant) else { continue };
                let pris = sqlx::query(
                    "INSERT INTO ent_pub_attente_relance (id, etablissement_id, attente_id, jalon, nb_destinataires)
                     VALUES ($1,$2,$3,$4,0) ON CONFLICT DO NOTHING",
                )
                .bind(Uuid::new_v4())
                .bind(etab)
                .bind(aid)
                .bind(jalon)
                .execute(&mut *tx)
                .await?
                .rows_affected();
                if pris == 0 {
                    continue;
                }
                let cibles = repondants_a_relancer(&mut tx, etab, fid).await?;
                for (u, e, compte_eleve) in &cibles {
                    notifier_personne(
                        &mut tx,
                        EnvoiAPlanifier {
                            etablissement_id: etab,
                            user_id: *u,
                            kind: "annonce",
                            titre: &titre,
                            corps: &format!(
                                "Une réponse est attendue avant le {} : à compléter dans l'ENT.",
                                echeance.format("%d/%m/%Y")
                            ),
                            eleve_id: *e,
                            notification_id: None,
                            source_type: "systeme",
                            source_id: pid,
                            cle_dedup: format!("pub:{pid}:attente:{aid}:j{jalon}"),
                            droit_requis: if *compte_eleve { None } else { Some("lien") },
                            regroupable: false,
                            canaux_voulus: &["email", "push"],
                        },
                        Uuid::new_v4(),
                        maintenant,
                    )
                    .await?;
                }
                sqlx::query("UPDATE ent_pub_attente_relance SET nb_destinataires = $4 WHERE etablissement_id = $1 AND attente_id = $2 AND jalon = $3")
                    .bind(etab)
                    .bind(aid)
                    .bind(jalon)
                    .bind(cibles.len() as i32)
                    .execute(&mut *tx)
                    .await?;
                notifies += cibles.len();
            }
            tx.commit().await?;
        }
        Ok(notifies)
    }
}
