//! Discipline (socle 13, lots D5 et D6) : conseil de discipline, conseil consultatif du privé et recours. Routes de
//! `ent-api/src/discipline_d5.rs` ; types d'`ent-types::discipline_d5`. Le quorum, la composition, les
//! incompatibilités, les délais, la voix prépondérante, les droits et les refus sont décidés par le serveur.

use chrono::NaiveDate;
use ent_types::discipline_d5::*;
use serde_json::Value;
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

fn corps<T: serde::Serialize>(valeur: &T) -> Result<Option<serde_json::Value>, ApiError> {
    serde_json::to_value(valeur)
        .map(Some)
        .map_err(|e| ApiError::Decodage(e.to_string()))
}

impl ApiClient {
    /// `POST /discipline/procedures/{id}/saisine-conseil` : saisir le conseil.
    pub async fn discipline_saisir_conseil(&self, procedure: Uuid) -> Result<Value, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/procedures/{procedure}/saisine-conseil"),
            None,
        )
        .await
    }

    /// `GET /discipline/conseil/membres?le=`.
    pub async fn discipline_membres_conseil(
        &self,
        le: Option<NaiveDate>,
    ) -> Result<Vec<MembreDto>, ApiError> {
        let chemin = match le {
            Some(d) => format!("/discipline/conseil/membres?le={d}"),
            None => "/discipline/conseil/membres".to_string(),
        };
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `POST /discipline/conseil/membres`.
    pub async fn discipline_ajouter_membre(&self, b: &MembreBody) -> Result<MembreDto, ApiError> {
        self.appel(Methode::Post, "/discipline/conseil/membres", corps(b)?)
            .await
    }

    /// `POST /discipline/conseil/membres/{id}/fin`.
    pub async fn discipline_terminer_membre(
        &self,
        id: Uuid,
        b: &FinMembreBody,
    ) -> Result<MembreDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/conseil/membres/{id}/fin"),
            corps(b)?,
        )
        .await
    }

    /// `POST /discipline/conseil/seances`.
    pub async fn discipline_planifier_seance_conseil(
        &self,
        b: &SeanceConseilBody,
    ) -> Result<SeanceConseilDto, ApiError> {
        self.appel(Methode::Post, "/discipline/conseil/seances", corps(b)?)
            .await
    }

    /// `GET /discipline/conseil/seances/{id}`.
    pub async fn discipline_seance_conseil(&self, id: Uuid) -> Result<SeanceDetailDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/discipline/conseil/seances/{id}"),
            None,
        )
        .await
    }

    /// `POST /discipline/conseil/seances/{id}/composition`.
    pub async fn discipline_composition_conseil(
        &self,
        id: Uuid,
        b: &CompositionBody,
    ) -> Result<SeanceDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/conseil/seances/{id}/composition"),
            corps(b)?,
        )
        .await
    }

    /// `POST /discipline/conseil/seances/{id}/convocations`.
    pub async fn discipline_convoquer_conseil(
        &self,
        id: Uuid,
        b: &ConvocationBody,
    ) -> Result<Vec<ent_types::discipline_d3::ExemplaireDto>, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/conseil/seances/{id}/convocations"),
            corps(b)?,
        )
        .await
    }

    /// `POST /discipline/conseil/seances/{id}/ouverture`.
    pub async fn discipline_ouvrir_seance(
        &self,
        id: Uuid,
        b: &OuvertureBody,
    ) -> Result<SeanceConseilDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/conseil/seances/{id}/ouverture"),
            corps(b)?,
        )
        .await
    }

    /// `POST /discipline/conseil/seances/{id}/report`.
    pub async fn discipline_reporter_seance(
        &self,
        id: Uuid,
        b: &ReportBody,
    ) -> Result<SeanceConseilDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/conseil/seances/{id}/report"),
            corps(b)?,
        )
        .await
    }

    /// `POST /discipline/conseil/seances/{id}/annulation`.
    pub async fn discipline_annuler_seance_conseil(
        &self,
        id: Uuid,
        b: &MotifBody,
    ) -> Result<SeanceConseilDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/conseil/seances/{id}/annulation"),
            corps(b)?,
        )
        .await
    }

    /// `POST /discipline/conseil/seances/{id}/auditions`.
    pub async fn discipline_auditionner(
        &self,
        id: Uuid,
        b: &AuditionBody,
    ) -> Result<AuditionDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/conseil/seances/{id}/auditions"),
            corps(b)?,
        )
        .await
    }

    /// `POST /discipline/conseil/seances/{id}/votes`.
    pub async fn discipline_voter(&self, id: Uuid, b: &VoteBody) -> Result<VoteDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/conseil/seances/{id}/votes"),
            corps(b)?,
        )
        .await
    }

    /// `POST /discipline/conseil/seances/{id}/decisions`.
    pub async fn discipline_decider_conseil(
        &self,
        id: Uuid,
        b: &DecisionConseilBody,
    ) -> Result<DecisionConseilDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/conseil/seances/{id}/decisions"),
            corps(b)?,
        )
        .await
    }

    /// `POST /discipline/conseil/seances/{id}/cloture`.
    pub async fn discipline_clore_seance_conseil(
        &self,
        id: Uuid,
    ) -> Result<SeanceConseilDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/conseil/seances/{id}/cloture"),
            None,
        )
        .await
    }

    /// `POST /discipline/conseil/seances/{id}/pv/signature`.
    pub async fn discipline_signer_pv(&self, id: Uuid) -> Result<SeanceConseilDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/conseil/seances/{id}/pv/signature"),
            None,
        )
        .await
    }

    /// `POST /discipline/conseil/seances/{id}/copie-recteur`.
    pub async fn discipline_copie_recteur(&self, id: Uuid) -> Result<SeanceConseilDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/conseil/seances/{id}/copie-recteur"),
            None,
        )
        .await
    }

    /// `GET /discipline/conseil/seances/{id}/procedures/{pid}/dossier`.
    pub async fn discipline_dossier_membre(
        &self,
        seance: Uuid,
        procedure: Uuid,
    ) -> Result<DossierMembreDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/discipline/conseil/seances/{seance}/procedures/{procedure}/dossier"),
            None,
        )
        .await
    }

    /// `GET /discipline/conseil/taches`.
    pub async fn discipline_taches_conseil(&self) -> Result<TachesConseilDto, ApiError> {
        self.appel(Methode::Get, "/discipline/conseil/taches", None)
            .await
    }

    /// `POST /discipline/conseil/seances/{id}/avis` (conseil consultatif du privé).
    pub async fn discipline_rendre_avis(
        &self,
        id: Uuid,
        b: &AvisBody,
    ) -> Result<AvisDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/conseil/seances/{id}/avis"),
            corps(b)?,
        )
        .await
    }

    /// `GET /discipline/procedures/{id}/avis-conseil`.
    pub async fn discipline_avis_procedure(&self, procedure: Uuid) -> Result<AvisDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/discipline/procedures/{procedure}/avis-conseil"),
            None,
        )
        .await
    }

    /// `POST /discipline/procedures/{id}/decision-apres-avis`.
    pub async fn discipline_decider_apres_avis(
        &self,
        procedure: Uuid,
        b: &DecisionApresAvisBody,
    ) -> Result<DecisionApresAvisDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/procedures/{procedure}/decision-apres-avis"),
            corps(b)?,
        )
        .await
    }

    /// `GET /discipline/conseil/decisions-apres-avis`.
    pub async fn discipline_decisions_apres_avis(&self) -> Result<Vec<AvisDto>, ApiError> {
        self.appel(
            Methode::Get,
            "/discipline/conseil/decisions-apres-avis",
            None,
        )
        .await
    }

    /// `GET /discipline/sanctions/{id}/recours`.
    pub async fn discipline_recours_sanction(
        &self,
        sanction: Uuid,
    ) -> Result<Vec<RecoursDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/discipline/sanctions/{sanction}/recours"),
            None,
        )
        .await
    }

    /// `POST /discipline/sanctions/{id}/recours`.
    pub async fn discipline_former_recours(
        &self,
        sanction: Uuid,
        b: &RecoursBody,
    ) -> Result<RecoursDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/sanctions/{sanction}/recours"),
            corps(b)?,
        )
        .await
    }

    /// `POST /discipline/recours/{id}/issue`.
    pub async fn discipline_trancher_recours(
        &self,
        id: Uuid,
        b: &IssueRecoursBody,
    ) -> Result<RecoursDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/discipline/recours/{id}/issue"),
            corps(b)?,
        )
        .await
    }

    /// `GET /discipline/sanctions/{id}/dossier-appel`.
    pub async fn discipline_dossier_appel(
        &self,
        sanction: Uuid,
    ) -> Result<DossierAppelDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/discipline/sanctions/{sanction}/dossier-appel"),
            None,
        )
        .await
    }
}
