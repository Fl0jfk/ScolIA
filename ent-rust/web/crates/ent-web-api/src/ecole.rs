//! Service du premier degré (socle 50) : routes `/ecoles/*` d'`ent-api`.

use chrono::NaiveDate;
use uuid::Uuid;

use crate::{
    ApiClient, ApiError, AppelEcoleApi, EcoleProfilApi, LigneAppelSaisieApi, Methode,
    OuvrirAppelEcoleApi, SaisirAppelEcoleApi,
};

impl ApiClient {
    /// `GET /ecoles` : profils des écoles de l'établissement.
    pub async fn ecoles(&self) -> Result<Vec<EcoleProfilApi>, ApiError> {
        self.appel(Methode::Get, "/ecoles", None).await
    }
}

fn corps<T: serde::Serialize>(valeur: &T) -> Result<serde_json::Value, ApiError> {
    serde_json::to_value(valeur).map_err(|e| ApiError::Decodage(e.to_string()))
}

impl ApiClient {
    /// `POST /ecoles/appels` : ouvre (ou rend) l'appel d'une classe pour une demi-journée.
    pub async fn ecole_appel_ouvrir(
        &self,
        classe_id: Uuid,
        jour: NaiveDate,
        demi_journee: &str,
    ) -> Result<AppelEcoleApi, ApiError> {
        let b = OuvrirAppelEcoleApi {
            classe_id,
            jour,
            demi_journee: demi_journee.to_string(),
        };
        self.appel(Methode::Post, "/ecoles/appels", Some(corps(&b)?))
            .await
    }

    /// `POST /ecoles/appels/{id}/lignes` : saisit des lignes d'appel.
    pub async fn ecole_appel_saisir(
        &self,
        appel: Uuid,
        lignes: Vec<LigneAppelSaisieApi>,
    ) -> Result<AppelEcoleApi, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/ecoles/appels/{appel}/lignes"),
            Some(corps(&SaisirAppelEcoleApi { lignes })?),
        )
        .await
    }

    /// `POST /ecoles/appels/{id}/cloturer` : clôture l'appel.
    pub async fn ecole_appel_cloturer(&self, appel: Uuid) -> Result<AppelEcoleApi, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/ecoles/appels/{appel}/cloturer"),
            None,
        )
        .await
    }
}
