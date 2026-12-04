//! Inclusion (socle 35) : routes `/inclusion/…` d'`ent-api`, inchangées ; types d'`ent-types::inclusion`.

use ent_types::inclusion::MesAccesInclusionDto;

use crate::{ApiClient, ApiError, Methode};

impl ApiClient {
    /// `GET /inclusion/mes-acces` : capacités de l'appelant (menu seulement, le serveur revérifie chaque route).
    pub async fn inclusion_mes_acces(&self) -> Result<MesAccesInclusionDto, ApiError> {
        self.appel(Methode::Get, "/inclusion/mes-acces", None).await
    }
}
