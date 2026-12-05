//! Évaluations, lot V8 « fin de période » (socle 21) : état de saisie et relances, aperçu et arrêt des notes, date
//! d'arrêt, clôture des appréciations, réouverture motivée, contrôle de 3ᵉ et clôture de la période. Routes
//! `/eva/v8/*` d'`ent-api/src/evaluations_v8.rs` ; types d'`ent-types::evaluations_v8`. Les droits (direction :
//! `periodes.verrouiller`), les états de la période et de la classe et les bornes de réouverture sont décidés par le
//! serveur.

use chrono::NaiveDate;
use ent_types::evaluations_v8::*;
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

fn corps<T: serde::Serialize>(valeur: &T) -> Result<Option<serde_json::Value>, ApiError> {
    serde_json::to_value(valeur)
        .map(Some)
        .map_err(|e| ApiError::Decodage(e.to_string()))
}

impl ApiClient {
    /// `GET /eva/v8/periodes/{p}/classes/{c}/etat-saisie`.
    pub async fn eva8_etat_saisie(
        &self,
        periode: Uuid,
        classe: Uuid,
    ) -> Result<EtatSaisieDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/eva/v8/periodes/{periode}/classes/{classe}/etat-saisie"),
            None,
        )
        .await
    }

    /// `GET /eva/v8/periodes/{p}/classes/{c}/relances`.
    pub async fn eva8_relances(
        &self,
        periode: Uuid,
        classe: Uuid,
    ) -> Result<Vec<RelanceDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/eva/v8/periodes/{periode}/classes/{classe}/relances"),
            None,
        )
        .await
    }

    /// `POST /eva/v8/periodes/{p}/classes/{c}/relances` : relancer des professeurs.
    pub async fn eva8_relancer(
        &self,
        periode: Uuid,
        classe: Uuid,
        b: &RelancerBody,
    ) -> Result<Vec<RelanceDto>, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/eva/v8/periodes/{periode}/classes/{classe}/relances"),
            corps(b)?,
        )
        .await
    }

    /// `GET /eva/v8/periodes/{p}/classes/{c}/apercu-arret`.
    pub async fn eva8_apercu_arret(
        &self,
        periode: Uuid,
        classe: Uuid,
    ) -> Result<ApercuArretDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/eva/v8/periodes/{periode}/classes/{classe}/apercu-arret"),
            None,
        )
        .await
    }

    /// `POST /eva/v8/periodes/{p}/arreter` : arrêter les notes (publie tout).
    pub async fn eva8_arreter(
        &self,
        periode: Uuid,
        classes: Vec<Uuid>,
    ) -> Result<Vec<GesteClasseDto>, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/eva/v8/periodes/{periode}/arreter"),
            corps(&ArreterBody { classes })?,
        )
        .await
    }

    /// `POST /eva/v8/periodes/{p}/date-arret` (204).
    pub async fn eva8_date_arret(
        &self,
        periode: Uuid,
        classes: Vec<Uuid>,
        date_arret: NaiveDate,
    ) -> Result<(), ApiError> {
        self.appel(
            Methode::Post,
            &format!("/eva/v8/periodes/{periode}/date-arret"),
            corps(&DateArretBody {
                classes,
                date_arret,
            })?,
        )
        .await
    }

    /// `POST /eva/v8/periodes/{p}/clore-appreciations`.
    pub async fn eva8_clore_appreciations(
        &self,
        periode: Uuid,
        classes: Vec<Uuid>,
    ) -> Result<Vec<GesteClasseDto>, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/eva/v8/periodes/{periode}/clore-appreciations"),
            corps(&ClassesBody { classes })?,
        )
        .await
    }

    /// `POST /eva/v8/periodes/{p}/rouvrir` : réouverture motivée et bornée.
    pub async fn eva8_rouvrir(
        &self,
        periode: Uuid,
        b: &RouvrirBody,
    ) -> Result<Vec<ReouvertureDto>, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/eva/v8/periodes/{periode}/rouvrir"),
            corps(b)?,
        )
        .await
    }

    /// `GET /eva/v8/periodes/{p}/classes/{c}/reouvertures`.
    pub async fn eva8_reouvertures(
        &self,
        periode: Uuid,
        classe: Uuid,
    ) -> Result<Vec<ReouvertureDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/eva/v8/periodes/{periode}/classes/{classe}/reouvertures"),
            None,
        )
        .await
    }

    /// `GET /eva/v8/periodes/{p}/classes/{c}/controle-3e`.
    pub async fn eva8_controle_3e(
        &self,
        periode: Uuid,
        classe: Uuid,
    ) -> Result<Controle3eDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/eva/v8/periodes/{periode}/classes/{classe}/controle-3e"),
            None,
        )
        .await
    }

    /// `POST /eva/v8/periodes/{p}/classes/{c}/clore` : clore la période de la classe.
    pub async fn eva8_clore_periode(
        &self,
        periode: Uuid,
        classe: Uuid,
    ) -> Result<GesteClasseDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/eva/v8/periodes/{periode}/classes/{classe}/clore"),
            None,
        )
        .await
    }
}
