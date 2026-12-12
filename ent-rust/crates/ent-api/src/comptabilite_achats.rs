//! Routes `/comptabilite/achats/*` et `/comptabilite/fournisseurs/*` du socle 48, lots CG5 à CG7a : fournisseurs, demandes, commandes,
//! réceptions, factures fournisseurs, lots de paiement.
//!
//! Aucune règle ici : droits (`fournisseurs.*`, `achats.*`, `factures_fournisseurs.*`, `paiements_fournisseurs.*`, D-017), séparation
//! des tâches, seuils, rapprochement et cloisonnement par établissement sont dans `ent-db`. Types JSON :
//! `ent_types::comptabilite_achats`. Montants en centimes ; jamais d'IBAN en clair dans une réponse (R-CG47).

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use ent_types::comptabilite_achats::*;
use serde::Deserialize;
use uuid::Uuid;

use crate::auth::EntSession;
use crate::routes::map_db;
use crate::AppState;

type Res<T> = Result<T, (StatusCode, String)>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/comptabilite/achats/parametres", get(parametres).put(modifier_parametres))
        .route("/comptabilite/achats/categories", get(categories).post(creer_categorie))
        .route("/comptabilite/achats/categories/initialiser", post(initialiser_categories))
        .route("/comptabilite/achats/categories/{id}/desactiver", post(desactiver_categorie))
        .route("/comptabilite/fournisseurs", get(fournisseurs).post(creer_fournisseur))
        .route("/comptabilite/fournisseurs/doublons", get(doublons))
        .route("/comptabilite/fournisseurs/vigilances", get(vigilances_a_echoir))
        .route("/comptabilite/fournisseurs/iban/{banque}/contre-appel", post(contre_appel))
        .route("/comptabilite/fournisseurs/iban/{banque}/valider", post(valider_iban))
        .route("/comptabilite/fournisseurs/iban/{banque}/refuser", post(refuser_iban))
        .route("/comptabilite/fournisseurs/{id}", get(fournisseur).put(modifier_fournisseur))
        .route("/comptabilite/fournisseurs/{id}/bloquer", post(bloquer))
        .route("/comptabilite/fournisseurs/{id}/debloquer", post(debloquer))
        .route("/comptabilite/fournisseurs/{id}/archiver", post(archiver))
        .route("/comptabilite/fournisseurs/{id}/contacts", post(ajouter_contact))
        .route("/comptabilite/fournisseurs/{id}/contacts/{contact}/retirer", post(retirer_contact))
        .route("/comptabilite/fournisseurs/{id}/vigilances", post(saisir_vigilance))
        .route("/comptabilite/fournisseurs/{id}/iban", post(proposer_iban))
}

#[derive(Deserialize)]
struct HorizonVigilance {
    #[serde(default = "horizon_defaut")]
    jours: i64,
}

fn horizon_defaut() -> i64 {
    30
}

// ── Réglages et catégories ──────────────────────────────────────────────────────────────────────────────────────

async fn parametres(State(st): State<AppState>, s: EntSession) -> Res<Json<AchatParametreDto>> {
    Ok(Json(st.ent.cg_achat_parametre_a(s.etablissement_id, s.user_id, &s.role).await.map_err(map_db)?))
}

async fn modifier_parametres(
    State(st): State<AppState>,
    s: EntSession,
    Json(b): Json<ModifierAchatParametreBody>,
) -> Res<Json<AchatParametreDto>> {
    Ok(Json(st.ent.cg_achat_parametre_modifier_a(s.etablissement_id, s.user_id, &s.role, &b, Utc::now()).await.map_err(map_db)?))
}

async fn categories(State(st): State<AppState>, s: EntSession) -> Res<Json<Vec<CategorieAchatDto>>> {
    Ok(Json(st.ent.cg_categories_achat_a(s.etablissement_id, s.user_id, &s.role).await.map_err(map_db)?))
}

async fn creer_categorie(
    State(st): State<AppState>,
    s: EntSession,
    Json(b): Json<CreerCategorieAchatBody>,
) -> Res<(StatusCode, Json<CategorieAchatDto>)> {
    let c = st.ent.cg_creer_categorie_achat_a(s.etablissement_id, s.user_id, &s.role, &b, Utc::now()).await.map_err(map_db)?;
    Ok((StatusCode::CREATED, Json(c)))
}

async fn initialiser_categories(State(st): State<AppState>, s: EntSession) -> Res<Json<Vec<CategorieAchatDto>>> {
    Ok(Json(st.ent.cg_initialiser_categories_achat_a(s.etablissement_id, s.user_id, &s.role, Utc::now()).await.map_err(map_db)?))
}

async fn desactiver_categorie(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>) -> Res<StatusCode> {
    st.ent.cg_desactiver_categorie_achat_a(s.etablissement_id, s.user_id, &s.role, id, Utc::now()).await.map_err(map_db)?;
    Ok(StatusCode::NO_CONTENT)
}

// ── Fournisseurs ────────────────────────────────────────────────────────────────────────────────────────────────

async fn fournisseurs(State(st): State<AppState>, s: EntSession, Query(f): Query<FiltreFournisseurs>) -> Res<Json<Vec<FournisseurDto>>> {
    Ok(Json(st.ent.cg_fournisseurs_a(s.etablissement_id, s.user_id, &s.role, &f).await.map_err(map_db)?))
}

async fn creer_fournisseur(
    State(st): State<AppState>,
    s: EntSession,
    Json(b): Json<CreerFournisseurBody>,
) -> Res<(StatusCode, Json<FournisseurDetailDto>)> {
    let d = st.ent.cg_creer_fournisseur_a(s.etablissement_id, s.user_id, &s.role, &b, Utc::now()).await.map_err(map_db)?;
    Ok((StatusCode::CREATED, Json(d)))
}

async fn doublons(State(st): State<AppState>, s: EntSession) -> Res<Json<Vec<(DoublonFournisseurDto, DoublonFournisseurDto)>>> {
    Ok(Json(st.ent.cg_fournisseurs_doublons_a(s.etablissement_id, s.user_id, &s.role).await.map_err(map_db)?))
}

async fn vigilances_a_echoir(State(st): State<AppState>, s: EntSession, Query(h): Query<HorizonVigilance>) -> Res<Json<Vec<VigilanceDto>>> {
    Ok(Json(st.ent.cg_vigilances_a_echoir_a(s.etablissement_id, s.user_id, &s.role, h.jours, Utc::now()).await.map_err(map_db)?))
}

async fn fournisseur(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>) -> Res<Json<FournisseurDetailDto>> {
    Ok(Json(st.ent.cg_fournisseur_a(s.etablissement_id, s.user_id, &s.role, id).await.map_err(map_db)?))
}

async fn modifier_fournisseur(
    State(st): State<AppState>,
    s: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<ModifierFournisseurBody>,
) -> Res<Json<FournisseurDetailDto>> {
    Ok(Json(st.ent.cg_modifier_fournisseur_a(s.etablissement_id, s.user_id, &s.role, id, &b, Utc::now()).await.map_err(map_db)?))
}

async fn bloquer(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>, Json(b): Json<MotifBody>) -> Res<Json<FournisseurDto>> {
    Ok(Json(st.ent.cg_bloquer_fournisseur_a(s.etablissement_id, s.user_id, &s.role, id, &b, Utc::now()).await.map_err(map_db)?))
}

async fn debloquer(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>) -> Res<Json<FournisseurDto>> {
    Ok(Json(st.ent.cg_debloquer_fournisseur_a(s.etablissement_id, s.user_id, &s.role, id, Utc::now()).await.map_err(map_db)?))
}

async fn archiver(State(st): State<AppState>, s: EntSession, Path(id): Path<Uuid>) -> Res<Json<FournisseurDto>> {
    Ok(Json(st.ent.cg_archiver_fournisseur_a(s.etablissement_id, s.user_id, &s.role, id, Utc::now()).await.map_err(map_db)?))
}

async fn ajouter_contact(
    State(st): State<AppState>,
    s: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<AjouterContactBody>,
) -> Res<(StatusCode, Json<Vec<ContactFournisseurDto>>)> {
    let l = st.ent.cg_ajouter_contact_fournisseur_a(s.etablissement_id, s.user_id, &s.role, id, &b, Utc::now()).await.map_err(map_db)?;
    Ok((StatusCode::CREATED, Json(l)))
}

async fn retirer_contact(
    State(st): State<AppState>,
    s: EntSession,
    Path((id, contact)): Path<(Uuid, Uuid)>,
) -> Res<Json<Vec<ContactFournisseurDto>>> {
    Ok(Json(
        st.ent.cg_retirer_contact_fournisseur_a(s.etablissement_id, s.user_id, &s.role, id, contact, Utc::now()).await.map_err(map_db)?,
    ))
}

async fn saisir_vigilance(
    State(st): State<AppState>,
    s: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<SaisirVigilanceBody>,
) -> Res<(StatusCode, Json<Vec<VigilanceDto>>)> {
    let l = st.ent.cg_saisir_vigilance_a(s.etablissement_id, s.user_id, &s.role, id, &b, Utc::now()).await.map_err(map_db)?;
    Ok((StatusCode::CREATED, Json(l)))
}

// ── Coordonnées bancaires ───────────────────────────────────────────────────────────────────────────────────────

async fn proposer_iban(
    State(st): State<AppState>,
    s: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<ProposerIbanBody>,
) -> Res<(StatusCode, Json<PropositionIbanDto>)> {
    let p = st.ent.cg_proposer_iban_a(s.etablissement_id, s.user_id, &s.role, id, &b, Utc::now()).await.map_err(map_db)?;
    Ok((StatusCode::CREATED, Json(p)))
}

async fn contre_appel(
    State(st): State<AppState>,
    s: EntSession,
    Path(banque): Path<Uuid>,
    Json(b): Json<ContreAppelBody>,
) -> Res<Json<BanqueFournisseurDto>> {
    Ok(Json(st.ent.cg_contre_appel_iban_a(s.etablissement_id, s.user_id, &s.role, banque, &b, Utc::now()).await.map_err(map_db)?))
}

async fn valider_iban(State(st): State<AppState>, s: EntSession, Path(banque): Path<Uuid>) -> Res<Json<BanqueFournisseurDto>> {
    Ok(Json(st.ent.cg_valider_iban_a(s.etablissement_id, s.user_id, &s.role, banque, Utc::now()).await.map_err(map_db)?))
}

async fn refuser_iban(
    State(st): State<AppState>,
    s: EntSession,
    Path(banque): Path<Uuid>,
    Json(b): Json<MotifBody>,
) -> Res<Json<BanqueFournisseurDto>> {
    Ok(Json(st.ent.cg_refuser_iban_a(s.etablissement_id, s.user_id, &s.role, banque, &b, Utc::now()).await.map_err(map_db)?))
}
