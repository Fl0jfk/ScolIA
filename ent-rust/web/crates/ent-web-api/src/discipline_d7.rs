//! Discipline (socle 13, lot D7) : effacement, gel, archives et droits. Routes de `ent-api/src/discipline_d7.rs` ;
//! types d'`ent-types::discipline_d7`. Les délais, les gels, les droits et les refus sont décidés par le serveur.

use chrono::NaiveDate;
use ent_types::discipline_d7::*;
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

fn corps<T: serde::Serialize>(valeur: &T) -> Result<Option<serde_json::Value>, ApiError> {
    serde_json::to_value(valeur)
        .map(Some)
        .map_err(|e| ApiError::Decodage(e.to_string()))
}

impl ApiClient {
    /// `POST /discipline/gels`.
    pub async fn discipline_geler_dossier(&self, b: &GelBody) -> Result<GelDto, ApiError> {
        self.appel(Methode::Post, "/discipline/gels", corps(b)?)
            .await
    }

    /// `POST /discipline/gels/{id}` : revoir ou lever.
    pub async fn discipline_geste_gel(
        &self,
        id: Uuid,
        b: &GesteGelBody,
    ) -> Result<GelDto, ApiError> {
        self.appel(Methode::Post, &format!("/discipline/gels/{id}"), corps(b)?)
            .await
    }

    /// `GET /discipline/effacement?jusqu_au=`.
    pub async fn discipline_tableau_effacements(
        &self,
        jusqu_au: Option<NaiveDate>,
    ) -> Result<TableauEffacementsDto, ApiError> {
        let chemin = match jusqu_au {
            Some(d) => format!("/discipline/effacement?jusqu_au={d}"),
            None => "/discipline/effacement".to_string(),
        };
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `GET /discipline/effacement/demandes` : mes demandes.
    pub async fn discipline_mes_demandes_effacement(
        &self,
    ) -> Result<Vec<DemandeEffacementDto>, ApiError> {
        self.appel(Methode::Get, "/discipline/effacement/demandes", None)
            .await
    }

    /// `POST /discipline/effacement/demandes`.
    pub async fn discipline_demander_effacement(
        &self,
        b: &DemandeEffacementBody,
    ) -> Result<DemandeEffacementDto, ApiError> {
        self.appel(Methode::Post, "/discipline/effacement/demandes", corps(b)?)
            .await
    }

    /// `POST /discipline/effacement/demandes/{id}/decision`.
    pub async fn discipline_decider_demande_effacement(
        &self,
        id: Uuid,
        b: &DecisionDemandeBody,
    ) -> Result<DemandeEffacementDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/effacement/demandes/{id}/decision"),
            corps(b)?,
        )
        .await
    }

    /// `POST /discipline/eleves/{id}/fin-scolarite`.
    pub async fn discipline_fin_scolarite(
        &self,
        eleve: Uuid,
        b: &FinScolariteBody,
    ) -> Result<FinScolariteDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/eleves/{eleve}/fin-scolarite"),
            corps(b)?,
        )
        .await
    }

    /// `GET /discipline/sanctions/{id}/attestation-effacement`.
    pub async fn discipline_attestation_effacement(
        &self,
        sanction: Uuid,
    ) -> Result<AttestationEffacementDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/discipline/sanctions/{sanction}/attestation-effacement"),
            None,
        )
        .await
    }

    /// `POST /discipline/eleves/{id}/archive` : consulter l'archive (motif tracé).
    pub async fn discipline_consulter_archive(
        &self,
        eleve: Uuid,
        b: &ArchiveBody,
    ) -> Result<Vec<TexteArchiveDto>, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/eleves/{eleve}/archive"),
            corps(b)?,
        )
        .await
    }

    /// `GET /discipline/eleves/{id}/extraction` : droit d'accès.
    pub async fn discipline_extraction_dossier(
        &self,
        eleve: Uuid,
    ) -> Result<ExtraitDossierDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/discipline/eleves/{eleve}/extraction"),
            None,
        )
        .await
    }

    /// `GET /discipline/eleves/{id}/journal-acces`.
    pub async fn discipline_journal_acces(
        &self,
        eleve: Uuid,
    ) -> Result<Vec<AccesDossierDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/discipline/eleves/{eleve}/journal-acces"),
            None,
        )
        .await
    }

    /// `GET /discipline/procedures/{id}/contestations`.
    pub async fn discipline_contestations(
        &self,
        procedure: Uuid,
    ) -> Result<Vec<ContestationDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/discipline/procedures/{procedure}/contestations"),
            None,
        )
        .await
    }

    /// `POST /discipline/procedures/{id}/contestations`.
    pub async fn discipline_contester_faits(
        &self,
        procedure: Uuid,
        b: &ContestationBody,
    ) -> Result<ContestationDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/procedures/{procedure}/contestations"),
            corps(b)?,
        )
        .await
    }
}
