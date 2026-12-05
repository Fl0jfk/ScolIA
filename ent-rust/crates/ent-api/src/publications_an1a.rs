//! Socle 17, lot AN1a : publications de l'établissement (`/publications`).
//!
//! Le droit et la portée (`annonces.publier`, PD-05) sont jugés par `ent-db` ; ces routes ne font que traduire
//! HTTP ↔ service. Côté destinataire, le fil ne rend que ce qui a été adressé au compte (jamais d'identifiant libre).

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use domain_eleve::publication::{CreerPublication, CritereAudience};
use ent_db::publications::{
    ApercuPublication, ApercuRelance, AttenteVue, LigneExportAttente, NouvelleAttente, ConfirmationPublication, CorrectionPublication,
    ExplicationAudience, ModifierPublication, PublicationFil, PublicationVue, RubriqueVue,
    SuiviPublication, VersionVue,
};
use ent_db::PgEnt;
use serde::Deserialize;
use uuid::Uuid;

use crate::auth::EntSession;
use crate::routes::map_db;
use crate::AppState;

type Res<T> = Result<T, (StatusCode, String)>;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/publications", get(mes_publications).post(creer))
        .route("/publications/fil", get(fil))
        .route("/publications/a-valider", get(a_valider))
        .route("/publications/rubriques", get(rubriques).post(creer_rubrique))
        .route("/publications/{id}", get(lire_une).put(modifier))
        .route("/publications/{id}/apercu", post(apercu))
        .route("/publications/{id}/publier", post(publier))
        .route("/publications/{id}/retirer", post(retirer))
        .route("/publications/{id}/lue", post(marquer_lue))
        .route("/publications/{id}/dupliquer", post(dupliquer))
        .route("/publications/{id}/soumettre", post(soumettre))
        .route("/publications/{id}/suivi", get(suivi))
        .route("/publications/{id}/attentes", get(attentes).post(ajouter_attente))
        .route("/attentes/{id}/prolonger", post(prolonger_attente))
        .route("/attentes/{id}/cloturer", post(cloturer_attente))
        .route("/attentes/{id}/export", get(export_attente))
        .route("/publications/{id}/relance-apercu", post(relance_apercu))
        .route("/publications/{id}/relancer", post(relancer))
        .route(
            "/publications/{id}/prise-de-connaissance",
            post(prendre_connaissance),
        )
        .route(
            "/publications/{id}/exiger-prise-de-connaissance",
            post(exiger_prise_de_connaissance),
        )
        .route("/publications/{id}/corriger", post(corriger))
        .route("/publications/{id}/versions", get(versions))
        .route("/publications/{id}/programmer", post(programmer))
        .route("/publications/{id}/annuler-programmation", post(annuler_programmation))
        .route("/publications/{id}/epingler", post(epingler))
        .route("/publications/{id}/desepingler", post(desepingler))
        .route("/publications/{id}/apercu-validation", post(apercu_validation))
        .route("/publications/{id}/valider", post(valider))
        .route("/publications/{id}/renvoyer", post(renvoyer))
        .route("/publications/{id}/pourquoi/{eleve_id}", get(pourquoi))
}

fn ent(s: &AppState) -> &PgEnt {
    &s.ent
}

#[derive(Deserialize)]
struct CreerBody {
    nature: String,
    #[serde(default)]
    rubrique: Option<String>,
    titre: String,
    #[serde(default)]
    chapeau: Option<String>,
    corps: String,
    public_vise: String,
    #[serde(default = "normale")]
    importance: String,
    #[serde(default)]
    justification_importance: Option<String>,
    #[serde(default)]
    affiche_jusqu_au: Option<chrono::NaiveDate>,
    criteres: Vec<CritereAudience>,
}

fn normale() -> String {
    "normale".into()
}

#[derive(Deserialize)]
struct RetirerBody {
    motif: String,
}

#[derive(Deserialize)]
struct RubriqueBody {
    code: String,
    libelle: String,
    #[serde(default)]
    ordre: i16,
}

async fn creer(State(s): State<AppState>, se: EntSession, Json(b): Json<CreerBody>) -> Res<Json<PublicationVue>> {
    let cmd = CreerPublication {
        etablissement_id: se.etablissement_id,
        auteur_user_id: se.user_id,
        nature: b.nature,
        rubrique_code: b.rubrique,
        titre: b.titre,
        chapeau: b.chapeau,
        corps: b.corps,
        public_vise: b.public_vise,
        importance: b.importance,
        justification_importance: b.justification_importance,
        affiche_jusqu_au: b.affiche_jusqu_au,
        criteres: b.criteres,
    };
    ent(&s).pub_creer_for_actor(se.etablissement_id, se.user_id, &se.role, cmd).await.map(Json).map_err(map_db)
}

async fn modifier(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<ModifierPublication>,
) -> Res<Json<PublicationVue>> {
    ent(&s).pub_modifier_for_actor(se.etablissement_id, se.user_id, &se.role, id, b).await.map(Json).map_err(map_db)
}

async fn mes_publications(State(s): State<AppState>, se: EntSession) -> Res<Json<Vec<PublicationVue>>> {
    ent(&s).pub_mes_publications_for_actor(se.etablissement_id, se.user_id, &se.role).await.map(Json).map_err(map_db)
}

async fn lire_une(State(s): State<AppState>, se: EntSession, Path(id): Path<Uuid>) -> Res<Json<PublicationVue>> {
    ent(&s).pub_lire_une_for_actor(se.etablissement_id, se.user_id, &se.role, id).await.map(Json).map_err(map_db)
}

async fn dupliquer(State(s): State<AppState>, se: EntSession, Path(id): Path<Uuid>) -> Res<Json<PublicationVue>> {
    ent(&s).pub_dupliquer_for_actor(se.etablissement_id, se.user_id, &se.role, id).await.map(Json).map_err(map_db)
}

async fn pourquoi(
    State(s): State<AppState>,
    se: EntSession,
    Path((id, eleve_id)): Path<(Uuid, Uuid)>,
) -> Res<Json<ExplicationAudience>> {
    ent(&s)
        .pub_pourquoi_for_actor(se.etablissement_id, se.user_id, &se.role, id, eleve_id)
        .await
        .map(Json)
        .map_err(map_db)
}

#[derive(Deserialize)]
struct ProgrammerBody {
    quand: chrono::DateTime<chrono::Utc>,
    empreinte: String,
    nb_destinataires: usize,
}

async fn programmer(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<ProgrammerBody>,
) -> Res<Json<PublicationVue>> {
    let conf = ConfirmationPublication { empreinte: b.empreinte, nb_destinataires: b.nb_destinataires };
    ent(&s)
        .pub_programmer_for_actor(se.etablissement_id, se.user_id, &se.role, id, b.quand, conf)
        .await
        .map(Json)
        .map_err(map_db)
}

async fn annuler_programmation(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
) -> Res<Json<PublicationVue>> {
    ent(&s)
        .pub_annuler_programmation_for_actor(se.etablissement_id, se.user_id, &se.role, id)
        .await
        .map(Json)
        .map_err(map_db)
}

#[derive(Deserialize)]
struct EpinglerBody {
    jusqu_au: chrono::NaiveDate,
}

async fn epingler(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<EpinglerBody>,
) -> Res<Json<PublicationVue>> {
    ent(&s)
        .pub_epingler_for_actor(se.etablissement_id, se.user_id, &se.role, id, b.jusqu_au)
        .await
        .map(Json)
        .map_err(map_db)
}

async fn desepingler(State(s): State<AppState>, se: EntSession, Path(id): Path<Uuid>) -> Res<Json<PublicationVue>> {
    ent(&s).pub_desepingler_for_actor(se.etablissement_id, se.user_id, &se.role, id).await.map(Json).map_err(map_db)
}

async fn corriger(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<CorrectionPublication>,
) -> Res<Json<PublicationVue>> {
    ent(&s).pub_corriger_for_actor(se.etablissement_id, se.user_id, &se.role, id, b).await.map(Json).map_err(map_db)
}

async fn versions(State(s): State<AppState>, se: EntSession, Path(id): Path<Uuid>) -> Res<Json<Vec<VersionVue>>> {
    ent(&s).pub_versions_for_actor(se.etablissement_id, se.user_id, &se.role, id).await.map(Json).map_err(map_db)
}

async fn suivi(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
) -> Res<Json<SuiviPublication>> {
    ent(&s)
        .pub_suivi_for_actor(se.etablissement_id, se.user_id, &se.role, id)
        .await
        .map(Json)
        .map_err(map_db)
}

async fn relance_apercu(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
) -> Res<Json<ApercuRelance>> {
    ent(&s)
        .pub_relance_apercu_for_actor(se.etablissement_id, se.user_id, &se.role, id)
        .await
        .map(Json)
        .map_err(map_db)
}

async fn relancer(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<ConfirmationPublication>,
) -> Res<Json<SuiviPublication>> {
    ent(&s)
        .pub_relancer_for_actor(se.etablissement_id, se.user_id, &se.role, id, b)
        .await
        .map(Json)
        .map_err(map_db)
}

async fn prendre_connaissance(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
) -> Res<Json<serde_json::Value>> {
    ent(&s)
        .pub_prendre_connaissance_for_actor(se.etablissement_id, se.user_id, &se.role, id)
        .await
        .map(|_| Json(serde_json::json!({ "pris_connaissance": true })))
        .map_err(map_db)
}

#[derive(Deserialize)]
struct ExigerPcBody {
    requise: bool,
    #[serde(default)]
    echeance: Option<chrono::NaiveDate>,
}

async fn exiger_prise_de_connaissance(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<ExigerPcBody>,
) -> Res<Json<PublicationVue>> {
    ent(&s)
        .pub_prise_de_connaissance_exiger_for_actor(
            se.etablissement_id,
            se.user_id,
            &se.role,
            id,
            b.requise,
            b.echeance,
        )
        .await
        .map(Json)
        .map_err(map_db)
}

async fn soumettre(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
) -> Res<Json<PublicationVue>> {
    ent(&s)
        .pub_soumettre_for_actor(se.etablissement_id, se.user_id, &se.role, id)
        .await
        .map(Json)
        .map_err(map_db)
}

async fn a_valider(State(s): State<AppState>, se: EntSession) -> Res<Json<Vec<PublicationVue>>> {
    ent(&s).pub_a_valider_for_actor(se.etablissement_id, se.user_id, &se.role).await.map(Json).map_err(map_db)
}

async fn apercu_validation(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
) -> Res<Json<ApercuPublication>> {
    ent(&s)
        .pub_apercu_validation_for_actor(se.etablissement_id, se.user_id, &se.role, id)
        .await
        .map(Json)
        .map_err(map_db)
}

async fn valider(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<ConfirmationPublication>,
) -> Res<Json<PublicationVue>> {
    ent(&s).pub_valider_for_actor(se.etablissement_id, se.user_id, &se.role, id, b).await.map(Json).map_err(map_db)
}

#[derive(Deserialize)]
struct RenvoiBody {
    commentaire: String,
}

async fn renvoyer(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<RenvoiBody>,
) -> Res<Json<PublicationVue>> {
    ent(&s)
        .pub_renvoyer_for_actor(se.etablissement_id, se.user_id, &se.role, id, &b.commentaire)
        .await
        .map(Json)
        .map_err(map_db)
}

async fn apercu(State(s): State<AppState>, se: EntSession, Path(id): Path<Uuid>) -> Res<Json<ApercuPublication>> {
    ent(&s).pub_apercu_for_actor(se.etablissement_id, se.user_id, &se.role, id).await.map(Json).map_err(map_db)
}

async fn publier(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<ConfirmationPublication>,
) -> Res<Json<PublicationVue>> {
    ent(&s).pub_publier_for_actor(se.etablissement_id, se.user_id, &se.role, id, b).await.map(Json).map_err(map_db)
}

async fn retirer(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<RetirerBody>,
) -> Res<Json<PublicationVue>> {
    ent(&s)
        .pub_retirer_for_actor(se.etablissement_id, se.user_id, &se.role, id, &b.motif)
        .await
        .map(Json)
        .map_err(map_db)
}

async fn fil(State(s): State<AppState>, se: EntSession) -> Res<Json<Vec<PublicationFil>>> {
    ent(&s).pub_fil_for_actor(se.etablissement_id, se.user_id, &se.role).await.map(Json).map_err(map_db)
}

async fn marquer_lue(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
) -> Res<Json<serde_json::Value>> {
    ent(&s)
        .pub_marquer_lue_for_actor(se.etablissement_id, se.user_id, &se.role, id)
        .await
        .map(|_| Json(serde_json::json!({ "lue": true })))
        .map_err(map_db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ent_db::publications::PublicationVue;
    use ent_types::publications::PublicationDto;

    /// Contrat : le JSON du service se lit tel quel dans le type partagé avec le frontend.
    #[test]
    fn la_vue_du_service_se_lit_dans_le_type_partage() {
        let v = PublicationVue {
            id: Uuid::new_v4(),
            nature: "annonce".into(),
            statut: "brouillon".into(),
            rubrique: None,
            titre: "t".into(),
            chapeau: None,
            corps: "c".into(),
            public_vise: "responsables".into(),
            importance: "normale".into(),
            justification_importance: None,
            affiche_jusqu_au: None,
            soumise_le: None,
            programmee_le: None,
            epinglee_jusqu_au: None,
            prise_connaissance_requise: false,
            prise_connaissance_echeance: None,
            validee_par_user_id: None,
            renvoi_commentaire: None,
            version: 1,
            auteur_user_id: Uuid::new_v4(),
            criteres: vec![],
            cree_le: chrono::Utc::now(),
            publiee_le: None,
            nb_destinataires: 0,
            nb_lues: 0,
        };
        let dto: PublicationDto = serde_json::from_value(serde_json::to_value(&v).unwrap()).unwrap();
        assert_eq!(dto.id, v.id);
    }
}

async fn rubriques(State(s): State<AppState>, se: EntSession) -> Res<Json<Vec<RubriqueVue>>> {
    ent(&s).pub_rubriques_for_actor(se.etablissement_id, se.user_id, &se.role).await.map(Json).map_err(map_db)
}

async fn creer_rubrique(
    State(s): State<AppState>,
    se: EntSession,
    Json(b): Json<RubriqueBody>,
) -> Res<Json<RubriqueVue>> {
    ent(&s)
        .pub_rubrique_creer_for_actor(se.etablissement_id, se.user_id, &se.role, &b.code, &b.libelle, b.ordre)
        .await
        .map(Json)
        .map_err(map_db)
}

async fn attentes(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
) -> Res<Json<Vec<AttenteVue>>> {
    ent(&s)
        .pub_attentes_for_actor(se.etablissement_id, se.user_id, &se.role, id)
        .await
        .map(Json)
        .map_err(map_db)
}

async fn ajouter_attente(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<NouvelleAttente>,
) -> Res<Json<AttenteVue>> {
    ent(&s)
        .pub_attente_ajouter_for_actor(se.etablissement_id, se.user_id, &se.role, id, b)
        .await
        .map(Json)
        .map_err(map_db)
}

#[derive(Deserialize)]
struct ProlongerAttente {
    echeance: chrono::DateTime<chrono::Utc>,
    motif: String,
}

async fn prolonger_attente(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
    Json(b): Json<ProlongerAttente>,
) -> Res<Json<AttenteVue>> {
    ent(&s)
        .pub_attente_prolonger_for_actor(se.etablissement_id, se.user_id, &se.role, id, b.echeance, &b.motif)
        .await
        .map(Json)
        .map_err(map_db)
}

async fn cloturer_attente(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
) -> Res<Json<AttenteVue>> {
    ent(&s)
        .pub_attente_cloturer_for_actor(se.etablissement_id, se.user_id, &se.role, id)
        .await
        .map(Json)
        .map_err(map_db)
}

async fn export_attente(
    State(s): State<AppState>,
    se: EntSession,
    Path(id): Path<Uuid>,
) -> Res<Json<Vec<LigneExportAttente>>> {
    ent(&s)
        .pub_attente_export_for_actor(se.etablissement_id, se.user_id, &se.role, id)
        .await
        .map(Json)
        .map_err(map_db)
}
