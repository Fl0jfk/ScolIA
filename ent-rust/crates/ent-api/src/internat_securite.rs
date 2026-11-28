//! Routes du socle 41, palier I5 « Sécurité de nuit » : présents de nuit, liste imprimée des présents prévus, exercices
//! d'évacuation et de confinement (saisie, liste, export CSV, obligations de l'année), fiche de nuit d'un interne.
//!
//! L'établissement et l'acteur viennent de la session, jamais du corps. Aucune règle ici : `ent-db` vérifie les droits
//! (`internat.securite`, `internat.appel`, `internat.lire`) et la portée sur les élèves (R-IT30). L'heure de chaque
//! commande est celle du serveur. **Aucune route sans session.**

use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{NaiveDate, Utc};
use ent_types::internat_securite::*;
use serde::Deserialize;
use uuid::Uuid;

use crate::auth::EntSession;
use crate::routes::{attachment_response, map_db};
use crate::AppState;

type Res<T> = Result<T, (StatusCode, String)>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/internat/securite/presents", get(presents))
        .route(
            "/internat/securite/presents-prevus/pdf",
            get(presents_prevus_pdf),
        )
        .route(
            "/internat/securite/exercices",
            get(exercices).post(enregistrer_exercice),
        )
        .route("/internat/securite/exercices/csv", get(exercices_csv))
        .route(
            "/internat/securite/exercices/a-faire",
            get(exercices_a_faire),
        )
        .route("/internat/eleves/{id}/fiche-nuit", get(fiche_nuit))
}

#[derive(Debug, Deserialize)]
struct FiltreBatiment {
    batiment_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
struct Periode {
    du: Option<NaiveDate>,
    au: Option<NaiveDate>,
}

/// Bornes raisonnables d'une date reçue d'un client (une date absurde ferait déborder les calculs de la base).
fn date_bornee(d: Option<NaiveDate>) -> Res<Option<NaiveDate>> {
    let (min, max) = (
        NaiveDate::from_ymd_opt(2000, 1, 1).unwrap_or(NaiveDate::MIN),
        NaiveDate::from_ymd_opt(2100, 12, 31).unwrap_or(NaiveDate::MAX),
    );
    match d {
        Some(x) if x < min || x > max => Err((
            StatusCode::BAD_REQUEST,
            "date hors des bornes raisonnables (2000 à 2100)".into(),
        )),
        _ => Ok(d),
    }
}

async fn presents(
    State(s): State<AppState>,
    se: EntSession,
    Query(q): Query<FiltreBatiment>,
) -> Res<Json<PresentsNuitDto>> {
    Ok(Json(
        s.ent
            .presents_nuit_a(
                se.etablissement_id,
                se.user_id,
                &se.role,
                q.batiment_id,
                Utc::now(),
            )
            .await
            .map_err(map_db)?,
    ))
}

async fn presents_prevus_pdf(
    State(s): State<AppState>,
    se: EntSession,
    Query(q): Query<FiltreBatiment>,
) -> Res<Response> {
    let octets = s
        .ent
        .pdf_presents_prevus_a(
            se.etablissement_id,
            se.user_id,
            &se.role,
            q.batiment_id,
            Utc::now(),
        )
        .await
        .map_err(map_db)?;
    // F2 : liste nominative de mineurs, jamais gardée dans un cache de navigateur ou de mandataire.
    let mut r = attachment_response(octets, "presents-prevus.pdf", "application/pdf")?;
    r.headers_mut().insert(
        header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    Ok(r)
}

async fn exercices(
    State(s): State<AppState>,
    se: EntSession,
    Query(p): Query<Periode>,
) -> Res<Json<Vec<ExerciceDto>>> {
    let (du, au) = (date_bornee(p.du)?, date_bornee(p.au)?);
    Ok(Json(
        s.ent
            .lister_exercices_a(se.etablissement_id, se.user_id, &se.role, du, au)
            .await
            .map_err(map_db)?,
    ))
}

async fn enregistrer_exercice(
    State(s): State<AppState>,
    se: EntSession,
    Json(b): Json<ExerciceSaisieDto>,
) -> Res<(StatusCode, Json<ExerciceDto>)> {
    date_bornee(Some(b.a.date_naive()))?;
    let r = s
        .ent
        .enregistrer_exercice_a(se.etablissement_id, se.user_id, &se.role, &b, Utc::now())
        .await
        .map_err(map_db)?;
    Ok((StatusCode::CREATED, Json(r)))
}

async fn exercices_csv(
    State(s): State<AppState>,
    se: EntSession,
    Query(p): Query<Periode>,
) -> Res<Response> {
    let (du, au) = (date_bornee(p.du)?, date_bornee(p.au)?);
    let csv = s
        .ent
        .exercices_csv_a(
            se.etablissement_id,
            se.user_id,
            &se.role,
            du,
            au,
            Utc::now(),
        )
        .await
        .map_err(map_db)?;
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"exercices-internat.csv\"",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        csv,
    )
        .into_response())
}

async fn exercices_a_faire(
    State(s): State<AppState>,
    se: EntSession,
) -> Res<Json<Vec<ExercicesAFaireDto>>> {
    Ok(Json(
        s.ent
            .exercices_a_faire_a(se.etablissement_id, se.user_id, &se.role, Utc::now())
            .await
            .map_err(map_db)?,
    ))
}

async fn fiche_nuit(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
) -> Res<Json<FicheNuitDto>> {
    Ok(Json(
        s.ent
            .fiche_nuit_a(se.etablissement_id, se.user_id, &se.role, id, Utc::now())
            .await
            .map_err(map_db)?,
    ))
}
