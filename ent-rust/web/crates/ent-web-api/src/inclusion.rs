//! Inclusion (socle 35) : routes `/inclusion/…` d'`ent-api`, inchangées ; types d'`ent-types::inclusion`.

use ent_types::inclusion::{
    DesignerReferentDto, DonnerRetourDto, EleveAmenageDto, MaConvocationDto, MaMesureDto,
    MesAccesInclusionDto, ModeleTraduitDto, ModifierParametresInclusionDto, MonAccompagneDto,
    NoteAccompagnementDto, NouveauModeleTraduitDto, NouvelleNoteAccompagnementDto,
    ParametresInclusionDto, ReferentInclusionDto,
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

    /// `GET /inclusion/parametres` : direction ou référent ; la lecture est tracée (charger une fois).
    pub async fn inclusion_parametres(&self) -> Result<ParametresInclusionDto, ApiError> {
        self.appel(Methode::Get, "/inclusion/parametres", None)
            .await
    }

    /// `PUT /inclusion/parametres` : 409 si la version lue est périmée ; le mode du document est réservé à la direction.
    pub async fn inclusion_modifier_parametres(
        &self,
        m: &ModifierParametresInclusionDto,
    ) -> Result<ParametresInclusionDto, ApiError> {
        let corps = serde_json::to_value(m).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Put, "/inclusion/parametres", Some(corps))
            .await
    }

    /// `GET /inclusion/referents` : en fonction d'abord, puis anciens ; lecture tracée (charger une fois).
    pub async fn inclusion_referents(&self) -> Result<Vec<ReferentInclusionDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/referents", None).await
    }

    /// `POST /inclusion/referents` (201) : direction seule ; 409 si déjà référent ou agent fusionné ; jamais soi-même.
    pub async fn inclusion_designer_referent(
        &self,
        agent_id: uuid::Uuid,
    ) -> Result<ReferentInclusionDto, ApiError> {
        let corps = serde_json::to_value(DesignerReferentDto { agent_id })
            .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Post, "/inclusion/referents", Some(corps))
            .await
    }

    /// `DELETE /inclusion/referents/{id}` (204) : retrait daté, la ligne reste dans l'historique.
    pub async fn inclusion_retirer_referent(&self, id: uuid::Uuid) -> Result<(), ApiError> {
        self.appel(Methode::Delete, &format!("/inclusion/referents/{id}"), None)
            .await
    }

    /// `GET /inclusion/mes-eleves-amenages` : élèves que je peux lire avec une mesure en vigueur, non lus d'abord.
    /// Chaque lecture est tracée par élève côté serveur : l'écran charge **une fois**, sans rafraîchissement automatique.
    pub async fn inclusion_mes_eleves_amenages(&self) -> Result<Vec<EleveAmenageDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/mes-eleves-amenages", None)
            .await
    }

    /// `GET /inclusion/mes-accompagnes` : les élèves de mes accompagnements en cours (plages, libellés des mesures).
    pub async fn inclusion_mes_accompagnes(&self) -> Result<Vec<MonAccompagneDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/mes-accompagnes", None)
            .await
    }

    /// `GET /inclusion/accompagnements/{id}/notes` : les notes (200 au plus, récentes d'abord) ; lecture tracée,
    /// donc chargée à la demande, jamais en rafraîchissement automatique.
    pub async fn inclusion_notes_accompagnement(
        &self,
        accompagnement: uuid::Uuid,
    ) -> Result<Vec<NoteAccompagnementDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/accompagnements/{accompagnement}/notes"),
            None,
        )
        .await
    }

    /// `POST /inclusion/accompagnements/{id}/notes` (201, `{id}`) : note inaltérable. Pas d'`Idempotency-Key` : deux
    /// envois font deux notes ; l'écran recharge les notes après une erreur réseau avant de proposer de réessayer.
    pub async fn inclusion_noter_accompagnement(
        &self,
        accompagnement: uuid::Uuid,
        texte: &str,
    ) -> Result<(), ApiError> {
        let corps = serde_json::to_value(NouvelleNoteAccompagnementDto {
            texte: texte.to_string(),
        })
        .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/accompagnements/{accompagnement}/notes"),
            Some(corps),
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/mes-convocations[?langue=xx]` : mes convocations (100 au plus). `langue` (2 ou 3 lettres ASCII
    /// minuscules, sinon ignorée) joint le modèle traduit validé à la famille et à l'élève. Lecture tracée par élève.
    pub async fn inclusion_mes_convocations(
        &self,
        langue: Option<&str>,
    ) -> Result<Vec<MaConvocationDto>, ApiError> {
        let chemin = match langue
            .filter(|l| (2..=3).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_lowercase()))
        {
            Some(l) => format!("/inclusion/mes-convocations?langue={l}"),
            None => "/inclusion/mes-convocations".to_string(),
        };
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `GET /inclusion/mes-mesures?eleve=` : mesures de l'élève avec une explication simple ; l'avis n'est rendu qu'à
    /// l'élève lui-même. Lecture tracée : charger une fois.
    pub async fn inclusion_mes_mesures(
        &self,
        eleve: uuid::Uuid,
    ) -> Result<Vec<MaMesureDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/mes-mesures?eleve={eleve}"),
            None,
        )
        .await
    }

    /// `POST /inclusion/mesures/retour` (201) : avis de l'élève sur une mesure ; les avis s'ajoutent (le dernier compte).
    pub async fn inclusion_donner_retour(
        &self,
        eleve: uuid::Uuid,
        code: &str,
        avis: &str,
    ) -> Result<(), ApiError> {
        let corps = serde_json::to_value(DonnerRetourDto {
            eleve_id: eleve,
            code: code.to_string(),
            avis: avis.to_string(),
        })
        .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel::<serde_json::Value>(Methode::Post, "/inclusion/mesures/retour", Some(corps))
            .await
            .map(|_| ())
    }
}
