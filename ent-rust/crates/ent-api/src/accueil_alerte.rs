//! Routes du socle 14, lot AC4a « alerte de mise en sûreté et appel d'urgence ».
//!
//! L'établissement et l'acteur viennent de la session, jamais du corps. Aucune règle ici : `ent-db` vérifie les droits
//! (`accueil.alerte`, `accueil.appel_urgence`). L'heure de chaque commande est celle du serveur. **Aucune route sans session.**
//! Les routes visent « l'alerte en cours » : un adulte sous stress n'a pas d'identifiant à chercher.

use axum::extract::State;
use axum::http::{header, HeaderValue, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use ent_types::accueil_alerte::*;

use crate::auth::EntSession;
use crate::routes::map_db;
use crate::AppState;

type Res<T> = Result<T, (StatusCode, String)>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/accueil/alertes", get(historique).post(declencher))
        .route("/accueil/alertes/en-cours", get(situation))
        .route("/accueil/alertes/en-cours/lever", post(lever))
        .route("/accueil/alertes/en-cours/mon-appel", get(mon_appel).post(signaler))
}

/// Effectifs et identifiants d'élèves : jamais gardés dans un cache de navigateur ou de mandataire.
fn sans_cache<T: serde::Serialize>(j: T) -> axum::response::Response {
    let mut r = axum::response::IntoResponse::into_response(Json(j));
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

async fn declencher(
    State(s): State<AppState>,
    se: EntSession,
    Json(b): Json<AlerteDeclenchementDto>,
) -> Res<(StatusCode, Json<AlerteDto>)> {
    let a = s
        .ent
        .declencher_alerte_a(se.etablissement_id, se.user_id, &se.role, &b, Utc::now())
        .await
        .map_err(map_db)?;
    Ok((StatusCode::CREATED, Json(a)))
}

async fn lever(
    State(s): State<AppState>,
    se: EntSession,
    body: Option<Json<AlerteLeveeDto>>,
) -> Res<Json<AlerteDto>> {
    let b = body.map(|Json(b)| b).unwrap_or_default();
    Ok(Json(
        s.ent
            .lever_alerte_a(se.etablissement_id, se.user_id, &se.role, &b, Utc::now())
            .await
            .map_err(map_db)?,
    ))
}

/// 200 avec la situation, ou 204 quand aucune alerte n'est ouverte.
async fn situation(State(s): State<AppState>, se: EntSession) -> Res<axum::response::Response> {
    let r = s
        .ent
        .situation_alerte_a(se.etablissement_id, se.user_id, &se.role, Utc::now())
        .await
        .map_err(map_db)?;
    Ok(match r {
        Some(v) => sans_cache(v),
        None => axum::response::IntoResponse::into_response(StatusCode::NO_CONTENT),
    })
}

async fn historique(State(s): State<AppState>, se: EntSession) -> Res<axum::response::Response> {
    let v = s
        .ent
        .lister_alertes_a(se.etablissement_id, se.user_id, &se.role)
        .await
        .map_err(map_db)?;
    Ok(sans_cache(v))
}

async fn mon_appel(State(s): State<AppState>, se: EntSession) -> Res<axum::response::Response> {
    let r = s
        .ent
        .mon_appel_urgence_a(se.etablissement_id, se.user_id, &se.role)
        .await
        .map_err(map_db)?;
    Ok(match r {
        Some(v) => sans_cache(v),
        None => axum::response::IntoResponse::into_response(StatusCode::NO_CONTENT),
    })
}

async fn signaler(
    State(s): State<AppState>,
    se: EntSession,
    Json(b): Json<AppelUrgenceSaisieDto>,
) -> Res<(StatusCode, axum::response::Response)> {
    let a = s
        .ent
        .signaler_appel_urgence_a(se.etablissement_id, se.user_id, &se.role, &b, Utc::now())
        .await
        .map_err(map_db)?;
    Ok((StatusCode::CREATED, sans_cache(a)))
}
