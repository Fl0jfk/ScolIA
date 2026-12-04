//! Préparation de la répartition de l'année suivante (socle 6, lot P8) : routes `/personnels/repartition/…`
//! d'`ent-api`, inchangées. Droit `services.gerer` décidé par le serveur ; types d'`ent-types::personnels_repartition`.

use ent_types::personnels_repartition::{
    ComparaisonRepartitionDto, OuvertureRepartitionDto, ReconductionDto,
};
use serde_json::json;
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

impl ApiClient {
    /// `POST /personnels/repartition/reconduction/apercu` : rien n'est écrit.
    pub async fn apercu_reconduction_repartition(
        &self,
        source: Uuid,
        cible: Uuid,
        avec_titulaires: bool,
    ) -> Result<ReconductionDto, ApiError> {
        self.appel(
            Methode::Post,
            "/personnels/repartition/reconduction/apercu",
            Some(json!({
                "source_annee_id": source,
                "cible_annee_id": cible,
                "avec_titulaires": avec_titulaires,
            })),
        )
        .await
    }

    /// `POST /personnels/repartition/reconduction` (201) : crée les services `prevu` de l'année cible, rejouable.
    pub async fn reconduire_repartition(
        &self,
        source: Uuid,
        cible: Uuid,
        avec_titulaires: bool,
    ) -> Result<ReconductionDto, ApiError> {
        self.appel(
            Methode::Post,
            "/personnels/repartition/reconduction",
            Some(json!({
                "source_annee_id": source,
                "cible_annee_id": cible,
                "avec_titulaires": avec_titulaires,
            })),
        )
        .await
    }

    /// `GET /personnels/repartition/comparaison?source=&cible=` : décomptes N / N+1, sans nom.
    pub async fn comparaison_repartition(
        &self,
        source: Uuid,
        cible: Uuid,
    ) -> Result<ComparaisonRepartitionDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/personnels/repartition/comparaison?source={source}&cible={cible}"),
            None,
        )
        .await
    }

    /// `POST /personnels/repartition/ouverture` : confirmation humaine obligatoire, année courante seulement.
    pub async fn ouvrir_repartition(
        &self,
        annee: Uuid,
    ) -> Result<OuvertureRepartitionDto, ApiError> {
        self.appel(
            Methode::Post,
            "/personnels/repartition/ouverture",
            Some(json!({ "annee_id": annee, "confirmer": true })),
        )
        .await
    }
}
