//! Annuaire du personnel et fiche d'organisation d'un agent (socle 6, lots P1 et P11a) : routes
//! `/personnels/annuaire` et `/personnels/agents/{id}` d'`ent-api`, inchangées. Les droits (annuaire pour tout le
//! personnel, fiche pour `personnels.lire`) sont décidés par le serveur ; types d'`ent-types::personnels`.

use ent_types::personnels::{AgentResumeDto, FicheAgentDto, InvitationDto};
use serde_json::json;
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

    /// `GET /personnels/agents/{id}/invitations` : invitations de l'agent, sans jeton ni adresse en clair.
    pub async fn invitations_agent(&self, agent: Uuid) -> Result<Vec<InvitationDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/personnels/agents/{agent}/invitations"),
            None,
        )
        .await
    }

    /// `POST /personnels/agents/{id}/invitations` (201), canal `email` : lien valable 7 jours envoyé à l'adresse
    /// de la fiche. Le canal QR n'est pas proposé ici (le lien ne s'affiche qu'au guichet).
    pub async fn inviter_agent_par_email(
        &self,
        agent: Uuid,
        profil: &str,
    ) -> Result<InvitationDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/personnels/agents/{agent}/invitations"),
            Some(json!({ "canal": "email", "profil": profil })),
        )
        .await
    }

    /// `POST /personnels/invitations/{id}/annuler`.
    pub async fn annuler_invitation(&self, id: Uuid) -> Result<InvitationDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/personnels/invitations/{id}/annuler"),
            None,
        )
        .await
    }

    /// `POST /personnels/invitations/{id}/relancer` (201) : nouvelle invitation par e-mail.
    pub async fn relancer_invitation(&self, id: Uuid) -> Result<InvitationDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/personnels/invitations/{id}/relancer"),
            None,
        )
        .await
    }
}
