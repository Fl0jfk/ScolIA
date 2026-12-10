//! Inclusion (socle 35) : routes `/inclusion/…` d'`ent-api`, inchangées ; types d'`ent-types::inclusion`.

use ent_types::inclusion::{
    AccuserLectureDto, EleveAmenageDto, MesAccesInclusionDto, MesureServieDto, ModeleTraduitDto,
    MonAccompagneDto, NoteAccompagnementDto, NouveauModeleTraduitDto, NouvelleNoteDto,
};

use crate::{ApiClient, ApiError, Methode};

impl ApiClient {
    /// `GET /inclusion/mes-acces` : capacités de l'appelant (menu seulement, le serveur revérifie chaque route).
    pub async fn inclusion_mes_acces(&self) -> Result<MesAccesInclusionDto, ApiError> {
        self.appel(Methode::Get, "/inclusion/mes-acces", None).await
    }

    /// `GET /inclusion/modeles-traduits` : dernière version de chaque couple document × langue (200 au plus).
    /// Chaque lecture est tracée par le serveur : l'écran charge **une fois**, il ne rafraîchit pas.
    pub async fn inclusion_modeles_traduits(&self) -> Result<Vec<ModeleTraduitDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/modeles-traduits", None)
            .await
    }

    /// `POST /inclusion/modeles-traduits` (201) : valide la version suivante. Pas d'`Idempotency-Key` : deux envois
    /// font deux versions ; l'écran recharge la liste après une erreur réseau avant de proposer de réessayer.
    pub async fn inclusion_creer_modele_traduit(
        &self,
        n: &NouveauModeleTraduitDto,
    ) -> Result<ModeleTraduitDto, ApiError> {
        let corps = serde_json::to_value(n).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Post, "/inclusion/modeles-traduits", Some(corps))
            .await
    }
}

impl ApiClient {
    /// `GET /inclusion/mes-eleves-amenages` : mes élèves ayant des mesures en vigueur, avec l'état de lecture.
    /// Lecture tracée par le serveur : l'écran charge une fois, sans rafraîchissement automatique.
    pub async fn inclusion_mes_eleves_amenages(&self) -> Result<Vec<EleveAmenageDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/mes-eleves-amenages", None)
            .await
    }

    /// `POST /inclusion/mesures/lecture` : accuse lecture des mesures de l'élève et les renvoie.
    pub async fn inclusion_accuser_lecture(
        &self,
        eleve_id: uuid::Uuid,
    ) -> Result<Vec<MesureServieDto>, ApiError> {
        let corps = serde_json::to_value(AccuserLectureDto { eleve_id })
            .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Post, "/inclusion/mesures/lecture", Some(corps))
            .await
    }

    /// `GET /inclusion/mes-accompagnes` : élèves que j'accompagne (affectation en cours).
    pub async fn inclusion_mes_accompagnes(&self) -> Result<Vec<MonAccompagneDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/mes-accompagnes", None)
            .await
    }
}

impl ApiClient {
    /// `GET /inclusion/accompagnements/{id}/notes` : notes de l'accompagnement (lecture tracée : à la demande seulement).
    pub async fn inclusion_notes_accompagnement(
        &self,
        accompagnement_id: uuid::Uuid,
    ) -> Result<Vec<NoteAccompagnementDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/accompagnements/{accompagnement_id}/notes"),
            None,
        )
        .await
    }

    /// `POST /inclusion/accompagnements/{id}/notes` (201) : ajoute une note. Pas d'`Idempotency-Key` : l'écran
    /// recharge les notes après une erreur réseau avant de proposer de réessayer.
    pub async fn inclusion_noter_accompagnement(
        &self,
        accompagnement_id: uuid::Uuid,
        texte: &str,
    ) -> Result<(), ApiError> {
        let corps = serde_json::to_value(NouvelleNoteDto {
            texte: texte.to_string(),
        })
        .map_err(|e| ApiError::Decodage(e.to_string()))?;
        let _: serde_json::Value = self
            .appel(
                Methode::Post,
                &format!("/inclusion/accompagnements/{accompagnement_id}/notes"),
                Some(corps),
            )
            .await?;
        Ok(())
    }
}
