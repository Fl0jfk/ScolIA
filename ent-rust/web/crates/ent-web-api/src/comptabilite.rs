//! Comptabilité (socle 48, lot CG1b) : routes `/comptabilite/*` d'`ent-api`. Droits, équilibre, période ouverte et
//! immuabilité sont décidés par le serveur ; ce client transporte.

use ent_types::comptabilite::*;
use serde_json::json;
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

fn corps<T: serde::Serialize>(valeur: &T) -> Result<serde_json::Value, ApiError> {
    serde_json::to_value(valeur).map_err(|e| ApiError::Decodage(e.to_string()))
}

impl ApiClient {
    /// `GET /comptabilite/entite` : l'entité comptable de l'établissement (404 tant qu'elle n'est pas créée).
    pub async fn cg_entite(&self) -> Result<EntiteDto, ApiError> {
        self.appel(Methode::Get, "/comptabilite/entite", None).await
    }

    /// `POST /comptabilite/entite`.
    pub async fn cg_creer_entite(&self, b: &CreerEntiteBody) -> Result<EntiteDto, ApiError> {
        self.appel(Methode::Post, "/comptabilite/entite", Some(corps(b)?))
            .await
    }

    /// `GET /comptabilite/exercices`.
    pub async fn cg_exercices(&self) -> Result<Vec<ExerciceDto>, ApiError> {
        self.appel(Methode::Get, "/comptabilite/exercices", None)
            .await
    }

    /// `POST /comptabilite/exercices`.
    pub async fn cg_ouvrir_exercice(
        &self,
        b: &OuvrirExerciceBody,
    ) -> Result<ExerciceDto, ApiError> {
        self.appel(Methode::Post, "/comptabilite/exercices", Some(corps(b)?))
            .await
    }

    /// `POST /comptabilite/exercices/{id}/integrite`.
    pub async fn cg_integrite(&self, exercice: Uuid) -> Result<IntegriteDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/exercices/{exercice}/integrite"),
            None,
        )
        .await
    }

    /// `POST /comptabilite/periodes/{id}/cloturer`.
    pub async fn cg_cloturer_periode(&self, periode: Uuid) -> Result<PeriodeDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/periodes/{periode}/cloturer"),
            None,
        )
        .await
    }

    /// `GET /comptabilite/plan`.
    pub async fn cg_plan(&self) -> Result<Vec<CompteDto>, ApiError> {
        self.appel(Methode::Get, "/comptabilite/plan", None).await
    }

    /// `POST /comptabilite/plan/comptes` : ajoute un sous-compte.
    pub async fn cg_ajouter_compte(&self, b: &AjouterCompteBody) -> Result<CompteDto, ApiError> {
        self.appel(Methode::Post, "/comptabilite/plan/comptes", Some(corps(b)?))
            .await
    }

    /// `POST /comptabilite/plan/comptes/{numero}/actif` : active ou masque un compte.
    pub async fn cg_activer_compte(&self, numero: &str, actif: bool) -> Result<(), ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/plan/comptes/{numero}/actif"),
            Some(json!({ "actif": actif })),
        )
        .await
    }

    /// `POST /comptabilite/tiers`.
    pub async fn cg_creer_tiers(&self, b: &CreerTiersBody) -> Result<TiersDto, ApiError> {
        self.appel(Methode::Post, "/comptabilite/tiers", Some(corps(b)?))
            .await
    }

    /// `POST /comptabilite/operations-diverses` : saisie en brouillard.
    pub async fn cg_saisir_od(&self, b: &SaisirOdBody) -> Result<EcritureDto, ApiError> {
        self.appel(
            Methode::Post,
            "/comptabilite/operations-diverses",
            Some(corps(b)?),
        )
        .await
    }

    /// `GET /comptabilite/ecritures?exercice=…&etat=…&journal=…`.
    pub async fn cg_ecritures(
        &self,
        exercice: Uuid,
        etat: Option<&str>,
        journal: Option<&str>,
    ) -> Result<Vec<EcritureDto>, ApiError> {
        let mut chemin = format!("/comptabilite/ecritures?exercice={exercice}");
        if let Some(e) = etat {
            chemin.push_str(&format!("&etat={e}"));
        }
        if let Some(j) = journal {
            chemin.push_str(&format!("&journal={j}"));
        }
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `POST /comptabilite/ecritures/valider` : tout ou rien.
    pub async fn cg_valider(&self, ids: Vec<Uuid>) -> Result<Vec<EcritureDto>, ApiError> {
        self.appel(
            Methode::Post,
            "/comptabilite/ecritures/valider",
            Some(corps(&ValiderBody { ecriture_ids: ids })?),
        )
        .await
    }

    /// `POST /comptabilite/ecritures/{id}/contrepasser`.
    pub async fn cg_contrepasser(&self, id: Uuid, motif: &str) -> Result<EcritureDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/ecritures/{id}/contrepasser"),
            Some(json!({ "motif": motif })),
        )
        .await
    }

    /// `GET /comptabilite/balance?exercice=…`.
    pub async fn cg_balance(&self, exercice: Uuid) -> Result<Vec<BalanceLigneDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/comptabilite/balance?exercice={exercice}"),
            None,
        )
        .await
    }

    /// `POST /comptabilite/faits/finances` : comptabilise en brouillard les faits des finances de la période.
    pub async fn cg_comptabiliser_finances(
        &self,
        du: chrono::NaiveDate,
        au: chrono::NaiveDate,
    ) -> Result<RapportFaitsDto, ApiError> {
        self.appel(
            Methode::Post,
            "/comptabilite/faits/finances",
            Some(corps(&ComptabiliserFinancesBody { du, au })?),
        )
        .await
    }

    /// `GET /comptabilite/exercices/{id}/fec` : le fichier des écritures comptables et les anomalies du validateur.
    pub async fn cg_fec(&self, exercice: Uuid) -> Result<FecDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/comptabilite/exercices/{exercice}/fec"),
            None,
        )
        .await
    }

    /// `GET /comptabilite/analytique/axes`.
    pub async fn cg_axes(&self) -> Result<Vec<AxeDto>, ApiError> {
        self.appel(Methode::Get, "/comptabilite/analytique/axes", None)
            .await
    }

    /// `POST /comptabilite/analytique/initialiser` : pose les axes fixes d'une entité plus ancienne.
    pub async fn cg_analytique_initialiser(&self) -> Result<Vec<AxeDto>, ApiError> {
        self.appel(Methode::Post, "/comptabilite/analytique/initialiser", None)
            .await
    }

    /// `POST /comptabilite/analytique/sections`.
    pub async fn cg_creer_section(&self, b: &CreerSectionBody) -> Result<SectionDto, ApiError> {
        self.appel(
            Methode::Post,
            "/comptabilite/analytique/sections",
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /comptabilite/analytique/sections/{id}/actif`.
    pub async fn cg_activer_section(&self, id: Uuid, actif: bool) -> Result<(), ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/analytique/sections/{id}/actif"),
            Some(json!({ "actif": actif })),
        )
        .await
    }

    /// `GET /comptabilite/analytique/realise?exercice=…&axe=…`.
    pub async fn cg_realise(&self, exercice: Uuid, axe: &str) -> Result<RealiseDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/comptabilite/analytique/realise?exercice={exercice}&axe={axe}"),
            None,
        )
        .await
    }
}
