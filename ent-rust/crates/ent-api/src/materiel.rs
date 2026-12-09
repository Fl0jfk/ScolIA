//! Routes `/materiel/*` du socle 44, lot M1 : inventaire, prêts et retours, demandes d'intervention.
//!
//! Aucune règle ici : droits, états, unicité du prêt ouvert et cloisonnement sont dans `ent-db` (`materiel_m1.rs`).

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use ent_db::materiel_m1::{
    BienSaisie, BienVue, EmprunteurVue, EtatSaisie, InterventionSaisie, InterventionVue,
    PretSaisie, PretVue, RetourSaisie, SuiviSaisie,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::auth::EntSession;
use crate::referentiel::acteur;
use crate::routes::map_db;
use crate::AppState;

type Res<T> = Result<T, (StatusCode, String)>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/materiel/biens", get(biens).post(bien_creer))
        .route("/materiel/biens/{id}/etat", post(bien_etat))
        .route("/materiel/prets", get(prets).post(preter))
        .route("/materiel/prets/{id}/retour", post(retour))
        .route("/materiel/mes-prets", get(mes_prets))
        .route("/materiel/emprunteurs", get(emprunteurs))
        .route(
            "/materiel/interventions",
            get(interventions).post(intervention_ouvrir),
        )
        .route(
            "/materiel/interventions/{id}/suivi",
            post(intervention_suivre),
        )
}

#[derive(Debug, Deserialize)]
struct FiltreBiens {
    categorie: Option<String>,
    etat: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FiltrePrets {
    #[serde(default)]
    ouverts: bool,
    #[serde(default)]
    retards: bool,
}

#[derive(Debug, Deserialize)]
struct FiltreInterventions {
    #[serde(default)]
    ouvertes: bool,
}

async fn biens(
    State(s): State<AppState>,
    session: EntSession,
    Query(f): Query<FiltreBiens>,
) -> Res<Json<Vec<BienVue>>> {
    Ok(Json(
        s.ent
            .materiel_biens(&acteur(&session), f.categorie.as_deref(), f.etat.as_deref())
            .await
            .map_err(map_db)?,
    ))
}

async fn bien_creer(
    State(s): State<AppState>,
    session: EntSession,
    Json(b): Json<BienSaisie>,
) -> Res<(StatusCode, Json<BienVue>)> {
    let v = s
        .ent
        .materiel_bien_creer(&acteur(&session), b)
        .await
        .map_err(map_db)?;
    Ok((StatusCode::CREATED, Json(v)))
}

async fn bien_etat(
    State(s): State<AppState>,
    session: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<EtatSaisie>,
) -> Res<Json<BienVue>> {
    Ok(Json(
        s.ent
            .materiel_bien_etat(&acteur(&session), id, b)
            .await
            .map_err(map_db)?,
    ))
}

async fn prets(
    State(s): State<AppState>,
    session: EntSession,
    Query(f): Query<FiltrePrets>,
) -> Res<Json<Vec<PretVue>>> {
    Ok(Json(
        s.ent
            .materiel_prets(&acteur(&session), f.ouverts, f.retards)
            .await
            .map_err(map_db)?,
    ))
}

async fn preter(
    State(s): State<AppState>,
    session: EntSession,
    Json(b): Json<PretSaisie>,
) -> Res<(StatusCode, Json<PretVue>)> {
    let v = s
        .ent
        .materiel_preter(&acteur(&session), b)
        .await
        .map_err(map_db)?;
    Ok((StatusCode::CREATED, Json(v)))
}

async fn retour(
    State(s): State<AppState>,
    session: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<RetourSaisie>,
) -> Res<Json<PretVue>> {
    Ok(Json(
        s.ent
            .materiel_retour(&acteur(&session), id, b)
            .await
            .map_err(map_db)?,
    ))
}

async fn mes_prets(State(s): State<AppState>, session: EntSession) -> Res<Json<Vec<PretVue>>> {
    Ok(Json(
        s.ent
            .materiel_mes_prets(&acteur(&session))
            .await
            .map_err(map_db)?,
    ))
}

async fn interventions(
    State(s): State<AppState>,
    session: EntSession,
    Query(f): Query<FiltreInterventions>,
) -> Res<Json<Vec<InterventionVue>>> {
    Ok(Json(
        s.ent
            .materiel_interventions(&acteur(&session), f.ouvertes)
            .await
            .map_err(map_db)?,
    ))
}

async fn intervention_ouvrir(
    State(s): State<AppState>,
    session: EntSession,
    Json(b): Json<InterventionSaisie>,
) -> Res<(StatusCode, Json<InterventionVue>)> {
    let v = s
        .ent
        .materiel_intervention_ouvrir(&acteur(&session), b)
        .await
        .map_err(map_db)?;
    Ok((StatusCode::CREATED, Json(v)))
}

async fn intervention_suivre(
    State(s): State<AppState>,
    session: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<SuiviSaisie>,
) -> Res<Json<InterventionVue>> {
    Ok(Json(
        s.ent
            .materiel_intervention_suivre(&acteur(&session), id, b)
            .await
            .map_err(map_db)?,
    ))
}

#[derive(Debug, Deserialize)]
struct FiltreEmprunteurs {
    q: String,
}

async fn emprunteurs(
    State(s): State<AppState>,
    session: EntSession,
    Query(f): Query<FiltreEmprunteurs>,
) -> Res<Json<Vec<EmprunteurVue>>> {
    Ok(Json(
        s.ent
            .materiel_emprunteurs(&acteur(&session), &f.q)
            .await
            .map_err(map_db)?,
    ))
}
