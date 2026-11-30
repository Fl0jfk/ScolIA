//! Routes du lot D13 du socle 13 : sanctions prononcées hors ScolIA (DIS-274 ; §32 n° 2) et reprise de l'ancienne
//! génération (§26 ; Q-DS1) avec sa file de requalification pour la direction.
//!
//! L'autorité est `ent-db` (`discipline_d13.rs` : actions `sanctions.prononcer` et `discipline.reprise.conduire` du
//! catalogue D-017 ; profil de direction pour enregistrer, requalifier ou classer). **Aucun contrôle de rôle codé en
//! dur ici.** Les codes sont lus par les listes fermées de `ent-discipline` : un code inconnu est un 422. Une sanction
//! enregistrée n'émet aucune pièce et n'envoie aucun courrier.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::NaiveDate;
use ent_db::discipline_d13::{EnregistrerSanction, RapportReprise, SanctionEnregistree};
use ent_db::EntDbError;
use ent_discipline::{AutoriteExterne, CategorieSanction, ServiceAnnexe, Sursis};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::EntSession;
use crate::routes::map_db;
use crate::AppState;

type Res<T> = Result<T, (StatusCode, String)>;

pub fn routes() -> Router<AppState> {
    Router::new()
        // Sanction prononcée hors ScolIA (DIS-274)
        .route("/discipline/sanctions-enregistrees", post(enregistrer))
        // Reprise de l'ancienne génération (§26)
        .route("/discipline/reprise", post(reprendre))
        .route("/discipline/reprise/rapport", get(rapport))
        .route("/discipline/reprise/sanctions/{id}/requalification", post(requalifier))
        .route("/discipline/reprise/{table}/{id}/classement", post(classer))
}

fn lire<T>(champ: &str, code: &str, parse: fn(&str) -> Option<T>) -> Res<T> {
    parse(code).ok_or_else(|| (StatusCode::UNPROCESSABLE_ENTITY, format!("{champ} : valeur inconnue")))
}

fn lire_opt<T>(champ: &str, code: Option<&str>, parse: fn(&str) -> Option<T>) -> Res<Option<T>> {
    code.map(|c| lire(champ, c, parse)).transpose()
}

fn json<T: Serialize>(r: Result<T, EntDbError>) -> Res<Json<T>> {
    r.map(Json).map_err(map_db)
}

fn cree<T: Serialize>(r: Result<T, EntDbError>) -> Res<(StatusCode, Json<T>)> {
    r.map(|v| (StatusCode::CREATED, Json(v))).map_err(map_db)
}

/// Contenu d'une sanction prononcée hors ScolIA (l'élève et la date viennent de la requête ou de l'ancienne ligne).
#[derive(Deserialize)]
struct ContenuSanction {
    categorie: String,
    autorite: String,
    service: Option<String>,
    duree_jours: Option<i16>,
    debut: Option<NaiveDate>,
    heures: Option<i16>,
    #[serde(default = "aucun")]
    sursis: String,
    sursis_jours: Option<i16>,
}

fn aucun() -> String {
    "aucun".into()
}

impl ContenuSanction {
    fn commande(&self, eleve_id: Uuid, decision_le: NaiveDate) -> Res<EnregistrerSanction> {
        Ok(EnregistrerSanction {
            eleve_id,
            categorie: lire("categorie", &self.categorie, CategorieSanction::parse)?,
            autorite: lire("autorite", &self.autorite, AutoriteExterne::parse)?,
            decision_le,
            service: lire_opt("service", self.service.as_deref(), ServiceAnnexe::parse)?,
            duree_jours: self.duree_jours,
            debut: self.debut,
            heures: self.heures,
            sursis: lire("sursis", &self.sursis, Sursis::parse)?,
            sursis_jours: self.sursis_jours,
        })
    }
}

#[derive(Deserialize)]
struct EnregistrerEntree {
    eleve_id: Uuid,
    decision_le: NaiveDate,
    #[serde(flatten)]
    contenu: ContenuSanction,
}

async fn enregistrer(State(st): State<AppState>, s: EntSession, Json(e): Json<EnregistrerEntree>)
    -> Res<(StatusCode, Json<SanctionEnregistree>)> {
    let cmd = e.contenu.commande(e.eleve_id, e.decision_le)?;
    cree(st.ent.discipline_enregistrer_sanction_for_actor(s.etablissement_id, s.user_id, &s.role, cmd).await)
}

async fn reprendre(State(st): State<AppState>, s: EntSession) -> Res<Json<RapportReprise>> {
    json(st.ent.discipline_reprendre_for_actor(s.etablissement_id, s.user_id, &s.role).await)
}

async fn rapport(State(st): State<AppState>, s: EntSession) -> Res<Json<RapportReprise>> {
    json(st.ent.discipline_reprise_rapport_for_actor(s.etablissement_id, s.user_id, &s.role).await)
}

/// Requalification d'une ancienne sanction : l'élève et la date de décision sont ceux de l'ancienne ligne (le service
/// les impose) ; la direction ne saisit que la catégorie, l'autorité et les modalités.
async fn requalifier(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>,
                     Json(e): Json<ContenuSanction>) -> Res<(StatusCode, Json<SanctionEnregistree>)> {
    let cmd = e.commande(Uuid::nil(), NaiveDate::MIN)?;
    cree(st.ent.discipline_requalifier_sanction_for_actor(s.etablissement_id, s.user_id, &s.role, id, cmd).await)
}

async fn classer(State(st): State<AppState>, s: EntSession, Path((table, id)): Path<(String, Uuid)>)
    -> Res<StatusCode> {
    st.ent.discipline_classer_reprise_for_actor(s.etablissement_id, s.user_id, &s.role, &table, id).await
        .map(|_| StatusCode::NO_CONTENT).map_err(map_db)
}
