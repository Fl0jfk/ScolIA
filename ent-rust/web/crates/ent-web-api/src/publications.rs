//! Publications de l'établissement (socle 17, AN1b) : routes `/publications` d'`ent-api`. Le droit et la portée de
//! l'auteur (`annonces.publier`), l'aperçu chiffré et le contrôle du lien des responsables sont jugés par le serveur.

use ent_types::publications::{
    ApercuPublicationDto, ConfirmationPublicationBody, ExplicationAudienceDto,
    NouvellePublicationBody, PublicationDto, PublicationFilDto, RubriquePublicationDto,
};
use serde_json::json;
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

fn corps<T: serde::Serialize>(valeur: &T) -> Result<serde_json::Value, ApiError> {
    serde_json::to_value(valeur).map_err(|e| ApiError::Decodage(e.to_string()))
}

impl ApiClient {
    /// `GET /publications` : mes publications (tout l'établissement pour qui publie à ce niveau).
    pub async fn publications(&self) -> Result<Vec<PublicationDto>, ApiError> {
        self.appel(Methode::Get, "/publications", None).await
    }

    /// `POST /publications` : brouillon.
    pub async fn creer_publication(
        &self,
        b: &NouvellePublicationBody,
    ) -> Result<PublicationDto, ApiError> {
        self.appel(Methode::Post, "/publications", Some(corps(b)?))
            .await
    }

    /// `POST /publications/{id}/apercu` : calcule les destinataires, n'envoie rien.
    pub async fn apercu_publication(&self, id: Uuid) -> Result<ApercuPublicationDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/publications/{id}/apercu"),
            Some(json!({})),
        )
        .await
    }

    /// `POST /publications/{id}/publier` : confirmation de l'aperçu (le serveur recalcule et compare l'empreinte).
    pub async fn publier_publication(
        &self,
        id: Uuid,
        b: &ConfirmationPublicationBody,
    ) -> Result<PublicationDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/publications/{id}/publier"),
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /publications/{id}/retirer` : motif obligatoire.
    pub async fn retirer_publication(
        &self,
        id: Uuid,
        motif: &str,
    ) -> Result<PublicationDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/publications/{id}/retirer"),
            Some(json!({ "motif": motif })),
        )
        .await
    }

    /// `GET /publications/fil` : ce qui m'a été adressé.
    pub async fn fil_publications(&self) -> Result<Vec<PublicationFilDto>, ApiError> {
        self.appel(Methode::Get, "/publications/fil", None).await
    }

    /// `POST /publications/{id}/lue`.
    pub async fn marquer_publication_lue(&self, id: Uuid) -> Result<serde_json::Value, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/publications/{id}/lue"),
            Some(json!({})),
        )
        .await
    }

    /// `POST /publications/{id}/dupliquer` : nouveau brouillon à partir d'une publication passée.
    pub async fn dupliquer_publication(&self, id: Uuid) -> Result<PublicationDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/publications/{id}/dupliquer"),
            Some(json!({})),
        )
        .await
    }

    /// `GET /publications/{id}/pourquoi/{eleve_id}` : pourquoi cet élève est (ou n'est pas) dans l'audience.
    pub async fn pourquoi_publication(
        &self,
        id: Uuid,
        eleve: Uuid,
    ) -> Result<ExplicationAudienceDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/publications/{id}/pourquoi/{eleve}"),
            None,
        )
        .await
    }

    /// `POST /publications/{id}/soumettre` : demande la validation d'une autre personne.
    pub async fn soumettre_publication(&self, id: Uuid) -> Result<PublicationDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/publications/{id}/soumettre"),
            Some(json!({})),
        )
        .await
    }

    /// `GET /publications/a-valider` : file du valideur.
    pub async fn publications_a_valider(&self) -> Result<Vec<PublicationDto>, ApiError> {
        self.appel(Methode::Get, "/publications/a-valider", None)
            .await
    }

    /// `POST /publications/{id}/apercu-validation` : l'aperçu exact vu par le valideur.
    pub async fn apercu_validation_publication(
        &self,
        id: Uuid,
    ) -> Result<ApercuPublicationDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/publications/{id}/apercu-validation"),
            Some(json!({})),
        )
        .await
    }

    /// `POST /publications/{id}/valider`.
    pub async fn valider_publication(
        &self,
        id: Uuid,
        b: &ConfirmationPublicationBody,
    ) -> Result<PublicationDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/publications/{id}/valider"),
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /publications/{id}/renvoyer` : commentaire obligatoire.
    pub async fn renvoyer_publication(
        &self,
        id: Uuid,
        commentaire: &str,
    ) -> Result<PublicationDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/publications/{id}/renvoyer"),
            Some(json!({ "commentaire": commentaire })),
        )
        .await
    }

    /// `GET /publications/rubriques`.
    pub async fn rubriques_publications(&self) -> Result<Vec<RubriquePublicationDto>, ApiError> {
        self.appel(Methode::Get, "/publications/rubriques", None)
            .await
    }
}
