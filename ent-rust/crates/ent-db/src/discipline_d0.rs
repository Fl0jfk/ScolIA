//! Socle 13, lot D0 « correctifs urgents » (`docs/socles/13_DISCIPLINE.md` §27.1 et §32.8 ; DV-01 à DV-12, DV-14).
//!
//! Ce module porte ce que D0 ajoute à la génération S2-4 (`discipline_vs.rs`) et aux sanctions historiques
//! (`service.rs`) :
//! - **effacement R511-13 IV codé** (non paramétrable) : avertissement à la fin de l'année scolaire, blâme et mesure
//!   de responsabilisation à la fin de l'année suivante, exclusions temporaires à la fin de la deuxième année suivante ;
//!   exclusion définitive au terme de la scolarité (lot D7) ; catégorie `autre` jamais effacée, à requalifier ;
//! - **effacement en profondeur** (DV-04) : note de la sanction, texte de l'incident lié, faits et décision de la
//!   procédure, motifs du dossier de commission, corps des SMS ; la chronologie ne montre plus la sanction ;
//! - **registre minimal des effacements** (migration 719) et **tâche quotidienne** idempotente, étalée (DIS-320) ;
//! - **sanction prononcée seulement par la décision d'une procédure** (DV-01), par la direction ;
//! - **jours ouvrables** (lundi–samedi hors fériés) pour le délai de défense (R421-10-1, RG-13, RG-14) et mention du
//!   **droit de se taire** dans l'information préalable (R511-12-1, RG-08) ;
//! - **vues famille** des sanctions et incidents (DV-06, DV-14) : ni texte interne, ni sanction annulée.
//!
//! Choix par défaut (D-069), notés dans `docs/socles/13_DISCIPLINE_D0_LIVRAISON.md` : la fin de l'année scolaire
//! est le 31 août (effacement le 1ᵉʳ septembre, Q-DS3) ; les fériés sont ceux de la métropole ; la décision du chef
//! d'établissement est possible au plus tôt le jour qui suit le **deuxième jour ouvrable** après l'information.

use crate::outbox::Publier;
use crate::service::{EntDbError, PgEnt};
use crate::structure_feries::{feries, Territoire};
use crate::tenant_tx::{etablissements_systeme, ContexteSysteme, TenantTx};
use crate::vie_scolaire::{db, introuvable, invalide, types_vs};
use chrono::{Datelike, Duration, NaiveDate, Weekday};
use domain_eleve::{DomainError, Incident, PrononcerSanction, Sanction, SanctionStatut};
use ent_auth::{Action, Role};
use ent_events::{types, AggregateKind, MetierEventDraft};
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

// ---------------------------------------------------------------------------------------------------------------
// Règles pures
// ---------------------------------------------------------------------------------------------------------------

/// Échelle fermée des sanctions (R511-13 I) : seules catégories avec lesquelles une sanction se prononce.
pub const CATEGORIES_R511_13: [&str; 6] = [
    "avertissement",
    "blame",
    "mesure_responsabilisation",
    "exclusion_temporaire_classe",
    "exclusion_temporaire_etablissement",
    "exclusion_definitive",
];

/// Catégorie de reprise des types sans catégorie (migration 714) : bloquée, jamais effacée, à requalifier.
pub const CATEGORIE_A_REQUALIFIER: &str = "autre";

/// Texte qui remplace un contenu effacé (R511-13 IV).
pub const TEXTE_EFFACE: &str = "Contenu effacé (R511-13 IV).";

/// Corps d'un SMS de sanction purgé.
pub const SMS_PURGE: &str = "Contenu purgé (socle 13, D0).";

/// Effacements au plus par établissement et par passage (DIS-320 : effacement étalé, en paquets).
pub const EFFACEMENTS_PAR_PASSAGE: i64 = 200;

/// Délai de défense minimal devant le chef d'établissement, en jours ouvrables (R421-10-1).
pub const DELAI_DEFENSE_JOURS_OUVRABLES: u32 = 2;

/// Délai minimal de convocation au conseil de discipline, en jours calendaires (D511-31, §32.2 RG-20).
pub const DELAI_CONVOCATION_MIN_JOURS: i32 = 5;

/// Mention obligatoire du droit de se taire (R511-12-1, RG-08), reprise dans l'information préalable.
pub const MENTION_DROIT_DE_SE_TAIRE: &str = "Vous disposez du droit de garder le silence pendant toute la procédure : \
     vous pouvez répondre aux questions, présenter des observations, ou vous taire. Votre silence ne peut pas vous \
     être reproché.";

/// Une catégorie avec laquelle une sanction peut être prononcée.
pub fn categorie_prononcable(categorie: &str) -> bool {
    CATEGORIES_R511_13.contains(&categorie)
}

/// Contre-revue M8 : prononcer ou annuler une sanction exige le **profil** direction, en plus de l'action
/// `sanctions.prononcer` ; un rôle libre ou une délégation qui porterait l'action ne suffit pas (R511-14).
pub fn exiger_profil_direction(role: &str) -> Result<(), EntDbError> {
    if Role::parse(role) == Some(Role::Direction) {
        Ok(())
    } else {
        Err(EntDbError::Forbidden)
    }
}

/// Instance compétente (R511-14) : le chef d'établissement seul prononce les sanctions 1° à 5° ; l'exclusion
/// définitive est réservée au conseil de discipline, qui peut prononcer toute sanction de l'échelle.
pub fn instance_competente(instance: &str, categorie: &str) -> bool {
    match instance {
        "conseil_discipline" => categorie_prononcable(categorie),
        "chef_etablissement" => categorie_prononcable(categorie) && categorie != "exclusion_definitive",
        _ => false,
    }
}

/// Une exclusion temporaire se compte en jours (8 au plus) ; les autres sanctions n'ont pas de durée.
pub fn exige_duree_jours(categorie: &str) -> bool {
    matches!(
        categorie,
        "exclusion_temporaire_classe" | "exclusion_temporaire_etablissement"
    )
}

/// 1ᵉʳ septembre qui suit la fin de la `k`-ième année scolaire à compter de celle de `jour` (k = 1 : fin de l'année
/// en cours). Convention : l'année scolaire finit le 31 août (Q-DS3).
fn rentree_apres(jour: NaiveDate, k: i32) -> Option<NaiveDate> {
    let debut = if jour.month() >= 9 { jour.year() } else { jour.year() - 1 };
    NaiveDate::from_ymd_opt(debut + k, 9, 1)
}

/// Premier jour où une sanction de `categorie` prononcée le `prononcee_le` doit être effacée (R511-13 IV), ou `None`
/// si elle ne l'est pas automatiquement (exclusion définitive : terme de la scolarité, lot D7 ; `autre` : à
/// requalifier). Non paramétrable (DV-02, DV-03).
pub fn echeance_effacement(categorie: &str, prononcee_le: NaiveDate) -> Option<NaiveDate> {
    match categorie {
        "avertissement" => rentree_apres(prononcee_le, 1),
        "blame" | "mesure_responsabilisation" => rentree_apres(prononcee_le, 2),
        "exclusion_temporaire_classe" | "exclusion_temporaire_etablissement" => {
            rentree_apres(prononcee_le, 3)
        }
        _ => None,
    }
}

/// Jour ouvrable : du lundi au samedi, hors jours fériés (RG-14 : le délai court pendant les vacances).
pub fn est_ouvrable(jour: NaiveDate) -> bool {
    jour.weekday() != Weekday::Sun
        && !feries(jour.year(), Territoire::Metropole, false)
            .iter()
            .any(|f| f.date == jour)
}

/// Le `n`-ième jour ouvrable strictement après `depart`.
pub fn plus_jours_ouvrables(depart: NaiveDate, n: u32) -> NaiveDate {
    let mut d = depart;
    let mut restants = n;
    while restants > 0 {
        d += Duration::days(1);
        if est_ouvrable(d) {
            restants -= 1;
        }
    }
    d
}

/// Première date de décision du chef d'établissement après une information le `informe_le` : le jour qui suit la fin
/// du délai de défense de deux jours ouvrables (lecture prudente, D-069).
pub fn decision_possible_le(informe_le: NaiveDate) -> NaiveDate {
    plus_jours_ouvrables(informe_le, DELAI_DEFENSE_JOURS_OUVRABLES) + Duration::days(1)
}

/// Information préalable de l'élève (R421-10-1) : faits, délai de défense, assistance, consultation du dossier et
/// droit de se taire. Texte rendu pour l'édition ; jamais envoyé par SMS.
pub fn texte_information_prealable(faits: &str, informe_le: NaiveDate) -> String {
    let fin = plus_jours_ouvrables(informe_le, DELAI_DEFENSE_JOURS_OUVRABLES);
    format!(
        "Information préalable à une procédure disciplinaire (le {informe}).\n\n\
         Faits reprochés : {faits}\n\n\
         Vous pouvez présenter votre défense oralement, par écrit ou en vous faisant assister par une personne de \
         votre choix, jusqu'au {fin} inclus. Vous (et votre représentant légal si vous êtes mineur) pouvez consulter \
         le dossier.\n\n{silence}",
        informe = informe_le.format("%d/%m/%Y"),
        fin = fin.format("%d/%m/%Y"),
        silence = MENTION_DROIT_DE_SE_TAIRE,
    )
}

/// Vue famille (parent, élève) des sanctions : ni note interne, ni sanction annulée (DV-06, DV-14). Les sanctions
/// effacées ne sont déjà plus servies par le dépôt.
pub fn vue_famille_sanctions(v: Vec<Sanction>) -> Vec<Sanction> {
    v.into_iter()
        .filter(|s| s.statut != SanctionStatut::Annulee)
        .map(|s| Sanction { note: None, ..s })
        .collect()
}

/// Vue famille des incidents : le texte libre (qui peut nommer d'autres élèves ou des témoins) n'est jamais servi ;
/// le texte destiné aux familles viendra avec le lot D1 (DV-06).
pub fn vue_famille_incidents(v: Vec<Incident>) -> Vec<Incident> {
    v.into_iter()
        .map(|i| Incident { description: None, ..i })
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize)]
pub struct RapportEffacement {
    pub examinees: usize,
    pub effacees: Vec<Uuid>,
    /// Sanctions déjà inscrites au registre, retrouvées non effacées (restauration) et effacées à nouveau.
    pub rejouees: Vec<Uuid>,
    /// Sanctions dues mais laissées au passage suivant (paquet plein).
    pub reportees: usize,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct TypeARequalifier {
    pub id: Uuid,
    pub code: String,
    pub libelle: String,
    pub sanctions: i64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct EffacementInscrit {
    pub sanction_id: Uuid,
    pub echeance: NaiveDate,
    pub motif: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

// ---------------------------------------------------------------------------------------------------------------
// Service
// ---------------------------------------------------------------------------------------------------------------

impl PgEnt {
    /// Prononce une sanction **à l'issue d'une procédure décidée** (DV-01, R511-14) : direction seule
    /// (`sanctions.prononcer`), même élève, une seule sanction par procédure, catégorie de l'échelle (jamais
    /// `autre`), durée en jours (1 à 8) pour une exclusion temporaire et aucune durée sinon. La date de la sanction
    /// est celle de la décision. Événement publié dans la transaction ; **aucun SMS** (DV-07).
    pub async fn prononcer_sanction_decidee_for_actor(
        &self,
        acteur: Uuid,
        role: &str,
        procedure_id: Uuid,
        cmd: PrononcerSanction,
        duree_jours: Option<i32>,
    ) -> Result<Sanction, EntDbError> {
        let etab = cmd.etablissement_id;
        exiger_profil_direction(role)?;
        self.exiger_action_eleve(etab, acteur, role, Action::SanctionsPrononcer, cmd.eleve_id)
            .await?;
        if cmd.duree_minutes.is_some() {
            return Err(invalide());
        }
        let note = match cmd.note.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(n) if n.chars().count() > 2000 || n.chars().any(|c| c.is_control() && c != '\n') => {
                return Err(invalide())
            }
            Some(n) => Some(n.to_string()),
        };
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let proc: Option<(Uuid, String, Option<NaiveDate>, Option<Uuid>, Option<Uuid>, String)> = sqlx::query_as(
            "SELECT eleve_id, statut, decision_le, sanction_id, incident_id, instance FROM ent_procedure_disciplinaire
              WHERE etablissement_id = $1 AND id = $2 FOR UPDATE",
        )
        .bind(etab)
        .bind(procedure_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        let (eleve_id, statut, decision_le, deja, incident_proc, instance) = proc.ok_or_else(introuvable)?;
        if eleve_id != cmd.eleve_id {
            return Err(introuvable());
        }
        let Some(jour) = decision_le.filter(|_| statut == "decidee") else {
            return Err(EntDbError::Domain(DomainError::Conflit));
        };
        if deja.is_some() {
            return Err(EntDbError::Domain(DomainError::Conflit));
        }
        let typ: Option<(bool, String)> = sqlx::query_as(
            "SELECT actif, categorie FROM ent_sanction_type WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(cmd.type_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        let Some((true, categorie)) = typ else {
            return Err(EntDbError::Domain(DomainError::ReferentielVsInconnu));
        };
        if !categorie_prononcable(&categorie) {
            // Type à requalifier par la direction (catégorie `autre`).
            return Err(EntDbError::Domain(DomainError::Conflit));
        }
        // Contre-revue E2 (R511-14, RG-09) : l'exclusion définitive relève du seul conseil de discipline.
        if !instance_competente(&instance, &categorie) {
            return Err(EntDbError::Domain(DomainError::Conflit));
        }
        match (exige_duree_jours(&categorie), duree_jours) {
            (true, Some(j)) if (1..=8).contains(&j) => {}
            (false, None) => {}
            _ => return Err(invalide()),
        }
        if let Some(mid) = cmd.motif_id {
            let ok: Option<(bool,)> = sqlx::query_as(
                "SELECT actif FROM ent_sanction_motif WHERE etablissement_id = $1 AND id = $2",
            )
            .bind(etab)
            .bind(mid)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            if ok != Some((true,)) {
                return Err(EntDbError::Domain(DomainError::ReferentielVsInconnu));
            }
        }
        // Contre-revue F2 : l'incident de la procédure prime ; un autre ne se rattache que si la procédure n'en a pas.
        let incident_id = incident_proc.or(cmd.incident_id);
        if let Some(inc) = incident_id {
            let ok: Option<(i32,)> = sqlx::query_as(
                "SELECT 1 FROM ent_incident WHERE etablissement_id = $1 AND id = $2 AND eleve_id = $3",
            )
            .bind(etab)
            .bind(inc)
            .bind(eleve_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            if ok.is_none() {
                return Err(introuvable());
            }
        }
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO ent_sanction (id, etablissement_id, eleve_id, type_id, motif_id, incident_id, jour,
                                       duree_minutes, note, statut, created_by_user_id, created_at, duree_jours)
             VALUES ($1,$2,$3,$4,$5,$6,$7,NULL,$8,'active',$9, now(), $10)",
        )
        .bind(id)
        .bind(etab)
        .bind(eleve_id)
        .bind(cmd.type_id)
        .bind(cmd.motif_id)
        .bind(incident_id)
        .bind(jour)
        .bind(&note)
        .bind(acteur)
        .bind(duree_jours)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        sqlx::query(
            "UPDATE ent_procedure_disciplinaire SET sanction_id = $3 WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(procedure_id)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        tx.publier(MetierEventDraft {
            etablissement_id: etab,
            type_name: types::ELEVE_SANCTION_PRONONCEE.to_string(),
            aggregate: AggregateKind::Sanction,
            aggregate_id: id,
            eleve_id: Some(eleve_id),
            payload: json!({
                "type_id": cmd.type_id.to_string(),
                "categorie": categorie,
                "duree_jours": duree_jours,
                "procedure_id": procedure_id,
                "statut": "active",
            }),
            actor_user_id: Some(acteur.to_string()),
        })
        .await?;
        tx.commit().await.map_err(db)?;
        Ok(Sanction {
            id,
            etablissement_id: etab,
            eleve_id,
            type_id: cmd.type_id,
            motif_id: cmd.motif_id,
            incident_id,
            jour,
            duree_minutes: None,
            note,
            statut: SanctionStatut::Active,
            created_by_user_id: Some(acteur),
        })
    }

    /// Types de sanction de catégorie `autre` (reprise des types sans catégorie) : file de requalification de la
    /// direction (`discipline.gerer`). Leurs sanctions ne s'effacent pas automatiquement tant qu'ils ne sont pas
    /// rangés dans l'échelle.
    pub async fn types_sanction_a_requalifier_for_actor(
        &self,
        etab: Uuid,
        acteur: Uuid,
        role: &str,
    ) -> Result<Vec<TypeARequalifier>, EntDbError> {
        self.exiger_action_etab(etab, acteur, role, Action::DisciplineGerer)
            .await?;
        sqlx::query_as::<_, TypeARequalifier>(
            "SELECT t.id, t.code, t.libelle,
                    (SELECT count(*) FROM ent_sanction s
                      WHERE s.etablissement_id = t.etablissement_id AND s.type_id = t.id
                        AND s.effacee_at IS NULL) AS sanctions
               FROM ent_sanction_type t
              WHERE t.etablissement_id = $1 AND t.categorie = $2
              ORDER BY t.code",
        )
        .bind(etab)
        .bind(CATEGORIE_A_REQUALIFIER)
        .fetch_all(&mut *TenantTx::begin(self.pool(), etab).await.map_err(db)?)
        .await
        .map_err(db)
    }

    /// Registre des effacements (preuve sans contenu) : direction (`discipline.gerer`).
    pub async fn registre_effacements_for_actor(
        &self,
        etab: Uuid,
        acteur: Uuid,
        role: &str,
    ) -> Result<Vec<EffacementInscrit>, EntDbError> {
        self.exiger_action_etab(etab, acteur, role, Action::DisciplineGerer)
            .await?;
        sqlx::query_as::<_, EffacementInscrit>(
            "SELECT sanction_id, echeance, motif, created_at
               FROM ent_dis_effacement WHERE etablissement_id = $1
              ORDER BY created_at DESC, sanction_id LIMIT 1000",
        )
        .bind(etab)
        .fetch_all(&mut *TenantTx::begin(self.pool(), etab).await.map_err(db)?)
        .await
        .map_err(db)
    }

    /// Efface les sanctions échues au `au_jour` (R511-13 IV), en profondeur, par paquets de
    /// [`EFFACEMENTS_PAR_PASSAGE`], puis rejoue le registre (une sanction inscrite mais retrouvée non effacée, après
    /// une restauration, l'est à nouveau). Idempotent.
    pub async fn discipline_effacer_echues(
        &self,
        etab: Uuid,
        au_jour: NaiveDate,
        acteur: Option<Uuid>,
    ) -> Result<RapportEffacement, EntDbError> {
        let mut rapport = RapportEffacement::default();
        let candidates: Vec<(Uuid, NaiveDate, String)> = sqlx::query_as(
            "SELECT s.id, s.jour, t.categorie
               FROM ent_sanction s
               JOIN ent_sanction_type t ON t.id = s.type_id AND t.etablissement_id = s.etablissement_id
              WHERE s.etablissement_id = $1 AND s.effacee_at IS NULL
                -- Lot D7 : un gel (recours, contentieux, réquisition) reporte l'effacement jusqu'à sa levée.
                AND NOT public.ent_dis_eleve_gele(s.etablissement_id, s.eleve_id)
              ORDER BY s.jour, s.id",
        )
        .bind(etab)
        .fetch_all(&mut *TenantTx::begin(self.pool(), etab).await.map_err(db)?)
        .await
        .map_err(db)?;
        rapport.examinees = candidates.len();
        for (id, jour, categorie) in candidates {
            let Some(due) = echeance_effacement(&categorie, jour) else {
                continue;
            };
            if au_jour < due {
                continue;
            }
            if (rapport.effacees.len() as i64) >= EFFACEMENTS_PAR_PASSAGE {
                rapport.reportees += 1;
                continue;
            }
            if self
                .effacer_sanction_en_profondeur(etab, id, &categorie, due, "delai_reglementaire", acteur)
                .await?
            {
                rapport.effacees.push(id);
            }
        }
        // Rejeu du registre (la catégorie se relit sur le type : le registre n'en garde pas, contre-revue M9).
        let a_rejouer: Vec<(Uuid, String, NaiveDate)> = sqlx::query_as(
            "SELECT r.sanction_id, t.categorie, r.echeance
               FROM ent_dis_effacement r
               JOIN ent_sanction s ON s.etablissement_id = r.etablissement_id AND s.id = r.sanction_id
               JOIN ent_sanction_type t ON t.etablissement_id = s.etablissement_id AND t.id = s.type_id
              WHERE r.etablissement_id = $1 AND s.effacee_at IS NULL
              ORDER BY r.created_at LIMIT $2",
        )
        .bind(etab)
        .bind(EFFACEMENTS_PAR_PASSAGE)
        .fetch_all(&mut *TenantTx::begin(self.pool(), etab).await.map_err(db)?)
        .await
        .map_err(db)?;
        for (id, categorie, due) in a_rejouer {
            if self
                .effacer_sanction_en_profondeur(etab, id, &categorie, due, "rejeu", acteur)
                .await?
            {
                rapport.rejouees.push(id);
            }
        }
        // Durée de conservation du registre (contre-revue M9, D-069) : trois ans, puis purge par la tâche.
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        sqlx::query(
            "DELETE FROM ent_dis_effacement
              WHERE etablissement_id = $1 AND created_at < now() - interval '3 years'",
        )
        .bind(etab)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(rapport)
    }

    /// Effacement en profondeur d'une sanction, dans une seule transaction (DV-04) : la sanction est retirée du
    /// dossier (note vidée), le texte de l'incident lié est effacé, les faits et la décision de la procédure qui l'a
    /// prononcée sont remplacés, le dossier de commission lié perd ses textes, le corps des SMS est purgé ; une ligne
    /// sans texte est inscrite au registre ; `vs.sanction_effacee` est publié. `false` si elle l'était déjà.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn effacer_sanction_en_profondeur(
        &self,
        etab: Uuid,
        sanction_id: Uuid,
        categorie: &str,
        echeance: NaiveDate,
        motif: &str,
        acteur: Option<Uuid>,
    ) -> Result<bool, EntDbError> {
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let ligne: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
            "UPDATE ent_sanction
                SET effacee_at = now(),
                    effacee_motif = CASE WHEN $3 IN ('demande', 'fin_scolarite') THEN $3 ELSE 'delai_reglementaire' END,
                    note = NULL
              WHERE etablissement_id = $1 AND id = $2 AND effacee_at IS NULL
              RETURNING eleve_id, incident_id",
        )
        .bind(etab)
        .bind(sanction_id)
        .bind(motif)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        let Some((eleve_id, incident_id)) = ligne else {
            return Ok(false);
        };
        if let Some(inc) = incident_id {
            sqlx::query("UPDATE ent_incident SET description = NULL WHERE etablissement_id = $1 AND id = $2")
                .bind(etab)
                .bind(inc)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            sqlx::query("UPDATE ent_punition SET motif = $3 WHERE etablissement_id = $1 AND incident_id = $2")
                .bind(etab)
                .bind(inc)
                .bind(TEXTE_EFFACE)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
        }
        sqlx::query(
            "UPDATE ent_procedure_disciplinaire
                SET faits = $3, decision = CASE WHEN decision IS NULL THEN NULL ELSE $3 END
              WHERE etablissement_id = $1 AND sanction_id = $2",
        )
        .bind(etab)
        .bind(sanction_id)
        .bind(TEXTE_EFFACE)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        sqlx::query(
            "UPDATE ent_vs_commission_dossier SET motifs = $3, note_interne = '', decision_texte = ''
              WHERE etablissement_id = $1 AND sanction_id = $2",
        )
        .bind(etab)
        .bind(sanction_id)
        .bind(TEXTE_EFFACE)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        sqlx::query("UPDATE ent_sms_outbox SET body = $3 WHERE etablissement_id = $1 AND source_id = $2")
            .bind(etab)
            .bind(sanction_id)
            .bind(SMS_PURGE)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        sqlx::query(
            "INSERT INTO ent_dis_effacement (id, etablissement_id, sanction_id, echeance, motif, efface_par_user_id)
             VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT (etablissement_id, sanction_id) DO NOTHING",
        )
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(sanction_id)
        .bind(echeance)
        .bind(motif)
        .bind(acteur)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        tx.publier(MetierEventDraft {
            etablissement_id: etab,
            type_name: types_vs::SANCTION_EFFACEE.to_string(),
            aggregate: AggregateKind::Sanction,
            aggregate_id: sanction_id,
            eleve_id: Some(eleve_id),
            payload: json!({ "categorie": categorie, "echeance": echeance.to_string(), "motif": motif }),
            actor_user_id: acteur.map(|a| a.to_string()),
        })
        .await?;
        tx.commit().await.map_err(db)?;
        Ok(true)
    }

    /// Tâche quotidienne (planificateur de `ent-api`, toutes les heures) : pour chaque établissement, effacement
    /// des sanctions échues au jour métier de l'établissement, puis rejeu du registre. Idempotente ; une erreur
    /// d'un établissement n'arrête pas les autres. Rend le nombre de sanctions effacées.
    pub async fn discipline_effacement_tache(&self) -> Result<usize, EntDbError> {
        let etabs = etablissements_systeme(self.pool(), ContexteSysteme::JobPlanifie("discipline_effacement"))
            .await
            .map_err(EntDbError::from)?;
        let mut n = 0;
        for etab in etabs {
            let jour = match self.aujourdhui_etablissement(etab).await {
                Ok(j) => j,
                Err(e) => {
                    tracing::warn!(error = %e, "effacement des sanctions : jour de l'établissement inconnu");
                    continue;
                }
            };
            match self.discipline_effacer_echues(etab, jour, None).await {
                Ok(r) => n += r.effacees.len() + r.rejouees.len(),
                Err(e) => tracing::warn!(error = %e, "effacement des sanctions non exécuté"),
            }
            // Socle 13, lot D3 : les sanctions de la nouvelle procédure (ent_dis_sanction) suivent la même règle.
            match self.discipline_effacer_echues_d3(etab, jour, None).await {
                Ok(r) => n += r.effacees.len() + r.rejouees.len(),
                Err(e) => tracing::warn!(error = %e, "effacement des sanctions (lot D3) non exécuté"),
            }
            // Socle 13, lot D4 : jours d'exclusion passés marqués exécutés, sursis échus constatés.
            match self.discipline_execution_quotidienne(etab, jour).await {
                Ok(r) => n += r.sursis_echus.len(),
                Err(e) => tracing::warn!(error = %e, "suivi quotidien de l'exécution des sanctions non exécuté"),
            }
            // Socle 13, lot D7 : silence de deux mois, demandes et termes de scolarité exécutés (sauf gel), sort
            // final de l'archive, purges à durée des observations et des punitions.
            match self.discipline_d7_quotidienne(etab, jour).await {
                Ok(r) => n += r.demandes_executees + r.fins_scolarite_executees,
                Err(e) => tracing::warn!(error = %e, "passe quotidienne de l'effacement (lot D7) non exécutée"),
            }
        }
        Ok(n)
    }

    /// Consigne l'**information préalable** de l'élève (R421-10-1) : point de départ du délai de défense (deux jours
    /// ouvrables) et mention du droit de se taire (R511-12-1). Direction (`discipline.gerer`) ; une fois, avant la
    /// décision ; jamais datée dans le futur ni avant l'engagement. Rend le texte de l'information.
    pub async fn informer_eleve_procedure(
        &self,
        etab: Uuid,
        procedure_id: Uuid,
        acteur: Uuid,
        role: &str,
        le: NaiveDate,
    ) -> Result<String, EntDbError> {
        self.informer_procedure(etab, procedure_id, acteur, role, le, false).await
    }

    /// Contre-revue M4 (R421-10-1) : la même information remise au représentant légal d'un élève mineur. Exigée
    /// avant la décision du chef pour un mineur ; le délai de défense court depuis la plus tardive des deux dates.
    pub async fn informer_representants_procedure(
        &self,
        etab: Uuid,
        procedure_id: Uuid,
        acteur: Uuid,
        role: &str,
        le: NaiveDate,
    ) -> Result<String, EntDbError> {
        self.informer_procedure(etab, procedure_id, acteur, role, le, true).await
    }

    async fn informer_procedure(
        &self,
        etab: Uuid,
        procedure_id: Uuid,
        acteur: Uuid,
        role: &str,
        le: NaiveDate,
        representants: bool,
    ) -> Result<String, EntDbError> {
        self.exiger_action_etab(etab, acteur, role, Action::DisciplineGerer)
            .await?;
        let aujourdhui = self.aujourdhui_etablissement(etab).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let p: Option<(String, NaiveDate, Option<NaiveDate>, Option<NaiveDate>, String)> = sqlx::query_as(
            "SELECT statut, engagee_le, informe_le, representant_informe_le, faits FROM ent_procedure_disciplinaire
              WHERE etablissement_id = $1 AND id = $2 FOR UPDATE",
        )
        .bind(etab)
        .bind(procedure_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        let (statut, engagee_le, informe_le, representant_le, faits) = p.ok_or_else(introuvable)?;
        let deja = if representants { representant_le } else { informe_le };
        if matches!(statut.as_str(), "decidee" | "close") || deja.is_some() {
            return Err(EntDbError::Domain(DomainError::Conflit));
        }
        // Contre-revue M3 (C5) : une information se saisit le jour même ou le lendemain ; jamais antidatée plus
        // loin, sinon le délai de défense se contourne.
        if le < engagee_le || le > aujourdhui || le < aujourdhui - Duration::days(1) {
            return Err(invalide());
        }
        let sql = if representants {
            "UPDATE ent_procedure_disciplinaire SET representant_informe_le = $3 WHERE etablissement_id = $1 AND id = $2"
        } else {
            "UPDATE ent_procedure_disciplinaire SET informe_le = $3 WHERE etablissement_id = $1 AND id = $2"
        };
        sqlx::query(sql)
            .bind(etab)
            .bind(procedure_id)
            .bind(le)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(texte_information_prealable(&faits, le))
    }

    /// Texte de l'information préalable d'une procédure déjà informée (réédition).
    pub async fn texte_information_procedure_for_actor(
        &self,
        etab: Uuid,
        procedure_id: Uuid,
        acteur: Uuid,
        role: &str,
    ) -> Result<String, EntDbError> {
        self.exiger_action_etab(etab, acteur, role, Action::DisciplineGerer)
            .await?;
        let p: Option<(Option<NaiveDate>, String)> = sqlx::query_as(
            "SELECT informe_le, faits FROM ent_procedure_disciplinaire WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(procedure_id)
        .fetch_optional(&mut *TenantTx::begin(self.pool(), etab).await.map_err(db)?)
        .await
        .map_err(db)?;
        let (informe_le, faits) = p.ok_or_else(introuvable)?;
        let le = informe_le.ok_or(EntDbError::Domain(DomainError::Conflit))?;
        Ok(texte_information_prealable(&faits, le))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, j).unwrap()
    }

    #[test]
    fn table_r511_13_iv() {
        // Avertissement : fin de l'année scolaire (N).
        assert_eq!(echeance_effacement("avertissement", d(2026, 10, 12)), Some(d(2027, 9, 1)));
        assert_eq!(echeance_effacement("avertissement", d(2027, 8, 31)), Some(d(2027, 9, 1)));
        assert_eq!(echeance_effacement("avertissement", d(2027, 9, 1)), Some(d(2028, 9, 1)));
        // Blâme, responsabilisation : fin de l'année suivante (N+1).
        assert_eq!(echeance_effacement("blame", d(2026, 10, 12)), Some(d(2028, 9, 1)));
        assert_eq!(echeance_effacement("mesure_responsabilisation", d(2027, 6, 30)), Some(d(2028, 9, 1)));
        // Exclusions temporaires : fin de la deuxième année suivante (N+2), et non plus 12 mois (DV-02).
        assert_eq!(echeance_effacement("exclusion_temporaire_classe", d(2026, 10, 12)), Some(d(2029, 9, 1)));
        assert_eq!(
            echeance_effacement("exclusion_temporaire_etablissement", d(2027, 2, 1)),
            Some(d(2029, 9, 1))
        );
        // Exclusion définitive (terme de la scolarité, lot D7) et `autre` (à requalifier) : jamais automatiquement.
        assert_eq!(echeance_effacement("exclusion_definitive", d(2026, 10, 12)), None);
        assert_eq!(echeance_effacement("autre", d(2026, 10, 12)), None);
        assert!(!categorie_prononcable("autre"));
        assert!(CATEGORIES_R511_13.iter().all(|c| categorie_prononcable(c)));
    }

    #[test]
    fn jours_ouvrables_du_lundi_au_samedi_hors_feries() {
        // Lundi 16 novembre 2026 → mercredi 18 ; décision au plus tôt le jeudi 19.
        assert_eq!(plus_jours_ouvrables(d(2026, 11, 16), 2), d(2026, 11, 18));
        assert_eq!(decision_possible_le(d(2026, 11, 16)), d(2026, 11, 19));
        // Vendredi 20 → samedi 21 (ouvrable), lundi 23 (le dimanche ne compte pas).
        assert_eq!(plus_jours_ouvrables(d(2026, 11, 20), 2), d(2026, 11, 23));
        // Mardi 10 novembre 2026 : le 11 (armistice) est férié → 12 et 13.
        assert_eq!(plus_jours_ouvrables(d(2026, 11, 10), 2), d(2026, 11, 13));
        assert!(!est_ouvrable(d(2026, 11, 11)));
        assert!(est_ouvrable(d(2026, 11, 21)));
        assert!(!est_ouvrable(d(2026, 11, 22)));
    }

    #[test]
    fn information_prealable_mentionne_le_droit_de_se_taire() {
        let t = texte_information_prealable("Insultes envers un surveillant", d(2026, 11, 16));
        assert!(t.contains(MENTION_DROIT_DE_SE_TAIRE));
        assert!(t.contains("garder le silence"));
        assert!(t.contains("18/11/2026"));
        assert!(t.contains("Insultes envers un surveillant"));
    }

    #[test]
    fn vues_famille_sans_texte_interne_ni_annulee() {
        let base = Sanction {
            id: Uuid::new_v4(),
            etablissement_id: Uuid::new_v4(),
            eleve_id: Uuid::new_v4(),
            type_id: Uuid::new_v4(),
            motif_id: None,
            incident_id: None,
            jour: d(2026, 11, 2),
            duree_minutes: None,
            note: Some("a insulté X devant Y".into()),
            statut: SanctionStatut::Active,
            created_by_user_id: None,
        };
        let annulee = Sanction { id: Uuid::new_v4(), statut: SanctionStatut::Annulee, ..base.clone() };
        let v = vue_famille_sanctions(vec![base.clone(), annulee]);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].id, base.id);
        assert!(v[0].note.is_none());
        let i = Incident {
            id: Uuid::new_v4(),
            etablissement_id: base.etablissement_id,
            eleve_id: base.eleve_id,
            type_id: Uuid::new_v4(),
            jour: d(2026, 11, 2),
            description: Some("bagarre avec Tom, témoin Léa".into()),
            created_by_user_id: None,
        };
        assert!(vue_famille_incidents(vec![i])[0].description.is_none());
    }
}
