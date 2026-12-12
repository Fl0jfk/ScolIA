//! Routes `/cahier/c10/*` du lot C10 du socle 20 : exercices à correction automatique (`20_CAHIER_DE_TEXTES.md` §15).
//!
//! Professeur :
//! * `GET` / `POST /cahier/c10/exercices`, `GET` / `PUT /cahier/c10/exercices/{id}` : banque et éditeur (un exercice figé
//!   modifié donne une nouvelle version) ; `POST …/{id}/archiver`, `POST …/{id}/copier`, `POST …/{id}/corriger` (CC-64).
//! * `GET` / `PUT /cahier/c10/travaux/{travail}/exercices` : exercices joints à un travail.
//! * `GET /cahier/c10/travaux/{travail}/exercices/{exercice}/statistiques`, `GET …/eleves/{eleve}` : résultats du cours.
//!
//! Élève :
//! * `GET /cahier/c10/travaux/{travail}/passation` ; `POST /cahier/c10/travaux/{travail}/exercices/{exercice}/tentatives`
//!   (commencer ou reprendre) ; `GET /cahier/c10/tentatives/{id}` ; `PUT /cahier/c10/tentatives/{id}/reponses/{question}` ;
//!   `POST /cahier/c10/tentatives/{id}/terminer`.
//!
//! L'établissement vient de la session, jamais de la requête. L'heure de référence d'une passation est celle du serveur.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use chrono::Utc;
use ent_types::cahier_c10::*;
use uuid::Uuid;

use crate::auth::EntSession;
use crate::referentiel::acteur;
use crate::routes::map_db;
use crate::AppState;

type Res<T> = Result<T, (StatusCode, String)>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/cahier/c10/exercices", get(banque).post(creer))
        .route("/cahier/c10/exercices/{id}", get(lire).put(modifier))
        .route("/cahier/c10/exercices/{id}/archiver", post(archiver))
        .route("/cahier/c10/exercices/{id}/copier", post(copier))
        .route("/cahier/c10/exercices/{id}/corriger", post(corriger))
        .route(
            "/cahier/c10/travaux/{travail}/exercices",
            get(joints).put(joindre),
        )
        .route(
            "/cahier/c10/travaux/{travail}/exercices/{exercice}/statistiques",
            get(statistiques),
        )
        .route(
            "/cahier/c10/travaux/{travail}/exercices/{exercice}/eleves/{eleve}",
            get(tentatives_eleve),
        )
        .route("/cahier/c10/travaux/{travail}/passation", get(passation))
        .route(
            "/cahier/c10/travaux/{travail}/exercices/{exercice}/tentatives",
            post(commencer),
        )
        .route("/cahier/c10/tentatives/{id}", get(tentative))
        .route(
            "/cahier/c10/tentatives/{id}/reponses/{question}",
            put(repondre),
        )
        .route("/cahier/c10/tentatives/{id}/terminer", post(terminer))
}

async fn banque(State(s): State<AppState>, session: EntSession) -> Res<Json<BanqueDto>> {
    Ok(Json(
        s.ent
            .cdt_c10_banque(&acteur(&session))
            .await
            .map_err(map_db)?,
    ))
}

async fn creer(
    State(s): State<AppState>,
    session: EntSession,
    Json(b): Json<ExerciceBody>,
) -> Res<(StatusCode, Json<ExerciceDto>)> {
    Ok((
        StatusCode::CREATED,
        Json(
            s.ent
                .cdt_c10_exercice_creer(&acteur(&session), b)
                .await
                .map_err(map_db)?,
        ),
    ))
}

async fn lire(
    State(s): State<AppState>,
    session: EntSession,
    Path(id): Path<Uuid>,
) -> Res<Json<ExerciceDto>> {
    Ok(Json(
        s.ent
            .cdt_c10_exercice_lire(&acteur(&session), id)
            .await
            .map_err(map_db)?,
    ))
}

async fn modifier(
    State(s): State<AppState>,
    session: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<ExerciceBody>,
) -> Res<Json<ExerciceDto>> {
    Ok(Json(
        s.ent
            .cdt_c10_exercice_modifier(&acteur(&session), id, b)
            .await
            .map_err(map_db)?,
    ))
}

async fn archiver(
    State(s): State<AppState>,
    session: EntSession,
    Path(id): Path<Uuid>,
) -> Res<StatusCode> {
    s.ent
        .cdt_c10_exercice_archiver(&acteur(&session), id)
        .await
        .map_err(map_db)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn copier(
    State(s): State<AppState>,
    session: EntSession,
    Path(id): Path<Uuid>,
) -> Res<(StatusCode, Json<ExerciceDto>)> {
    Ok((
        StatusCode::CREATED,
        Json(
            s.ent
                .cdt_c10_exercice_copier(&acteur(&session), id)
                .await
                .map_err(map_db)?,
        ),
    ))
}

async fn corriger(
    State(s): State<AppState>,
    session: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<CorrectionBody>,
) -> Res<Json<CorrectionDto>> {
    Ok(Json(
        s.ent
            .cdt_c10_corriger(&acteur(&session), id, b)
            .await
            .map_err(map_db)?,
    ))
}

async fn joints(
    State(s): State<AppState>,
    session: EntSession,
    Path(travail): Path<Uuid>,
) -> Res<Json<Vec<ExerciceJointDto>>> {
    Ok(Json(
        s.ent
            .cdt_c10_joints(&acteur(&session), travail)
            .await
            .map_err(map_db)?,
    ))
}

async fn joindre(
    State(s): State<AppState>,
    session: EntSession,
    Path(travail): Path<Uuid>,
    Json(b): Json<JoindreBody>,
) -> Res<Json<Vec<ExerciceJointDto>>> {
    Ok(Json(
        s.ent
            .cdt_c10_joindre(&acteur(&session), travail, b)
            .await
            .map_err(map_db)?,
    ))
}

async fn statistiques(
    State(s): State<AppState>,
    session: EntSession,
    Path((travail, exercice)): Path<(Uuid, Uuid)>,
) -> Res<Json<StatistiquesDto>> {
    Ok(Json(
        s.ent
            .cdt_c10_statistiques(&acteur(&session), travail, exercice)
            .await
            .map_err(map_db)?,
    ))
}

async fn tentatives_eleve(
    State(s): State<AppState>,
    session: EntSession,
    Path((travail, exercice, eleve)): Path<(Uuid, Uuid, Uuid)>,
) -> Res<Json<Vec<TentativeProfDto>>> {
    Ok(Json(
        s.ent
            .cdt_c10_tentatives_eleve(&acteur(&session), travail, exercice, eleve)
            .await
            .map_err(map_db)?,
    ))
}

async fn passation(
    State(s): State<AppState>,
    session: EntSession,
    Path(travail): Path<Uuid>,
) -> Res<Json<Vec<ExerciceEleveDto>>> {
    Ok(Json(
        s.ent
            .cdt_c10_passation(&acteur(&session), travail, Utc::now())
            .await
            .map_err(map_db)?,
    ))
}

async fn commencer(
    State(s): State<AppState>,
    session: EntSession,
    Path((travail, exercice)): Path<(Uuid, Uuid)>,
    Json(b): Json<AppareilBody>,
) -> Res<Json<TentativeEleveDto>> {
    Ok(Json(
        s.ent
            .cdt_c10_commencer(&acteur(&session), travail, exercice, b.appareil, Utc::now())
            .await
            .map_err(map_db)?,
    ))
}

async fn tentative(
    State(s): State<AppState>,
    session: EntSession,
    Path(id): Path<Uuid>,
) -> Res<Json<TentativeEleveDto>> {
    Ok(Json(
        s.ent
            .cdt_c10_tentative_lire(&acteur(&session), id, Utc::now())
            .await
            .map_err(map_db)?,
    ))
}

async fn repondre(
    State(s): State<AppState>,
    session: EntSession,
    Path((id, question)): Path<(Uuid, Uuid)>,
    Json(b): Json<ReponseBody>,
) -> Res<Json<ReponseEnregistreeDto>> {
    Ok(Json(
        s.ent
            .cdt_c10_repondre(&acteur(&session), id, question, b, Utc::now())
            .await
            .map_err(map_db)?,
    ))
}

async fn terminer(
    State(s): State<AppState>,
    session: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<AppareilBody>,
) -> Res<Json<TentativeEleveDto>> {
    Ok(Json(
        s.ent
            .cdt_c10_terminer(&acteur(&session), id, b.appareil, Utc::now())
            .await
            .map_err(map_db)?,
    ))
}
