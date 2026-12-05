//! Socle 30 (assistant IA), lot CH2 : journal de l'assistant (ajout seul, sans contenu) et compteurs de consommation
//! (`30_ASSISTANT_IA.md` §26.3, §26.6, AST-237). Migration 2601.
//!
//! Le journal dit **qui** a demandé **quelle tâche**, **quelles capacités** ont servi, **combien** de données de quelle
//! sensibilité, **quelle décision**. Il ne contient jamais la question, la réponse, ni un nom. L'écriture et le compteur du jour
//! sont dans la même transaction. Lecture : `ia.journal.lire` (administrateur, direction).

use chrono::{DateTime, NaiveDate, Utc};
use ent_auth::Action;
use ent_ia::Profil;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use crate::pg_err::map_sqlx;
use crate::service::{EntDbError, PgEnt};
use crate::tenant_tx::TenantTx;

fn db(e: sqlx::Error) -> EntDbError {
    EntDbError::Domain(map_sqlx("ia_journal", e))
}

/// Capacité appelée pendant la tâche.
#[derive(Debug, Clone)]
pub struct CapaciteAppelee {
    pub capacite_code: String,
    pub cible_type: Option<String>,
    pub cible_id: Option<Uuid>,
    /// `servi`, `refuse`, `masque` ou `hors_ia`.
    pub resultat: &'static str,
    pub volume: i32,
}

/// Inventaire (pas le contenu) des données lues pour la tâche.
#[derive(Debug, Clone)]
pub struct DonneeLue {
    pub type_entite: String,
    pub nombre: i32,
    /// `C0`, `C1` ou `C2` (C3 et C4 sont refusées par la base).
    pub classe_sensibilite: &'static str,
    pub pseudonymise: bool,
}

/// Une entrée de journal à écrire.
#[derive(Debug, Clone)]
pub struct EntreeJournalIa {
    pub acteur_user_id: Uuid,
    pub session_id: Option<Uuid>,
    pub mobile: bool,
    pub profil: Profil,
    pub tache_code: String,
    pub classe_traitement: &'static str,
    pub fournisseur_code: Option<String>,
    pub modele_code: Option<String>,
    pub jetons_entree: i32,
    pub jetons_sortie: i32,
    pub cout_millicentimes: i64,
    pub duree_ms: i32,
    pub brouillon_id: Option<Uuid>,
    pub conversation_id: Option<Uuid>,
    /// Voir la contrainte `ent_ia_journal_decision_chk`.
    pub decision: &'static str,
    pub capacites: Vec<CapaciteAppelee>,
    pub donnees: Vec<DonneeLue>,
    /// Alertes : `injection_suspectee`, `sortie_invalide`, `fuite_bloquee`, `nombre_hors_source`, `quota`, `lien_externe_supprime`.
    pub alertes: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LigneJournalIa {
    pub id: Uuid,
    pub acteur_user_id: Uuid,
    pub profil: String,
    pub tache_code: String,
    pub avec_modele: bool,
    pub decision: String,
    pub capacites: i64,
    pub alertes: i64,
    pub cree_le: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct FiltreJournalIa {
    pub acteur_user_id: Option<Uuid>,
    pub tache_code: Option<String>,
    pub du: Option<NaiveDate>,
    pub au: Option<NaiveDate>,
    /// Seulement les refus et les alertes.
    pub refus_ou_alertes: Option<bool>,
}

/// Écrit l'entrée, ses filles et le compteur du jour **dans la transaction de l'appelant**.
pub(crate) async fn ecrire_journal(
    conn: &mut PgConnection,
    etab: Uuid,
    jour: NaiveDate,
    e: &EntreeJournalIa,
) -> Result<Uuid, EntDbError> {
    let id = Uuid::new_v4();
    let avec_modele = e.fournisseur_code.is_some();
    sqlx::query(
        "INSERT INTO ent_ia_journal (id, etablissement_id, acteur_user_id, session_id, canal, profil, tache_code,
             classe_traitement, fournisseur_code, modele_code, avec_modele, jetons_entree, jetons_sortie,
             cout_millicentimes, duree_ms, brouillon_id, decision, conversation_id)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)",
    )
    .bind(id)
    .bind(etab)
    .bind(e.acteur_user_id)
    .bind(e.session_id)
    .bind(if e.mobile { "mobile" } else { "web" })
    .bind(e.profil.code())
    .bind(&e.tache_code)
    .bind(e.classe_traitement)
    .bind(&e.fournisseur_code)
    .bind(&e.modele_code)
    .bind(avec_modele)
    .bind(e.jetons_entree)
    .bind(e.jetons_sortie)
    .bind(e.cout_millicentimes)
    .bind(e.duree_ms)
    .bind(e.brouillon_id)
    .bind(e.decision)
    .bind(e.conversation_id)
    .execute(&mut *conn)
    .await
    .map_err(db)?;
    for (rang, c) in e.capacites.iter().enumerate() {
        sqlx::query(
            "INSERT INTO ent_ia_journal_capacite (id, etablissement_id, journal_id, rang, capacite_code, cible_type, cible_id, resultat, volume)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
        )
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(id)
        .bind(rang as i16)
        .bind(&c.capacite_code)
        .bind(&c.cible_type)
        .bind(c.cible_id)
        .bind(c.resultat)
        .bind(c.volume)
        .execute(&mut *conn)
        .await
        .map_err(db)?;
    }
    for d in &e.donnees {
        sqlx::query(
            "INSERT INTO ent_ia_journal_donnee (id, etablissement_id, journal_id, type_entite, nombre, classe_sensibilite, pseudonymise)
             VALUES ($1,$2,$3,$4,$5,$6,$7)",
        )
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(id)
        .bind(&d.type_entite)
        .bind(d.nombre)
        .bind(d.classe_sensibilite)
        .bind(d.pseudonymise)
        .execute(&mut *conn)
        .await
        .map_err(db)?;
    }
    for a in &e.alertes {
        sqlx::query("INSERT INTO ent_ia_journal_alerte (id, etablissement_id, journal_id, alerte) VALUES ($1,$2,$3,$4)")
            .bind(Uuid::new_v4())
            .bind(etab)
            .bind(id)
            .bind(*a)
            .execute(&mut *conn)
            .await
            .map_err(db)?;
    }
    // Compteur du jour : mise à jour atomique, reconstructible depuis le journal.
    sqlx::query(
        "INSERT INTO ent_ia_consommation (id, etablissement_id, jour, user_id, tache_code, demandes, demandes_avec_modele,
             jetons_entree, jetons_sortie, cout_millicentimes)
         VALUES ($1,$2,$3,$4,$5,1,$6,$7,$8,$9)
         ON CONFLICT (etablissement_id, jour, user_id, tache_code) DO UPDATE SET
             demandes = ent_ia_consommation.demandes + 1,
             demandes_avec_modele = ent_ia_consommation.demandes_avec_modele + EXCLUDED.demandes_avec_modele,
             jetons_entree = ent_ia_consommation.jetons_entree + EXCLUDED.jetons_entree,
             jetons_sortie = ent_ia_consommation.jetons_sortie + EXCLUDED.jetons_sortie,
             cout_millicentimes = ent_ia_consommation.cout_millicentimes + EXCLUDED.cout_millicentimes,
             modifie_le = now()",
    )
    .bind(Uuid::new_v4())
    .bind(etab)
    .bind(jour)
    .bind(e.acteur_user_id)
    .bind(&e.tache_code)
    .bind(i32::from(avec_modele))
    .bind(i64::from(e.jetons_entree))
    .bind(i64::from(e.jetons_sortie))
    .bind(e.cout_millicentimes)
    .execute(&mut *conn)
    .await
    .map_err(db)?;
    Ok(id)
}

impl PgEnt {
    /// Journalise une demande à l'assistant (transaction propre). Le jour est celui de l'établissement.
    pub async fn ia_journaliser(&self, etab: Uuid, e: &EntreeJournalIa) -> Result<Uuid, EntDbError> {
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let jour = self.aujourdhui_etablissement_conn(&mut tx, etab).await?;
        let id = ecrire_journal(&mut tx, etab, jour, e).await?;
        tx.commit().await.map_err(db)?;
        Ok(id)
    }

    /// AST-237 : journal sans contenu, `ia.journal.lire`. 200 lignes au plus, les plus récentes d'abord.
    pub async fn ia_journal_lire(
        &self,
        etab: Uuid,
        acteur: Uuid,
        role: &str,
        f: FiltreJournalIa,
    ) -> Result<Vec<LigneJournalIa>, EntDbError> {
        self.exiger_action_etab(etab, acteur, role, Action::IaJournalLire).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let rows = sqlx::query(
            "SELECT j.id, j.acteur_user_id, j.profil, j.tache_code, j.avec_modele, j.decision, j.cree_le,
                    (SELECT count(*) FROM ent_ia_journal_capacite c WHERE c.etablissement_id = j.etablissement_id AND c.journal_id = j.id) AS capacites,
                    (SELECT count(*) FROM ent_ia_journal_alerte a WHERE a.etablissement_id = j.etablissement_id AND a.journal_id = j.id) AS alertes
               FROM ent_ia_journal j
              WHERE j.etablissement_id = $1
                AND ($2::uuid IS NULL OR j.acteur_user_id = $2)
                AND ($3::text IS NULL OR j.tache_code = $3)
                AND ($4::date IS NULL OR j.cree_le >= $4::date)
                AND ($5::date IS NULL OR j.cree_le < $5::date + 1)
                AND (NOT $6 OR j.decision NOT IN ('servie', 'brouillon_prepare', 'confirme', 'modifie')
                     OR EXISTS (SELECT 1 FROM ent_ia_journal_alerte a WHERE a.etablissement_id = j.etablissement_id AND a.journal_id = j.id))
              ORDER BY j.cree_le DESC, j.id
              LIMIT 200",
        )
        .bind(etab)
        .bind(f.acteur_user_id)
        .bind(f.tache_code)
        .bind(f.du)
        .bind(f.au)
        .bind(f.refus_ou_alertes.unwrap_or(false))
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(rows
            .iter()
            .map(|r| LigneJournalIa {
                id: r.get("id"),
                acteur_user_id: r.get("acteur_user_id"),
                profil: r.get("profil"),
                tache_code: r.get("tache_code"),
                avec_modele: r.get("avec_modele"),
                decision: r.get("decision"),
                capacites: r.get("capacites"),
                alertes: r.get("alertes"),
                cree_le: r.get("cree_le"),
            })
            .collect())
    }
}
