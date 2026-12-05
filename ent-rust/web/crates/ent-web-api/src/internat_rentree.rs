//! Internat (socle 41, palier I8) : préparation de la rentrée (tableau, capacité, répartition
//! proposée puis acceptée chambre par chambre, reconduction des internes). Routes d'`ent-api/src/
//! internat_rentree.rs`. Le serveur décide des droits, des contraintes (public de la chambre,
//! interdictions de contact, accessibilité) et de la reconduction ; ce client n'en suppose aucune.

use chrono::NaiveDate;
use ent_types::internat_rentree::{
    AcceptationChambreDto, AffectationRentreeDto, CapaciteDto, ReconductionSaisieDto,
    RepartitionDemandeDto, RepartitionDto, TableauRentreeDto,
};
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

fn corps<T: serde::Serialize>(valeur: &T) -> Result<serde_json::Value, ApiError> {
    serde_json::to_value(valeur).map_err(|e| ApiError::Decodage(e.to_string()))
}

impl ApiClient {
    /// `GET /internat/rentree/tableau?annee_id=`.
    pub async fn tableau_rentree_internat(
        &self,
        annee: Uuid,
    ) -> Result<TableauRentreeDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/internat/rentree/tableau?annee_id={annee}"),
            None,
        )
        .await
    }

    /// `GET /internat/rentree/capacite?date=` : lits actifs, occupés, libres par unité.
    pub async fn capacite_internat(&self, date: NaiveDate) -> Result<CapaciteDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/internat/rentree/capacite?date={date}"),
            None,
        )
        .await
    }

    /// `POST /internat/rentree/repartition` : proposition, rien n'est affecté.
    pub async fn proposer_repartition_internat(
        &self,
        body: &RepartitionDemandeDto,
    ) -> Result<RepartitionDto, ApiError> {
        self.appel(
            Methode::Post,
            "/internat/rentree/repartition",
            Some(corps(body)?),
        )
        .await
    }

    /// `POST /internat/rentree/repartition/chambres/{id}/accepter`.
    pub async fn accepter_chambre_internat(
        &self,
        chambre: Uuid,
        body: &AcceptationChambreDto,
    ) -> Result<Vec<AffectationRentreeDto>, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/internat/rentree/repartition/chambres/{chambre}/accepter"),
            Some(corps(body)?),
        )
        .await
    }

    /// `POST /internat/rentree/reconductions`.
    pub async fn reconduire_internat(
        &self,
        body: &ReconductionSaisieDto,
    ) -> Result<AffectationRentreeDto, ApiError> {
        self.appel(
            Methode::Post,
            "/internat/rentree/reconductions",
            Some(corps(body)?),
        )
        .await
    }
}
