//! Socle 13, lot D13 « reprise » : dépôt de la brique `discipline` (`13_DISCIPLINE.md` §26, §32 n° 2 ; DIS-274 ;
//! migration 2273). Règles pures : `ent_discipline::reprise`.
//!
//! Ce que porte ce module :
//! - **sanction enregistrée** (DIS-274) : une sanction prononcée hors ScolIA (historique Charlemagne, année de
//!   doublon) est saisie par la direction avec sa catégorie, sa date, son autorité et sa durée ; une procédure
//!   d'instance `hors_scolia` la porte ; la date d'effacement est calculée (R511-13 IV) ; **aucun courrier** ;
//! - **reprise** idempotente des anciennes tables (P0, S2-4) : incidents (auteur présumé, clos), punitions (motif
//!   ancien gardé en interne, motif famille neutre), sanctions de catégorie connue (avec une procédure
//!   `hors_scolia`), procédures anciennes rattachées à leur sanction ; tout le reste va à la **file de
//!   requalification** de la direction ou est noté non repris, avec sa raison ;
//! - **requalification** d'une sanction reprise (la direction donne la catégorie manquante) ou classement sans reprise.
//!
//! Les anciennes tables ne sont jamais modifiées (lecture seule ; retrait au lot D14). Tout accès passe par
//! `TenantTx` ; journal du socle et événements dans la transaction du fait.

use crate::discipline_d0::exiger_profil_direction;
use crate::discipline_d1::{annee_scolaire, journaliser, prochain_numero, publier};
use crate::discipline_d3::profil;
use crate::discipline_d5::{aujourdhui, refus};
use crate::service::{EntDbError, PgEnt, RefusMetier};
use crate::tenant_tx::TenantTx;
use crate::vie_scolaire::{db, introuvable};
use chrono::{DateTime, NaiveDate, Utc};
use ent_auth::{Action, Role};
use ent_discipline::evenements as ev;
use ent_discipline::procedures as rp;
use ent_discipline::regles::Refus;
use ent_discipline::reprise::{self as rr, SanctionExterne};
use ent_discipline::{
    AutoriteExterne, CategorieSanction, EtatPunition, Origine, RaisonReprise, ServiceAnnexe, StatutReprise, Sursis,
};
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

fn interdit() -> EntDbError {
    EntDbError::Forbidden
}

/// Les refus propres au lot D13 ; les autres suivent le classement de D5.
fn refus13(r: Refus) -> EntDbError {
    match r {
        Refus::SanctionDejaEffacee | Refus::RepriseDejaTraitee => EntDbError::Refus(RefusMetier::Conflit, r.message()),
        _ => refus(r),
    }
}

fn staff(role: &str) -> bool {
    Role::parse(role).is_some_and(|r| r.is_staff())
}

/// Instant de midi, au fuseau de l'établissement, d'un jour ancien (les anciennes tables ne gardent que le jour).
const MIDI_LOCAL: &str = "(($2::date + time '12:00') AT TIME ZONE coalesce((SELECT fuseau FROM ent_etablissement_parametre
                              WHERE etablissement_id = $1), 'Europe/Paris'))";

// ---------------------------------------------------------------------------------------------------------------
// Vues et commandes
// ---------------------------------------------------------------------------------------------------------------

/// Enregistrer une sanction prononcée hors ScolIA (DIS-274).
#[derive(Debug, Clone)]
pub struct EnregistrerSanction {
    pub eleve_id: Uuid,
    pub categorie: CategorieSanction,
    pub autorite: AutoriteExterne,
    pub decision_le: NaiveDate,
    pub service: Option<ServiceAnnexe>,
    pub duree_jours: Option<i16>,
    pub debut: Option<NaiveDate>,
    pub heures: Option<i16>,
    pub sursis: Sursis,
    pub sursis_jours: Option<i16>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SanctionEnregistree {
    pub sanction_id: Uuid,
    pub numero: String,
    pub procedure_id: Uuid,
    pub efface_prevu_le: Option<NaiveDate>,
}

/// Une ligne de la file de requalification ou du rapport.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct LigneReprise {
    pub ancienne_table: String,
    pub ancien_id: Uuid,
    pub statut: String,
    pub raison: Option<String>,
    pub nouvel_objet_type: Option<String>,
    pub nouvel_id: Option<Uuid>,
    pub reprise_le: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompteReprise {
    pub ancienne_table: String,
    pub statut: String,
    pub n: i64,
}

/// Rapport de reprise à la direction : comptes par table et par sort, lignes signalées (à requalifier ou avec une
/// raison).
#[derive(Debug, Clone, Serialize)]
pub struct RapportReprise {
    pub nouvelles: i64,
    pub comptes: Vec<CompteReprise>,
    pub signalees: Vec<LigneReprise>,
}

/// La sanction à insérer, contrôlée.
struct SanctionAInserer {
    eleve_id: Uuid,
    categorie: CategorieSanction,
    autorite: AutoriteExterne,
    decision_le: NaiveDate,
    service: Option<ServiceAnnexe>,
    duree_jours: Option<i16>,
    debut: Option<NaiveDate>,
    heures: Option<i16>,
    sursis: Sursis,
    sursis_jours: Option<i16>,
    efface_prevu_le: Option<NaiveDate>,
    /// Reprise d'une sanction déjà effacée ou annulée par l'ancienne génération.
    effacee_le: Option<DateTime<Utc>>,
    annulee_le: Option<DateTime<Utc>>,
    prononcee_par: Uuid,
    prononcee_le: Option<DateTime<Utc>>,
    incident_id: Option<Uuid>,
}

/// Insère la procédure `hors_scolia` et sa sanction ; aucune pièce, aucun destinataire, aucun courrier.
async fn inserer_sanction(tx: &mut TenantTx<'_>, etab: Uuid, acteur: Uuid, s: &SanctionAInserer)
    -> Result<SanctionEnregistree, EntDbError> {
    let (cadre, delai, jours_mode) = profil(tx, etab).await?;
    let annee = annee_scolaire(s.decision_le);
    let num_proc = prochain_numero(tx, etab, annee, "PROC").await?;
    let procedure_id = Uuid::new_v4();
    let effacee = s.effacee_le.is_some();
    sqlx::query(
        "INSERT INTO ent_dis_procedure (id, etablissement_id, numero, eleve_id, cadre, instance, etat, faits_reproches,
                                        delai_defense_jours, jours_mode, engagee_par, efface_le)
         VALUES ($1, $2, $3, $4, $5, 'hors_scolia', 'notifiee',
                 CASE WHEN $10 THEN public.ent_dis_texte_efface() ELSE $6 END, $7, $8, $9,
                 CASE WHEN $10 THEN $11 ELSE NULL END)",
    )
    .bind(procedure_id)
    .bind(etab)
    .bind(&num_proc)
    .bind(s.eleve_id)
    .bind(&cadre)
    .bind(rr::FAITS_HORS_SCOLIA)
    .bind(delai)
    .bind(&jours_mode)
    .bind(acteur)
    .bind(effacee)
    .bind(s.effacee_le)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    let revocable = if s.sursis == Sursis::Aucun {
        None
    } else {
        Some(rp::revocable_jusqu_au(None, s.decision_le, s.efface_prevu_le).map_err(refus13)?)
    };
    let fin = match (s.debut, s.duree_jours) {
        (Some(d), Some(n)) => Some(rp::fin_exclusion(d, n, crate::discipline_d2::est_ouvre)),
        _ => None,
    };
    let etat = if effacee { "effacee" } else if s.annulee_le.is_some() { "annulee" } else { "notifiee" };
    let numero = prochain_numero(tx, etab, annee, "SAN").await?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO ent_dis_sanction (id, etablissement_id, numero, eleve_id, procedure_id, categorie, service,
                                       duree_jours, debut, fin, heures_responsabilisation, sursis, sursis_jours,
                                       revocable_jusqu_au, prononcee_par_instance, autorite_externe, prononcee_par,
                                       prononcee_le, decision_le, notifiee_le, etat, efface_regle, efface_prevu_le,
                                       efface_le, annulee_motif, annulee_par, annulee_le)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, 'hors_scolia', $15, $16,
                 coalesce($17, now()), $18, coalesce($17, now()), $19, $20, $21, $22,
                 CASE WHEN $23::timestamptz IS NULL THEN NULL ELSE $24 END,
                 CASE WHEN $23::timestamptz IS NULL THEN NULL ELSE $16::uuid END, $23)",
    )
    .bind(id)
    .bind(etab)
    .bind(&numero)
    .bind(s.eleve_id)
    .bind(procedure_id)
    .bind(s.categorie.code())
    .bind(s.service.map(|x| x.code()))
    .bind(s.duree_jours)
    .bind(s.debut)
    .bind(fin)
    .bind(s.heures)
    .bind(s.sursis.code())
    .bind(s.sursis_jours)
    .bind(revocable)
    .bind(s.autorite.code())
    .bind(s.prononcee_par)
    .bind(s.prononcee_le)
    .bind(s.decision_le)
    .bind(etat)
    .bind(if s.efface_prevu_le.is_some() { "date" } else { "fin_scolarite" })
    .bind(s.efface_prevu_le)
    .bind(s.effacee_le)
    .bind(s.annulee_le)
    .bind(rr::ANNULEE_AVANT_REPRISE)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    if let Some(inc) = s.incident_id {
        sqlx::query(
            "INSERT INTO ent_dis_procedure_incident (etablissement_id, procedure_id, incident_id, eleve_id)
             VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
        )
        .bind(etab)
        .bind(procedure_id)
        .bind(inc)
        .bind(s.eleve_id)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    }
    journaliser(&mut *tx, etab, "sanction", id, "sanction_enregistree", Some(acteur), Origine::Ecran,
                Some(s.autorite.code())).await?;
    // Aucun courrier : l'événement ne part pas aux familles (la décision a été notifiée hors ScolIA).
    publier(tx, etab, ev::SANCTION_ENREGISTREE, id, Some(s.eleve_id),
            json!({ "sanction_id": id, "procedure_id": procedure_id, "categorie": s.categorie.code(),
                    "autorite": s.autorite.code(), "decision_le": s.decision_le, "etat": etat, "famille": false }),
            acteur).await?;
    if etat == "notifiee" {
        // Une exclusion enregistrée publie ses états attendus (lot D4) comme une exclusion décidée dans ScolIA.
        crate::discipline_d4::reconcilier_tx(tx, etab, s.eleve_id, acteur).await?;
    }
    Ok(SanctionEnregistree { sanction_id: id, numero, procedure_id, efface_prevu_le: s.efface_prevu_le })
}

async fn noter(tx: &mut TenantTx<'_>, etab: Uuid, acteur: Uuid, table: &str, ancien: Uuid, statut: StatutReprise,
               raison: Option<RaisonReprise>, objet: Option<(&str, Uuid)>) -> Result<(), EntDbError> {
    sqlx::query(
        "INSERT INTO ent_dis_reprise_correspondance (etablissement_id, ancienne_table, ancien_id, statut, raison,
                                                     nouvel_objet_type, nouvel_id, reprise_par)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(etab)
    .bind(table)
    .bind(ancien)
    .bind(statut.code())
    .bind(raison.map(|r| r.code()))
    .bind(objet.map(|o| o.0))
    .bind(objet.map(|o| o.1))
    .bind(acteur)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    Ok(())
}

async fn nouvel_id(tx: &mut TenantTx<'_>, etab: Uuid, table: &str, ancien: Option<Uuid>)
    -> Result<Option<Uuid>, EntDbError> {
    let Some(a) = ancien else { return Ok(None) };
    let v: Option<Option<Uuid>> = sqlx::query_scalar(
        "SELECT nouvel_id FROM ent_dis_reprise_correspondance
          WHERE etablissement_id = $1 AND ancienne_table = $2 AND ancien_id = $3 AND statut = 'reprise'",
    )
    .bind(etab)
    .bind(table)
    .bind(a)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    Ok(v.flatten())
}

async fn rapport(tx: &mut TenantTx<'_>, etab: Uuid, nouvelles: i64) -> Result<RapportReprise, EntDbError> {
    let comptes: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT ancienne_table, statut, count(*) FROM ent_dis_reprise_correspondance WHERE etablissement_id = $1
          GROUP BY 1, 2 ORDER BY 1, 2",
    )
    .bind(etab)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let signalees: Vec<LigneReprise> = sqlx::query_as(
        "SELECT ancienne_table, ancien_id, statut, raison, nouvel_objet_type, nouvel_id, reprise_le
           FROM ent_dis_reprise_correspondance
          WHERE etablissement_id = $1 AND (statut = 'a_requalifier' OR (raison IS NOT NULL AND requalifiee_le IS NULL))
          ORDER BY statut, ancienne_table, reprise_le, ancien_id",
    )
    .bind(etab)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    Ok(RapportReprise {
        nouvelles,
        comptes: comptes.into_iter().map(|(ancienne_table, statut, n)| CompteReprise { ancienne_table, statut, n })
            .collect(),
        signalees,
    })
}

impl PgEnt {
    async fn d13_exiger(&self, etab: Uuid, acteur: Uuid, role: &str, action: Action) -> Result<(), EntDbError> {
        if staff(role) && self.a_action_etablissement(etab, acteur, role, action).await? {
            Ok(())
        } else {
            Err(interdit())
        }
    }

    // ── Sanction prononcée hors ScolIA (DIS-274) ───────────────────────────────────────────────────────────

    /// Enregistre une sanction prononcée hors ScolIA : la direction seule (`sanctions.prononcer` et profil
    /// direction) ; contrôles de l'échelle, de la durée, du sursis et de la compétence ; une sanction déjà effaçable
    /// n'est pas enregistrée ; aucun courrier.
    pub async fn discipline_enregistrer_sanction_for_actor(&self, etab: Uuid, acteur: Uuid, role: &str,
                                                           cmd: EnregistrerSanction)
        -> Result<SanctionEnregistree, EntDbError> {
        self.d13_exiger(etab, acteur, role, Action::SanctionsPrononcer).await?;
        exiger_profil_direction(role)?;
        self.exiger_eleve_existe(etab, cmd.eleve_id).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let jour = aujourdhui(&mut tx, etab).await?;
        let r = Self::enregistrer_tx(&mut tx, etab, acteur, &cmd, jour).await?;
        tx.commit().await.map_err(db)?;
        Ok(r)
    }

    async fn enregistrer_tx(tx: &mut TenantTx<'_>, etab: Uuid, acteur: Uuid, cmd: &EnregistrerSanction,
                            jour: NaiveDate) -> Result<SanctionEnregistree, EntDbError> {
        let efface = rr::controler_externe(&SanctionExterne {
            categorie: cmd.categorie,
            autorite: cmd.autorite,
            decision_le: cmd.decision_le,
            service: cmd.service.is_some(),
            duree_jours: cmd.duree_jours,
            debut: cmd.debut,
            heures: cmd.heures,
            sursis: cmd.sursis,
            sursis_jours: cmd.sursis_jours,
        }, jour).map_err(refus13)?;
        inserer_sanction(tx, etab, acteur, &SanctionAInserer {
            eleve_id: cmd.eleve_id,
            categorie: cmd.categorie,
            autorite: cmd.autorite,
            decision_le: cmd.decision_le,
            service: cmd.service,
            duree_jours: cmd.duree_jours,
            debut: cmd.debut,
            heures: cmd.heures,
            sursis: cmd.sursis,
            sursis_jours: cmd.sursis_jours,
            efface_prevu_le: efface,
            effacee_le: None,
            annulee_le: None,
            prononcee_par: acteur,
            prononcee_le: None,
            incident_id: None,
        }).await
    }

    // ── Reprise de l'ancienne génération (§26) ─────────────────────────────────────────────────────────────

    /// Reprend les lignes anciennes pas encore traitées (idempotente) et rend le rapport. Les anciennes tables ne
    /// sont jamais modifiées.
    pub async fn discipline_reprendre_for_actor(&self, etab: Uuid, acteur: Uuid, role: &str)
        -> Result<RapportReprise, EntDbError> {
        self.d13_exiger(etab, acteur, role, Action::DisciplineRepriseConduire).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let jour = aujourdhui(&mut tx, etab).await?;
        let mut nouvelles = 0i64;
        const PAS_REPRIS: &str = "NOT EXISTS (SELECT 1 FROM ent_dis_reprise_correspondance c
              WHERE c.etablissement_id = x.etablissement_id AND c.ancienne_table = $2 AND c.ancien_id = x.id)";

        // 1. Incidents : un incident clos, l'élève auteur présumé ; aucun texte famille créé.
        let incidents: Vec<(Uuid, Uuid, NaiveDate, Option<String>, Option<Uuid>, DateTime<Utc>, bool)> =
            sqlx::query_as(&format!(
                "SELECT x.id, x.eleve_id, x.jour, x.description, x.created_by_user_id, x.created_at, x.fait_constate
                   FROM ent_incident x WHERE x.etablissement_id = $1 AND {PAS_REPRIS} ORDER BY x.jour, x.created_at, x.id"
            ))
            .bind(etab)
            .bind("ent_incident")
            .fetch_all(&mut *tx)
            .await
            .map_err(db)?;
        for (ancien, eleve, j, description, auteur, cree, constate) in incidents {
            let par = auteur.unwrap_or(acteur);
            let faits = description.as_deref().map(str::trim).filter(|t| !t.is_empty())
                .map(|t| t.chars().take(8000).collect::<String>())
                .unwrap_or_else(|| rr::INCIDENT_SANS_DESCRIPTION.to_string());
            let numero = prochain_numero(&mut tx, etab, annee_scolaire(j), "INC").await?;
            let id = Uuid::new_v4();
            sqlx::query(&format!(
                "INSERT INTO ent_dis_incident (id, etablissement_id, numero, survenu_le, precision, lieu_type,
                                               faits_internes, gravite, declare_par_user_id, fait_constate, etat,
                                               termine_par, termine_le)
                 VALUES ($3, $1, $4, {MIDI_LOCAL}, 'jour', 'autre', $5, 'ordinaire', $6, $7, 'clos', $6, $8)"
            ))
            .bind(etab)
            .bind(j)
            .bind(id)
            .bind(&numero)
            .bind(&faits)
            .bind(par)
            .bind(constate)
            .bind(cree)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
            sqlx::query(
                "INSERT INTO ent_dis_implique (id, etablissement_id, incident_id, eleve_id, role, ajoute_par)
                 VALUES ($1, $2, $3, $4, 'auteur_presume', $5)",
            )
            .bind(Uuid::new_v4())
            .bind(etab)
            .bind(id)
            .bind(eleve)
            .bind(par)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
            journaliser(&mut tx, etab, "incident", id, "incident_repris", Some(acteur), Origine::Systeme, None).await?;
            noter(&mut tx, etab, acteur, "ent_incident", ancien, StatutReprise::Reprise, None, Some(("incident", id)))
                .await?;
            nouvelles += 1;
        }

        // 2. Punitions : motif ancien gardé en interne (jamais relu comme texte famille), motif famille neutre.
        let type_reprise: Uuid = sqlx::query_scalar(
            "INSERT INTO ent_dis_punition_type (id, etablissement_id, nature, libelle, actif, ordre)
             VALUES (gen_random_uuid(), $1, 'autre', $2, false, 999)
             ON CONFLICT (etablissement_id, libelle) DO UPDATE SET libelle = EXCLUDED.libelle
             RETURNING id",
        )
        .bind(etab)
        .bind(rr::TYPE_PUNITION_REPRISE)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        #[allow(clippy::type_complexity)]
        let punitions: Vec<(Uuid, Uuid, NaiveDate, String, Option<Uuid>, String, Uuid, Option<DateTime<Utc>>,
                            Option<Uuid>, Option<DateTime<Utc>>, Option<NaiveDate>)> = sqlx::query_as(&format!(
            "SELECT x.id, x.eleve_id, x.jour, x.motif, x.incident_id, x.statut, x.donnee_par_user_id, x.effectuee_at,
                    x.annulee_par_user_id, x.annulee_at, x.echeance
               FROM ent_punition x WHERE x.etablissement_id = $1 AND {PAS_REPRIS} ORDER BY x.jour, x.created_at, x.id"
        ))
        .bind(etab)
        .bind("ent_punition")
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        for (ancien, eleve, j, motif, incident, statut, donneur, faite, annule_par, annulee, echeance) in punitions {
            let incident = nouvel_id(&mut tx, etab, "ent_incident", incident).await?;
            let etat = rr::etat_punition_ancien(&statut);
            let (etat_motif, etat_par, etat_le) = match etat {
                EtatPunition::Annulee => (Some(rr::ANNULEE_AVANT_REPRISE), Some(annule_par.unwrap_or(donneur)),
                                          Some(annulee.unwrap_or_else(Utc::now))),
                EtatPunition::Effectuee => (None, faite.map(|_| donneur), faite),
                _ => (None, None, None),
            };
            let interne: Option<String> = Some(motif.trim()).filter(|t| !t.is_empty())
                .map(|t| t.chars().take(1000).collect());
            let numero = prochain_numero(&mut tx, etab, annee_scolaire(j), "PUN").await?;
            let id = Uuid::new_v4();
            sqlx::query(&format!(
                "INSERT INTO ent_dis_punition (id, etablissement_id, numero, eleve_id, type_id, nature, incident_id,
                                               motif_famille, motif_interne, echeance, donnee_par, donnee_le, etat,
                                               etat_motif, etat_par, etat_le)
                 VALUES ($3, $1, $4, $5, $6, 'autre', $7, $8, $9, $10, $11, {MIDI_LOCAL}, $12, $13, $14, $15)"
            ))
            .bind(etab)
            .bind(j)
            .bind(id)
            .bind(&numero)
            .bind(eleve)
            .bind(type_reprise)
            .bind(incident)
            .bind(rr::MOTIF_FAMILLE_REPRIS)
            .bind(&interne)
            .bind(echeance)
            .bind(donneur)
            .bind(etat.code())
            .bind(etat_motif)
            .bind(etat_par)
            .bind(etat_le)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
            journaliser(&mut tx, etab, "punition", id, "punition_reprise", Some(acteur), Origine::Systeme, None).await?;
            noter(&mut tx, etab, acteur, "ent_punition", ancien, StatutReprise::Reprise, None, Some(("punition", id)))
                .await?;
            nouvelles += 1;
        }

        // 3. Sanctions : catégorie connue → procédure « hors ScolIA » ; sinon file de requalification. On ne
        //    ressuscite pas une sanction effacée.
        #[allow(clippy::type_complexity)]
        let sanctions: Vec<(Uuid, Uuid, NaiveDate, Option<i32>, String, Option<Uuid>, Option<DateTime<Utc>>,
                            Option<DateTime<Utc>>, DateTime<Utc>, Option<Uuid>, String, Option<String>)> =
            sqlx::query_as(&format!(
                "SELECT x.id, x.eleve_id, x.jour, x.duree_jours, x.statut, x.created_by_user_id, x.annulee_at,
                        x.effacee_at, x.created_at, x.incident_id, t.categorie,
                        (SELECT p.instance FROM ent_procedure_disciplinaire p
                          WHERE p.etablissement_id = x.etablissement_id AND p.sanction_id = x.id LIMIT 1)
                   FROM ent_sanction x
                   JOIN ent_sanction_type t ON t.etablissement_id = x.etablissement_id AND t.id = x.type_id
                  WHERE x.etablissement_id = $1 AND {PAS_REPRIS} ORDER BY x.jour, x.created_at, x.id"
            ))
            .bind(etab)
            .bind("ent_sanction")
            .fetch_all(&mut *tx)
            .await
            .map_err(db)?;
        for (ancien, eleve, j, duree, statut, auteur, annulee, effacee, cree, incident, cat, instance) in sanctions {
            let categorie = match rr::categorie_ancienne(Some(&cat), duree) {
                Ok(c) => c,
                Err(raison) => {
                    noter(&mut tx, etab, acteur, "ent_sanction", ancien, StatutReprise::ARequalifier, Some(raison), None)
                        .await?;
                    nouvelles += 1;
                    continue;
                }
            };
            let efface = rp::echeance_effacement(categorie, j);
            // Contre-revue D13 (E1) : une sanction dont l'échéance d'effacement est passée est effacée en droit
            // (R511-13 IV) ; elle n'est pas reprise vivante dans le dossier, elle est signalée et non reprise.
            if effacee.is_none() && annulee.is_none() && statut != "annulee" && efface.is_some_and(|e| e <= jour) {
                noter(&mut tx, etab, acteur, "ent_sanction", ancien, StatutReprise::Ignoree,
                      Some(RaisonReprise::DejaEffacable), None).await?;
                nouvelles += 1;
                continue;
            }
            let raison = match effacee {
                Some(e) if rr::effacee_trop_tot(categorie, j, e.date_naive()) => Some(RaisonReprise::EffaceeAvantEcheance),
                _ => None,
            };
            // L'exclusion définitive et une décision du conseil relèvent du conseil ; le reste, du chef.
            let autorite = if instance.as_deref() == Some("conseil_discipline")
                || matches!(categorie, CategorieSanction::ExclusionDefinitive) {
                AutoriteExterne::Conseil
            } else {
                AutoriteExterne::Chef
            };
            let temporaire = categorie.exclusion_temporaire();
            let incident = nouvel_id(&mut tx, etab, "ent_incident", incident).await?;
            let s = inserer_sanction(&mut tx, etab, acteur, &SanctionAInserer {
                eleve_id: eleve,
                categorie,
                autorite,
                decision_le: j,
                service: None,
                duree_jours: if temporaire { duree.and_then(|n| i16::try_from(n).ok()) } else { None },
                debut: if temporaire { Some(j) } else { None },
                heures: None,
                sursis: Sursis::Aucun,
                sursis_jours: None,
                efface_prevu_le: efface,
                effacee_le: effacee,
                annulee_le: if effacee.is_none() && statut == "annulee" { Some(annulee.unwrap_or(cree)) } else { None },
                prononcee_par: auteur.unwrap_or(acteur),
                prononcee_le: Some(cree),
                incident_id: incident,
            }).await?;
            noter(&mut tx, etab, acteur, "ent_sanction", ancien, StatutReprise::Reprise, raison,
                  Some(("sanction", s.sanction_id))).await?;
            nouvelles += 1;
        }

        // 4. Procédures : rattachées à leur sanction reprise ; en cours, à réengager ; closes sans sanction, non
        //    reprises. Leur texte de décision n'est pas repris (jamais relu comme un texte famille).
        let procedures: Vec<(Uuid, String, Option<Uuid>)> = sqlx::query_as(&format!(
            "SELECT x.id, x.statut, x.sanction_id FROM ent_procedure_disciplinaire x
              WHERE x.etablissement_id = $1 AND {PAS_REPRIS} ORDER BY x.created_at, x.id"
        ))
        .bind(etab)
        .bind("ent_procedure_disciplinaire")
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        for (ancien, statut, sanction) in procedures {
            // La procédure suit le sort de sa sanction : une sanction non reprise (déjà effaçable) emporte sa
            // procédure, avec la même raison (contre-revue D13, E1).
            let sort_sanction: Option<(String, Option<String>)> = match sanction {
                Some(a) => sqlx::query_as(
                    "SELECT statut, raison FROM ent_dis_reprise_correspondance
                      WHERE etablissement_id = $1 AND ancienne_table = 'ent_sanction' AND ancien_id = $2",
                )
                .bind(etab)
                .bind(a)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db)?,
                None => None,
            };
            match nouvel_id(&mut tx, etab, "ent_sanction", sanction).await? {
                Some(s) => {
                    noter(&mut tx, etab, acteur, "ent_procedure_disciplinaire", ancien, StatutReprise::Reprise, None,
                          Some(("sanction", s))).await?;
                }
                None if sort_sanction.as_ref().is_some_and(|(st, r)| {
                    st == "ignoree" && r.as_deref() == Some(RaisonReprise::DejaEffacable.code())
                }) => {
                    noter(&mut tx, etab, acteur, "ent_procedure_disciplinaire", ancien, StatutReprise::Ignoree,
                          Some(RaisonReprise::DejaEffacable), None).await?;
                }
                None => {
                    let raison = if sanction.is_some() {
                        RaisonReprise::SansCategorie
                    } else {
                        rr::raison_procedure(&statut)
                    };
                    let st = if raison == RaisonReprise::ProcedureSansSanction {
                        StatutReprise::Ignoree
                    } else {
                        StatutReprise::ARequalifier
                    };
                    noter(&mut tx, etab, acteur, "ent_procedure_disciplinaire", ancien, st, Some(raison), None).await?;
                }
            }
            nouvelles += 1;
        }

        journaliser(&mut tx, etab, "reprise", etab, "reprise_executee", Some(acteur), Origine::Ecran, None).await?;
        publier(&mut tx, etab, ev::REPRISE_EXECUTEE, etab, None, json!({ "nouvelles": nouvelles }), acteur).await?;
        let r = rapport(&mut tx, etab, nouvelles).await?;
        tx.commit().await.map_err(db)?;
        Ok(r)
    }

    /// Le rapport de reprise, sans rien reprendre.
    pub async fn discipline_reprise_rapport_for_actor(&self, etab: Uuid, acteur: Uuid, role: &str)
        -> Result<RapportReprise, EntDbError> {
        self.d13_exiger(etab, acteur, role, Action::DisciplineRepriseConduire).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let r = rapport(&mut tx, etab, 0).await?;
        tx.commit().await.map_err(db)?;
        Ok(r)
    }

    /// Requalifie une ancienne sanction de la file : la direction donne la catégorie (et la durée, les heures) ; la
    /// date de décision reste l'ancienne ; une sanction déjà effaçable n'est pas enregistrée (on la classe).
    pub async fn discipline_requalifier_sanction_for_actor(&self, etab: Uuid, acteur: Uuid, role: &str,
                                                           ancien_id: Uuid, mut cmd: EnregistrerSanction)
        -> Result<SanctionEnregistree, EntDbError> {
        self.d13_exiger(etab, acteur, role, Action::DisciplineRepriseConduire).await?;
        exiger_profil_direction(role)?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let jour = aujourdhui(&mut tx, etab).await?;
        let ligne: Option<String> = sqlx::query_scalar(
            "SELECT statut FROM ent_dis_reprise_correspondance
              WHERE etablissement_id = $1 AND ancienne_table = 'ent_sanction' AND ancien_id = $2 FOR UPDATE",
        )
        .bind(etab)
        .bind(ancien_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        match ligne.as_deref() {
            None => return Err(introuvable()),
            Some("a_requalifier") => {}
            Some(_) => return Err(refus13(Refus::RepriseDejaTraitee)),
        }
        let (eleve, j): (Uuid, NaiveDate) = sqlx::query_as(
            "SELECT eleve_id, jour FROM ent_sanction WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(ancien_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?
        .ok_or_else(introuvable)?;
        cmd.eleve_id = eleve;
        cmd.decision_le = j;
        let s = Self::enregistrer_tx(&mut tx, etab, acteur, &cmd, jour).await?;
        sqlx::query(
            "UPDATE ent_dis_reprise_correspondance SET statut = 'reprise', nouvel_objet_type = 'sanction', nouvel_id = $3,
                    requalifiee_le = now(), requalifiee_par = $4
              WHERE etablissement_id = $1 AND ancienne_table = 'ent_sanction' AND ancien_id = $2",
        )
        .bind(etab)
        .bind(ancien_id)
        .bind(s.sanction_id)
        .bind(acteur)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        journaliser(&mut tx, etab, "reprise", ancien_id, "sanction_requalifiee", Some(acteur), Origine::Ecran, None)
            .await?;
        tx.commit().await.map_err(db)?;
        Ok(s)
    }

    /// Classe sans reprise une ligne de la file (ancienne procédure réengagée dans ScolIA, sanction déjà effaçable…).
    pub async fn discipline_classer_reprise_for_actor(&self, etab: Uuid, acteur: Uuid, role: &str, table: &str,
                                                      ancien_id: Uuid) -> Result<(), EntDbError> {
        self.d13_exiger(etab, acteur, role, Action::DisciplineRepriseConduire).await?;
        exiger_profil_direction(role)?;
        if !rr::bornes::TABLES.contains(&table) {
            return Err(introuvable());
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let n = sqlx::query(
            "UPDATE ent_dis_reprise_correspondance SET statut = 'ignoree', requalifiee_le = now(), requalifiee_par = $4
              WHERE etablissement_id = $1 AND ancienne_table = $2 AND ancien_id = $3 AND statut = 'a_requalifier'",
        )
        .bind(etab)
        .bind(table)
        .bind(ancien_id)
        .bind(acteur)
        .execute(&mut *tx)
        .await
        .map_err(db)?
        .rows_affected();
        if n == 0 {
            return Err(refus13(Refus::RepriseDejaTraitee));
        }
        journaliser(&mut tx, etab, "reprise", ancien_id, "reprise_classee", Some(acteur), Origine::Ecran, None).await?;
        tx.commit().await.map_err(db)?;
        Ok(())
    }
}
