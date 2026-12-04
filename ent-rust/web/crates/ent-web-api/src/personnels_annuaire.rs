//! Annuaire du personnel et fiche d'organisation d'un agent (socle 6, lots P1 et P11a) : routes
//! `/personnels/annuaire` et `/personnels/agents/{id}` d'`ent-api`, inchangées. Les droits (annuaire pour tout le
//! personnel, fiche pour `personnels.lire`) sont décidés par le serveur ; types d'`ent-types::personnels`.

use ent_types::personnels::{AgentResumeDto, FicheAgentDto};
use uuid::Uuid;

use crate::communication::encoder_requete as encoder;
use crate::{ApiClient, ApiError, Methode};

impl ApiClient {
    /// `GET /personnels/annuaire` : `etats` séparés par des virgules (défaut du serveur : `actif`).
    /// Le texte de recherche est encodé ici ; jamais de téléphone dans la réponse.
    pub async fn annuaire_personnel(
        &self,
        recherche: &str,
        etats: &str,
    ) -> Result<Vec<AgentResumeDto>, ApiError> {
        let mut chemin = format!("/personnels/annuaire?limite=200&etat={}", encoder(etats));
        let q = recherche.trim();
        if !q.is_empty() {
            chemin.push_str(&format!("&q={}", encoder(q)));
        }
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `GET /personnels/agents/{id}` : fiche d'organisation (`personnels.lire`).
    pub async fn fiche_agent(&self, id: Uuid) -> Result<FicheAgentDto, ApiError> {
        self.appel(Methode::Get, &format!("/personnels/agents/{id}"), None)
            .await
    }
}
