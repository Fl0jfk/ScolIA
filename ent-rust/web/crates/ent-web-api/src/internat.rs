//! Internat (socle 41, lots I1 et I2) : plan des lits, attendu, appels de nuit, pointages, cas.
//! Routes d'`ent-api/src/internat.rs` et `internat_nuit.rs`. Les droits (`internat.lire`,
//! `internat.appel`, `internat.appel.valider`) et le périmètre (liste confiée, élève protégé non
//! nommé) sont décidés par le serveur ; ce client n'en suppose aucun.

use chrono::NaiveDate;
use ent_types::internat::PlanDto;
use ent_types::internat_nuit::{
    AppelDto, AppelOuvertureDto, AppelVueDto, AttenduDto, CasDto, CasEtapeSaisieDto,
    CasIssueSaisieDto, CasVueDto, ClotureResultatDto, PointageResultatDto, PointageSaisieDto,
    ToutPresentSaisieDto, ValidationResultatDto,
};
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

fn corps<T: serde::Serialize>(valeur: &T) -> Result<serde_json::Value, ApiError> {
    serde_json::to_value(valeur).map_err(|e| ApiError::Decodage(e.to_string()))
}

impl ApiClient {
    /// `GET /internat/plan?jour=` : lits libres, occupés et neutralisés (identifiants seulement).
    pub async fn plan_internat(&self, jour: NaiveDate) -> Result<PlanDto, ApiError> {
        self.appel(Methode::Get, &format!("/internat/plan?jour={jour}"), None)
            .await
    }

    /// `GET /internat/nuits/{nuit}/attendu`.
    pub async fn attendu_internat(&self, nuit: NaiveDate) -> Result<AttenduDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/internat/nuits/{nuit}/attendu"),
            None,
        )
        .await
    }

    /// `GET /internat/appels?nuit=`.
    pub async fn appels_internat(&self, nuit: NaiveDate) -> Result<Vec<AppelDto>, ApiError> {
        self.appel(Methode::Get, &format!("/internat/appels?nuit={nuit}"), None)
            .await
    }

    /// `POST /internat/appels` : ouvre un appel (la liste attendue est figée à l'ouverture).
    pub async fn ouvrir_appel_internat(
        &self,
        body: &AppelOuvertureDto,
    ) -> Result<AppelVueDto, ApiError> {
        self.appel(Methode::Post, "/internat/appels", Some(corps(body)?))
            .await
    }

    /// `GET /internat/appels/{id}`.
    pub async fn vue_appel_internat(&self, appel: Uuid) -> Result<AppelVueDto, ApiError> {
        self.appel(Methode::Get, &format!("/internat/appels/{appel}"), None)
            .await
    }

    /// `POST /internat/appels/{id}/pointages`.
    pub async fn pointer_internat(
        &self,
        appel: Uuid,
        body: &PointageSaisieDto,
    ) -> Result<PointageResultatDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/internat/appels/{appel}/pointages"),
            Some(corps(body)?),
        )
        .await
    }

    /// `POST /internat/appels/{id}/tous-presents` : toute une chambre présente d'un geste.
    pub async fn tous_presents_internat(
        &self,
        appel: Uuid,
        chambre: Uuid,
    ) -> Result<Vec<PointageResultatDto>, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/internat/appels/{appel}/tous-presents"),
            Some(corps(&ToutPresentSaisieDto {
                chambre_id: chambre,
            })?),
        )
        .await
    }

    /// `POST /internat/appels/{id}/cloture`.
    pub async fn cloturer_appel_internat(
        &self,
        appel: Uuid,
    ) -> Result<ClotureResultatDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/internat/appels/{appel}/cloture"),
            Some(serde_json::json!({})),
        )
        .await
    }

    /// `POST /internat/appels/{id}/validation`.
    pub async fn valider_appel_internat(
        &self,
        appel: Uuid,
    ) -> Result<ValidationResultatDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/internat/appels/{appel}/validation"),
            Some(serde_json::json!({})),
        )
        .await
    }

    /// `GET /internat/cas?nuit=`.
    pub async fn cas_internat(&self, nuit: NaiveDate) -> Result<Vec<CasDto>, ApiError> {
        self.appel(Methode::Get, &format!("/internat/cas?nuit={nuit}"), None)
            .await
    }

    /// `GET /internat/cas/{id}` : procédure, minuteur, lieux vérifiés, numéros autorisés.
    pub async fn cas_vue_internat(&self, cas: Uuid) -> Result<CasVueDto, ApiError> {
        self.appel(Methode::Get, &format!("/internat/cas/{cas}"), None)
            .await
    }

    /// `POST /internat/cas/{id}/etapes` : étape faite ou lieu vérifié.
    pub async fn cas_etape_internat(
        &self,
        cas: Uuid,
        body: &CasEtapeSaisieDto,
    ) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .appel(
                Methode::Post,
                &format!("/internat/cas/{cas}/etapes"),
                Some(corps(body)?),
            )
            .await?;
        Ok(())
    }

    /// `POST /internat/cas/{id}/issue`.
    pub async fn cas_issue_internat(
        &self,
        cas: Uuid,
        body: &CasIssueSaisieDto,
    ) -> Result<CasDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/internat/cas/{cas}/issue"),
            Some(corps(body)?),
        )
        .await
    }
}
