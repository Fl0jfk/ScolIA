//! Socle 30 (assistant IA), lot CH4 (suite) : marque « hors IA » d'un élève (`30_ASSISTANT_IA.md` R-CH31, AST-242,
//! Q-IA6). Migration 2605.
//!
//! - **Effet sur tous les profils** : tant que la marque est active, aucune donnée de l'élève n'entre dans un contexte
//!   envoyé à un modèle. [`PgEnt::ia_eleves_exclus`] est la lecture que la construction du contexte appelle.
//! - **Pose et levée** : `ia.exclusion.poser` (secrétariat, direction). La demande de la famille ou de l'élève majeur
//!   depuis son espace est le lot CH12. Aucun motif n'est saisi ; seule l'origine de la demande est une liste fermée.
//! - **Idempotent** : poser deux fois ne crée pas de seconde marque ; lever sans marque active ne fait rien.
//! - Chaque pose et chaque levée est tracée au journal métier (domaine `assistant`), sans contenu libre.

use std::collections::HashSet;

use ent_auth::Action;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use crate::pg_err::map_sqlx;
use crate::service::{EntDbError, PgEnt};
use crate::tenant_tx::TenantTx;

fn db(e: sqlx::Error) -> EntDbError {
    EntDbError::Domain(map_sqlx("ia_exclusion", e))
}

/// Origine de la demande de marque (liste fermée, `ent_ia_exclusion_demandee_chk`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DemandeePar {
    Responsable,
    EleveMajeur,
    Etablissement,
}

impl DemandeePar {
    fn code(self) -> &'static str {
        match self {
            Self::Responsable => "responsable",
            Self::EleveMajeur => "eleve_majeur",
            Self::Etablissement => "etablissement",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ExclusionVue {
    pub eleve_id: Uuid,
    pub demandee_par: String,
    pub posee_le: chrono::DateTime<chrono::Utc>,
    pub active: bool,
    pub levee_le: Option<chrono::DateTime<chrono::Utc>>,
}

async fn journaliser(conn: &mut PgConnection, etab: Uuid, acteur: Uuid, eleve: Uuid, action: &str, libelle: &str) -> Result<(), EntDbError> {
    sqlx::query(
        "INSERT INTO ent_journal_modif (id, etablissement_id, eleve_id, domaine, action, libelle,
                                         payload, visible_famille, actor_user_id, created_at)
         VALUES ($1,$2,$3,$4,$5,$6,'{}'::jsonb,false,$7, now())",
    )
    .bind(Uuid::new_v4())
    .bind(etab)
    .bind(eleve)
    .bind(crate::ia_reglages::DOMAINE_JOURNAL_ASSISTANT)
    .bind(action)
    .bind(libelle)
    .bind(acteur)
    .execute(conn)
    .await
    .map_err(db)?;
    Ok(())
}

fn vue(r: &sqlx::postgres::PgRow) -> ExclusionVue {
    let levee_le: Option<chrono::DateTime<chrono::Utc>> = r.get("levee_le");
    ExclusionVue { eleve_id: r.get("eleve_id"), demandee_par: r.get("demandee_par"), posee_le: r.get("posee_le"), active: levee_le.is_none(), levee_le }
}

impl PgEnt {
    async fn ia_exiger_exclusion(&self, etab: Uuid, acteur: Uuid, role: &str) -> Result<(), EntDbError> {
        self.exiger_action_etab(etab, acteur, role, Action::IaExclusionPoser).await
    }

    /// Pose la marque « hors IA » (AST-242). Idempotent : une marque active existante est renvoyée telle quelle.
    pub async fn ia_exclusion_poser(
        &self,
        etab: Uuid,
        acteur: Uuid,
        role: &str,
        eleve_id: Uuid,
        demandee_par: DemandeePar,
    ) -> Result<ExclusionVue, EntDbError> {
        self.ia_exiger_exclusion(etab, acteur, role).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let existe: Option<Uuid> = sqlx::query_scalar("SELECT id FROM ent_eleve WHERE etablissement_id = $1 AND id = $2")
            .bind(etab)
            .bind(eleve_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
        if existe.is_none() {
            return Err(EntDbError::Domain(domain_eleve::DomainError::NotFound));
        }
        let r = sqlx::query(
            "INSERT INTO ent_ia_exclusion (id, etablissement_id, eleve_id, demandee_par, posee_par_user_id)
             VALUES ($1,$2,$3,$4,$5)
             ON CONFLICT (etablissement_id, eleve_id) WHERE levee_le IS NULL DO NOTHING",
        )
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(eleve_id)
        .bind(demandee_par.code())
        .bind(acteur)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        if r.rows_affected() == 1 {
            journaliser(&mut tx, etab, acteur, eleve_id, "exclusion_posee", "Élève marqué « hors assistant »").await?;
        }
        let row = sqlx::query(
            "SELECT eleve_id, demandee_par, posee_le, levee_le FROM ent_ia_exclusion
              WHERE etablissement_id = $1 AND eleve_id = $2 AND levee_le IS NULL",
        )
        .bind(etab)
        .bind(eleve_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        let v = vue(&row);
        tx.commit().await.map_err(db)?;
        Ok(v)
    }

    /// Lève la marque active (AST-242). Sans marque active : aucun effet (idempotent), la réponse est `None`.
    pub async fn ia_exclusion_lever(
        &self,
        etab: Uuid,
        acteur: Uuid,
        role: &str,
        eleve_id: Uuid,
    ) -> Result<Option<ExclusionVue>, EntDbError> {
        self.ia_exiger_exclusion(etab, acteur, role).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let row = sqlx::query(
            "UPDATE ent_ia_exclusion SET levee_le = now(), levee_par_user_id = $3, modifie_le = now()
              WHERE etablissement_id = $1 AND eleve_id = $2 AND levee_le IS NULL
          RETURNING eleve_id, demandee_par, posee_le, levee_le",
        )
        .bind(etab)
        .bind(eleve_id)
        .bind(acteur)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        let v = row.as_ref().map(vue);
        if v.is_some() {
            journaliser(&mut tx, etab, acteur, eleve_id, "exclusion_levee", "Marque « hors assistant » levée").await?;
        }
        tx.commit().await.map_err(db)?;
        Ok(v)
    }

    /// Marques actives de l'établissement (secrétariat, direction : `ia.exclusion.poser`).
    pub async fn ia_exclusions_actives(&self, etab: Uuid, acteur: Uuid, role: &str) -> Result<Vec<ExclusionVue>, EntDbError> {
        self.ia_exiger_exclusion(etab, acteur, role).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let rows = sqlx::query(
            "SELECT eleve_id, demandee_par, posee_le, levee_le FROM ent_ia_exclusion
              WHERE etablissement_id = $1 AND levee_le IS NULL ORDER BY posee_le, eleve_id",
        )
        .bind(etab)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(rows.iter().map(vue).collect())
    }

    /// Lecture de la **construction du contexte** (R-CH31) : parmi `eleves`, ceux qui sont marqués « hors IA ». Sans
    /// contrôle de droit : c'est une garde interne, jamais exposée par une route ; elle ne renvoie que des identifiants
    /// que l'appelant a déjà.
    pub async fn ia_eleves_exclus(&self, etab: Uuid, eleves: &[Uuid]) -> Result<HashSet<Uuid>, EntDbError> {
        if eleves.is_empty() {
            return Ok(HashSet::new());
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT eleve_id FROM ent_ia_exclusion WHERE etablissement_id = $1 AND levee_le IS NULL AND eleve_id = ANY($2)",
        )
        .bind(etab)
        .bind(eleves)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(ids.into_iter().collect())
    }
}
