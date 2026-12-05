//! Routes du socle 45 (CDI), lots BIB0–BIB1 : paramètres, localisations, catalogue, exemplaires.
//!
//! L'autorité est `ent-db` (`cdi.rs`) : **aucun contrôle de rôle codé en dur ici**. Aucune réponse n'est mise en cache.

use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use ent_db::cdi::{
    AutoriteVue, ChangerStatut, CreerAutorite, CreerExemplaires, ExemplaireVue, FaitExemplaire, LocalisationVue, ModifierExemplaire,
    NoticeSaisie, NoticeVue, ParametresCdi, PoserLocalisationCdi, RechercheNotices, ReglerParametresCdi, RetirerExemplaire, SerieVue, SujetVue,
};
use ent_db::EntDbError;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::EntSession;
use crate::routes::map_db;
use crate::AppState;

type Res<T> = Result<T, (StatusCode, String)>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/cdi/parametres", get(parametres).put(regler_parametres))
        .route("/cdi/localisations", get(localisations).post(poser_localisation))
        .route("/cdi/autorites", get(autorites).post(creer_autorite))
        .route("/cdi/sujets", get(sujets).post(creer_sujet))
        .route("/cdi/series", get(series).post(creer_serie))
        .route("/cdi/notices", get(chercher_notices).post(creer_notice))
        .route("/cdi/notices/{id}", get(lire_notice).put(modifier_notice))
        .route("/cdi/notices/{id}/retrait", post(retirer_notice))
        .route("/cdi/notices/{id}/exemplaires", get(exemplaires_de_notice))
        .route("/cdi/exemplaires", post(creer_exemplaires))
        .route("/cdi/exemplaires/par-code/{code}", get(exemplaire_par_code))
        .route("/cdi/exemplaires/{id}", axum::routing::put(modifier_exemplaire))
        .route("/cdi/exemplaires/{id}/statut", post(statut_exemplaire))
        .route("/cdi/exemplaires/{id}/retrait", post(retirer_exemplaire))
        .route("/cdi/exemplaires/{id}/faits", get(faits_exemplaire))
        .layer(axum::middleware::map_response(sans_cache))
}

async fn sans_cache(mut r: axum::response::Response) -> axum::response::Response {
    r.headers_mut().insert(header::CACHE_CONTROL, header::HeaderValue::from_static("no-store"));
    r
}

fn json<T: Serialize>(r: Result<T, EntDbError>) -> Res<Json<T>> {
    r.map(Json).map_err(map_db)
}

fn cree<T: Serialize>(r: Result<T, EntDbError>) -> Res<(StatusCode, Json<T>)> {
    r.map(|v| (StatusCode::CREATED, Json(v))).map_err(map_db)
}

async fn parametres(State(st): State<AppState>, s: EntSession) -> Res<Json<ParametresCdi>> {
    json(st.ent.cdi_parametres_for_actor(s.etablissement_id, s.user_id, &s.role).await)
}

async fn regler_parametres(State(st): State<AppState>, s: EntSession, Json(p): Json<ReglerParametresCdi>) -> Res<Json<ParametresCdi>> {
    json(st.ent.cdi_parametres_regler_for_actor(s.etablissement_id, s.user_id, &s.role, p).await)
}

async fn localisations(State(st): State<AppState>, s: EntSession) -> Res<Json<Vec<LocalisationVue>>> {
    json(st.ent.cdi_localisations_for_actor(s.etablissement_id, s.user_id, &s.role).await)
}

async fn poser_localisation(State(st): State<AppState>, s: EntSession, Json(l): Json<PoserLocalisationCdi>) -> Res<Json<LocalisationVue>> {
    json(st.ent.cdi_localisation_poser_for_actor(s.etablissement_id, s.user_id, &s.role, l).await)
}

#[derive(Debug, Deserialize)]
struct Recherche {
    q: Option<String>,
}

async fn autorites(State(st): State<AppState>, s: EntSession, Query(r): Query<Recherche>) -> Res<Json<Vec<AutoriteVue>>> {
    json(st.ent.cdi_autorites_for_actor(s.etablissement_id, s.user_id, &s.role, r.q.as_deref()).await)
}

async fn creer_autorite(State(st): State<AppState>, s: EntSession, Json(a): Json<CreerAutorite>) -> Res<(StatusCode, Json<AutoriteVue>)> {
    cree(st.ent.cdi_autorite_creer_for_actor(s.etablissement_id, s.user_id, &s.role, a).await)
}

#[derive(Debug, Deserialize)]
struct SujetBody {
    libelle: String,
    parent_id: Option<Uuid>,
}

async fn sujets(State(st): State<AppState>, s: EntSession) -> Res<Json<Vec<SujetVue>>> {
    json(st.ent.cdi_sujets_for_actor(s.etablissement_id, s.user_id, &s.role).await)
}

async fn creer_sujet(State(st): State<AppState>, s: EntSession, Json(b): Json<SujetBody>) -> Res<(StatusCode, Json<SujetVue>)> {
    cree(st.ent.cdi_sujet_creer_for_actor(s.etablissement_id, s.user_id, &s.role, &b.libelle, b.parent_id).await)
}

#[derive(Debug, Deserialize)]
struct SerieBody {
    titre: String,
}

async fn series(State(st): State<AppState>, s: EntSession) -> Res<Json<Vec<SerieVue>>> {
    json(st.ent.cdi_series_for_actor(s.etablissement_id, s.user_id, &s.role).await)
}

async fn creer_serie(State(st): State<AppState>, s: EntSession, Json(b): Json<SerieBody>) -> Res<(StatusCode, Json<SerieVue>)> {
    cree(st.ent.cdi_serie_creer_for_actor(s.etablissement_id, s.user_id, &s.role, &b.titre).await)
}

async fn chercher_notices(State(st): State<AppState>, s: EntSession, Query(r): Query<RechercheNotices>) -> Res<Json<Vec<NoticeVue>>> {
    json(st.ent.cdi_notices_chercher_for_actor(s.etablissement_id, s.user_id, &s.role, r).await)
}

async fn creer_notice(State(st): State<AppState>, s: EntSession, Json(n): Json<NoticeSaisie>) -> Res<(StatusCode, Json<NoticeVue>)> {
    cree(st.ent.cdi_notice_creer_for_actor(s.etablissement_id, s.user_id, &s.role, n).await)
}

async fn lire_notice(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>) -> Res<Json<NoticeVue>> {
    json(st.ent.cdi_notice_lire_for_actor(s.etablissement_id, s.user_id, &s.role, id).await)
}

async fn modifier_notice(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>, Json(n): Json<NoticeSaisie>) -> Res<Json<NoticeVue>> {
    json(st.ent.cdi_notice_modifier_for_actor(s.etablissement_id, s.user_id, &s.role, id, n).await)
}

async fn retirer_notice(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>) -> Res<StatusCode> {
    st.ent.cdi_notice_retirer_for_actor(s.etablissement_id, s.user_id, &s.role, id).await.map(|_| StatusCode::NO_CONTENT).map_err(map_db)
}

async fn exemplaires_de_notice(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>) -> Res<Json<Vec<ExemplaireVue>>> {
    json(st.ent.cdi_exemplaires_lister_for_actor(s.etablissement_id, s.user_id, &s.role, id).await)
}

async fn creer_exemplaires(State(st): State<AppState>, s: EntSession, Json(c): Json<CreerExemplaires>) -> Res<(StatusCode, Json<Vec<ExemplaireVue>>)> {
    cree(st.ent.cdi_exemplaires_creer_for_actor(s.etablissement_id, s.user_id, &s.role, c).await)
}

async fn exemplaire_par_code(State(st): State<AppState>, s: EntSession, Path(code): Path<String>) -> Res<Json<ExemplaireVue>> {
    json(st.ent.cdi_exemplaire_par_code_for_actor(s.etablissement_id, s.user_id, &s.role, &code).await)
}

async fn modifier_exemplaire(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>, Json(m): Json<ModifierExemplaire>) -> Res<Json<ExemplaireVue>> {
    json(st.ent.cdi_exemplaire_modifier_for_actor(s.etablissement_id, s.user_id, &s.role, id, m).await)
}

async fn statut_exemplaire(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>, Json(b): Json<ChangerStatut>) -> Res<Json<ExemplaireVue>> {
    json(st.ent.cdi_exemplaire_statut_for_actor(s.etablissement_id, s.user_id, &s.role, id, b).await)
}

async fn retirer_exemplaire(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>, Json(b): Json<RetirerExemplaire>) -> Res<Json<ExemplaireVue>> {
    json(st.ent.cdi_exemplaire_retirer_for_actor(s.etablissement_id, s.user_id, &s.role, id, b).await)
}

async fn faits_exemplaire(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>) -> Res<Json<Vec<FaitExemplaire>>> {
    json(st.ent.cdi_exemplaire_faits_for_actor(s.etablissement_id, s.user_id, &s.role, id).await)
}
