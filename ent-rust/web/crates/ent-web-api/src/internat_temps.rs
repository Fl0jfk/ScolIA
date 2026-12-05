//! Internat (socle 41, lot I4) : études et activités du soir, inscriptions et pointage.
//! Routes d'`ent-api/src/internat_vie.rs`. Le nombre d'inscrits et les places ne sont jamais
//! rendus à un élève ; le serveur décide des droits.

use chrono::NaiveDate;
use ent_types::internat_vie::{InscriptionTempsDto, PointageTempsDto, TempsDto, TempsSaisieDto};
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

fn corps<T: serde::Serialize>(valeur: &T) -> Result<serde_json::Value, ApiError> {
    serde_json::to_value(valeur).map_err(|e| ApiError::Decodage(e.to_string()))
}

impl ApiClient {
    /// `GET /internat/temps?du=&au=`.
    pub async fn temps_internat(
        &self,
        du: NaiveDate,
        au: NaiveDate,
    ) -> Result<Vec<TempsDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/internat/temps?du={du}&au={au}"),
            None,
        )
        .await
    }

    /// `POST /internat/temps`.
    pub async fn creer_temps_internat(&self, body: &TempsSaisieDto) -> Result<TempsDto, ApiError> {
        self.appel(Methode::Post, "/internat/temps", Some(corps(body)?))
            .await
    }

    /// `POST /internat/temps/{id}/annulation`.
    pub async fn annuler_temps_internat(&self, temps: Uuid) -> Result<TempsDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/internat/temps/{temps}/annulation"),
            Some(serde_json::json!({})),
        )
        .await
    }

    /// `POST /internat/temps/{id}/inscription`.
    pub async fn inscrire_temps_internat(
        &self,
        temps: Uuid,
        eleve: Uuid,
    ) -> Result<TempsDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/internat/temps/{temps}/inscription"),
            Some(corps(&InscriptionTempsDto { eleve_id: eleve })?),
        )
        .await
    }

    /// `POST /internat/temps/{id}/desinscription`.
    pub async fn desinscrire_temps_internat(
        &self,
        temps: Uuid,
        eleve: Uuid,
    ) -> Result<TempsDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/internat/temps/{temps}/desinscription"),
            Some(corps(&InscriptionTempsDto { eleve_id: eleve })?),
        )
        .await
    }

    /// `POST /internat/temps/{id}/pointage` (`present`, `absent`, `rentre` pour une activité).
    pub async fn pointer_temps_internat(
        &self,
        temps: Uuid,
        eleve: Uuid,
        etat: &str,
    ) -> Result<TempsDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/internat/temps/{temps}/pointage"),
            Some(corps(&PointageTempsDto {
                eleve_id: eleve,
                etat: etat.to_string(),
            })?),
        )
        .await
    }
}
