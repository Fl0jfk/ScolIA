//! Socle 30 (assistant IA), lot CH1 : réglages de l'assistant par établissement et décision d'autorisation d'une tâche
//! (`30_ASSISTANT_IA.md` §17, §26.1, §21 ; AST-221 coupe-circuit). Migration 2600.
//!
//! - **Inactif par défaut** : une ligne absente vaut « coupé ». Activer exige l'AIPD attestée (aussi gardé par un CHECK).
//! - **Coupe-circuit instantané** (AST-221) : `ia.parametrer` ou `ia.journal.lire` (administrateur, direction) ; rien n'est effacé.
//! - **Tâches ouvertes par profil** : ScolIA ferme certaines tâches d'avance, aucun réglage ne les ouvre.
//! - **Décision** : [`PgEnt::ia_autoriser`] charge les réglages et les droits **de la personne à l'instant de l'appel**
//!   (moteur D-017) et délègue à `ent_ia::decider` ; ni mémoire de droits, ni texte saisi par un tiers dans la décision.
//!
//! Chaque modification est tracée au journal métier (`ent_journal_modif`, domaine `assistant`) sans contenu libre.

use std::collections::HashSet;

use chrono::{Duration, NaiveDate};
use ent_auth::Action;
use ent_ia::{Decision, Profil, Reglage};
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use crate::droits_ctx::accorde;
use crate::pg_err::map_sqlx;
use crate::sante_s1::refus;
use crate::service::{EntDbError, PgEnt, RefusMetier};
use crate::tenant_tx::TenantTx;

/// Domaine du journal métier pour les réglages de l'assistant.
pub const DOMAINE_JOURNAL_ASSISTANT: &str = "assistant";

fn db(e: sqlx::Error) -> EntDbError {
    EntDbError::Domain(map_sqlx("ia_reglage", e))
}

#[derive(Debug, Clone, Serialize)]
pub struct TacheOuverteVue {
    pub tache_code: String,
    pub profil: String,
    pub ouverte: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReglageIaVue {
    pub actif: bool,
    pub conservation_jours: i16,
    pub mention_retirable: bool,
    pub formation_obligatoire: bool,
    pub plafond_mensuel_centimes: i32,
    pub quota_personnel_jour: i32,
    pub quota_famille_jour: i32,
    pub quota_eleve_jour: i32,
    pub aipd_attestee_le: Option<NaiveDate>,
    pub aipd_revue_avant: Option<NaiveDate>,
    pub lecture_juridique_public_le: Option<NaiveDate>,
    pub coupe_le: Option<chrono::DateTime<chrono::Utc>>,
    pub taches: Vec<TacheOuverteVue>,
}

/// Modification des limites (jamais l'activation, qui a sa propre commande).
#[derive(Debug, Clone, Deserialize)]
pub struct ModifierLimitesIa {
    pub conservation_jours: Option<i16>,
    pub mention_retirable: Option<bool>,
    pub formation_obligatoire: Option<bool>,
    pub plafond_mensuel_centimes: Option<i32>,
    pub quota_personnel_jour: Option<i32>,
    pub quota_famille_jour: Option<i32>,
    pub quota_eleve_jour: Option<i32>,
}

fn vue_par_defaut() -> ReglageIaVue {
    ReglageIaVue {
        actif: false,
        conservation_jours: 30,
        mention_retirable: true,
        formation_obligatoire: true,
        plafond_mensuel_centimes: 5000,
        quota_personnel_jour: 60,
        quota_famille_jour: 20,
        quota_eleve_jour: 15,
        aipd_attestee_le: None,
        aipd_revue_avant: None,
        lecture_juridique_public_le: None,
        coupe_le: None,
        taches: Vec::new(),
    }
}

async fn journaliser(
    conn: &mut PgConnection,
    etab: Uuid,
    acteur: Uuid,
    action: &str,
    libelle: &str,
) -> Result<(), EntDbError> {
    sqlx::query(
        "INSERT INTO ent_journal_modif (id, etablissement_id, eleve_id, domaine, action, libelle,
                                         payload, visible_famille, actor_user_id, created_at)
         VALUES ($1,$2,NULL,$3,$4,$5,'{}'::jsonb,false,$6, now())",
    )
    .bind(Uuid::new_v4())
    .bind(etab)
    .bind(DOMAINE_JOURNAL_ASSISTANT)
    .bind(action)
    .bind(libelle)
    .bind(acteur)
    .execute(conn)
    .await
    .map_err(db)?;
    Ok(())
}

/// Garantit la ligne de réglage (inactive) avant une modification.
async fn assurer_ligne(conn: &mut PgConnection, etab: Uuid) -> Result<(), EntDbError> {
    sqlx::query("INSERT INTO ent_ia_reglage (etablissement_id) VALUES ($1) ON CONFLICT (etablissement_id) DO NOTHING")
        .bind(etab)
        .execute(conn)
        .await
        .map_err(db)?;
    Ok(())
}

async fn lire_vue(conn: &mut PgConnection, etab: Uuid) -> Result<ReglageIaVue, EntDbError> {
    let mut vue = vue_par_defaut();
    if let Some(r) = sqlx::query(
        "SELECT actif, conservation_jours, mention_retirable, formation_obligatoire, plafond_mensuel_centimes,
                quota_personnel_jour, quota_famille_jour, quota_eleve_jour, aipd_attestee_le, aipd_revue_avant,
                lecture_juridique_public_le, coupe_le
           FROM ent_ia_reglage WHERE etablissement_id = $1",
    )
    .bind(etab)
    .fetch_optional(&mut *conn)
    .await
    .map_err(db)?
    {
        vue.actif = r.get("actif");
        vue.conservation_jours = r.get("conservation_jours");
        vue.mention_retirable = r.get("mention_retirable");
        vue.formation_obligatoire = r.get("formation_obligatoire");
        vue.plafond_mensuel_centimes = r.get("plafond_mensuel_centimes");
        vue.quota_personnel_jour = r.get("quota_personnel_jour");
        vue.quota_famille_jour = r.get("quota_famille_jour");
        vue.quota_eleve_jour = r.get("quota_eleve_jour");
        vue.aipd_attestee_le = r.get("aipd_attestee_le");
        vue.aipd_revue_avant = r.get("aipd_revue_avant");
        vue.lecture_juridique_public_le = r.get("lecture_juridique_public_le");
        vue.coupe_le = r.get("coupe_le");
    }
    vue.taches = sqlx::query(
        "SELECT tache_code, profil, ouverte FROM ent_ia_tache_ouverte WHERE etablissement_id = $1 ORDER BY tache_code, profil",
    )
    .bind(etab)
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?
    .iter()
    .map(|r| TacheOuverteVue { tache_code: r.get("tache_code"), profil: r.get("profil"), ouverte: r.get("ouverte") })
    .collect();
    Ok(vue)
}

impl PgEnt {
    async fn ia_exiger_parametrer(&self, etab: Uuid, acteur: Uuid, role: &str) -> Result<(), EntDbError> {
        self.exiger_action_etab(etab, acteur, role, Action::IaParametrer).await
    }

    /// Réglages de l'assistant (administrateur : `ia.parametrer` ; direction : `ia.journal.lire`).
    pub async fn ia_reglage_lire(&self, etab: Uuid, acteur: Uuid, role: &str) -> Result<ReglageIaVue, EntDbError> {
        if !self.a_action_etablissement(etab, acteur, role, Action::IaParametrer).await?
            && !self.a_action_etablissement(etab, acteur, role, Action::IaJournalLire).await?
        {
            return Err(EntDbError::Forbidden);
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let vue = lire_vue(&mut tx, etab).await?;
        tx.commit().await.map_err(db)?;
        Ok(vue)
    }

    /// Attestation de l'AIPD (R-CH18, §15.1) : date du jour ou passée (un an au plus), revue avant une date future.
    pub async fn ia_aipd_attester(
        &self,
        etab: Uuid,
        acteur: Uuid,
        role: &str,
        attestee_le: NaiveDate,
        revue_avant: NaiveDate,
    ) -> Result<ReglageIaVue, EntDbError> {
        self.ia_exiger_parametrer(etab, acteur, role).await?;
        let jour = self.aujourdhui_etablissement(etab).await?;
        if attestee_le > jour || attestee_le < jour - Duration::days(366) {
            return Err(refus(RefusMetier::Invalide, "La date d'attestation de l'AIPD ne peut être ni future ni vieille de plus d'un an."));
        }
        if revue_avant <= attestee_le || revue_avant > attestee_le + Duration::days(366) {
            return Err(refus(RefusMetier::Invalide, "La revue de l'AIPD est à prévoir dans l'année qui suit l'attestation."));
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        assurer_ligne(&mut tx, etab).await?;
        sqlx::query(
            "UPDATE ent_ia_reglage SET aipd_attestee_le = $2, aipd_attestee_par = $3, aipd_revue_avant = $4,
                    modifie_le = now(), modifie_par = $3 WHERE etablissement_id = $1",
        )
        .bind(etab)
        .bind(attestee_le)
        .bind(acteur)
        .bind(revue_avant)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        journaliser(&mut tx, etab, acteur, "aipd_attestee", "AIPD de l'assistant attestée").await?;
        let vue = lire_vue(&mut tx, etab).await?;
        tx.commit().await.map_err(db)?;
        Ok(vue)
    }

    /// Active l'assistant. Refusé sans AIPD attestée et à jour (§15.1, R-CH18). Lève le coupe-circuit.
    pub async fn ia_activer(&self, etab: Uuid, acteur: Uuid, role: &str) -> Result<ReglageIaVue, EntDbError> {
        self.ia_exiger_parametrer(etab, acteur, role).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        assurer_ligne(&mut tx, etab).await?;
        let (le, revue): (Option<NaiveDate>, Option<NaiveDate>) = sqlx::query_as(
            "SELECT aipd_attestee_le, aipd_revue_avant FROM ent_ia_reglage WHERE etablissement_id = $1 FOR UPDATE",
        )
        .bind(etab)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        if le.is_none() {
            return Err(refus(RefusMetier::Conflit, "L'assistant ne s'active qu'après l'attestation de l'AIPD."));
        }
        let jour = self.aujourdhui_etablissement_conn(&mut tx, etab).await?;
        if revue.is_some_and(|r| r < jour) {
            return Err(refus(RefusMetier::Conflit, "L'AIPD est à revoir avant de réactiver l'assistant."));
        }
        sqlx::query(
            "UPDATE ent_ia_reglage SET actif = true, coupe_le = NULL, coupe_par = NULL, modifie_le = now(), modifie_par = $2
              WHERE etablissement_id = $1",
        )
        .bind(etab)
        .bind(acteur)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        journaliser(&mut tx, etab, acteur, "active", "Assistant activé").await?;
        let vue = lire_vue(&mut tx, etab).await?;
        tx.commit().await.map_err(db)?;
        Ok(vue)
    }

    /// Coupe-circuit (AST-221) : instantané, rien n'est effacé, idempotent. `ia.parametrer` ou `ia.journal.lire`.
    pub async fn ia_coupe_circuit(&self, etab: Uuid, acteur: Uuid, role: &str) -> Result<ReglageIaVue, EntDbError> {
        if !self.a_action_etablissement(etab, acteur, role, Action::IaParametrer).await?
            && !self.a_action_etablissement(etab, acteur, role, Action::IaJournalLire).await?
        {
            return Err(EntDbError::Forbidden);
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        assurer_ligne(&mut tx, etab).await?;
        let r = sqlx::query(
            "UPDATE ent_ia_reglage SET actif = false, coupe_le = now(), coupe_par = $2, modifie_le = now(), modifie_par = $2
              WHERE etablissement_id = $1 AND actif",
        )
        .bind(etab)
        .bind(acteur)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        if r.rows_affected() > 0 {
            journaliser(&mut tx, etab, acteur, "coupe", "Assistant coupé (coupe-circuit)").await?;
        }
        let vue = lire_vue(&mut tx, etab).await?;
        tx.commit().await.map_err(db)?;
        Ok(vue)
    }

    /// Limites : conservation, mention, formation, plafond mensuel, quotas.
    pub async fn ia_limites_modifier(
        &self,
        etab: Uuid,
        acteur: Uuid,
        role: &str,
        m: ModifierLimitesIa,
    ) -> Result<ReglageIaVue, EntDbError> {
        self.ia_exiger_parametrer(etab, acteur, role).await?;
        if m.conservation_jours.is_some_and(|j| !(0..=30).contains(&j)) {
            return Err(refus(RefusMetier::Invalide, "La conservation des conversations va de 0 à 30 jours."));
        }
        if [m.plafond_mensuel_centimes, m.quota_personnel_jour, m.quota_famille_jour, m.quota_eleve_jour]
            .iter()
            .flatten()
            .any(|v| *v < 0)
        {
            return Err(refus(RefusMetier::Invalide, "Les plafonds et les quotas ne peuvent pas être négatifs."));
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        assurer_ligne(&mut tx, etab).await?;
        sqlx::query(
            "UPDATE ent_ia_reglage SET
                conservation_jours = COALESCE($2, conservation_jours),
                mention_retirable = COALESCE($3, mention_retirable),
                formation_obligatoire = COALESCE($4, formation_obligatoire),
                plafond_mensuel_centimes = COALESCE($5, plafond_mensuel_centimes),
                quota_personnel_jour = COALESCE($6, quota_personnel_jour),
                quota_famille_jour = COALESCE($7, quota_famille_jour),
                quota_eleve_jour = COALESCE($8, quota_eleve_jour),
                modifie_le = now(), modifie_par = $9
              WHERE etablissement_id = $1",
        )
        .bind(etab)
        .bind(m.conservation_jours)
        .bind(m.mention_retirable)
        .bind(m.formation_obligatoire)
        .bind(m.plafond_mensuel_centimes)
        .bind(m.quota_personnel_jour)
        .bind(m.quota_famille_jour)
        .bind(m.quota_eleve_jour)
        .bind(acteur)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        journaliser(&mut tx, etab, acteur, "limites_modifiees", "Limites de l'assistant modifiées").await?;
        let vue = lire_vue(&mut tx, etab).await?;
        tx.commit().await.map_err(db)?;
        Ok(vue)
    }

    /// Ouvre ou ferme une tâche pour un profil. Une tâche inconnue, fermée par ScolIA ou non admise pour ce profil se refuse.
    pub async fn ia_tache_regler(
        &self,
        etab: Uuid,
        acteur: Uuid,
        role: &str,
        tache_code: &str,
        profil: &str,
        ouverte: bool,
    ) -> Result<ReglageIaVue, EntDbError> {
        self.ia_exiger_parametrer(etab, acteur, role).await?;
        let Some(p) = Profil::parse(profil) else {
            return Err(refus(RefusMetier::Invalide, "Profil inconnu."));
        };
        let Some(t) = ent_ia::tache(tache_code) else {
            return Err(refus(RefusMetier::Invalide, "Tâche inconnue."));
        };
        if ouverte && t.fermee_par_scolia {
            return Err(refus(RefusMetier::Interdit, "Cette tâche est fermée par ScolIA : aucun réglage ne l'ouvre."));
        }
        if ouverte && !t.profils.contains(&p) {
            return Err(refus(RefusMetier::Interdit, "Cette tâche n'est pas permise à ce profil."));
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        sqlx::query(
            "INSERT INTO ent_ia_tache_ouverte (id, etablissement_id, tache_code, profil, ouverte, modifie_par)
             VALUES ($1,$2,$3,$4,$5,$6)
             ON CONFLICT (etablissement_id, tache_code, profil)
             DO UPDATE SET ouverte = EXCLUDED.ouverte, modifie_le = now(), modifie_par = EXCLUDED.modifie_par",
        )
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(t.code)
        .bind(p.code())
        .bind(ouverte)
        .bind(acteur)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        journaliser(
            &mut tx,
            etab,
            acteur,
            if ouverte { "tache_ouverte" } else { "tache_fermee" },
            "Tâche de l'assistant ouverte ou fermée pour un profil",
        )
        .await?;
        let vue = lire_vue(&mut tx, etab).await?;
        tx.commit().await.map_err(db)?;
        Ok(vue)
    }

    /// Réglages au format de la politique (`ent_ia::Reglage`).
    async fn ia_reglage_politique(&self, etab: Uuid) -> Result<Reglage, EntDbError> {
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let jour = self.aujourdhui_etablissement_conn(&mut tx, etab).await?;
        let vue = lire_vue(&mut tx, etab).await?;
        let sensible: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM ent_ia_fournisseur_autorise
                             WHERE etablissement_id = $1 AND classe = 'sensible'
                               AND actif_du <= $2 AND (actif_au IS NULL OR actif_au >= $2))",
        )
        .bind(etab)
        .bind(jour)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        let mut r = Reglage { actif: vue.actif, classe_sensible_disponible: sensible, ..Reglage::default() };
        for t in vue.taches.iter().filter(|t| t.ouverte) {
            if let Some(p) = Profil::parse(&t.profil) {
                r.ouvrir(&t.tache_code, p);
            }
        }
        Ok(r)
    }

    /// Décision d'autorisation d'une tâche pour la personne, **maintenant** : réglages de l'établissement et droits
    /// effectifs (D-017, rôles attribués et délégations compris). Aucune mémoire entre deux appels.
    pub async fn ia_autoriser(
        &self,
        etab: Uuid,
        acteur: Uuid,
        role: &str,
        tache_code: &str,
        profil: Profil,
    ) -> Result<Decision, EntDbError> {
        let reglage = self.ia_reglage_politique(etab).await?;
        let droits = self.droits_effectifs(etab, acteur, role).await?;
        // Le droit est détenu à une portée quelconque ; c'est le service de lecture qui borne ensuite la portée.
        let detenus: HashSet<Action> = Action::TOUTES
            .iter()
            .copied()
            .filter(|a| droits.iter().any(|d| accorde(d.action, *a)))
            .collect();
        Ok(ent_ia::decider(&reglage, tache_code, profil, |a| detenus.contains(&a)))
    }
}
