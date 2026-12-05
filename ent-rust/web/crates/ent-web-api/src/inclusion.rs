//! Inclusion (socle 35) : routes `/inclusion/…` d'`ent-api`, inchangées ; types d'`ent-types::inclusion`.

use ent_types::inclusion::{
    AvisARendreDto, BesoinDto, ClorerDossierDto, CreerVersionDto, DesignerReferentDto,
    DonnerRetourDto, DossierDto, EleveAmenageDto, InviteDto, LigneJournalDto, MaConvocationDto,
    MaMesureDto, MesAccesInclusionDto, ModeleTraduitDto, ModifierParametresInclusionDto,
    MonAccompagneDto, NoteAccompagnementDto, NouveauBesoinDto, NouveauModeleTraduitDto,
    NouvelleInvitationDto, NouvelleNoteAccompagnementDto, OuvrirDossierDto, ParametresInclusionDto,
    PersonneInvitableDto, ReferentInclusionDto, SignerVersionDto, VersionDto,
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

    /// `GET /inclusion/besoins` : file des besoins à traiter (gestion seule) ; lecture tracée par élève : charger une fois.
    pub async fn inclusion_besoins(&self) -> Result<Vec<BesoinDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/besoins", None).await
    }

    /// `POST /inclusion/besoins/{id}/sans-suite` (204).
    pub async fn inclusion_besoin_sans_suite(&self, id: uuid::Uuid) -> Result<(), ApiError> {
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/besoins/{id}/sans-suite"),
            None,
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/dossiers[?clos=true]` : dossiers ouverts (avec les clos si demandé), sans détail.
    pub async fn inclusion_dossiers(&self, avec_clos: bool) -> Result<Vec<DossierDto>, ApiError> {
        let chemin = if avec_clos {
            "/inclusion/dossiers?clos=true"
        } else {
            "/inclusion/dossiers"
        };
        self.appel(Methode::Get, chemin, None).await
    }

    /// `GET /inclusion/dossiers/{id}` : étapes, avis et versions ; lecture tracée, à la demande.
    pub async fn inclusion_dossier(&self, id: uuid::Uuid) -> Result<DossierDto, ApiError> {
        self.appel(Methode::Get, &format!("/inclusion/dossiers/{id}"), None)
            .await
    }

    /// `POST /inclusion/dossiers` (201) : 409 si un dossier est déjà ouvert sur cette piste. Pas d'`Idempotency-Key`.
    pub async fn inclusion_ouvrir_dossier(
        &self,
        o: &OuvrirDossierDto,
    ) -> Result<DossierDto, ApiError> {
        let corps = serde_json::to_value(o).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Post, "/inclusion/dossiers", Some(corps))
            .await
    }

    /// `POST /inclusion/dossiers/{id}/redaction` : PPRE ou MDPH en préparation passent à la rédaction.
    pub async fn inclusion_dossier_redaction(
        &self,
        id: uuid::Uuid,
    ) -> Result<DossierDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/inclusion/dossiers/{id}/redaction"),
            None,
        )
        .await
    }

    /// `POST /inclusion/dossiers/{id}/avis` : demande l'avis du médecin (PAP seulement).
    pub async fn inclusion_demander_avis(&self, id: uuid::Uuid) -> Result<DossierDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/inclusion/dossiers/{id}/avis"),
            None,
        )
        .await
    }

    /// `POST /inclusion/dossiers/{id}/cloture` : les mesures cessent à la date de clôture.
    pub async fn inclusion_clore_dossier(
        &self,
        id: uuid::Uuid,
        motif: &str,
    ) -> Result<DossierDto, ApiError> {
        let corps = serde_json::to_value(ClorerDossierDto {
            motif: motif.to_string(),
        })
        .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/dossiers/{id}/cloture"),
            Some(corps),
        )
        .await
    }

    /// `POST /inclusion/dossiers/{id}/versions` (201) : crée une version (1 à 30 mesures du catalogue, sans doublon).
    pub async fn inclusion_creer_version(
        &self,
        dossier: uuid::Uuid,
        codes: Vec<String>,
    ) -> Result<VersionDto, ApiError> {
        let corps = serde_json::to_value(CreerVersionDto { codes })
            .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/dossiers/{dossier}/versions"),
            Some(corps),
        )
        .await
    }

    /// `POST /inclusion/dossiers/{id}/reconduction` (201) : nouvelle version à partir de celle en vigueur.
    pub async fn inclusion_reconduire(&self, dossier: uuid::Uuid) -> Result<VersionDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/inclusion/dossiers/{dossier}/reconduction"),
            None,
        )
        .await
    }

    /// `GET /inclusion/versions/{id}` : contenu, signatures, empreinte ; lecture tracée, à la demande.
    pub async fn inclusion_version(&self, id: uuid::Uuid) -> Result<VersionDto, ApiError> {
        self.appel(Methode::Get, &format!("/inclusion/versions/{id}"), None)
            .await
    }

    /// `POST /inclusion/versions/{id}/soumission` : la version passe en signature.
    pub async fn inclusion_soumettre_version(
        &self,
        id: uuid::Uuid,
    ) -> Result<VersionDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/inclusion/versions/{id}/soumission"),
            None,
        )
        .await
    }

    /// `POST /inclusion/versions/{id}/abandon`.
    pub async fn inclusion_abandonner_version(
        &self,
        id: uuid::Uuid,
    ) -> Result<VersionDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/inclusion/versions/{id}/abandon"),
            None,
        )
        .await
    }

    /// `POST /inclusion/versions/{id}/signature` : 409 si la version a changé depuis la lecture (relire avant de signer).
    pub async fn inclusion_signer_version(
        &self,
        id: uuid::Uuid,
        partie: &str,
        empreinte: &str,
    ) -> Result<VersionDto, ApiError> {
        let corps = serde_json::to_value(SignerVersionDto {
            partie: partie.to_string(),
            empreinte: empreinte.to_string(),
        })
        .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/versions/{id}/signature"),
            Some(corps),
        )
        .await
    }

    /// `GET /inclusion/a-signer` : versions que je dois signer (direction, titulaire d'un élève mineur, élève majeur).
    pub async fn inclusion_a_signer(&self) -> Result<Vec<VersionDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/a-signer", None).await
    }

    /// `GET /inclusion/journal` : les 200 derniers accès (gestion seule) ; lire le journal est lui-même tracé.
    pub async fn inclusion_journal(&self) -> Result<Vec<LigneJournalDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/journal?limite=200", None)
            .await
    }

    /// `GET /inclusion/invites` : intervenants invités (gestion seule).
    pub async fn inclusion_invites(&self) -> Result<Vec<InviteDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/invites", None).await
    }

    /// `POST /inclusion/invites/{id}/revocation` (204).
    pub async fn inclusion_revoquer_invite(&self, id: uuid::Uuid) -> Result<(), ApiError> {
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/invites/{id}/revocation"),
            None,
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/avis-a-rendre` : demandes d'avis en attente (médecin du cercle de soin) ; lecture tracée.
    pub async fn inclusion_avis_a_rendre(&self) -> Result<Vec<AvisARendreDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/avis-a-rendre", None)
            .await
    }

    /// `POST /inclusion/dossiers/{id}/avis/reponse` (204) : `favorable` ou `defavorable`, définitif.
    pub async fn inclusion_rendre_avis(
        &self,
        dossier: uuid::Uuid,
        sens: &str,
    ) -> Result<(), ApiError> {
        let corps = serde_json::json!({ "sens": sens });
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/dossiers/{dossier}/avis/reponse"),
            Some(corps),
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/personnes-invitables?q=` : comptes qu'on peut inviter (2 à 60 caractères, 20 résultats) ; tracée.
    pub async fn inclusion_personnes_invitables(
        &self,
        q: &str,
    ) -> Result<Vec<PersonneInvitableDto>, ApiError> {
        let q: String = q.trim().chars().take(60).collect();
        let encode: String = q
            .bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() {
                    (b as char).to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect();
        self.appel(
            Methode::Get,
            &format!("/inclusion/personnes-invitables?q={encode}"),
            None,
        )
        .await
    }

    /// `POST /inclusion/invites` (201) : 409 si la personne a déjà une invitation en cours. Pas d'`Idempotency-Key`.
    pub async fn inclusion_inviter(
        &self,
        n: &NouvelleInvitationDto,
    ) -> Result<InviteDto, ApiError> {
        let corps = serde_json::to_value(n).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Post, "/inclusion/invites", Some(corps))
            .await
    }

    /// `POST /inclusion/besoins` (201) : signale un besoin ; 409 au-delà de 20 besoins en attente. Pas d'`Idempotency-Key`.
    pub async fn inclusion_signaler_besoin(
        &self,
        eleve: uuid::Uuid,
        texte: &str,
    ) -> Result<(), ApiError> {
        let corps = serde_json::to_value(NouveauBesoinDto {
            eleve_id: eleve,
            texte: texte.to_string(),
        })
        .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel::<serde_json::Value>(Methode::Post, "/inclusion/besoins", Some(corps))
            .await
            .map(|_| ())
    }
}
