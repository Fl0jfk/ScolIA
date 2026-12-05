//! Internat (socle 41, lot I4) : sorties de groupe (sorties pédagogiques ou de loisir encadrées).
//! Routes d'`ent-api/src/internat_vie.rs`. Le serveur décide des droits, de l'accord de chaque
//! titulaire, des interdictions et de l'encadrement ; ce client n'en suppose aucun.

use chrono::NaiveDate;
use ent_types::internat_vie::{
    AnnulationGroupeDto, AppelGroupeDto, ClotureGroupeDto, DecisionGroupeDto, ElevesAjoutDto,
    ResultatAppelDto, SortieGroupeDto, SortieGroupeResumeDto, SortieGroupeSaisieDto,
};
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

fn corps<T: serde::Serialize>(valeur: &T) -> Result<serde_json::Value, ApiError> {
    serde_json::to_value(valeur).map_err(|e| ApiError::Decodage(e.to_string()))
}

impl ApiClient {
    /// `GET /internat/sorties-groupe?du=&au=`.
    pub async fn groupes_internat(
        &self,
        du: NaiveDate,
        au: NaiveDate,
    ) -> Result<Vec<SortieGroupeResumeDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/internat/sorties-groupe?du={du}&au={au}"),
            None,
        )
        .await
    }

    /// `GET /internat/sorties-groupe/{id}`.
    pub async fn groupe_internat(&self, id: Uuid) -> Result<SortieGroupeDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/internat/sorties-groupe/{id}"),
            None,
        )
        .await
    }

    /// `POST /internat/sorties-groupe` : brouillon.
    pub async fn creer_groupe_internat(
        &self,
        body: &SortieGroupeSaisieDto,
    ) -> Result<SortieGroupeDto, ApiError> {
        self.appel(
            Methode::Post,
            "/internat/sorties-groupe",
            Some(corps(body)?),
        )
        .await
    }

    async fn action_groupe(
        &self,
        id: Uuid,
        action: &str,
        body: serde_json::Value,
    ) -> Result<SortieGroupeDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/internat/sorties-groupe/{id}/{action}"),
            Some(body),
        )
        .await
    }

    /// `POST …/soumission` : envoie la sortie à la direction.
    pub async fn soumettre_groupe_internat(&self, id: Uuid) -> Result<SortieGroupeDto, ApiError> {
        self.action_groupe(id, "soumission", serde_json::json!({}))
            .await
    }

    /// `POST …/decision` : acceptation, ou refus avec motif codé.
    pub async fn decider_groupe_internat(
        &self,
        id: Uuid,
        body: &DecisionGroupeDto,
    ) -> Result<SortieGroupeDto, ApiError> {
        self.action_groupe(id, "decision", corps(body)?).await
    }

    /// `POST …/annulation`.
    pub async fn annuler_groupe_internat(
        &self,
        id: Uuid,
        body: &AnnulationGroupeDto,
    ) -> Result<SortieGroupeDto, ApiError> {
        self.action_groupe(id, "annulation", corps(body)?).await
    }

    /// `POST …/eleves` : invitation ; les élèves écartés sont rendus avec leur motif.
    pub async fn inviter_groupe_internat(
        &self,
        id: Uuid,
        eleves: Vec<Uuid>,
    ) -> Result<SortieGroupeDto, ApiError> {
        self.action_groupe(id, "eleves", corps(&ElevesAjoutDto { eleves })?)
            .await
    }

    /// `POST …/eleves/{eleve}/retrait`.
    pub async fn retirer_eleve_groupe_internat(
        &self,
        id: Uuid,
        eleve: Uuid,
    ) -> Result<SortieGroupeDto, ApiError> {
        self.action_groupe(
            id,
            &format!("eleves/{eleve}/retrait"),
            serde_json::json!({}),
        )
        .await
    }

    /// `POST …/depart` : appel de départ ; résultat par élève.
    pub async fn depart_groupe_internat(
        &self,
        id: Uuid,
        body: &AppelGroupeDto,
    ) -> Result<Vec<ResultatAppelDto>, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/internat/sorties-groupe/{id}/depart"),
            Some(corps(body)?),
        )
        .await
    }

    /// `POST …/retour` : appel de retour ; résultat par élève.
    pub async fn retour_groupe_internat(
        &self,
        id: Uuid,
        body: &AppelGroupeDto,
    ) -> Result<Vec<ResultatAppelDto>, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/internat/sorties-groupe/{id}/retour"),
            Some(corps(body)?),
        )
        .await
    }

    /// `POST …/cloture`.
    pub async fn clore_groupe_internat(
        &self,
        id: Uuid,
        body: &ClotureGroupeDto,
    ) -> Result<SortieGroupeDto, ApiError> {
        self.action_groupe(id, "cloture", corps(body)?).await
    }
}
