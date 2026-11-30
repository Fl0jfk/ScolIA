//! Règles pures de la saisie et du traitement (DV-18 : textes bornés, dates contrôlées ; R-DS1 ; R-DS10).

use crate::vocab::{EtatIncident, NatureSuite, RoleImplique};
use chrono::{DateTime, Duration, Utc};
use std::fmt;

/// Bornes des textes libres (en caractères), reprises à l'identique par les `CHECK` des migrations 2262 et 2263.
pub mod bornes {
    pub const FAITS_INTERNES: usize = 8000;
    pub const MESURES_IMMEDIATES: usize = 2000;
    pub const LIEU_TEXTE: usize = 120;
    pub const MOTIF_SUITE: usize = 1000;
    pub const TEXTE_FAMILLE: usize = 4000;
    pub const OBSERVATION: usize = 300;
    pub const RAPPORT: usize = 8000;
    pub const PERSONNE_EXTERNE: usize = 80;
    pub const ANONYMAT_MOTIF: usize = 300;
    pub const MOTIF_JOURNAL: usize = 500;
    pub const LIBELLE_CATEGORIE: usize = 80;
    /// Nombre maximal de personnes dans une même déclaration (au-delà : un fait collectif à décrire autrement).
    pub const PERSONNES_PAR_INCIDENT: usize = 40;
    /// Nombre maximal de catégories sur un incident.
    pub const CATEGORIES_PAR_INCIDENT: usize = 6;
    /// Élèves au plus dans une observation saisie d'un coup (une observation par élève).
    pub const ELEVES_PAR_OBSERVATION: usize = 40;
}

/// Un fait peut être déclaré au plus tard ce nombre de jours après qu'il est survenu (au-delà : reprise, D13).
pub const ANCIENNETE_MAX_JOURS: i64 = 400;
/// Tolérance d'horloge pour un fait « à l'instant » (mobile en avance de quelques minutes).
pub const AVANCE_MAX_MINUTES: i64 = 10;
/// Une observation se corrige ou se retire par son auteur pendant 24 h ; ensuite par la vie scolaire (DIS-121).
pub const CORRECTION_AUTEUR_HEURES: i64 = 24;

/// Refus d'une règle, avec un message **sans donnée personnelle** (servi tel quel par l'API).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refus {
    TexteVide,
    TexteTropLong,
    CaractereInterdit,
    DateFuture,
    DateTropAncienne,
    TropDePersonnes,
    AucunePersonne,
    AucunEleve,
    PersonneEnDouble,
    TropDeCategories,
    ImpliqueMalForme,
    SuiteNonAdmise,
    SuiteReserveeDirection,
    TransitionInterdite,
    SuitesManquantes,
    MotifObligatoire,
    FusionImpossible,
    TexteFamilleNomEleve,
    TexteFamilleSante,
    TexteFamilleInsulte,
    CategorieInconnue,
    // ── Lot D2 ──
    PunitionInterdite,
    TypePunitionInconnu,
    ExclusionHorsAppel,
    TravailObligatoire,
    DureeHorsBornes,
    PunitionTerminee,
    PasUneRetenue,
    SeanceComplete,
    SeanceIndisponible,
    SeanceMalFormee,
    EleveIndisponible,
    PreavisInsuffisant,
    DejaAffectee,
    DescriptionObligatoire,
    DejaRendu,
    ContestationOuverte,
    ContestationHorsDelai,
    SalleOccupee,
    // ── Lot D3 ──
    ModeNonAdmis,
    HorsCompetence,
    ServiceAnnexe,
    DureeExclusion,
    DebutExclusion,
    HeuresResponsabilisation,
    SursisNonAdmis,
    AlternativeNonAdmise,
    MotivationTropCourte,
    MentionManquante,
    RenoncementImpossible,
    DejaPoursuivi,
    EleveNonImplique,
    DecisionImpossible,
    MesureHorsDelai,
    MesureEnCours,
    DestinataireManquant,
    PieceNonAdmise,
    DejaRepondu,
    ReserveeFamille,
    // ── Lot D4 ──
    PasDeSursis,
    SursisEchu,
    SursisDejaRevoque,
    NiveauInsuffisant,
    RevocationReserveeConseil,
    PlafondHuitJours,
    MemeProcedure,
    SanctionNonNotifiee,
    AccordManquant,
    ConventionManquante,
    HeuresDepassees,
    PasUneResponsabilisation,
    AlternativeAbsente,
    EngagementNonSigne,
    SuspensionTropLongue,
    RemiseRefusee,
    StructureInconnue,
    PasDExclusion,
    DatesExecution,
    SeanceAccueilInvalide,
    PorteeNonAdmise,
    // ── Lot D7 ──
    ReponseEchue,
    RevueGelInvalide,
    GelLeve,
    DemandeEnCours,
    DemandeDejaDecidee,
    DemandeurNonQualifie,
    RienAEffacer,
    FinScolariteDejaConstatee,
    PasEffacee,
    ArchiveEliminee,
    // ── Lot D5 ──
    SeanceDateInvalide,
    SeanceFigee,
    SeanceNonOuverte,
    ProcedureHorsSeance,
    ProcedureNonSaisie,
    CompositionIncomplete,
    NonMembre,
    MembreEnDouble,
    SuppleantInvalide,
    ConvocationTardive,
    QuorumNonAtteint,
    ReportHorsFenetre,
    VoteIncoherent,
    VoixPreponderante,
    PropositionNonAdoptee,
    AccesMembreClos,
    PvSigne,
    PvNonSigne,
    RecoursTranche,
    RecoursNonAdmis,
    ConseilConsultatif,
    SeanceAVenir,
    SiegesDepasses,
    ProceduresEnAttente,
    // ── Lot D6 ──
    InstancePublique,
    AvisManquant,
    AvisDejaRendu,
    ConseilDecisionnel,
    EcartAvisNonMotive,
    // ── Lot D8 ──
    BilanHorsDelai,
    EntreeTropAncienne,
    SuiviDejaOuvert,
    SuiviClos,
    NonMembreSuivi,
    ReferentNonPersonnel,
    PasUnEngagement,
    EngagementDejaSigne,
    TypeMesureInactif,
    OrigineMesureInconnue,
    HorairesRapproches,
    HoraireHorsSeance,
    CommissionIncomplete,
    CasEnAttente,
    DejaRequalifie,
    // Lot D9 : harcèlement.
    SignalementsTropNombreux,
    SignalementDejaTraite,
    SituationClose,
    NonReferent,
    PersonneDejaDesignee,
    EloignementSoiMeme,
    EloignementDejaPose,
    AccordCibleRequis,
    FaitsDejaEtablis,
    FaitsNonEtablis,
    EngagementsDus,
    PasUnAuteur,
    NonInformationNonMotivee,
    ReferentRequis,
    // Lot D10
    VigilanceHorsBornes,
    AlerteClose,
    SuiviEleveTropLong,
    SuiviEleveDejaEnCours,
    // Lot D13
    SanctionDejaEffacee,
    RepriseDejaTraitee,
}

impl Refus {
    pub fn message(self) -> &'static str {
        match self {
            Self::TexteVide => "texte obligatoire",
            Self::TexteTropLong => "texte trop long",
            Self::CaractereInterdit => "caractère de contrôle interdit dans le texte",
            Self::DateFuture => "la date du fait est dans le futur",
            Self::DateTropAncienne => "la date du fait est trop ancienne pour une déclaration",
            Self::TropDePersonnes => "trop de personnes pour une seule déclaration",
            Self::AucunePersonne => "au moins une personne doit être rattachée au fait",
            Self::AucunEleve => "au moins un élève doit être rattaché au fait",
            Self::PersonneEnDouble => "une même personne est rattachée deux fois au fait",
            Self::TropDeCategories => "trop de catégories pour un même fait",
            Self::ImpliqueMalForme => "une personne rattachée est un élève, un adulte de l'établissement ou une personne extérieure décrite",
            Self::SuiteNonAdmise => "cette suite n'est pas admise pour ce rôle",
            Self::SuiteReserveeDirection => "cette suite relève de la direction",
            Self::TransitionInterdite => "l'état de l'incident ne permet pas cette action",
            Self::SuitesManquantes => "une suite doit être décidée pour chaque élève concerné avant la clôture",
            Self::MotifObligatoire => "motif obligatoire",
            Self::FusionImpossible => "fusion impossible entre ces deux incidents",
            Self::TexteFamilleNomEleve => "texte famille refusé : il cite un autre élève",
            Self::TexteFamilleSante => "texte famille refusé : il contient une information de santé",
            Self::TexteFamilleInsulte => "texte famille refusé : propos injurieux à citer entre guillemets ou à reformuler",
            Self::CategorieInconnue => "catégorie de fait inconnue ou inactive",
            Self::PunitionInterdite => "punition interdite (zéro, lignes, punition collective ou pénalité financière)",
            Self::TypePunitionInconnu => "type de punition inconnu ou inactif",
            Self::ExclusionHorsAppel => "une exclusion ponctuelle de cours se saisit depuis l'appel",
            Self::TravailObligatoire => "travail demandé obligatoire pour cette punition",
            Self::DureeHorsBornes => "durée de retenue hors bornes (15 à 480 minutes, retenue seulement)",
            Self::PunitionTerminee => "punition déjà faite, annulée ou levée",
            Self::PasUneRetenue => "cette punition n'est pas une retenue",
            Self::SeanceComplete => "séance de retenue complète",
            Self::SeanceIndisponible => "séance de retenue passée, tenue ou annulée",
            Self::SeanceMalFormee => "séance de retenue mal formée (horaires, lieu ou capacité)",
            Self::EleveIndisponible => "l'élève n'est pas disponible à cette heure (cours, stage ou autre retenue)",
            Self::PreavisInsuffisant => "préavis insuffisant pour prévenir la famille",
            Self::DejaAffectee => "punition déjà affectée à une séance",
            Self::DescriptionObligatoire => "description de l'objet obligatoire",
            Self::DejaRendu => "objet déjà rendu",
            Self::ContestationOuverte => "une contestation est déjà en cours pour cette punition",
            Self::ContestationHorsDelai => "contestation hors délai",
            Self::SalleOccupee => "salle déjà occupée à cette heure",
            Self::ModeNonAdmis => "mode de remise non admis pour cette pièce (remise contre signature ou recommandé exigés)",
            Self::HorsCompetence => "sanction hors de la compétence du chef d'établissement seul",
            Self::ServiceAnnexe => "service annexe à préciser pour une exclusion de service, et seulement pour elle",
            Self::DureeExclusion => "durée d'exclusion de 1 à 8 jours, pour une exclusion temporaire seulement",
            Self::DebutExclusion => "date de début de l'exclusion invalide (au plus tôt le jour de la décision)",
            Self::HeuresResponsabilisation => "mesure de responsabilisation : de 1 à 20 heures, et seulement pour elle",
            Self::SursisNonAdmis => "sursis non admis pour cette sanction ou mal formé",
            Self::AlternativeNonAdmise => "mesure alternative proposée seulement pour une exclusion temporaire",
            Self::MotivationTropCourte => "motivation trop courte : faits retenus et raisons du choix",
            Self::MentionManquante => "mention obligatoire absente de la pièce",
            Self::RenoncementImpossible => "les faits imposent l'engagement d'une procédure : renoncement impossible",
            Self::DejaPoursuivi => "ces faits fondent déjà une procédure pour cet élève (non bis in idem)",
            Self::EleveNonImplique => "l'élève n'est pas auteur présumé de ce fait",
            Self::DecisionImpossible => "décision impossible : la liste « avant de pouvoir décider » n'est pas complète",
            Self::MesureHorsDelai => "mesure conservatoire au-delà du délai de défense",
            Self::MesureEnCours => "une mesure conservatoire est déjà en cours",
            Self::DestinataireManquant => "destinataire dû manquant ou inconnu",
            Self::PieceNonAdmise => "cette pièce ne peut pas être émise à ce stade de la procédure",
            Self::DejaRepondu => "demande déjà traitée",
            Self::ReserveeFamille => "dépôt réservé à l'élève et à ses représentants légaux",
            Self::PasDeSursis => "cette sanction n'est pas assortie d'un sursis",
            Self::SursisEchu => "le sursis n'est plus révocable : les nouveaux faits sont postérieurs à la durée de révocabilité",
            Self::SursisDejaRevoque => "ce sursis a déjà été révoqué",
            Self::NiveauInsuffisant => "révocation impossible : les nouveaux faits doivent être passibles d'une sanction de niveau égal ou supérieur (R511-13-1)",
            Self::RevocationReserveeConseil => "seul le conseil de discipline révoque le sursis d'une exclusion définitive",
            Self::PlafondHuitJours => "exécution cumulée au-delà de huit jours d'exclusion (R511-13-1)",
            Self::MemeProcedure => "la révocation suppose une nouvelle procédure, pour d'autres faits",
            Self::SanctionNonNotifiee => "la sanction n'est pas notifiée : rien à exécuter",
            Self::AccordManquant => "exécution hors temps scolaire : l'accord de l'élève ou de ses représentants est requis (R511-13 II)",
            Self::ConventionManquante => "mesure dans une structure partenaire : la convention signée est requise (R511-13 II)",
            Self::HeuresDepassees => "une mesure de responsabilisation ne dépasse pas vingt heures, ni les heures prévues",
            Self::PasUneResponsabilisation => "cette sanction n'est pas une mesure de responsabilisation",
            Self::AlternativeAbsente => "aucune mesure alternative n'a été proposée pour cette sanction",
            Self::EngagementNonSigne => "la mesure alternative suppose l'engagement signé de l'élève (R511-13 III)",
            Self::SuspensionTropLongue => "une suspension conservatoire de l'accès dure cinq jours au plus (R421-12-1)",
            Self::RemiseRefusee => "remise refusée : cette personne n'est pas autorisée à prendre l'élève aujourd'hui (R-DS41)",
            Self::StructureInconnue => "structure partenaire inconnue ou retirée de l'annuaire",
            Self::PasDExclusion => "cette sanction n'est pas une exclusion temporaire",
            Self::DatesExecution => "dates d'exécution invalides",
            Self::SeanceAccueilInvalide => "séance d'accueil des exclus invalide, complète ou hors de la période d'exclusion",
            Self::PorteeNonAdmise => "portée d'une mesure conservatoire : l'établissement, l'internat ou la demi-pension",
            Self::ReponseEchue => "le délai de deux mois est écoulé : le silence vaut acceptation de la demande (R511-13 IV)",
            Self::RevueGelInvalide => "un gel commence au plus tard aujourd'hui et se revoit dans les douze mois",
            Self::GelLeve => "ce gel est déjà levé",
            Self::DemandeEnCours => "une demande d'effacement est déjà en cours pour cet élève",
            Self::DemandeDejaDecidee => "cette demande d'effacement est déjà décidée",
            Self::DemandeurNonQualifie => "seuls l'élève majeur et les titulaires de l'autorité parentale demandent l'effacement",
            Self::RienAEffacer => "aucune sanction de cet élève n'est visée par l'effacement",
            Self::FinScolariteDejaConstatee => "le terme de la scolarité de cet élève est déjà constaté",
            Self::PasEffacee => "cette sanction n'est pas effacée",
            Self::ArchiveEliminee => "ce texte archivé a atteint son sort final : il est éliminé",
            Self::SeanceDateInvalide => "la séance doit laisser le délai de convocation et se tenir dans les quatre mois",
            Self::SeanceFigee => "cette séance est tenue, reportée ou annulée : elle ne change plus",
            Self::SeanceNonOuverte => "la séance n'est pas ouverte",
            Self::ProcedureHorsSeance => "cette procédure n'est pas inscrite à cette séance",
            Self::ProcedureNonSaisie => "la procédure n'est pas devant le conseil de discipline",
            Self::CompositionIncomplete => "la composition du conseil est incomplète",
            Self::NonMembre => "cette personne ne siège pas à cette séance",
            Self::MembreEnDouble => "cette personne siège déjà à ce titre",
            Self::SuppleantInvalide => "un suppléant remplace un titulaire de la même qualité",
            Self::ConvocationTardive => "une partie n'a pas reçu sa convocation au moins cinq jours avant la séance",
            Self::QuorumNonAtteint => "le quorum n'est pas atteint : la séance doit être reportée",
            Self::ReportHorsFenetre => "la nouvelle séance se tient entre cinq et dix jours après la première",
            Self::VoteIncoherent => "les comptes du vote ne correspondent pas aux membres présents",
            Self::VoixPreponderante => "partage des voix : le sens de la voix prépondérante du président est requis",
            Self::PropositionNonAdoptee => "aucune proposition adoptée ne correspond à cette décision",
            Self::AccesMembreClos => "l'accès des membres au dossier est clos",
            Self::PvSigne => "le procès-verbal est signé : il ne change plus",
            Self::PvNonSigne => "le procès-verbal n'est pas encore signé par le président et le secrétaire",
            Self::RecoursTranche => "ce recours est déjà tranché",
            Self::RecoursNonAdmis => "ce recours ne vise pas cette décision",
            Self::ConseilConsultatif => "dans le privé, le conseil rend un avis : la décision du chef d'établissement suit",
            Self::SeanceAVenir => "une séance ne s'ouvre qu'à sa date",
            Self::SiegesDepasses => "la composition dépasse le nombre de sièges de cette qualité",
            Self::ProceduresEnAttente => "une procédure inscrite à la séance n'est pas encore tranchée",
            Self::InstancePublique => "le conseil départemental, le recteur et la copie au recteur relèvent du public",
            Self::AvisManquant => "le conseil n'a pas encore rendu son avis sur cette procédure",
            Self::AvisDejaRendu => "le conseil a déjà rendu son avis sur cette procédure",
            Self::ConseilDecisionnel => "dans le public, le conseil décide lui-même : il ne rend pas d'avis",
            Self::EcartAvisNonMotive => "s'écarter de l'avis du conseil demande un motif écrit",
            Self::BilanHorsDelai => "le bilan se prévoit entre demain et un an",
            Self::EntreeTropAncienne => "une entrée se date au plus soixante jours en arrière",
            Self::SuiviDejaOuvert => "un suivi éducatif est déjà ouvert pour cet élève",
            Self::SuiviClos => "ce suivi est clos",
            Self::NonMembreSuivi => "vous ne faites pas partie de l'équipe de ce suivi",
            Self::ReferentNonPersonnel => "le référent et l'équipe sont des personnels de l'établissement",
            Self::PasUnEngagement => "seul un engagement se signe",
            Self::EngagementDejaSigne => "cet engagement est déjà signé à ce titre",
            Self::TypeMesureInactif => "ce type de mesure n'est pas proposé",
            Self::OrigineMesureInconnue => "l'origine de la mesure ne concerne pas cet élève",
            Self::HorairesRapproches => "les familles ne se croisent pas : quinze minutes au moins entre deux cas",
            Self::HoraireHorsSeance => "l'horaire d'un cas se place dans la demi-journée de la séance",
            Self::CommissionIncomplete => "la commission réunit au moins son président, un personnel et un parent",
            Self::CasEnAttente => "un cas de la séance n'est pas encore examiné",
            Self::DejaRequalifie => "ce dossier de l'ancienne commission est déjà requalifié",
            Self::SignalementsTropNombreux => "trop de signalements envoyés en peu de temps ; la vie scolaire reste joignable",
            Self::SignalementDejaTraite => "ce signalement est déjà traité",
            Self::SituationClose => "la situation est close",
            Self::NonReferent => "réservé aux référents de la situation et à la direction",
            Self::PersonneDejaDesignee => "cet élève a déjà ce rôle dans la situation",
            Self::EloignementSoiMeme => "un éloignement concerne deux élèves différents",
            Self::EloignementDejaPose => "un éloignement de cette portée est déjà en cours entre ces élèves",
            Self::AccordCibleRequis => "une mesure qui contraint l'élève cible exige son accord ou celui de sa famille",
            Self::FaitsDejaEtablis => "les faits de cette situation sont déjà établis",
            Self::FaitsNonEtablis => "les faits ne sont pas établis",
            Self::EngagementsDus => "une suite disciplinaire reste à engager contre un auteur",
            Self::PasUnAuteur => "cet élève n'est pas auteur présumé dans la situation",
            Self::NonInformationNonMotivee => "ne pas informer la famille exige un motif de la direction",
            Self::ReferentRequis => "une situation garde au moins un référent",
            Self::VigilanceHorsBornes => "une règle de vigilance compte de 2 à 20 faits sur 7 à 120 jours",
            Self::AlerteClose => "cette alerte est close",
            Self::SuiviEleveTropLong => "on suit un élève 90 jours au plus",
            Self::SuiviEleveDejaEnCours => "vous suivez déjà cet élève",
            Self::SanctionDejaEffacee => "cette sanction est déjà effacée (R511-13 IV) : rien à enregistrer",
            Self::RepriseDejaTraitee => "cette ligne de l'ancienne génération est déjà traitée",
        }
    }
}

impl fmt::Display for Refus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

/// Texte libre obligatoire : rogné, non vide, borné, sans caractère de contrôle (sauf retour à la ligne et tabulation).
pub fn texte(v: &str, max: usize) -> Result<String, Refus> {
    let t = v.trim();
    if t.is_empty() {
        return Err(Refus::TexteVide);
    }
    texte_borne(t, max).map(str::to_string)
}

/// Texte libre facultatif : `None` ou vide → `None`.
pub fn texte_facultatif(v: Option<&str>, max: usize) -> Result<Option<String>, Refus> {
    match v.map(str::trim) {
        None | Some("") => Ok(None),
        Some(t) => texte_borne(t, max).map(|t| Some(t.to_string())),
    }
}

fn texte_borne(t: &str, max: usize) -> Result<&str, Refus> {
    if t.chars().count() > max {
        return Err(Refus::TexteTropLong);
    }
    if t.chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t' && c != '\r')
    {
        return Err(Refus::CaractereInterdit);
    }
    Ok(t)
}

/// Date d'un fait déclaré (DV-18) : ni dans le futur (au-delà de la tolérance d'horloge), ni plus ancienne que
/// [`ANCIENNETE_MAX_JOURS`]. `maintenant` est l'horloge du serveur (R-DS10 : jamais celle du client).
pub fn date_du_fait(survenu_le: DateTime<Utc>, maintenant: DateTime<Utc>) -> Result<(), Refus> {
    if survenu_le > maintenant + Duration::minutes(AVANCE_MAX_MINUTES) {
        return Err(Refus::DateFuture);
    }
    if survenu_le < maintenant - Duration::days(ANCIENNETE_MAX_JOURS) {
        return Err(Refus::DateTropAncienne);
    }
    Ok(())
}

/// Une personne rattachée à un fait : un élève, un adulte de l'établissement (personne du cœur), ou une personne
/// extérieure décrite sans compte (« un jeune extérieur », « un parent »).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cible {
    Eleve(uuid::Uuid),
    Personne(uuid::Uuid),
    Externe(String),
}

/// Contrôle de la liste des personnes d'une déclaration : au moins un élève (un fait sans élève n'est pas un incident
/// disciplinaire), au plus [`bornes::PERSONNES_PAR_INCIDENT`], aucune personne deux fois (même avec deux rôles : un
/// seul rôle actif par personne et par incident, le changement de rôle se fait par DIS-124).
pub fn personnes_declarees(personnes: &[(Cible, RoleImplique)]) -> Result<(), Refus> {
    if personnes.is_empty() {
        return Err(Refus::AucunePersonne);
    }
    if personnes.len() > bornes::PERSONNES_PAR_INCIDENT {
        return Err(Refus::TropDePersonnes);
    }
    if !personnes.iter().any(|(c, _)| matches!(c, Cible::Eleve(_))) {
        return Err(Refus::AucunEleve);
    }
    let mut vus: Vec<&Cible> = Vec::new();
    for (c, _) in personnes {
        if let Cible::Externe(l) = c {
            texte(l, bornes::PERSONNE_EXTERNE).map_err(|_| Refus::ImpliqueMalForme)?;
            continue;
        }
        if vus.contains(&c) {
            return Err(Refus::PersonneEnDouble);
        }
        vus.push(c);
    }
    Ok(())
}

/// Transitions d'un incident.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Geste {
    PrendreEnCharge,
    DeciderSuite,
    Clore,
    ClasserSansSuite,
    Fusionner,
    ModifierPersonnes,
}

/// État atteint par un geste, ou refus. Un incident clos, classé ou fusionné ne bouge plus (on en ouvre un autre :
/// rien ne se réécrit, DV-16).
pub fn transition(etat: EtatIncident, geste: Geste) -> Result<EtatIncident, Refus> {
    use EtatIncident::*;
    match (etat, geste) {
        (Declare | PrisEnCharge, Geste::PrendreEnCharge) => Ok(PrisEnCharge),
        (Declare | PrisEnCharge, Geste::DeciderSuite | Geste::ModifierPersonnes) => {
            Ok(PrisEnCharge)
        }
        (Declare | PrisEnCharge, Geste::Clore) => Ok(Clos),
        (Declare | PrisEnCharge, Geste::ClasserSansSuite) => Ok(ClasseSansSuite),
        (Declare | PrisEnCharge, Geste::Fusionner) => Ok(Fusionne),
        _ => Err(Refus::TransitionInterdite),
    }
}

/// Suite décidée pour un impliqué : admise pour son rôle (§8.2) ; une procédure n'est **engagée** que par la
/// direction (la vie scolaire la **demande**).
pub fn suite_admise(
    nature: NatureSuite,
    role: RoleImplique,
    decideur_direction: bool,
) -> Result<(), Refus> {
    if !nature.admise_pour(role) {
        return Err(Refus::SuiteNonAdmise);
    }
    if nature.reservee_direction() && !decideur_direction {
        return Err(Refus::SuiteReserveeDirection);
    }
    Ok(())
}

/// Motif obligatoire d'une suite « aucune » et de tout classement sans suite (R-DS8).
pub fn motif_requis(nature: NatureSuite) -> bool {
    matches!(nature, NatureSuite::Aucune)
}

/// Clôture : chaque élève impliqué dont le rôle attend une suite en a une (individualisation, R-DS1).
pub fn cloture_possible(impliques: &[(RoleImplique, bool)]) -> Result<(), Refus> {
    if impliques
        .iter()
        .any(|(role, a_une_suite)| role.attend_une_suite() && !a_une_suite)
    {
        return Err(Refus::SuitesManquantes);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use uuid::Uuid;

    fn t(h: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 20, h, 0, 0).unwrap()
    }

    #[test]
    fn textes_bornes() {
        assert_eq!(texte("  ", 10), Err(Refus::TexteVide));
        assert_eq!(texte("abcdefghijk", 10), Err(Refus::TexteTropLong));
        assert_eq!(texte("a\u{0007}b", 10), Err(Refus::CaractereInterdit));
        assert_eq!(texte(" ligne 1\nligne 2 ", 40).unwrap(), "ligne 1\nligne 2");
        assert_eq!(texte_facultatif(Some("  "), 3), Ok(None));
        // Une borne en caractères, pas en octets.
        assert!(texte(&"é".repeat(300), bornes::OBSERVATION).is_ok());
    }

    #[test]
    fn dates_du_fait() {
        let maintenant = t(12);
        assert!(date_du_fait(t(11), maintenant).is_ok());
        assert!(
            date_du_fait(maintenant + Duration::minutes(5), maintenant).is_ok(),
            "horloge en avance"
        );
        assert_eq!(date_du_fait(t(13), maintenant), Err(Refus::DateFuture));
        assert_eq!(
            date_du_fait(
                maintenant - Duration::days(ANCIENNETE_MAX_JOURS + 1),
                maintenant
            ),
            Err(Refus::DateTropAncienne)
        );
    }

    #[test]
    fn personnes() {
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        assert_eq!(personnes_declarees(&[]), Err(Refus::AucunePersonne));
        assert_eq!(
            personnes_declarees(&[(Cible::Personne(a), RoleImplique::Victime)]),
            Err(Refus::AucunEleve)
        );
        assert_eq!(
            personnes_declarees(&[
                (Cible::Eleve(a), RoleImplique::AuteurPresume),
                (Cible::Eleve(a), RoleImplique::Victime)
            ]),
            Err(Refus::PersonneEnDouble)
        );
        assert!(personnes_declarees(&[
            (Cible::Eleve(a), RoleImplique::AuteurPresume),
            (Cible::Eleve(b), RoleImplique::Victime),
            (
                Cible::Externe("un jeune extérieur".into()),
                RoleImplique::Implique
            ),
            (Cible::Externe("un parent".into()), RoleImplique::Temoin),
        ])
        .is_ok());
        assert_eq!(
            personnes_declarees(&[
                (Cible::Eleve(a), RoleImplique::AuteurPresume),
                (Cible::Externe(" ".into()), RoleImplique::Implique)
            ]),
            Err(Refus::ImpliqueMalForme)
        );
    }

    #[test]
    fn machine_d_etats() {
        use EtatIncident::*;
        assert_eq!(
            transition(Declare, Geste::PrendreEnCharge),
            Ok(PrisEnCharge)
        );
        assert_eq!(transition(PrisEnCharge, Geste::Clore), Ok(Clos));
        for fini in [Clos, ClasseSansSuite, Fusionne] {
            for g in [
                Geste::PrendreEnCharge,
                Geste::DeciderSuite,
                Geste::Clore,
                Geste::Fusionner,
                Geste::ModifierPersonnes,
            ] {
                assert_eq!(
                    transition(fini, g),
                    Err(Refus::TransitionInterdite),
                    "{fini:?} {g:?}"
                );
            }
        }
    }

    #[test]
    fn suites_et_cloture() {
        assert_eq!(
            suite_admise(NatureSuite::Procedure, RoleImplique::AuteurPresume, false),
            Err(Refus::SuiteReserveeDirection)
        );
        assert!(suite_admise(
            NatureSuite::DemandeProcedure,
            RoleImplique::AuteurPresume,
            false
        )
        .is_ok());
        assert!(suite_admise(NatureSuite::Procedure, RoleImplique::AuteurPresume, true).is_ok());
        assert_eq!(
            suite_admise(NatureSuite::Punition, RoleImplique::Victime, true),
            Err(Refus::SuiteNonAdmise)
        );
        assert_eq!(
            cloture_possible(&[
                (RoleImplique::AuteurPresume, true),
                (RoleImplique::Victime, false)
            ]),
            Err(Refus::SuitesManquantes)
        );
        assert!(cloture_possible(&[
            (RoleImplique::AuteurPresume, true),
            (RoleImplique::Temoin, false)
        ])
        .is_ok());
    }
}
