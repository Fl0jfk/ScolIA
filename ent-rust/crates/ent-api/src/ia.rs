//! Routes du socle 30 (assistant IA), lot CH1 : réglages de l'établissement et coupe-circuit.
//!
//! L'autorité est `ent-db` (`ia_reglages.rs`). **Aucun contrôle de rôle codé en dur ici.** Aucune réponse n'est mise en
//! cache. Pour une tâche refusée, le corps du refus ne contient que le code du motif (jamais un nom ni un texte saisi).

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use chrono::NaiveDate;
use ent_db::ia_reglages::{ModifierLimitesIa, ReglageIaVue};
use ent_db::EntDbError;
use serde::{Deserialize, Serialize};

use crate::auth::EntSession;
use crate::routes::map_db;
use crate::AppState;

type Res<T> = Result<T, (StatusCode, String)>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/ia/reglage", get(lire))
        .route("/ia/exclusions", get(exclusions).post(exclusion_poser))
        .route("/ia/exclusions/{eleve_id}", axum::routing::delete(exclusion_lever))
        .route("/ia/journal", get(journal))
        .route("/ia/brouillons/{id}", get(brouillon_lire))
        .route("/ia/brouillons/{id}/elements/{rang}", put(brouillon_element))
        .route("/ia/brouillons/{id}/abandonner", post(brouillon_abandonner))
        .route("/ia/brouillons/{id}/confirmer", post(brouillon_confirmer))
        .route("/ia/reglage/limites", put(limites))
        .route("/ia/reglage/aipd", put(aipd))
        .route("/ia/reglage/activer", post(activer))
        .route("/ia/reglage/coupe-circuit", post(coupe_circuit))
        .route("/ia/taches/{code}/{profil}", put(regler_tache))
        .layer(axum::middleware::map_response(sans_cache))
}

async fn sans_cache(mut r: axum::response::Response) -> axum::response::Response {
    r.headers_mut().insert(header::CACHE_CONTROL, header::HeaderValue::from_static("no-store"));
    r
}

fn json<T: Serialize>(r: Result<T, EntDbError>) -> Res<Json<T>> {
    r.map(Json).map_err(map_db)
}

async fn lire(State(st): State<AppState>, s: EntSession) -> Res<Json<ReglageIaVue>> {
    json(st.ent.ia_reglage_lire(s.etablissement_id, s.user_id, &s.role).await)
}

async fn limites(State(st): State<AppState>, s: EntSession, Json(m): Json<ModifierLimitesIa>) -> Res<Json<ReglageIaVue>> {
    json(st.ent.ia_limites_modifier(s.etablissement_id, s.user_id, &s.role, m).await)
}

#[derive(Deserialize)]
struct AipdBody {
    attestee_le: NaiveDate,
    revue_avant: NaiveDate,
}

async fn aipd(State(st): State<AppState>, s: EntSession, Json(b): Json<AipdBody>) -> Res<Json<ReglageIaVue>> {
    json(st.ent.ia_aipd_attester(s.etablissement_id, s.user_id, &s.role, b.attestee_le, b.revue_avant).await)
}

async fn activer(State(st): State<AppState>, s: EntSession) -> Res<Json<ReglageIaVue>> {
    json(st.ent.ia_activer(s.etablissement_id, s.user_id, &s.role).await)
}

async fn coupe_circuit(State(st): State<AppState>, s: EntSession) -> Res<Json<ReglageIaVue>> {
    json(st.ent.ia_coupe_circuit(s.etablissement_id, s.user_id, &s.role).await)
}

#[derive(Deserialize)]
struct TacheBody {
    ouverte: bool,
}

async fn regler_tache(
    State(st): State<AppState>,
    s: EntSession,
    Path((code, profil)): Path<(String, String)>,
    Json(b): Json<TacheBody>,
) -> Res<Json<ReglageIaVue>> {
    json(st.ent.ia_tache_regler(s.etablissement_id, s.user_id, &s.role, &code, &profil, b.ouverte).await)
}

#[derive(Deserialize)]
struct FiltreQuery {
    acteur_user_id: Option<uuid::Uuid>,
    tache_code: Option<String>,
    du: Option<NaiveDate>,
    au: Option<NaiveDate>,
    refus_ou_alertes: Option<bool>,
}

async fn journal(
    State(st): State<AppState>,
    s: EntSession,
    axum::extract::Query(q): axum::extract::Query<FiltreQuery>,
) -> Res<Json<Vec<ent_db::ia_journal::LigneJournalIa>>> {
    let f = ent_db::ia_journal::FiltreJournalIa {
        acteur_user_id: q.acteur_user_id,
        tache_code: q.tache_code,
        du: q.du,
        au: q.au,
        refus_ou_alertes: q.refus_ou_alertes,
    };
    json(st.ent.ia_journal_lire(s.etablissement_id, s.user_id, &s.role, f).await)
}

async fn brouillon_lire(State(st): State<AppState>, s: EntSession, Path(id): Path<uuid::Uuid>) -> Res<Json<ent_db::brouillons::BrouillonVue>> {
    json(st.ent.brouillon_lire(s.etablissement_id, s.user_id, id).await)
}

#[derive(Deserialize)]
struct ElementBody {
    retenu: bool,
}

async fn brouillon_element(
    State(st): State<AppState>,
    s: EntSession,
    Path((id, rang)): Path<(uuid::Uuid, i16)>,
    Json(b): Json<ElementBody>,
) -> Res<Json<ent_db::brouillons::BrouillonVue>> {
    json(st.ent.brouillon_retenir_element(s.etablissement_id, s.user_id, id, rang, b.retenu).await)
}

async fn brouillon_abandonner(State(st): State<AppState>, s: EntSession, Path(id): Path<uuid::Uuid>) -> Res<Json<ent_db::brouillons::BrouillonVue>> {
    json(st.ent.brouillon_abandonner(s.etablissement_id, s.user_id, id).await)
}

#[derive(Deserialize)]
struct ConfirmerBody {
    empreinte: String,
}

/// Geste humain : exige la session de la personne. Le témoin de ré-authentification récente n'existe pas encore côté
/// session : il reste à `false`, donc **aucune confirmation N3 n'est possible** tant qu'il n'est pas branché (sûr par défaut).
async fn brouillon_confirmer(
    State(st): State<AppState>,
    s: EntSession,
    Path(id): Path<uuid::Uuid>,
    Json(b): Json<ConfirmerBody>,
) -> Res<Json<ent_db::brouillons::BrouillonVue>> {
    json(st.ent.brouillon_confirmer(s.etablissement_id, s.user_id, &s.role, id, &b.empreinte, false).await)
}

async fn exclusions(State(st): State<AppState>, s: EntSession) -> Res<Json<Vec<ent_db::ia_exclusion::ExclusionVue>>> {
    json(st.ent.ia_exclusions_actives(s.etablissement_id, s.user_id, &s.role).await)
}

#[derive(Deserialize)]
struct ExclusionBody {
    eleve_id: uuid::Uuid,
    demandee_par: ent_db::ia_exclusion::DemandeePar,
}

async fn exclusion_poser(State(st): State<AppState>, s: EntSession, Json(b): Json<ExclusionBody>) -> Res<Json<ent_db::ia_exclusion::ExclusionVue>> {
    json(st.ent.ia_exclusion_poser(s.etablissement_id, s.user_id, &s.role, b.eleve_id, b.demandee_par).await)
}

/// Lever une marque absente n'est pas une erreur (idempotent) : réponse 204 dans les deux cas.
async fn exclusion_lever(State(st): State<AppState>, s: EntSession, Path(eleve_id): Path<uuid::Uuid>) -> Res<StatusCode> {
    st.ent.ia_exclusion_lever(s.etablissement_id, s.user_id, &s.role, eleve_id).await.map_err(map_db)?;
    Ok(StatusCode::NO_CONTENT)
}
