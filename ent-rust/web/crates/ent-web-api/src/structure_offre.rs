//! Matières et offre d'enseignements (socle 5, S5) : routes `/structure/matieres` et `/structure/offres`
//! d'`ent-api`. Droits `referentiel.lire` / `referentiel.gerer` vérifiés par le serveur ; types d'
//! `ent-types::structure_offre`.

use ent_types::structure_offre::{
    ApercuFermetureDto, FermetureOffreDto, MatiereDto, MatiereModifDto, MatiereSaisieDto, OffreDto,
};
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

fn corps<T: serde::Serialize>(valeur: &T) -> Result<serde_json::Value, ApiError> {
    serde_json::to_value(valeur).map_err(|e| ApiError::Decodage(e.to_string()))
}

impl ApiClient {
    /// `GET /structure/matieres` (`avec_archivees` : inclut les matières archivées).
    pub async fn matieres_structure(
        &self,
        avec_archivees: bool,
    ) -> Result<Vec<MatiereDto>, ApiError> {
        let chemin = if avec_archivees {
            "/structure/matieres?archivees=true"
        } else {
            "/structure/matieres"
        };
        self.appel(Methode::Get, chemin, None).await
    }

    /// `POST /structure/matieres`.
    pub async fn creer_matiere_structure(
        &self,
        s: &MatiereSaisieDto,
    ) -> Result<MatiereDto, ApiError> {
        self.appel(Methode::Post, "/structure/matieres", Some(corps(s)?))
            .await
    }

    /// `PUT /structure/matieres/{id}`.
    pub async fn modifier_matiere_structure(
        &self,
        id: Uuid,
        m: &MatiereModifDto,
    ) -> Result<MatiereDto, ApiError> {
        self.appel(
            Methode::Put,
            &format!("/structure/matieres/{id}"),
            Some(corps(m)?),
        )
        .await
    }

    /// `POST /structure/matieres/{id}/archiver` ou `/desarchiver`.
    pub async fn archiver_matiere_structure(
        &self,
        id: Uuid,
        archiver: bool,
    ) -> Result<MatiereDto, ApiError> {
        let action = if archiver { "archiver" } else { "desarchiver" };
        self.appel(
            Methode::Post,
            &format!("/structure/matieres/{id}/{action}"),
            Some(serde_json::json!({})),
        )
        .await
    }

    /// `GET /structure/offres` (année courante si `annee_id` est absent).
    pub async fn offres_structure(
        &self,
        annee_id: Option<Uuid>,
    ) -> Result<Vec<OffreDto>, ApiError> {
        let chemin = match annee_id {
            Some(a) => format!("/structure/offres?annee_id={a}"),
            None => "/structure/offres".to_string(),
        };
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `POST /structure/offres/{id}/fermer` : aperçu sans `confirmer`, fermeture avec.
    pub async fn fermer_offre_structure(
        &self,
        id: Uuid,
        f: &FermetureOffreDto,
    ) -> Result<ApercuFermetureDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/structure/offres/{id}/fermer"),
            Some(corps(f)?),
        )
        .await
    }

    /// `POST /structure/offres/{id}/rouvrir`.
    pub async fn rouvrir_offre_structure(&self, id: Uuid) -> Result<OffreDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/structure/offres/{id}/rouvrir"),
            Some(serde_json::json!({})),
        )
        .await
    }
}
