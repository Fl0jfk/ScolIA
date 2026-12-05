//! Socle 47 (pilotage), lot P1 — écriture des valeurs figées d'indicateurs et journal de lecture.
//!
//! * R-PI1 : le périmètre est fermé (`Perimetre`), jamais une personne ; l'indicateur doit être au catalogue ;
//! * R-PI2 : le masquage est fait **à l'écriture** (une valeur masquée ne garde pas son nombre) ;
//! * R-PI7 : ajout seul ; recalculer ajoute une version, ne modifie rien.
//!
//! L'autorisation (action `pilotage.lire`) relève de l'API (lot P4) ; ce service est un port interne.

use chrono::NaiveDate;
use domain_eleve::pilotage::{self as pil, Perimetre, ValeurMasquee};
use serde::Serialize;
use sqlx::Row;
use uuid::Uuid;

use crate::service::{EntDbError, PgEnt, RefusMetier};
use crate::TenantTx;

fn invalide(msg: &'static str) -> EntDbError {
    EntDbError::Refus(RefusMetier::Invalide, msg)
}

fn db(e: sqlx::Error) -> EntDbError {
    EntDbError::Domain(crate::pg_err::map_sqlx("pilotage_p1", e))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ValeurFigee {
    pub id: Uuid,
    pub indicateur: String,
    pub perimetre: String,
    pub perimetre_id: Option<Uuid>,
    pub periode_debut: NaiveDate,
    pub periode_fin: NaiveDate,
    pub version: i32,
    pub valeur: Option<f64>,
    pub effectif: i32,
    pub masquee: bool,
    pub raison_masque: Option<String>,
}

impl PgEnt {
    /// Fige la valeur d'un indicateur. Retourne la valeur **telle qu'enregistrée** (éventuellement masquée).
    #[allow(clippy::too_many_arguments)]
    pub async fn figer_indicateur(
        &self,
        etablissement_id: Uuid,
        code: &str,
        perimetre: Perimetre,
        perimetre_id: Option<Uuid>,
        debut: NaiveDate,
        fin: NaiveDate,
        valeur: f64,
        effectif: u32,
    ) -> Result<ValeurFigee, EntDbError> {
        let def = pil::trouver(code).ok_or_else(|| invalide("indicateur inconnu du catalogue"))?;
        if !pil::perimetre_permis(def, perimetre) {
            return Err(invalide("périmètre non permis pour cet indicateur"));
        }
        if (perimetre == Perimetre::Etablissement) != perimetre_id.is_none() {
            return Err(invalide("identifiant de périmètre incohérent"));
        }
        if fin < debut || !valeur.is_finite() {
            return Err(invalide("période ou valeur invalide"));
        }
        let mut tx = TenantTx::begin(self.pool(), etablissement_id)
            .await
            .map_err(db)?;
        let reglage: Option<i32> =
            sqlx::query("SELECT seuil FROM ent_pilotage_indicateur WHERE etablissement_id = $1 AND code = $2 AND actif")
                .bind(etablissement_id)
                .bind(code)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db)?
                .and_then(|r| r.get("seuil"));
        let seuil = pil::seuil_effectif(def.source, reglage.map(|s| s as u32));
        let v: ValeurMasquee = pil::masquer(valeur, effectif, seuil);
        let version: i32 = sqlx::query(
            "SELECT COALESCE(MAX(version), 0) + 1 AS v FROM ent_pilotage_valeur
              WHERE etablissement_id = $1 AND indicateur = $2 AND perimetre_type = $3
                AND perimetre_id IS NOT DISTINCT FROM $4 AND periode_debut = $5 AND periode_fin = $6",
        )
        .bind(etablissement_id)
        .bind(code)
        .bind(perimetre.code())
        .bind(perimetre_id)
        .bind(debut)
        .bind(fin)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?
        .get("v");
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO ent_pilotage_valeur
                    (id, etablissement_id, indicateur, perimetre_type, perimetre_id, periode_debut, periode_fin,
                     version, valeur, effectif, masquee, raison_masque)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::float8::numeric, $10, $11, $12)",
        )
        .bind(id)
        .bind(etablissement_id)
        .bind(code)
        .bind(perimetre.code())
        .bind(perimetre_id)
        .bind(debut)
        .bind(fin)
        .bind(version)
        .bind(v.valeur)
        .bind(effectif as i32)
        .bind(v.masquee)
        .bind(v.raison)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(ValeurFigee {
            id,
            indicateur: code.to_string(),
            perimetre: perimetre.code().to_string(),
            perimetre_id,
            periode_debut: debut,
            periode_fin: fin,
            version,
            valeur: v.valeur,
            effectif: effectif as i32,
            masquee: v.masquee,
            raison_masque: v.raison.map(str::to_string),
        })
    }

    /// Dernière version figée d'un indicateur pour un périmètre et une période.
    pub async fn lire_indicateur(
        &self,
        etablissement_id: Uuid,
        acteur_user_id: Uuid,
        code: &str,
        perimetre: Perimetre,
        perimetre_id: Option<Uuid>,
        debut: NaiveDate,
        fin: NaiveDate,
    ) -> Result<Option<ValeurFigee>, EntDbError> {
        if pil::trouver(code).is_none() {
            return Err(invalide("indicateur inconnu du catalogue"));
        }
        let mut tx = TenantTx::begin(self.pool(), etablissement_id)
            .await
            .map_err(db)?;
        let r = sqlx::query(
            "SELECT id, indicateur, perimetre_type, perimetre_id, periode_debut, periode_fin, version,
                    valeur::float8 AS valeur, effectif, masquee, raison_masque
               FROM ent_pilotage_valeur
              WHERE etablissement_id = $1 AND indicateur = $2 AND perimetre_type = $3
                AND perimetre_id IS NOT DISTINCT FROM $4 AND periode_debut = $5 AND periode_fin = $6
              ORDER BY version DESC LIMIT 1",
        )
        .bind(etablissement_id)
        .bind(code)
        .bind(perimetre.code())
        .bind(perimetre_id)
        .bind(debut)
        .bind(fin)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        sqlx::query(
            "INSERT INTO ent_pilotage_journal (id, etablissement_id, acteur_user_id, indicateur, perimetre_type)
             VALUES (gen_random_uuid(), $1, $2, $3, $4)",
        )
        .bind(etablissement_id)
        .bind(acteur_user_id)
        .bind(code)
        .bind(perimetre.code())
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(r.map(|r| ValeurFigee {
            id: r.get("id"),
            indicateur: r.get("indicateur"),
            perimetre: r.get("perimetre_type"),
            perimetre_id: r.get("perimetre_id"),
            periode_debut: r.get("periode_debut"),
            periode_fin: r.get("periode_fin"),
            version: r.get("version"),
            valeur: r.get("valeur"),
            effectif: r.get("effectif"),
            masquee: r.get("masquee"),
            raison_masque: r.get("raison_masque"),
        }))
    }
}
