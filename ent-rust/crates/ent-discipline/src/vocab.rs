//! Vocabulaire fixé du socle 13 (`13_DISCIPLINE.md` §7.1, §25) : listes fermées, codées en base par des `CHECK`.
//! Chaque valeur a un code stable (celui de la base et de l'API) et un libellé neutre pour les écrans.

use serde::{Deserialize, Serialize};

/// Déclare une énumération à codes : `code()`, `parse()`, `TOUS`, sérialisation par le code.
macro_rules! liste_fermee {
    ($(#[$m:meta])* $nom:ident { $($(#[$vm:meta])* $var:ident => $code:literal, $lib:literal;)+ }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $nom { $($(#[$vm])* $var,)+ }

        impl $nom {
            pub const TOUS: &'static [$nom] = &[$($nom::$var,)+];
            pub fn code(self) -> &'static str { match self { $($nom::$var => $code,)+ } }
            pub fn libelle(self) -> &'static str { match self { $($nom::$var => $lib,)+ } }
            pub fn parse(s: &str) -> Option<Self> { match s { $($code => Some($nom::$var),)+ _ => None } }
        }
    };
}

liste_fermee! {
    /// Rôle d'une personne dans un incident (§7.1). Un rôle se **clôt**, il ne s'efface pas (DIS-124).
    RoleImplique {
        AuteurPresume => "auteur_presume", "Auteur présumé";
        Victime => "victime", "Victime";
        Temoin => "temoin", "Témoin";
        Signalant => "signalant", "Signalant";
        /// Rôle non qualifié (« impliqué »).
        Implique => "implique", "Impliqué";
    }
}

impl RoleImplique {
    /// Un élève qui a ce rôle a **sa** suite à décider (R-DS1). Le témoin et le signalant n'en ont pas par défaut.
    pub fn attend_une_suite(self) -> bool {
        matches!(self, Self::AuteurPresume | Self::Victime | Self::Implique)
    }

    /// Le fait entre dans la chronologie de l'élève et dans la vue de sa famille. Jamais pour un témoin ni un
    /// signalant : sa famille n'apprend pas par l'ENT qu'il a témoigné (protection du témoin, §12.4).
    pub fn visible_dans_le_dossier(self) -> bool {
        self.attend_une_suite()
    }
}

liste_fermee! {
    /// Lieu du fait (§25 `ent_dis_incident.lieu_type`).
    LieuType {
        Salle => "salle", "Salle de cours";
        Cour => "cour", "Cour";
        Couloir => "couloir", "Couloir";
        Cantine => "cantine", "Restauration";
        Internat => "internat", "Internat";
        Sortie => "sortie", "Sortie ou voyage";
        Transport => "transport", "Transport";
        Abords => "abords", "Abords de l'établissement";
        EnLigne => "en_ligne", "En ligne";
        Stage => "stage", "Stage";
        Autre => "autre", "Autre lieu";
    }
}

liste_fermee! {
    /// Précision de l'heure du fait (un fait rapporté le lendemain n'a souvent qu'une demi-journée).
    Precision {
        Minute => "minute", "à la minute";
        Heure => "heure", "à l'heure près";
        DemiJournee => "demi_journee", "dans la demi-journée";
        Jour => "jour", "dans la journée";
    }
}

liste_fermee! {
    /// Gravité déclarée. `immediate` prévient la direction (DIS-135).
    Gravite {
        Ordinaire => "ordinaire", "Ordinaire";
        Importante => "importante", "Importante";
        Immediate => "immediate", "Immédiate (direction prévenue)";
    }
}

liste_fermee! {
    /// État d'un incident (§25). `fusionne` : déclaré en double, rattaché à un autre (DIS-133).
    EtatIncident {
        Declare => "declare", "Déclaré";
        PrisEnCharge => "pris_en_charge", "Pris en charge";
        Clos => "clos", "Clos";
        ClasseSansSuite => "classe_sans_suite", "Classé sans suite";
        Fusionne => "fusionne", "Rattaché à un autre incident";
    }
}

impl EtatIncident {
    /// L'incident est encore dans la file de traitement de la vie scolaire.
    pub fn ouvert(self) -> bool {
        matches!(self, Self::Declare | Self::PrisEnCharge)
    }
}

liste_fermee! {
    /// Suite décidée pour **un** élève impliqué (DIS-129, R-DS1).
    NatureSuite {
        Aucune => "aucune", "Aucune suite";
        Observation => "observation", "Observation";
        Entretien => "entretien", "Entretien";
        Mesure => "mesure", "Mesure éducative";
        Punition => "punition", "Punition";
        Commission => "commission", "Commission éducative";
        DemandeProcedure => "demande_procedure", "Demande de procédure à la direction";
        Procedure => "procedure", "Procédure disciplinaire";
        Protection => "protection", "Mesure de protection";
        Transmission => "transmission", "Transmission";
    }
}

impl NatureSuite {
    /// Une suite disciplinaire ne vise que l'auteur présumé (ou l'impliqué) ; une victime reçoit protection ou
    /// accompagnement, jamais une punition (§8.2).
    pub fn admise_pour(self, role: RoleImplique) -> bool {
        match role {
            RoleImplique::AuteurPresume | RoleImplique::Implique => {
                !matches!(self, Self::Protection)
            }
            RoleImplique::Victime => matches!(
                self,
                Self::Aucune
                    | Self::Entretien
                    | Self::Mesure
                    | Self::Protection
                    | Self::Transmission
            ),
            RoleImplique::Temoin | RoleImplique::Signalant => {
                matches!(self, Self::Aucune | Self::Entretien | Self::Protection)
            }
        }
    }

    /// Engagement ou demande de procédure : décision de la direction seule.
    pub fn reservee_direction(self) -> bool {
        matches!(self, Self::Procedure)
    }

    /// Le mot rendu au **déclarant** (R-DS21) : l'état du traitement en un mot, jamais le détail d'une procédure.
    pub fn mot_declarant(self) -> &'static str {
        match self {
            Self::Aucune => "sans suite",
            Self::Observation | Self::Entretien => "entretien ou observation",
            Self::Mesure | Self::Commission | Self::Protection => "mesure éducative",
            Self::Punition => "punition",
            Self::DemandeProcedure | Self::Procedure => "suite donnée par la direction",
            Self::Transmission => "transmis",
        }
    }

    /// Le mot rendu à la **famille** de l'élève concerné (sa propre suite seulement).
    pub fn mot_famille(self) -> &'static str {
        match self {
            Self::Aucune => "Sans suite",
            Self::Observation => "Observation",
            Self::Entretien => "Entretien avec la vie scolaire",
            Self::Mesure | Self::Commission => "Mesure éducative",
            Self::Punition => "Punition",
            // La famille est informée de la procédure par l'information préalable, pas par l'incident.
            Self::DemandeProcedure | Self::Procedure => "Suite donnée par la direction",
            Self::Protection => "Mesure de protection",
            Self::Transmission => "Suivi par l'établissement",
        }
    }
}

liste_fermee! {
    /// Catégories ScolIA des faits (§25 `ent_dis_categorie_fait.code_scolia`). Codes fixes ; l'établissement règle
    /// les libellés, l'ordre et l'activation (DIS-101). Les drapeaux légaux sont **déduits** du code (R-DS11).
    CodeFait {
        Comportement => "comportement", "Comportement";
        ViolenceVerbalePersonnel => "violence_verbale_personnel", "Violence verbale envers un personnel";
        ViolenceVerbaleEleve => "violence_verbale_eleve", "Violence verbale envers un élève";
        ViolencePhysiquePersonnel => "violence_physique_personnel", "Violence physique envers un personnel";
        ViolencePhysiqueEleve => "violence_physique_eleve", "Violence physique envers un élève";
        ActeGrave => "acte_grave", "Acte grave";
        PrincipesRepublique => "principes_republique", "Atteinte aux principes de la République";
        Harcelement => "harcelement", "Harcèlement ou cyberharcèlement";
        Arme => "arme", "Port ou introduction d'une arme";
        AtteinteBiens => "atteinte_biens", "Atteinte aux biens";
        Vol => "vol", "Vol";
        Telephone => "telephone", "Usage du téléphone";
        Fraude => "fraude", "Fraude";
        Substances => "substances", "Substances";
        Intrusion => "intrusion", "Intrusion";
        Autre => "autre", "Autre";
    }
}

impl CodeFait {
    /// Engagement de la procédure **obligatoire** (R421-10 : violence verbale ou physique envers un personnel,
    /// acte grave, harcèlement ; §5, RG-11). La direction reçoit une tâche bloquante (lot D3) ; D1 la signale.
    pub fn engagement_obligatoire(self) -> bool {
        matches!(
            self,
            Self::ViolenceVerbalePersonnel
                | Self::ViolencePhysiquePersonnel
                | Self::ActeGrave
                | Self::Harcelement
                | Self::Arme
        )
    }

    /// Saisine du conseil de discipline obligatoire (violence physique envers un personnel, arme ; RG-12).
    pub fn saisine_conseil_obligatoire(self) -> bool {
        matches!(self, Self::ViolencePhysiquePersonnel | Self::Arme)
    }

    /// Gravité minimale imposée : une arme, une intrusion, une violence physique prévient la direction (DIS-135).
    pub fn impose_gravite_immediate(self) -> bool {
        matches!(
            self,
            Self::Arme
                | Self::Intrusion
                | Self::ViolencePhysiquePersonnel
                | Self::ViolencePhysiqueEleve
        )
    }
}

liste_fermee! {
    /// Nature d'une pièce jointe à un incident (document du socle 7, domaine disciplinaire).
    NaturePiece {
        Rapport => "rapport", "Rapport";
        Temoignage => "temoignage", "Témoignage";
        Capture => "capture", "Capture d'écran";
        Photo => "photo", "Photo";
        Autre => "autre", "Autre pièce";
    }
}

impl NaturePiece {
    /// Une capture d'écran est gelée dès son dépôt (preuve, DIS-125).
    pub fn gelee_au_depot(self) -> bool {
        matches!(self, Self::Capture)
    }
}

liste_fermee! {
    /// Profil de procédure de l'établissement (§7.1, DIS-100).
    CadreProcedure {
        Eple => "eple", "Établissement public (code de l'éducation)";
        PriveSousContrat => "prive_sous_contrat", "Privé sous contrat (règlement intérieur)";
        PriveHorsContrat => "prive_hors_contrat", "Privé hors contrat";
        PremierDegre => "premier_degre", "Premier degré";
    }
}

liste_fermee! {
    /// Origine d'une commande au journal du socle (R-DS30).
    Origine {
        Ecran => "ecran", "Écran";
        Mobile => "mobile", "Application mobile";
        Ia => "ia", "Brouillon de l'IA relu";
        Systeme => "systeme", "Système";
    }
}

liste_fermee! {
    /// Sens d'une observation (DIS-120).
    SensObservation {
        Positive => "positive", "Positive";
        Negative => "negative", "Négative";
    }
}

// ── Lot D2 : punitions, retenues, exclusions de cours, confiscations (§8.3 à §8.5, §25, §32.3) ──────────────────

liste_fermee! {
    /// Nature d'un type de punition, fixée par ScolIA (§8.3) ; le libellé est celui du règlement intérieur. Aucune
    /// nature « zéro », « lignes » ni « punition collective » n'existe (R-DS2). La confiscation n'est pas une
    /// punition (§32.3 point 8) : elle a sa propre table.
    NaturePunition {
        InscriptionCarnet => "inscription_carnet", "Inscription au carnet";
        Excuse => "excuse", "Excuse orale ou écrite";
        DevoirSupplementaire => "devoir_supplementaire", "Devoir supplémentaire";
        Retenue => "retenue", "Retenue";
        ExclusionCours => "exclusion_cours", "Exclusion ponctuelle de cours";
        TravailReparation => "travail_reparation", "Travail d'intérêt scolaire";
        /// Exige une description et reste soumis au contrôle de la vie scolaire.
        Autre => "autre", "Autre punition";
    }
}

impl NaturePunition {
    /// Une retenue a une séance (DIS-142) ; une exclusion de cours naît de l'appel (DIS-148), jamais d'une saisie libre.
    pub fn se_donne_hors_appel(self) -> bool {
        !matches!(self, Self::ExclusionCours)
    }

    /// La famille est informée par un avis (§8.3), sauf l'inscription au carnet, qui est déjà un mot écrit.
    pub fn avis_famille(self) -> bool {
        !matches!(self, Self::InscriptionCarnet)
    }

    /// Préréglage du catalogue (S-1303) : six types, un par nature sauf « autre ».
    pub const PREREGLAGE: [(NaturePunition, &'static str, Option<i16>); 6] = [
        (Self::InscriptionCarnet, "Mot dans le carnet de liaison", None),
        (Self::Excuse, "Excuse orale ou écrite", None),
        (Self::DevoirSupplementaire, "Devoir supplémentaire", None),
        (Self::Retenue, "Retenue", Some(60)),
        (Self::ExclusionCours, "Exclusion ponctuelle de cours", None),
        (Self::TravailReparation, "Travail d'intérêt scolaire", None),
    ];
}

liste_fermee! {
    /// État d'une punition (§25). Effectuée, annulée et levée sont terminales.
    EtatPunition {
        Donnee => "donnee", "À faire";
        Planifiee => "planifiee", "Retenue prévue";
        Effectuee => "effectuee", "Faite";
        NonEffectuee => "non_effectuee", "Non faite";
        /// Erreur : la punition n'a jamais existé pour la famille (l'avis est corrigé).
        Annulee => "annulee", "Annulée";
        /// La vie scolaire décide qu'elle n'est plus à faire.
        Levee => "levee", "Levée";
    }
}

impl EtatPunition {
    pub fn terminal(self) -> bool {
        matches!(self, Self::Effectuee | Self::Annulee | Self::Levee)
    }

    /// Ce que lit la famille (§15) : jamais « non faite » sans la suite qu'en donne la vie scolaire, qui est
    /// proposée et non automatique (R-DS15).
    pub fn mot_famille(self) -> &'static str {
        match self {
            Self::Donnee => "À faire",
            Self::Planifiee => "Retenue prévue",
            Self::Effectuee => "Faite",
            Self::NonEffectuee => "Non faite (la vie scolaire vous informera de la suite)",
            Self::Annulee => "Annulée",
            Self::Levee => "Levée",
        }
    }
}

liste_fermee! {
    /// Appel d'une séance de retenue (DIS-144). Une absence à une retenue n'est pas une absence d'assiduité (§8.4).
    PresenceRetenue {
        Present => "present", "Présent";
        Retard => "retard", "En retard";
        Absent => "absent", "Absent";
        /// Absence excusée : la retenue reste à faire, sur une autre séance.
        Excuse => "excuse", "Excusé";
    }
}

liste_fermee! {
    /// Comment l'élève exclu de cours rejoint la vie scolaire (§8.5).
    Accompagnement {
        Seul => "seul", "Seul";
        Delegue => "delegue", "Accompagné d'un délégué";
        Adulte => "adulte", "Accompagné d'un adulte";
    }
}

liste_fermee! {
    /// Objet confisqué (DIS-136, L511-5). « Autre » et « objet dangereux » exigent une description.
    ObjetConfisque {
        Telephone => "telephone", "Téléphone";
        Ecouteurs => "ecouteurs", "Écouteurs";
        ObjetDangereux => "objet_dangereux", "Objet dangereux";
        Autre => "autre", "Autre objet";
    }
}

liste_fermee! {
    /// À qui l'objet confisqué sera rendu (règlement intérieur).
    RemisePrevue {
        EleveFinJournee => "eleve_fin_journee", "À l'élève en fin de journée";
        Famille => "famille", "À la famille";
    }
}

liste_fermee! {
    /// Issue d'une contestation de punition (DIS-292), toujours motivée (RG-34).
    IssueContestation {
        Maintenue => "maintenue", "Punition maintenue";
        Annulee => "annulee", "Punition annulée";
        Levee => "levee", "Punition levée";
    }
}

// ── Lot D3 : procédure du chef d'établissement et sanctions (§8.6, §8.7, §16, §25, §32) ─────────────────────────

liste_fermee! {
    /// Instance qui décide (§25 `ent_dis_procedure.instance`). Le lot D3 conduit la procédure devant le chef
    /// d'établissement ; le conseil de discipline (saisine, séance, vote) est le lot D5.
    InstanceProcedure {
        Chef => "chef", "Chef d'établissement";
        Conseil => "conseil", "Conseil de discipline";
    }
}

liste_fermee! {
    /// État d'une procédure disciplinaire (§25). « Prête à décider » n'est pas un état : c'est le résultat calculé de
    /// la liste « avant de pouvoir décider » (§8.7).
    EtatProcedure {
        Engagee => "engagee", "Engagée";
        InformationEmise => "information_emise", "Information préalable émise";
        ConseilSaisi => "conseil_saisi", "Conseil de discipline saisi";
        Decidee => "decidee", "Décidée";
        Notifiee => "notifiee", "Décision notifiée";
        Classee => "classee", "Classée sans sanction";
        Abandonnee => "abandonnee", "Abandonnée";
        Suspendue => "suspendue", "Suspendue";
    }
}

impl EtatProcedure {
    /// Une procédure close (notifiée, classée, abandonnée) ne bouge plus.
    pub fn terminal(self) -> bool {
        matches!(self, Self::Notifiee | Self::Classee | Self::Abandonnee)
    }

    /// Une procédure « en cours » (DIS-173).
    pub fn en_cours(self) -> bool {
        matches!(
            self,
            Self::Engagee | Self::InformationEmise | Self::ConseilSaisi | Self::Decidee | Self::Suspendue
        )
    }

    /// État dit à la famille, en mots simples (§15).
    pub fn mot_famille(self) -> &'static str {
        match self {
            Self::Engagee | Self::InformationEmise => "Procédure en cours : vous pouvez présenter vos observations",
            Self::ConseilSaisi => "Conseil de discipline saisi",
            Self::Decidee => "Décision prise, notification en cours",
            Self::Notifiee => "Décision notifiée",
            Self::Classee => "Aucune sanction n'a été prononcée",
            Self::Abandonnee => "Procédure arrêtée",
            Self::Suspendue => "Procédure suspendue",
        }
    }
}

liste_fermee! {
    /// Échelle fermée des sanctions (R511-13 I, RG-01, R-DS4). Aucune catégorie libre.
    CategorieSanction {
        Avertissement => "avertissement", "Avertissement";
        Blame => "blame", "Blâme";
        Responsabilisation => "responsabilisation", "Mesure de responsabilisation";
        ExclusionClasse => "exclusion_classe", "Exclusion temporaire de la classe";
        ExclusionEtablissement => "exclusion_etablissement", "Exclusion temporaire de l'établissement";
        ExclusionService => "exclusion_service", "Exclusion temporaire d'un service annexe";
        ExclusionDefinitive => "exclusion_definitive", "Exclusion définitive de l'établissement";
        ExclusionDefinitiveService => "exclusion_definitive_service", "Exclusion définitive d'un service annexe";
    }
}

impl CategorieSanction {
    /// Rang dans l'échelle (1° à 6°) : sert à la révocation d'un sursis (niveau égal ou supérieur, RG-02, lot D4).
    pub fn rang(self) -> u8 {
        match self {
            Self::Avertissement => 1,
            Self::Blame => 2,
            Self::Responsabilisation => 3,
            Self::ExclusionClasse => 4,
            Self::ExclusionEtablissement | Self::ExclusionService => 5,
            Self::ExclusionDefinitive | Self::ExclusionDefinitiveService => 6,
        }
    }

    /// Le chef d'établissement seul prononce les sanctions 1° à 5° ; l'exclusion définitive relève du conseil
    /// (R511-14, RG-09, R-DS9).
    pub fn competence_du_chef(self) -> bool {
        self.rang() <= 5
    }

    /// Exclusion temporaire : une durée de 1 à 8 jours (RG-01).
    pub fn exclusion_temporaire(self) -> bool {
        matches!(self, Self::ExclusionClasse | Self::ExclusionEtablissement | Self::ExclusionService)
    }

    /// Toute exclusion (temporaire ou définitive) : notifiée par remise ou recommandé (R-DS33), PPS rappelé (R-DS43).
    pub fn exclusion(self) -> bool {
        self.rang() >= 4
    }

    /// Le sursis est possible pour les sanctions 3° à 6°, jamais pour l'avertissement ni le blâme (RG-02).
    pub fn sursis_admis(self) -> bool {
        self.rang() >= 3
    }

    /// Une mesure alternative se propose pour une exclusion temporaire (RG-04).
    pub fn alternative_admise(self) -> bool {
        self.exclusion_temporaire()
    }

    /// Une exclusion d'un service annexe désigne ce service.
    pub fn exige_service(self) -> bool {
        matches!(self, Self::ExclusionService | Self::ExclusionDefinitiveService)
    }
}

liste_fermee! {
    /// Sursis d'une sanction (RG-02).
    Sursis {
        Aucun => "aucun", "Sans sursis";
        Total => "total", "Sursis total";
        Partiel => "partiel", "Sursis partiel";
    }
}

liste_fermee! {
    /// Service annexe visé par une exclusion de service (RG-01).
    ServiceAnnexe {
        DemiPension => "demi_pension", "Demi-pension";
        Internat => "internat", "Internat";
        Autre => "autre", "Autre service annexe";
    }
}

liste_fermee! {
    /// Qualité d'un destinataire de la procédure (§25 `ent_dis_procedure_destinataire`).
    QualiteDestinataire {
        Eleve => "eleve", "Élève";
        RepresentantLegal => "representant_legal", "Représentant légal";
        /// Parent sans exercice de l'autorité parentale : information des décisions importantes, sur demande (DIS-304).
        ParentInformation => "parent_information", "Parent (information)";
        PersonneAssistante => "personne_assistante", "Personne qui assiste l'élève";
        /// Membre de la communauté éducative qui a demandé par écrit la saisine du conseil (D511-30).
        Demandeur => "demandeur", "Auteur de la demande de saisine";
        /// Membre du conseil de discipline convoqué (lot D5, D511-31 : tout moyen).
        Membre => "membre", "Membre du conseil de discipline";
        /// Témoin convoqué devant le conseil (lot D5).
        Temoin => "temoin", "Témoin";
    }
}

liste_fermee! {
    /// Nature d'une pièce émise par la procédure (§16) ; le contenu est rendu par la brique et figé à l'émission.
    NaturePieceProcedure {
        InformationPrealable => "information_prealable", "Information préalable";
        MesureConservatoire => "mesure_conservatoire", "Mesure conservatoire";
        LeveeMesure => "levee_mesure", "Levée de la mesure conservatoire";
        NotificationSanction => "notification_sanction", "Notification de la sanction";
        Classement => "classement", "Fin de procédure sans sanction";
        InformationParent => "information_parent", "Information du parent";
        RefusSaisine => "refus_saisine", "Réponse à une demande de saisine";
        /// Convocation devant le conseil de discipline (lot D5, D511-31).
        ConvocationConseil => "convocation_conseil", "Convocation devant le conseil de discipline";
    }
}

liste_fermee! {
    /// Mode de remise d'une pièce (§25, R-DS33).
    ModeRemise {
        /// Coffre de l'ENT : ne vaut notification qu'ouvert après authentification forte du titulaire (R-DS33).
        Coffre => "coffre", "Espace documents de l'ENT";
        RemiseMainPropre => "remise_main_propre", "Remise en main propre contre signature";
        Recommande => "recommande", "Lettre recommandée avec accusé de réception";
        CourrierSimple => "courrier_simple", "Courrier simple";
        Courriel => "courriel", "Courriel";
    }
}

liste_fermee! {
    /// États de remise d'une pièce (R-DS35).
    EtatRemise {
        Emise => "emise", "Émise";
        Presentee => "presentee", "Présentée";
        Avisee => "avisee", "Avisée";
        Distribuee => "distribuee", "Distribuée";
        NonReclamee => "non_reclamee", "Non réclamée";
        Retournee => "retournee", "Retournée";
        /// Refus de signer la remise, constaté par un témoin nommé (DIS-301).
        Refusee => "refusee", "Refusée";
    }
}

liste_fermee! {
    /// Élément de la défense (DIS-165, DIS-166, DIS-175).
    NatureDefense {
        Orale => "orale", "Observations orales (compte rendu)";
        Ecrite => "ecrite", "Observations écrites";
        ConsultationDossier => "consultation_dossier", "Consultation du dossier";
        /// L'élève a fait usage de son droit de se taire (RG-08) : rien ne peut lui être reproché.
        Silence => "silence", "Usage du droit de se taire";
        RendezVousDemande => "rendez_vous_demande", "Demande de rendez-vous";
    }
}

liste_fermee! {
    /// Fondement d'une mesure conservatoire (RG-15). Le lot D3 porte celle du chef pendant le délai de défense ;
    /// celle qui précède le conseil (D511-33) vient avec le lot D5.
    FondementMesure {
        DelaiDefense => "R421-10-1", "Pendant le délai de défense (R421-10-1)";
        ReglementInterieur => "reglement_interieur", "Règlement intérieur (privé)";
    }
}

liste_fermee! {
    /// Motif d'engagement obligatoire (R421-10 a à d, RG-11), porté par chaque élève (R-DS36).
    MotifEngagement {
        A => "a", "Violence verbale envers un membre du personnel";
        B => "b", "Acte grave envers un membre du personnel ou un autre élève";
        C => "c", "Atteinte grave aux principes de la République";
        D => "d", "Harcèlement ou cyberharcèlement envers un autre élève";
    }
}

liste_fermee! {
    /// Saisine du conseil de discipline imposée (R421-10, RG-12) : la décision du chef seul est refusée.
    MotifSaisine {
        ViolencePhysiquePersonnel => "violence_physique_personnel", "Violence physique envers un membre du personnel";
        Arme => "arme", "Arme introduite ou portée";
    }
}

liste_fermee! {
    /// Réponse de la direction à une demande d'engagement (DIS-160, DIS-162).
    ReponseDemandeProcedure {
        Engagee => "engagee", "Procédure engagée";
        Renoncee => "renoncee", "Renoncement motivé";
    }
}

liste_fermee! {
    /// Réponse à une demande écrite de saisine du conseil (D511-30, DIS-321).
    ReponseSaisine {
        Saisine => "saisine", "Conseil saisi";
        RefusMotive => "refus_motive", "Refus motivé";
    }
}

// ── Lot D4 : exécution ─────────────────────────────────────────────────────────────────────────────────────────

liste_fermee! {
    /// État attendu d'un élève publié aux autres socles (port `etat_attendu`, §6.3 ; 12, 14, 40, 41, 20, 21) : jamais
    /// un motif. `en_retenue` et `exclu_cours` restent portés par les retenues et l'appel (lot D2).
    EtatAttendu {
        ExcluEtablissement => "exclu_etablissement", "Exclu de l'établissement";
        /// Exclusion de la classe : l'élève est présent dans l'établissement, accueilli hors de ses cours.
        ExcluClasse => "exclu_classe", "Accueilli hors de la classe";
        ExcluService => "exclu_service", "Exclu d'un service annexe";
        MesureConservatoire => "mesure_conservatoire", "Accès interdit (mesure conservatoire)";
        /// Suspension conservatoire de l'accès (R421-12-1), élève ou parent.
        AccesSuspendu => "acces_suspendu", "Accès suspendu";
    }
}

impl EtatAttendu {
    /// L'élève n'entre pas dans l'établissement (vue de l'accueil, DIS-279) : jamais pour l'exclusion de la classe ni
    /// d'un service.
    pub fn acces_interdit(self) -> bool {
        matches!(self, Self::ExcluEtablissement | Self::MesureConservatoire | Self::AccesSuspendu)
    }

    /// L'élève est retiré de ses cours : l'appel ne le compte pas absent (R-DS19), le cahier de textes ouvre une
    /// continuité (socle 20).
    pub fn hors_des_cours(self) -> bool {
        !matches!(self, Self::ExcluService)
    }
}

liste_fermee! {
    /// Origine d'un état attendu.
    SourceEtatAttendu {
        Sanction => "sanction", "Sanction";
        MesureConservatoire => "mesure_conservatoire", "Mesure conservatoire";
        SuspensionAcces => "suspension_acces", "Suspension de l'accès";
    }
}

liste_fermee! {
    /// Nature d'une structure partenaire de responsabilisation (R511-13 II, RG-03).
    NatureStructure {
        EtablissementScolaire => "etablissement_scolaire", "Établissement d'enseignement scolaire";
        Association => "association", "Association";
        Collectivite => "collectivite", "Collectivité territoriale";
        GroupementPublic => "groupement_public", "Groupement public";
        AdministrationEtat => "administration_etat", "Administration de l'État";
    }
}

liste_fermee! {
    /// Origine d'une mesure de responsabilisation : la sanction 3°, ou la mesure alternative à une exclusion (RG-04).
    OrigineResponsabilisation {
        Sanction => "sanction", "Sanction";
        Alternative => "alternative", "Mesure alternative";
    }
}

liste_fermee! {
    /// Suivi d'une mesure de responsabilisation (§10).
    EtatResponsabilisation {
        Prevue => "prevue", "Prévue";
        EnCours => "en_cours", "En cours";
        Realisee => "realisee", "Réalisée";
        NonRealisee => "non_realisee", "Non réalisée";
        Annulee => "annulee", "Annulée";
    }
}

liste_fermee! {
    /// Issue d'une mesure alternative à l'exclusion (R511-13 III, RG-04).
    IssueAlternative {
        Proposee => "proposee", "Proposée";
        Acceptee => "acceptee", "Acceptée, engagement signé";
        Refusee => "refusee", "Refusée";
        Respectee => "respectee", "Respectée";
        NonRespectee => "non_respectee", "Non respectée";
    }
}

liste_fermee! {
    /// Portée d'une mesure conservatoire (Q-DS31 au juriste pour « internat seul »).
    PorteeMesure {
        Etablissement => "etablissement", "Établissement";
        Internat => "internat", "Internat";
        DemiPension => "demi_pension", "Demi-pension";
    }
}

liste_fermee! {
    /// Qui est visé par une suspension conservatoire de l'accès (R421-12-1 : le comportement d'un parent, DIS-284).
    QualiteSuspendu {
        Eleve => "eleve", "Élève";
        Parent => "parent", "Parent";
    }
}

liste_fermee! {
    /// Motif codé d'une suspension d'accès (aucun texte libre : aucun effet sur le dossier de l'élève).
    MotifSuspension {
        Menaces => "menaces", "Menaces envers un membre de la communauté éducative";
        Violences => "violences", "Violences";
        TroubleGrave => "trouble_grave", "Trouble grave au fonctionnement";
    }
}

liste_fermee! {
    /// Pourquoi un élève est remis à une personne (R-DS41, DIS-296, DIS-297).
    MotifRemiseEleve {
        MesureConservatoire => "mesure_conservatoire", "Mesure conservatoire";
        Exclusion => "exclusion", "Exclusion";
        SuspensionAcces => "suspension_acces", "Suspension de l'accès";
        RetourAnticipe => "retour_anticipe", "Retour anticipé d'un séjour";
    }
}

liste_fermee! {
    /// Présence d'un élève exclu de la classe à sa séance d'accueil (DIS-181, DIS-287).
    PresenceAccueil {
        Present => "present", "Présent";
        Absent => "absent", "Absent";
    }
}

liste_fermee! {
    /// Motif d'un gel du dossier disciplinaire (DIS-225) : l'effacement est reporté tant que le gel tient (CD-48, CD-53).
    MotifGel {
        Recours => "recours", "Recours administratif en cours";
        Contentieux => "contentieux", "Contentieux en cours";
        Requisition => "requisition", "Réquisition judiciaire";
        Autre => "autre", "Autre motif (motivé)";
    }
}

liste_fermee! {
    /// Qui demande l'effacement au changement d'établissement (R511-13 IV, DIS-223).
    QualiteDemandeur {
        EleveMajeur => "eleve_majeur", "Élève majeur";
        Titulaire => "titulaire", "Titulaire de l'autorité parentale";
    }
}

liste_fermee! {
    /// Réponse à une demande d'effacement : le silence de deux mois vaut acceptation.
    DecisionDemande {
        Acceptee => "acceptee", "Acceptée";
        Refusee => "refusee", "Refusée (motivée)";
        AccepteeSilence => "acceptee_silence", "Acceptée par le silence (deux mois)";
    }
}

liste_fermee! {
    /// Motif d'un effacement inscrit au registre (preuve sans contenu, DIS-224).
    MotifEffacement {
        DelaiReglementaire => "delai_reglementaire", "Délai réglementaire échu (R511-13 IV)";
        Rejeu => "rejeu", "Rejeu après une restauration";
        Demande => "demande", "Demande au changement d'établissement";
        FinScolarite => "fin_scolarite", "Terme de la scolarité dans le second degré";
    }
}

liste_fermee! {
    /// Motif tracé d'une consultation de l'archive des textes effacés (direction, DPO ; §25).
    MotifConsultation {
        Contentieux => "contentieux", "Contentieux ou recours";
        Requisition => "requisition", "Réquisition judiciaire";
        DroitAcces => "droit_acces", "Demande d'accès de la personne";
        ControleDpo => "controle_dpo", "Contrôle du délégué à la protection des données";
    }
}

// ── Lot D5 : conseil de discipline (EPLE) ─────────────────────────────────────────────────────────────────────

liste_fermee! {
    /// Formation de l'établissement pour la composition du conseil (R511-20 : 3 parents et 2 élèves en collège,
    /// 2 parents et 3 élèves en lycée).
    FormationConseil {
        College => "college", "Collège";
        Lycee => "lycee", "Lycée";
    }
}

liste_fermee! {
    /// Siège d'un membre du conseil de discipline (R511-20).
    QualiteMembre {
        President => "president", "Chef d'établissement, président";
        Adjoint => "adjoint", "Adjoint du chef d'établissement";
        Cpe => "cpe", "Conseiller principal d'éducation";
        Gestionnaire => "gestionnaire", "Adjoint gestionnaire";
        PersonnelEnseignement => "personnel_enseignement", "Personnel d'enseignement et d'éducation";
        PersonnelAtss => "personnel_atss", "Personnel administratif, technique, social ou de santé";
        Parent => "parent", "Représentant des parents d'élèves";
        Eleve => "eleve", "Représentant des élèves";
    }
}

liste_fermee! {
    /// Instance d'une séance : conseil de l'établissement (délocalisable) ou conseil départemental (R511-44).
    InstanceSeance {
        Conseil => "conseil", "Conseil de discipline de l'établissement";
        ConseilDepartemental => "conseil_departemental", "Conseil de discipline départemental";
    }
}

liste_fermee! {
    /// État d'une séance : planifiée, ouverte (quorum constaté), tenue, reportée, annulée.
    EtatSeance {
        Planifiee => "planifiee", "Planifiée";
        Ouverte => "ouverte", "Ouverte";
        Tenue => "tenue", "Tenue";
        Reportee => "reportee", "Reportée";
        Annulee => "annulee", "Annulée";
    }
}

liste_fermee! {
    /// Motif d'un déport (D511-34, 06 R-P6, CD-25) : proposé par le serveur ou déclaré.
    MotifDeport {
        LienPersonnel => "lien_personnel", "Lien personnel déclaré avec l'élève ou la victime";
        ParentEleveConcerne => "parent_eleve_concerne", "Parent de l'élève qui comparaît";
        EleveSousProcedure => "eleve_sous_procedure", "Élève lui-même sous procédure";
        EleveExclu => "eleve_exclu", "Élève exclu temporairement cette année";
        Demandeur => "demandeur", "Auteur de la demande de comparution";
        VictimeTemoin => "victime_temoin", "Victime ou témoin des faits";
        Autre => "autre", "Autre motif";
    }
}

liste_fermee! {
    /// Personne entendue en séance (D511-36 à D511-40).
    QualiteAudition {
        Eleve => "eleve", "Élève";
        RepresentantLegal => "representant_legal", "Représentant légal";
        PersonneAssistante => "personne_assistante", "Personne qui assiste l'élève";
        Professeur => "professeur", "Professeur de la classe";
        Delegue => "delegue", "Délégué de la classe";
        Temoin => "temoin", "Témoin";
        Autre => "autre", "Autre personne utile";
    }
}

liste_fermee! {
    /// Nature d'un recours (§8.10, RG-31, RG-32 ; les recours du privé viennent avec le lot D6).
    NatureRecours {
        Gracieux => "gracieux", "Recours gracieux";
        Hierarchique => "hierarchique", "Recours hiérarchique";
        AppelRecteur => "appel_recteur", "Appel au recteur";
        InternePrive => "interne_prive", "Recours interne du règlement";
        MediationTutelle => "mediation_tutelle", "Médiation de la tutelle";
        ContentieuxAdministratif => "contentieux_administratif", "Recours devant le tribunal administratif";
        ContentieuxJudiciaire => "contentieux_judiciaire", "Recours devant le juge judiciaire";
    }
}

liste_fermee! {
    /// Auteur d'un recours (R511-49 : représentant légal, élève majeur ou chef d'établissement).
    AuteurRecours {
        EleveMajeur => "eleve_majeur", "Élève majeur";
        Representant => "representant", "Représentant légal";
        Chef => "chef", "Chef d'établissement";
    }
}

liste_fermee! {
    /// Issue d'un recours.
    IssueRecours {
        Confirmee => "confirmee", "Décision confirmée";
        Reformee => "reformee", "Décision réformée";
        Annulee => "annulee", "Décision annulée";
        Irrecevable => "irrecevable", "Recours irrecevable";
        Desistement => "desistement", "Désistement";
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_aller_retour() {
        for r in RoleImplique::TOUS {
            assert_eq!(RoleImplique::parse(r.code()), Some(*r));
        }
        for c in CodeFait::TOUS {
            assert_eq!(CodeFait::parse(c.code()), Some(*c));
        }
        assert_eq!(CodeFait::TOUS.len(), 16);
        assert_eq!(NatureSuite::parse("inconnue"), None);
    }

    #[test]
    fn suites_admises_selon_le_role() {
        assert!(NatureSuite::Punition.admise_pour(RoleImplique::AuteurPresume));
        assert!(
            !NatureSuite::Punition.admise_pour(RoleImplique::Victime),
            "une victime n'est jamais punie"
        );
        assert!(!NatureSuite::Procedure.admise_pour(RoleImplique::Temoin));
        assert!(NatureSuite::Protection.admise_pour(RoleImplique::Victime));
        assert!(!NatureSuite::Protection.admise_pour(RoleImplique::AuteurPresume));
    }

    #[test]
    fn drapeaux_legaux_deduits_du_code() {
        assert!(
            CodeFait::Arme.engagement_obligatoire() && CodeFait::Arme.saisine_conseil_obligatoire()
        );
        assert!(CodeFait::Harcelement.engagement_obligatoire());
        assert!(!CodeFait::Telephone.engagement_obligatoire());
        assert!(CodeFait::Intrusion.impose_gravite_immediate());
    }

    #[test]
    fn le_mot_du_declarant_ne_dit_rien_de_la_procedure() {
        for n in NatureSuite::TOUS {
            let m = n.mot_declarant();
            assert!(
                !m.contains("exclusion") && !m.contains("blâme") && !m.contains("conseil"),
                "{m}"
            );
        }
        assert_eq!(
            NatureSuite::Procedure.mot_declarant(),
            NatureSuite::DemandeProcedure.mot_declarant()
        );
    }

    #[test]
    fn temoin_et_signalant_hors_du_dossier() {
        assert!(!RoleImplique::Temoin.visible_dans_le_dossier());
        assert!(!RoleImplique::Signalant.visible_dans_le_dossier());
        assert!(RoleImplique::Victime.visible_dans_le_dossier());
    }
}

// ── Lot D8 : suivi éducatif, mesures, commission éducative (§10, §11, §13.1, §25) ──────────────────────────────

liste_fermee! {
    /// Motif d'un suivi éducatif (§13.1).
    MotifSuivi {
        Comportement => "comportement", "Comportement";
        Decrochage => "decrochage", "Décrochage";
        Relations => "relations", "Relations avec les autres";
        Travail => "travail", "Travail scolaire";
        Reintegration => "reintegration", "Retour après une exclusion";
        Autre => "autre", "Autre";
    }
}

liste_fermee! {
    /// Nature d'une entrée de suivi (DIS-231, DIS-232).
    NatureEntreeSuivi {
        Entretien => "entretien", "Entretien";
        Observation => "observation", "Observation";
        Point => "point", "Point d'étape";
        Engagement => "engagement", "Engagement";
        Bilan => "bilan", "Bilan";
    }
}

liste_fermee! {
    /// Qui lit une entrée de suivi (§13.1) : la CPE et l'auteur, l'équipe du suivi, ou aussi la famille.
    VisibiliteSuivi {
        Cpe => "cpe", "Auteur et CPE";
        Equipe => "equipe", "Équipe du suivi";
        Famille => "famille", "Équipe et famille";
    }
}

liste_fermee! {
    /// Nature d'une mesure éducative (§10) : prévention, accompagnement ou réparation (jamais financière, R-DS16).
    NatureMesure {
        Prevention => "prevention", "Mesure de prévention";
        Accompagnement => "accompagnement", "Mesure d'accompagnement";
        Reparation => "reparation", "Mesure de réparation";
    }
}

liste_fermee! {
    /// D'où vient une mesure éducative.
    OrigineMesure {
        Incident => "incident", "Incident";
        Procedure => "procedure", "Procédure disciplinaire";
        Commission => "commission", "Commission éducative";
        Suivi => "suivi", "Suivi éducatif";
    }
}

liste_fermee! {
    /// État d'une mesure éducative.
    EtatMesure {
        Prevue => "prevue", "Prévue";
        EnCours => "en_cours", "En cours";
        Realisee => "realisee", "Réalisée";
        Abandonnee => "abandonnee", "Abandonnée";
    }
}

liste_fermee! {
    /// Motif de saisine de la commission éducative (§11).
    MotifCommission {
        Comportement => "comportement", "Comportement répété";
        Integration => "integration", "Difficulté d'intégration";
        Absenteisme => "absenteisme", "Absentéisme";
        PrealableProcedure => "prealable_procedure", "Avant une éventuelle procédure";
        SuiviMesures => "suivi_mesures", "Suivi de mesures";
        Autre => "autre", "Autre";
    }
}

liste_fermee! {
    /// Qualité d'un membre de la commission éducative (règlement intérieur ; §11).
    QualiteCommission {
        President => "president", "Président (chef d'établissement ou son représentant)";
        Cpe => "cpe", "Conseiller principal d'éducation";
        Professeur => "professeur", "Professeur";
        Parent => "parent", "Représentant des parents";
        Autre => "autre", "Autre membre";
    }
}

liste_fermee! {
    /// État d'un cas de commission éducative.
    EtatCasCommission {
        Propose => "propose", "Proposé";
        Saisi => "saisi", "Saisi";
        Inscrit => "inscrit", "Inscrit à une séance";
        Examine => "examine", "Examiné";
        Refuse => "refuse", "Saisine refusée";
        Retire => "retire", "Retiré";
    }
}

liste_fermee! {
    /// État d'une séance de commission éducative.
    EtatSeanceCommission {
        Planifiee => "planifiee", "Planifiée";
        Tenue => "tenue", "Tenue";
        Annulee => "annulee", "Annulée";
    }
}

liste_fermee! {
    /// Motif tracé de la direction qui lit le texte confidentiel d'une CPE dans un suivi (R-DS22).
    MotifLectureConfidentielle {
        ProtectionEleve => "protection_eleve", "Protection de l'élève";
        ContinuiteSuivi => "continuite_suivi", "Continuité du suivi (CPE absente ou partie)";
        Contentieux => "contentieux", "Contentieux ou recours";
    }
}

liste_fermee! {
    /// Qui signe un engagement (DIS-232).
    SignataireEngagement {
        Eleve => "eleve", "L'élève";
        Representant => "representant", "Un représentant légal";
    }
}

// ── Lot D9 : harcèlement (§14, §19.9, §32 ; R-DS23, R-DS36 à R-DS39) ──────────────────────────────────────────

liste_fermee! {
    /// D'où vient un signalement (recueil R470-1, DIS-250, DIS-294).
    SourceSignalement {
        Eleve => "eleve", "Un élève";
        Famille => "famille", "Une famille";
        Personnel => "personnel", "Un personnel";
        Temoin => "temoin", "Un témoin";
        Messagerie => "messagerie", "Un message signalé";
        Questionnaire => "questionnaire", "Un questionnaire";
        Telephone3018 => "telephone_3018", "Information du 3018";
        Autre => "autre", "Autre";
    }
}

liste_fermee! {
    /// Nature d'une situation (§14 ; RG-38 : menaces, intimidation, sexisme compris).
    NatureSituation {
        Harcelement => "harcelement", "Harcèlement";
        Cyberharcelement => "cyberharcelement", "Cyberharcèlement";
        ViolenceSexisteSexuelle => "violence_sexiste_sexuelle", "Violence sexiste ou sexuelle";
        Menace => "menace", "Menace";
        Intimidation => "intimidation", "Intimidation";
        Sexisme => "sexisme", "Agissement sexiste";
        Autre => "autre", "Autre atteinte";
    }
}

impl NatureSituation {
    /// Catégorie sensible (CD-58) : accès encore plus restreint (direction et référents désignés seulement).
    pub fn sensible(self) -> bool {
        matches!(self, NatureSituation::ViolenceSexisteSexuelle)
    }
}

liste_fermee! {
    /// Lieu ou cadre des faits signalés (R470-1 : dispositif propre à l'internat et aux voyages avec nuitées).
    CadreSignalement {
        Etablissement => "etablissement", "Dans l'établissement";
        Internat => "internat", "À l'internat";
        VoyageNuitee => "voyage_nuitee", "Pendant un voyage avec nuitée";
        EnLigne => "en_ligne", "En ligne";
        Trajet => "trajet", "Sur le trajet";
        Autre => "autre", "Ailleurs";
    }
}

liste_fermee! {
    /// État d'un signalement reçu.
    EtatSignalement {
        Recu => "recu", "Reçu";
        Rattache => "rattache", "Pris en charge";
        NonFonde => "non_fonde", "Non fondé";
    }
}

liste_fermee! {
    /// État d'une situation (§25).
    EtatSituation {
        Signalee => "signalee", "Signalée";
        Evaluation => "evaluation", "En évaluation";
        PriseEnCharge => "prise_en_charge", "Prise en charge";
        Suivi => "suivi", "En suivi";
        Close => "close", "Close";
    }
}

liste_fermee! {
    /// Issue d'une situation close (DIS-258).
    IssueSituation {
        Resolue => "resolue", "Résolue";
        Transmise => "transmise", "Transmise";
        NonConfirmee => "non_confirmee", "Non confirmée";
    }
}

liste_fermee! {
    /// Rôle d'un élève dans une situation (CD-57 : un élève peut tenir deux rôles).
    RoleSituation {
        Cible => "cible", "Élève cible";
        AuteurPresume => "auteur_presume", "Auteur présumé";
        Temoin => "temoin", "Témoin";
    }
}

liste_fermee! {
    /// Étapes du protocole (pHARe préréglé, DIS-253).
    EtapeSituation {
        AccueilCible => "accueil_cible", "Entretien de l'élève cible";
        Evaluation => "evaluation", "Évaluation de la situation";
        EntretienAuteur => "entretien_auteur", "Entretien des auteurs";
        InformationFamilleCible => "information_famille_cible", "Information de la famille de l'élève cible";
        InformationFamilleAuteur => "information_famille_auteur", "Information des familles des auteurs";
        MesureProtection => "mesure_protection", "Mesures de protection";
        PointSuivi => "point_suivi", "Point de suivi";
        Transmission => "transmission", "Transmission";
        Cloture => "cloture", "Clôture";
    }
}

liste_fermee! {
    /// Portée d'un éloignement (DIS-254, R-DS39 pour la messagerie et les espaces partagés).
    PorteeEloignement {
        Classe => "classe", "Classe";
        Groupe => "groupe", "Groupes";
        Cantine => "cantine", "Cantine";
        Sortie => "sortie", "Sorties et voyages";
        Chambre => "chambre", "Chambre d'internat";
        Transport => "transport", "Transport";
        Messagerie => "messagerie", "Messagerie";
        EspacesPartages => "espaces_partages", "Espaces partagés";
        Tout => "tout", "Partout";
    }
}

impl PorteeEloignement {
    /// Portée numérique, appliquée par la messagerie (socle 16) sans explication à l'auteur (R-DS39).
    pub fn numerique(self) -> bool {
        matches!(self, PorteeEloignement::Messagerie | PorteeEloignement::EspacesPartages | PorteeEloignement::Tout)
    }
}

liste_fermee! {
    /// Mesure de protection de l'élève cible (DIS-308).
    TypeProtection {
        AdulteReferent => "adulte_referent", "Adulte référent";
        LieuRefuge => "lieu_refuge", "Lieu refuge";
        AmenagementHoraires => "amenagement_horaires", "Aménagement des horaires";
        Autre => "autre", "Autre mesure";
    }
}

impl TypeProtection {
    /// La mesure contraint-elle l'élève cible (R-DS38 : on ne déplace pas la victime sans son accord) ?
    pub fn contraint_la_cible(self) -> bool {
        matches!(self, TypeProtection::AmenagementHoraires)
    }
}

liste_fermee! {
    /// Destinataire d'une transmission (DIS-256), jamais envoyée par ScolIA lui-même.
    DestinataireTransmission {
        InformationPreoccupante => "information_preoccupante", "Information préoccupante (CRIP)";
        Procureur => "procureur", "Avis au procureur de la République";
    }
}

liste_fermee! {
    /// Lien d'une situation vers une suite disciplinaire (DIS-257).
    LienSituation {
        Incident => "incident", "Incident";
        Procedure => "procedure", "Procédure disciplinaire";
    }
}

// ── Lot D10 : vigilance et pilotage (§13.2, §19.8, §21.4 ; DIS-107, DIS-238 à DIS-241, DIS-259, DIS-264, DIS-286) ──

liste_fermee! {
    /// Indicateur compté par une règle de vigilance (§13.2). Aucune règle ne lit les notes ni les moyennes (§32 n° 7).
    IndicateurVigilance {
        Punitions => "punitions", "Punitions";
        ExclusionsCours => "exclusions_cours", "Exclusions de cours";
        ObservationsNegatives => "observations_negatives", "Observations négatives";
        RetenuesManquees => "retenues_manquees", "Retenues manquées";
        Incidents => "incidents", "Incidents (auteur présumé)";
    }
}

liste_fermee! {
    /// Réglage d'ensemble des règles de vigilance, à trois positions (S-1310 à S-1313, comme 21 S-118).
    SensibiliteVigilance {
        Basse => "basse", "Basse";
        Normale => "normale", "Normale";
        Haute => "haute", "Haute";
    }
}

liste_fermee! {
    /// État d'une alerte de vigilance (DIS-238) : jamais visible de la famille ni de l'élève (R-DS14).
    EtatAlerteVigilance {
        Ouverte => "ouverte", "Ouverte";
        PriseEnCharge => "prise_en_charge", "Prise en charge";
        Close => "close", "Close";
    }
}

liste_fermee! {
    /// Suite donnée à une alerte quand on la clôt : une liste fermée, aucun texte libre sur l'élève.
    ClotureAlerte {
        EntretienEleve => "entretien_eleve", "Entretien avec l'élève";
        ContactFamille => "contact_famille", "Contact avec la famille";
        SuiviEducatif => "suivi_educatif", "Suivi éducatif ouvert ou en cours";
        MesureEducative => "mesure_educative", "Mesure éducative";
        DejaConnu => "deja_connu", "Situation déjà connue et suivie";
        SansSuite => "sans_suite", "Sans suite";
    }
}

liste_fermee! {
    /// Destinataire d'un signalement externe tracé (DIS-286, RG-17) : ScolIA n'envoie rien, il garde la trace.
    DestinataireExterne {
        FaitsEtablissement => "faits_etablissement", "Faits établissement (autorité académique)";
        Procureur => "procureur", "Procureur de la République";
        InformationPreoccupante => "information_preoccupante", "Information préoccupante (CRIP)";
        Police => "police", "Police ou gendarmerie";
        EquipeMobileSecurite => "equipe_mobile_securite", "Équipe mobile de sécurité";
        RetraitContenu => "retrait_contenu", "Demande de retrait d'un contenu en ligne";
    }
}

liste_fermee! {
    /// Objet d'un signalement externe : un incident, une situation de harcèlement, ou aucun (fait hors dossier).
    ObjetSignalementExterne {
        Incident => "incident", "Incident";
        Situation => "situation", "Situation de harcèlement";
        Aucun => "aucun", "Sans objet dans ScolIA";
    }
}

// ── Lot D13 : reprise (§26 ; DIS-274) ───────────────────────────────────────────────────────────────────────

liste_fermee! {
    /// Autorité qui a prononcé une sanction **hors ScolIA** (DIS-274 : historique, année de doublon).
    AutoriteExterne {
        Chef => "chef", "Chef d'établissement";
        Conseil => "conseil", "Conseil de discipline";
        ConseilDepartemental => "conseil_departemental", "Conseil de discipline départemental";
        Recteur => "recteur", "Recteur (sur appel)";
    }
}

liste_fermee! {
    /// Sort d'une ligne de l'ancienne génération lors de la reprise (`ent_dis_reprise_correspondance`).
    StatutReprise {
        Reprise => "reprise", "Reprise";
        ARequalifier => "a_requalifier", "À requalifier par la direction";
        Ignoree => "ignoree", "Non reprise";
    }
}

liste_fermee! {
    /// Pourquoi une ligne n'est pas reprise telle quelle ; signalé dans le rapport à la direction.
    RaisonReprise {
        SansCategorie => "sans_categorie", "Sanction sans catégorie";
        CategorieAutre => "categorie_autre", "Sanction de catégorie « autre »";
        DureeManquante => "duree_manquante", "Exclusion sans durée";
        HeuresManquantes => "heures_manquantes", "Mesure de responsabilisation sans heures";
        ProcedureOuverte => "procedure_ouverte", "Procédure en cours à réengager";
        ProcedureSansSanction => "procedure_sans_sanction", "Procédure close sans sanction";
        EffaceeAvantEcheance => "effacee_avant_echeance", "Sanction effacée avant son échéance (reste effacée)";
        DejaEffacable => "deja_effacable", "Sanction dont l'échéance d'effacement est passée";
    }
}
