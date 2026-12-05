//! Inclusion (socle 35) : routes `/inclusion/…` d'`ent-api`, inchangées ; types d'`ent-types::inclusion`.

use ent_types::inclusion::{
    AFaireExamenDto, AccordeExamenDto, AjouterConvoqueDto, AnnulerReunionDto, AvisARendreDto,
    BesoinDto, BilanARedigerDto, BilanCollectifDto, BilanDemandeDto, BilansReunionDto,
    CandidatExamenDto, CelluleStatDto, ClorerDossierDto, CollectifDto, CompteRenduAjouteDto,
    CompteRenduReunionDto, ConformiteEleveDto, ConvocableDto, CoordonnateurDto, CreerVersionDto,
    DecisionDemandeExamenDto, DemandeExamenDto, DemanderBilansDto, DesignerReferentDto,
    DesignerTuteurDto, DonnerRetourDto, DossierDto, EcheanceUpe2aDto, EleveAmenageDto,
    EntreeCollectifDto, IdCreeDto, InclusionPlanifieeDto, InviteDto, LiaisonDto, LigneJournalDto,
    MaConvocationDto, MaMesureDto, MembreCollectifDto, MesAccesInclusionDto, ModeleTraduitDto,
    ModifierParametresInclusionDto, MonAccompagneDto, MonCollectifDto, MonTutoratDto, MonTutoreDto,
    NoteAccompagnementDto, NouveauBesoinDto, NouveauBilanCollectifDto, NouveauBilanDto,
    NouveauCollectifDto, NouveauCompteRenduDto, NouveauModeleTraduitDto, NouveauPositionnementDto,
    NouvelleInclusionDto, NouvelleInvitationDto, NouvelleNoteAccompagnementDto,
    NouvelleRencontreDto, NouvelleSessionExamenDto, OuvrirDossierDto, ParametresInclusionDto,
    PersonneInvitableDto, PlanifierReunionDto, PositionnementDto, PreparerDemandeExamenDto,
    ProposerLiaisonDto, RecevoirLiaisonDto, ReferentInclusionDto, RencontreDto, ReponseLiaisonDto,
    ReporterReunionDto, ReunionDto, SessionCreeeDto, SessionExamenDto, SignerDemandeExamenDto,
    SignerVersionDto, SortieCollectifDto, TableauCycleDto, TenirReunionDto, TransmettreLiaisonDto,
    TutoratDto, VersionDto,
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

    // ── Réunions et bilans (W4) : aucune réponse en cache, pas d'`Idempotency-Key` ──

    /// `GET /inclusion/reunions?eleve=` : historique d'un élève (gestion seule).
    pub async fn inclusion_reunions(&self, eleve: uuid::Uuid) -> Result<Vec<ReunionDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/reunions?eleve={eleve}"),
            None,
        )
        .await
    }

    /// `POST /inclusion/reunions` (201).
    pub async fn inclusion_planifier_reunion(
        &self,
        p: &PlanifierReunionDto,
    ) -> Result<ReunionDto, ApiError> {
        let corps = serde_json::to_value(p).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Post, "/inclusion/reunions", Some(corps))
            .await
    }

    /// `POST /inclusion/reunions/{id}/report` (cinq reports au plus).
    pub async fn inclusion_reporter_reunion(
        &self,
        id: uuid::Uuid,
        r: &ReporterReunionDto,
    ) -> Result<ReunionDto, ApiError> {
        let corps = serde_json::to_value(r).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/reunions/{id}/report"),
            Some(corps),
        )
        .await
    }

    /// `POST /inclusion/reunions/{id}/annulation` (204).
    pub async fn inclusion_annuler_reunion(
        &self,
        id: uuid::Uuid,
        motif: &str,
    ) -> Result<(), ApiError> {
        let corps = serde_json::to_value(AnnulerReunionDto {
            motif: motif.to_string(),
        })
        .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/reunions/{id}/annulation"),
            Some(corps),
        )
        .await
        .map(|_| ())
    }

    /// `POST /inclusion/reunions/{id}/convoques`.
    pub async fn inclusion_convoquer(
        &self,
        id: uuid::Uuid,
        c: &AjouterConvoqueDto,
    ) -> Result<ReunionDto, ApiError> {
        let corps = serde_json::to_value(c).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/reunions/{id}/convoques"),
            Some(corps),
        )
        .await
    }

    /// `GET /inclusion/reunions/{id}/convocables` : comptes famille et élève encore convocables.
    pub async fn inclusion_convocables(
        &self,
        id: uuid::Uuid,
    ) -> Result<Vec<ConvocableDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/reunions/{id}/convocables"),
            None,
        )
        .await
    }

    /// `DELETE /inclusion/reunions/{id}/convoques/{participant}` (204).
    pub async fn inclusion_deconvoquer(
        &self,
        id: uuid::Uuid,
        participant: uuid::Uuid,
    ) -> Result<(), ApiError> {
        self.appel::<serde_json::Value>(
            Methode::Delete,
            &format!("/inclusion/reunions/{id}/convoques/{participant}"),
            None,
        )
        .await
        .map(|_| ())
    }

    /// `POST /inclusion/reunions/{id}/tenue` : présences et relevé de décisions codé.
    pub async fn inclusion_tenir_reunion(
        &self,
        id: uuid::Uuid,
        t: &TenirReunionDto,
    ) -> Result<ReunionDto, ApiError> {
        let corps = serde_json::to_value(t).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/reunions/{id}/tenue"),
            Some(corps),
        )
        .await
    }

    /// `GET /inclusion/reunions/{id}/comptes-rendus` : lecture tracée, à la demande.
    pub async fn inclusion_comptes_rendus(
        &self,
        id: uuid::Uuid,
    ) -> Result<Vec<CompteRenduReunionDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/reunions/{id}/comptes-rendus"),
            None,
        )
        .await
    }

    /// `POST /inclusion/reunions/{id}/comptes-rendus` (201) : scellé, jamais modifié.
    pub async fn inclusion_ajouter_compte_rendu(
        &self,
        id: uuid::Uuid,
        texte: &str,
    ) -> Result<CompteRenduAjouteDto, ApiError> {
        let corps = serde_json::to_value(NouveauCompteRenduDto {
            texte: texte.to_string(),
        })
        .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/reunions/{id}/comptes-rendus"),
            Some(corps),
        )
        .await
    }

    /// `POST /inclusion/reunions/{id}/diffusion` (204) : une fois, le relevé codé devient lisible des convoqués.
    pub async fn inclusion_diffuser_reunion(&self, id: uuid::Uuid) -> Result<(), ApiError> {
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/reunions/{id}/diffusion"),
            None,
        )
        .await
        .map(|_| ())
    }

    /// `POST /inclusion/reunions/{id}/bilans/demande` (201) : ouvre, une fois, la collecte des bilans.
    pub async fn inclusion_demander_bilans(
        &self,
        id: uuid::Uuid,
        d: &DemanderBilansDto,
    ) -> Result<BilanDemandeDto, ApiError> {
        let corps = serde_json::to_value(d).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/reunions/{id}/bilans/demande"),
            Some(corps),
        )
        .await
    }

    /// `GET /inclusion/reunions/{id}/bilans` : lecture tracée, à la demande (gestion seule).
    pub async fn inclusion_bilans_reunion(
        &self,
        id: uuid::Uuid,
    ) -> Result<BilansReunionDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/reunions/{id}/bilans"),
            None,
        )
        .await
    }

    /// `POST /inclusion/reunions/{id}/bilans` (201) : mon bilan de matière, scellé, sans diagnostic.
    pub async fn inclusion_saisir_bilan(
        &self,
        id: uuid::Uuid,
        b: &NouveauBilanDto,
    ) -> Result<(), ApiError> {
        let corps = serde_json::to_value(b).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/reunions/{id}/bilans"),
            Some(corps),
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/mes-bilans-a-rediger`.
    pub async fn inclusion_mes_bilans(&self) -> Result<Vec<BilanARedigerDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/mes-bilans-a-rediger", None)
            .await
    }

    // ── Pilotage (W5a) : lectures seules, aucune mise en cache ──

    /// `GET /inclusion/pilotage/cycle` (gestion) : les échéances nominatives sont tracées ; charger une fois.
    pub async fn inclusion_pilotage_cycle(&self) -> Result<TableauCycleDto, ApiError> {
        self.appel(Methode::Get, "/inclusion/pilotage/cycle", None)
            .await
    }

    /// `GET /inclusion/pilotage/statistiques` (direction seule) : anonymes, cellules de moins de 5 masquées.
    pub async fn inclusion_pilotage_statistiques(&self) -> Result<Vec<CelluleStatDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/pilotage/statistiques", None)
            .await
    }

    /// `GET /inclusion/pilotage/conformite?eleve=` (gestion) : lecture tracée, sans contenu.
    pub async fn inclusion_pilotage_conformite(
        &self,
        eleve: uuid::Uuid,
    ) -> Result<ConformiteEleveDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/pilotage/conformite?eleve={eleve}"),
            None,
        )
        .await
    }

    // ── Aménagements d'examens (W5b) : aucune réponse en cache, pas d'`Idempotency-Key` ──

    /// `GET /inclusion/examens/sessions` (gestion) : campagnes (400 au plus).
    pub async fn inclusion_sessions_examen(&self) -> Result<Vec<SessionExamenDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/examens/sessions", None)
            .await
    }

    /// `POST /inclusion/examens/sessions` (201) : 409 si une campagne ouverte porte déjà ce libellé.
    pub async fn inclusion_creer_session_examen(
        &self,
        n: &NouvelleSessionExamenDto,
    ) -> Result<SessionCreeeDto, ApiError> {
        let corps = serde_json::to_value(n).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Post, "/inclusion/examens/sessions", Some(corps))
            .await
    }

    /// `POST /inclusion/examens/sessions/{id}/fermeture` (204) : 409 tant que des demandes ne sont pas décidées.
    pub async fn inclusion_fermer_session_examen(&self, id: uuid::Uuid) -> Result<(), ApiError> {
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/examens/sessions/{id}/fermeture"),
            None,
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/examens/sessions/{id}/candidats` : élèves avec aménagements d'examen et sans demande.
    pub async fn inclusion_candidats_examen(
        &self,
        id: uuid::Uuid,
    ) -> Result<Vec<CandidatExamenDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/examens/sessions/{id}/candidats"),
            None,
        )
        .await
    }

    /// `GET /inclusion/examens/sessions/{id}/demandes` (400 au plus, abandonnées exclues).
    pub async fn inclusion_demandes_examen(
        &self,
        id: uuid::Uuid,
    ) -> Result<Vec<DemandeExamenDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/examens/sessions/{id}/demandes"),
            None,
        )
        .await
    }

    /// `POST /inclusion/examens/sessions/{id}/demandes` (201) : pré-remplie des mesures en place ou reconduite.
    pub async fn inclusion_preparer_demande_examen(
        &self,
        session: uuid::Uuid,
        p: &PreparerDemandeExamenDto,
    ) -> Result<DemandeExamenDto, ApiError> {
        let corps = serde_json::to_value(p).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/examens/sessions/{session}/demandes"),
            Some(corps),
        )
        .await
    }

    /// `GET /inclusion/examens/sessions/{id}/accordes` : le port vers le socle 38, demandes décidées seulement.
    pub async fn inclusion_accordes_examen(
        &self,
        id: uuid::Uuid,
    ) -> Result<Vec<AccordeExamenDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/examens/sessions/{id}/accordes"),
            None,
        )
        .await
    }

    /// `GET /inclusion/examens/a-faire` : campagnes à 15 jours ou moins de leur date limite.
    pub async fn inclusion_examens_a_faire(&self) -> Result<Vec<AFaireExamenDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/examens/a-faire", None)
            .await
    }

    /// `POST /inclusion/examens/demandes/{id}/abandon` (204) : demande préparée ou signée seulement.
    pub async fn inclusion_abandonner_demande_examen(
        &self,
        id: uuid::Uuid,
    ) -> Result<(), ApiError> {
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/examens/demandes/{id}/abandon"),
            None,
        )
        .await
        .map(|_| ())
    }

    /// `POST /inclusion/examens/demandes/{id}/depot` : marque « déposée » sur la plateforme académique.
    pub async fn inclusion_deposer_demande_examen(
        &self,
        id: uuid::Uuid,
    ) -> Result<DemandeExamenDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/inclusion/examens/demandes/{id}/depot"),
            None,
        )
        .await
    }

    /// `POST /inclusion/examens/demandes/{id}/decision` : une réponse par mesure demandée.
    pub async fn inclusion_decider_demande_examen(
        &self,
        id: uuid::Uuid,
        d: &DecisionDemandeExamenDto,
    ) -> Result<DemandeExamenDto, ApiError> {
        let corps = serde_json::to_value(d).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/examens/demandes/{id}/decision"),
            Some(corps),
        )
        .await
    }

    /// `POST /inclusion/examens/demandes/{id}/signature` : titulaire (mineur) ou élève (majeur), sur l'empreinte lue.
    pub async fn inclusion_signer_demande_examen(
        &self,
        id: uuid::Uuid,
        s: &SignerDemandeExamenDto,
    ) -> Result<DemandeExamenDto, ApiError> {
        let corps = serde_json::to_value(s).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/examens/demandes/{id}/signature"),
            Some(corps),
        )
        .await
    }

    /// `GET /inclusion/mes-demandes-examen?eleve=` : demandes d'un élève, pour sa famille ou lui-même.
    pub async fn inclusion_mes_demandes_examen(
        &self,
        eleve: uuid::Uuid,
    ) -> Result<Vec<DemandeExamenDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/mes-demandes-examen?eleve={eleve}"),
            None,
        )
        .await
    }

    // ── Dossiers de liaison (W5c) : aucune réponse en cache, pas d'`Idempotency-Key` ──

    /// `GET /inclusion/liaisons` (gestion) : 300 au plus ; lecture tracée, charger une fois.
    pub async fn inclusion_liaisons(&self) -> Result<Vec<LiaisonDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/liaisons", None).await
    }

    /// `POST /inclusion/liaisons` (201) : dossier de départ, mesures en vigueur figées par une empreinte.
    pub async fn inclusion_proposer_liaison(
        &self,
        p: &ProposerLiaisonDto,
    ) -> Result<LiaisonDto, ApiError> {
        let corps = serde_json::to_value(p).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Post, "/inclusion/liaisons", Some(corps))
            .await
    }

    /// `POST /inclusion/liaisons/arrivee` (201) : ce qu'un autre établissement transmet.
    pub async fn inclusion_recevoir_liaison(
        &self,
        r: &RecevoirLiaisonDto,
    ) -> Result<LiaisonDto, ApiError> {
        let corps = serde_json::to_value(r).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Post, "/inclusion/liaisons/arrivee", Some(corps))
            .await
    }

    /// `POST /inclusion/liaisons/{id}/reponse` : accord ou opposition de la famille (ou de l'élève majeur).
    pub async fn inclusion_repondre_liaison(
        &self,
        id: uuid::Uuid,
        r: &ReponseLiaisonDto,
    ) -> Result<LiaisonDto, ApiError> {
        let corps = serde_json::to_value(r).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/liaisons/{id}/reponse"),
            Some(corps),
        )
        .await
    }

    /// `POST /inclusion/liaisons/{id}/transmission` : seulement avec un accord et sans opposition.
    pub async fn inclusion_transmettre_liaison(
        &self,
        id: uuid::Uuid,
        t: &TransmettreLiaisonDto,
    ) -> Result<LiaisonDto, ApiError> {
        let corps = serde_json::to_value(t).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/liaisons/{id}/transmission"),
            Some(corps),
        )
        .await
    }

    /// `POST /inclusion/liaisons/{id}/relecture` : les mesures reçues deviennent des aménagements saisis.
    pub async fn inclusion_relire_liaison(&self, id: uuid::Uuid) -> Result<LiaisonDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/inclusion/liaisons/{id}/relecture"),
            None,
        )
        .await
    }

    /// `POST /inclusion/liaisons/{id}/abandon` (204).
    pub async fn inclusion_abandonner_liaison(&self, id: uuid::Uuid) -> Result<(), ApiError> {
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/liaisons/{id}/abandon"),
            None,
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/mes-liaisons?eleve=` : dossiers d'un élève, pour sa famille ou lui-même (lecture tracée).
    pub async fn inclusion_mes_liaisons(
        &self,
        eleve: uuid::Uuid,
    ) -> Result<Vec<LiaisonDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/mes-liaisons?eleve={eleve}"),
            None,
        )
        .await
    }

    // ── Tutorat (W5d) : aucune réponse en cache, pas d'`Idempotency-Key` ──

    /// `GET /inclusion/tutorats?eleve=` : tutorats d'un élève (gestion, lecture tracée).
    pub async fn inclusion_tutorats(&self, eleve: uuid::Uuid) -> Result<Vec<TutoratDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/tutorats?eleve={eleve}"),
            None,
        )
        .await
    }

    /// `POST /inclusion/tutorats` (201) : 409 si ce tuteur suit déjà cet élève.
    pub async fn inclusion_designer_tuteur(
        &self,
        d: &DesignerTuteurDto,
    ) -> Result<IdCreeDto, ApiError> {
        let corps = serde_json::to_value(d).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Post, "/inclusion/tutorats", Some(corps))
            .await
    }

    /// `GET /inclusion/tutorats/{id}/rencontres` : à la demande (lecture tracée).
    pub async fn inclusion_rencontres_tutorat(
        &self,
        id: uuid::Uuid,
    ) -> Result<Vec<RencontreDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/tutorats/{id}/rencontres"),
            None,
        )
        .await
    }

    /// `POST /inclusion/tutorats/{id}/rencontres` (201) : ajout seul, un tuteur pair n'écrit pas.
    pub async fn inclusion_noter_rencontre(
        &self,
        id: uuid::Uuid,
        n: &NouvelleRencontreDto,
    ) -> Result<IdCreeDto, ApiError> {
        let corps = serde_json::to_value(n).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/tutorats/{id}/rencontres"),
            Some(corps),
        )
        .await
    }

    /// `POST /inclusion/tutorats/{id}/cloture` (204) : une seule fois.
    pub async fn inclusion_clore_tutorat(&self, id: uuid::Uuid) -> Result<(), ApiError> {
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/tutorats/{id}/cloture"),
            None,
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/mes-tutores` : les élèves que je tutore (tuteur adulte).
    pub async fn inclusion_mes_tutores(&self) -> Result<Vec<MonTutoreDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/mes-tutores", None)
            .await
    }

    /// `GET /inclusion/mon-tutorat?eleve=` : vue de la famille ou de l'élève.
    pub async fn inclusion_mon_tutorat(
        &self,
        eleve: uuid::Uuid,
    ) -> Result<Vec<MonTutoratDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/mon-tutorat?eleve={eleve}"),
            None,
        )
        .await
    }

    // ── Dispositifs collectifs (W5e) : aucune réponse en cache, pas d'`Idempotency-Key` ──

    /// `GET /inclusion/collectifs` : dispositifs (gestion ; le coordonnateur voit les siens).
    pub async fn inclusion_collectifs(&self) -> Result<Vec<CollectifDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/collectifs", None)
            .await
    }

    /// `POST /inclusion/collectifs` (201) : 409 si un dispositif de cette nature porte déjà ce libellé.
    pub async fn inclusion_creer_collectif(
        &self,
        n: &NouveauCollectifDto,
    ) -> Result<IdCreeDto, ApiError> {
        let corps = serde_json::to_value(n).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Post, "/inclusion/collectifs", Some(corps))
            .await
    }

    /// `PUT /inclusion/collectifs/{id}/coordonnateur` (204) : un agent avec compte, ou aucun.
    pub async fn inclusion_coordonnateur_collectif(
        &self,
        id: uuid::Uuid,
        agent: Option<uuid::Uuid>,
    ) -> Result<(), ApiError> {
        let corps = serde_json::to_value(CoordonnateurDto { agent_id: agent })
            .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel::<serde_json::Value>(
            Methode::Put,
            &format!("/inclusion/collectifs/{id}/coordonnateur"),
            Some(corps),
        )
        .await
        .map(|_| ())
    }

    /// `POST /inclusion/collectifs/{id}/fermeture` (204) : 409 tant qu'un élève y est.
    pub async fn inclusion_fermer_collectif(&self, id: uuid::Uuid) -> Result<(), ApiError> {
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/collectifs/{id}/fermeture"),
            None,
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/collectifs/{id}/eleves` : membres (400 au plus), lecture tracée, à la demande.
    pub async fn inclusion_membres_collectif(
        &self,
        id: uuid::Uuid,
    ) -> Result<Vec<MembreCollectifDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/collectifs/{id}/eleves"),
            None,
        )
        .await
    }

    /// `POST /inclusion/collectifs/{id}/eleves` (201) : un seul dispositif de chaque nature à la fois.
    pub async fn inclusion_entrer_collectif(
        &self,
        id: uuid::Uuid,
        eleve: uuid::Uuid,
    ) -> Result<IdCreeDto, ApiError> {
        let corps = serde_json::to_value(EntreeCollectifDto { eleve_id: eleve })
            .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/collectifs/{id}/eleves"),
            Some(corps),
        )
        .await
    }

    /// `POST /inclusion/collectif-eleves/{membre}/sortie` (204) : met fin aux inclusions ; bilan facultatif, scellé.
    pub async fn inclusion_sortir_collectif(
        &self,
        membre: uuid::Uuid,
        bilan: Option<String>,
    ) -> Result<(), ApiError> {
        let corps = serde_json::to_value(SortieCollectifDto { bilan })
            .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/collectif-eleves/{membre}/sortie"),
            Some(corps),
        )
        .await
        .map(|_| ())
    }

    /// `POST /inclusion/collectif-eleves/{membre}/inclusions` (201) : une inclusion par matière à la fois.
    pub async fn inclusion_planifier_inclusion(
        &self,
        membre: uuid::Uuid,
        n: &NouvelleInclusionDto,
    ) -> Result<InclusionPlanifieeDto, ApiError> {
        let corps = serde_json::to_value(n).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/collectif-eleves/{membre}/inclusions"),
            Some(corps),
        )
        .await
    }

    /// `POST /inclusion/inclusions/{id}/fin` (204).
    pub async fn inclusion_fin_inclusion(&self, id: uuid::Uuid) -> Result<(), ApiError> {
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/inclusions/{id}/fin"),
            None,
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/collectif-eleves/{membre}/bilans` : à la demande (lecture tracée).
    pub async fn inclusion_bilans_collectif(
        &self,
        membre: uuid::Uuid,
    ) -> Result<Vec<BilanCollectifDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/collectif-eleves/{membre}/bilans"),
            None,
        )
        .await
    }

    /// `POST /inclusion/collectif-eleves/{membre}/bilans` (201) : scellé, un par période.
    pub async fn inclusion_ajouter_bilan_collectif(
        &self,
        membre: uuid::Uuid,
        b: &NouveauBilanCollectifDto,
    ) -> Result<IdCreeDto, ApiError> {
        let corps = serde_json::to_value(b).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/collectif-eleves/{membre}/bilans"),
            Some(corps),
        )
        .await
    }

    /// `GET /inclusion/collectif-eleves/{membre}/positionnements` (UPE2A) : à la demande.
    pub async fn inclusion_positionnements(
        &self,
        membre: uuid::Uuid,
    ) -> Result<Vec<PositionnementDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/collectif-eleves/{membre}/positionnements"),
            None,
        )
        .await
    }

    /// `POST /inclusion/collectif-eleves/{membre}/positionnements` (201) : ajout seul.
    pub async fn inclusion_positionner(
        &self,
        membre: uuid::Uuid,
        p: &NouveauPositionnementDto,
    ) -> Result<(), ApiError> {
        let corps = serde_json::to_value(p).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/collectif-eleves/{membre}/positionnements"),
            Some(corps),
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/upe2a/echeances?jours=` (0 à 366) : élèves dont la durée d'accueil arrive à échéance.
    pub async fn inclusion_echeances_upe2a(
        &self,
        jours: i64,
    ) -> Result<Vec<EcheanceUpe2aDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/upe2a/echeances?jours={jours}"),
            None,
        )
        .await
    }

    /// `GET /inclusion/mon-collectif?eleve=` : vue de la famille ou de l'élève.
    pub async fn inclusion_mon_collectif(
        &self,
        eleve: uuid::Uuid,
    ) -> Result<Vec<MonCollectifDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/mon-collectif?eleve={eleve}"),
            None,
        )
        .await
    }
}

// ── PPRE : objectifs et bilans (IN7a) ──

use ent_types::inclusion::{BilanObjectifPpreDto, NouvelObjectifPpreDto, OuvrirPpreDto, PpreDto};

impl ApiClient {
    /// `POST /inclusion/ppre` (201) : ouvre le PPRE d'un élève ; 409 s'il en a déjà un d'ouvert.
    pub async fn inclusion_ouvrir_ppre(&self, o: &OuvrirPpreDto) -> Result<IdCreeDto, ApiError> {
        let corps = serde_json::to_value(o).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Post, "/inclusion/ppre", Some(corps))
            .await
    }

    /// `GET /inclusion/ppre/{dossier}/objectifs` : lecture tracée, à la demande.
    pub async fn inclusion_objectifs_ppre(&self, dossier: uuid::Uuid) -> Result<PpreDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/ppre/{dossier}/objectifs"),
            None,
        )
        .await
    }

    /// `POST /inclusion/ppre/{dossier}/objectifs` (201).
    pub async fn inclusion_ajouter_objectif_ppre(
        &self,
        dossier: uuid::Uuid,
        n: &NouvelObjectifPpreDto,
    ) -> Result<IdCreeDto, ApiError> {
        let corps = serde_json::to_value(n).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/inclusion/ppre/{dossier}/objectifs"),
            Some(corps),
        )
        .await
    }

    /// `DELETE /inclusion/ppre/objectifs/{id}` (204) : retire un objectif sans bilan (erreur de saisie).
    pub async fn inclusion_retirer_objectif_ppre(&self, id: uuid::Uuid) -> Result<(), ApiError> {
        self.appel::<serde_json::Value>(
            Methode::Delete,
            &format!("/inclusion/ppre/objectifs/{id}"),
            None,
        )
        .await
        .map(|_| ())
    }

    /// `POST /inclusion/ppre/objectifs/{id}/bilan` (204) : un seul bilan par objectif.
    pub async fn inclusion_bilan_objectif_ppre(
        &self,
        id: uuid::Uuid,
        b: &BilanObjectifPpreDto,
    ) -> Result<(), ApiError> {
        let corps = serde_json::to_value(b).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/ppre/objectifs/{id}/bilan"),
            Some(corps),
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/mon-ppre?eleve=` : le PPRE de l'élève vu de sa famille ou de lui-même (objectifs non retirés).
    pub async fn inclusion_mon_ppre(&self, eleve: uuid::Uuid) -> Result<Vec<PpreDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/inclusion/mon-ppre?eleve={eleve}"),
            None,
        )
        .await
    }
}

// ── Application des mesures (IN3b) ──

use ent_types::inclusion::{
    AccuserLectureDto, MesureServieDto as MesureServieApi, MonSignalementDto, NoterApplicationDto,
    SignalementDto, SignalerNonApplicationDto, SyntheseApplicationDto, TraiterSignalementDto,
    VersionSansLectureDto,
};

impl ApiClient {
    /// `POST /inclusion/mesures/lecture` : accuse lecture des mesures en vigueur d'un élève ; renvoie les mesures lues.
    pub async fn inclusion_accuser_lecture(
        &self,
        eleve: uuid::Uuid,
    ) -> Result<Vec<MesureServieApi>, ApiError> {
        let corps = serde_json::to_value(AccuserLectureDto { eleve_id: eleve })
            .map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(Methode::Post, "/inclusion/mesures/lecture", Some(corps))
            .await
    }

    /// `POST /inclusion/mesures/application` (204) : une note par mesure, élève et jour (409 sinon).
    pub async fn inclusion_noter_application(
        &self,
        n: &NoterApplicationDto,
    ) -> Result<(), ApiError> {
        let corps = serde_json::to_value(n).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel::<serde_json::Value>(
            Methode::Post,
            "/inclusion/mesures/application",
            Some(corps),
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/mesures/non-lues` : versions en vigueur sans aucune lecture (gestion).
    pub async fn inclusion_mesures_non_lues(&self) -> Result<Vec<VersionSansLectureDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/mesures/non-lues", None)
            .await
    }

    /// `GET /inclusion/mesures/application/synthese` : appliquées et impossibles par élève et mesure.
    pub async fn inclusion_synthese_application(
        &self,
    ) -> Result<Vec<SyntheseApplicationDto>, ApiError> {
        self.appel(
            Methode::Get,
            "/inclusion/mesures/application/synthese",
            None,
        )
        .await
    }

    /// `GET /inclusion/mesures/signalements` : signalements en attente (gestion) ; jamais de nom de professeur.
    pub async fn inclusion_signalements(&self) -> Result<Vec<SignalementDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/mesures/signalements", None)
            .await
    }

    /// `POST /inclusion/mesures/signalements` (201) : la famille ou l'élève signale une mesure non appliquée.
    pub async fn inclusion_signaler_non_application(
        &self,
        s: &SignalerNonApplicationDto,
    ) -> Result<IdCreeDto, ApiError> {
        let corps = serde_json::to_value(s).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            "/inclusion/mesures/signalements",
            Some(corps),
        )
        .await
    }

    /// `POST /inclusion/mesures/signalements/{id}/reponse` (204) : `corrigee`, `expliquee` ou `sans_suite`.
    pub async fn inclusion_traiter_signalement(
        &self,
        id: uuid::Uuid,
        t: &TraiterSignalementDto,
    ) -> Result<(), ApiError> {
        let corps = serde_json::to_value(t).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel::<serde_json::Value>(
            Methode::Post,
            &format!("/inclusion/mesures/signalements/{id}/reponse"),
            Some(corps),
        )
        .await
        .map(|_| ())
    }

    /// `GET /inclusion/mesures/mes-signalements` : mes signalements et les réponses codées.
    pub async fn inclusion_mes_signalements(&self) -> Result<Vec<MonSignalementDto>, ApiError> {
        self.appel(Methode::Get, "/inclusion/mesures/mes-signalements", None)
            .await
    }
}
