//! # Brique `discipline` (socle 13, D-026)
//!
//! Conception : `docs/socles/13_DISCIPLINE.md` (branche `ent-socle-13-conception`), lot **D1** « brique et
//! incidents » (§27.1), puis lot **D2** « punitions et retenues » (module [`punitions`]), puis lot **D3** « procédure du chef d'établissement et sanctions » (module [`procedures`]), puis lot **D4** « exécution » (module [`execution`]), puis lot **D7** « effacement, gel, archives, droits » (module [`effacement`]), puis lot **D5** « conseil de discipline » (module [`conseil`]), puis lot **D8** « suivi éducatif et commission éducative » (module [`educatif`]). Cette crate porte la partie **pure** de la brique : vocabulaire fermé (§7.1, §25), règles de
//! saisie et de traitement (R-DS1, R-DS5, R-DS6, R-DS10, R-DS20, R-DS21), contrôle de contenu, projections par
//! lecteur (§15, §21.2) et événements déclarés dans la brique (§22). Elle n'a **aucune** dépendance de base ni de
//! réseau : ses règles sont testées sans PostgreSQL.
//!
//! Le dépôt (tables `ent_dis_*` des migrations 2262 et 2263, RLS, outbox, journal) vit dans
//! `ent-db/src/discipline_d1.rs`, et les routes dans `ent-api/src/discipline.rs`, tant que le kit de branchement
//! des briques (D-026, prototype `ent-kit` de la branche `ent-architecture-briques`) n'est pas sur `ENT`.

pub mod conseil;
pub mod contenu;
pub mod educatif;
pub mod effacement;
pub mod evenements;
pub mod execution;
pub mod harcelement;
pub mod projections;
pub mod procedures;
pub mod punitions;
pub mod regles;
pub mod reprise;
pub mod vigilance;
pub mod vocab;

pub use contenu::{controler, exiger_texte_famille, Alerte, NomProtege};
pub use projections::{fait_famille, retour_declarant, FaitFamille, RetourDeclarant};
pub use regles::{bornes, Cible, Geste, Refus};
pub use vocab::{
    Accompagnement, CadreProcedure, CodeFait, EtatIncident, EtatPunition, Gravite, IssueContestation,
    LieuType, NaturePiece, NaturePunition, NatureSuite, ObjetConfisque, Origine, Precision,
    PresenceRetenue, RemisePrevue, RoleImplique, SensObservation,
    CategorieSanction, EtatProcedure, EtatRemise, FondementMesure, InstanceProcedure, ModeRemise,
    MotifEngagement, MotifSaisine, NatureDefense, NaturePieceProcedure, QualiteDestinataire,
    ReponseDemandeProcedure, ReponseSaisine, ServiceAnnexe, Sursis,
    EtatAttendu, EtatResponsabilisation, IssueAlternative, MotifRemiseEleve, MotifSuspension, NatureStructure,
    OrigineResponsabilisation, PorteeMesure, PresenceAccueil, QualiteSuspendu, SourceEtatAttendu,
    DecisionDemande, MotifConsultation, MotifEffacement, MotifGel, QualiteDemandeur,
    AuteurRecours, EtatSeance, FormationConseil, InstanceSeance, IssueRecours, MotifDeport, NatureRecours,
    QualiteAudition, QualiteMembre,
    EtatCasCommission, EtatMesure, EtatSeanceCommission, MotifCommission, MotifSuivi, NatureEntreeSuivi, NatureMesure,
    OrigineMesure, QualiteCommission, VisibiliteSuivi, MotifLectureConfidentielle, SignataireEngagement,
    CadreSignalement, DestinataireTransmission, EtapeSituation, EtatSignalement, EtatSituation, IssueSituation,
    LienSituation, NatureSituation, PorteeEloignement, RoleSituation, SourceSignalement, TypeProtection,
    ClotureAlerte, DestinataireExterne, EtatAlerteVigilance, IndicateurVigilance, ObjetSignalementExterne,
    SensibiliteVigilance,
    AutoriteExterne, RaisonReprise, StatutReprise,
};
