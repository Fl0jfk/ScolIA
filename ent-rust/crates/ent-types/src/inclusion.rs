//! Inclusion (socle 35) : types partagés avec le web. Routes `ent-api/src/inclusion_in1.rs`. Aucune logique métier.

use serde::{Deserialize, Serialize};

/// Capacités de l'appelant dans l'inclusion (`GET /inclusion/mes-acces`) : sert à composer le menu, jamais à
/// décider (chaque route revérifie). `gestion` vaut `droit` (direction), `referent` ou rien.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MesAccesInclusionDto {
    #[serde(default)]
    pub gestion: Option<String>,
    #[serde(default)]
    pub coordonnateur_upe2a: bool,
    #[serde(default)]
    pub accompagnant: bool,
    #[serde(default)]
    pub lecture_mesures: bool,
    #[serde(default)]
    pub famille: bool,
    #[serde(default)]
    pub eleve: bool,
}

/// Documents pour lesquels un modèle traduit peut être validé (liste fermée, la même que `ent-db::inclusion_in8d::DOCUMENTS` :
/// un test de parité le vérifie).
pub const DOCUMENTS_MODELES: [&str; 5] = [
    "convocation_reunion",
    "invitation_ess",
    "information_dispositif",
    "accord_famille",
    "compte_rendu_reunion",
];

/// Longueur maximale du texte d'un modèle, en points de code (comme `ent-db`).
pub const TEXTE_MODELE_MAX: usize = 8000;

/// Dernière version validée d'un modèle (`GET /inclusion/modeles-traduits`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeleTraduitDto {
    pub id: uuid::Uuid,
    pub code: String,
    pub langue: String,
    pub version: i32,
    pub texte: String,
    pub valide_le: chrono::DateTime<chrono::Utc>,
}

/// Corps de `POST /inclusion/modeles-traduits` : crée la version suivante (inaltérable).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouveauModeleTraduitDto {
    pub code: String,
    pub langue: String,
    pub texte: String,
}

/// Réglages d'inclusion de l'établissement (`GET /inclusion/parametres`) ; `version` 0 = rien enregistré (défauts).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParametresInclusionDto {
    pub mode_document: String,
    pub rappel_jours: i32,
    pub delai_convocation_jours: i32,
    #[serde(default)]
    pub organisation_aesh_code: Option<String>,
    #[serde(default)]
    pub organisation_aesh_libelle: Option<String>,
    pub version: i32,
}

/// Corps de `PUT /inclusion/parametres` : `version_lue` périmée = 409.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModifierParametresInclusionDto {
    pub version_lue: i32,
    pub mode_document: String,
    pub rappel_jours: i32,
    pub delai_convocation_jours: i32,
    pub organisation_aesh_code: Option<String>,
    pub organisation_aesh_libelle: Option<String>,
}

/// Référent de l'inclusion (`GET /inclusion/referents`) : `au` vide = en fonction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferentInclusionDto {
    pub id: uuid::Uuid,
    pub agent_id: uuid::Uuid,
    pub nom: String,
    #[serde(default)]
    pub prenom: Option<String>,
    pub du: chrono::NaiveDate,
    #[serde(default)]
    pub au: Option<chrono::NaiveDate>,
    pub actif: bool,
}

/// Corps de `POST /inclusion/referents` : désigne un agent (direction seule ; jamais soi-même).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignerReferentDto {
    pub agent_id: uuid::Uuid,
}

/// Mesure diffusée à l'élève (libellé du catalogue seulement : ni dispositif, ni diagnostic).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MesureServieDto {
    pub code: String,
    pub libelle: String,
}

/// Élève d'une classe du professeur ayant une mesure en vigueur (`GET /inclusion/mes-eleves-amenages`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EleveAmenageDto {
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    #[serde(default)]
    pub classe: Option<String>,
    pub mesures: Vec<MesureServieDto>,
    /// J'ai accusé lecture de toutes les versions en vigueur.
    pub lu: bool,
}

/// Plage d'accompagnement hebdomadaire (`jour_semaine` 1 = lundi … 7 = dimanche ; heures « HH:MM:SS »).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlageAccompagnementDto {
    pub nature: String,
    pub jour_semaine: i16,
    pub debut: String,
    pub fin: String,
}

/// Élève que j'accompagne (`GET /inclusion/mes-accompagnes`) : plages et libellés des mesures seulement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonAccompagneDto {
    pub accompagnement_id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub type_accompagnement: String,
    #[serde(default)]
    pub plages: Vec<PlageAccompagnementDto>,
    #[serde(default)]
    pub mesures: Vec<MesureServieDto>,
}

/// Note d'accompagnement (`GET /inclusion/accompagnements/{id}/notes`, 200 au plus, récentes d'abord).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteAccompagnementDto {
    pub id: uuid::Uuid,
    pub cree_le: chrono::DateTime<chrono::Utc>,
    pub texte: String,
}

/// Corps de `POST /inclusion/accompagnements/{id}/notes` : note inaltérable de 1 à 600 caractères.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouvelleNoteAccompagnementDto {
    pub texte: String,
}

/// Longueur maximale d'une note d'accompagnement, en points de code (comme `ent-db::inclusion_in4a::NOTE_MAX`).
pub const NOTE_ACCOMPAGNEMENT_MAX: usize = 600;

/// Décision d'une réunion tenue, telle que le serveur la montre à un participant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionReunionDto {
    pub decision: String,
    #[serde(default)]
    pub mesure_code: Option<String>,
    #[serde(default)]
    pub mesure_libelle: Option<String>,
}

/// Texte générique validé de la convocation dans la langue demandée (jamais de donnée d'élève).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeleConvocationDto {
    pub id: uuid::Uuid,
    pub code: String,
    pub langue: String,
    pub version: i32,
    pub texte: String,
    pub valide_le: chrono::DateTime<chrono::Utc>,
}

/// Réunion à laquelle je suis convoqué (`GET /inclusion/mes-convocations`, 100 au plus, récentes d'abord).
/// `heure` : « HH:MM:SS » ; `modele_traduit` : famille et élève seulement, absent sans modèle validé.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaConvocationDto {
    pub reunion_id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub nature: String,
    pub jour: chrono::NaiveDate,
    #[serde(default)]
    pub heure: Option<String>,
    #[serde(default)]
    pub lieu: Option<String>,
    pub statut: String,
    pub qualite: String,
    #[serde(default)]
    pub releve: Option<Vec<DecisionReunionDto>>,
    #[serde(default)]
    pub modele_traduit: Option<ModeleConvocationDto>,
}

/// Mesure d'un élève expliquée avec des mots simples (`GET /inclusion/mes-mesures?eleve=`). `avis` : dernier avis de
/// l'élève (`aide`, `gene`, `ne_sait_pas`), rendu **à l'élève seulement** ; la famille ne le voit jamais.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaMesureDto {
    pub code: String,
    pub libelle: String,
    pub explication: String,
    #[serde(default)]
    pub avis: Option<String>,
}

/// Corps de `POST /inclusion/mesures/retour` : l'avis de l'élève sur une mesure (l'élève lui-même seulement).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DonnerRetourDto {
    pub eleve_id: uuid::Uuid,
    pub code: String,
    pub avis: String,
}

/// Pistes d'un dossier d'inclusion (liste fermée, comme `ent-db::inclusion_in2::PISTES`).
pub const PISTES_DOSSIER: [&str; 3] = ["ppre", "pap", "mdph"];
/// Motifs de clôture d'un dossier (liste fermée, comme `ent-db::inclusion_in2::MOTIFS_FIN`).
pub const MOTIFS_CLOTURE: [&str; 5] = ["besoin_couvert", "depart", "passage_pps", "refus", "sans_suite"];

/// Besoin signalé en attente de traitement (`GET /inclusion/besoins`, 200 au plus, anciens d'abord).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BesoinDto {
    pub id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub signale_le: chrono::DateTime<chrono::Utc>,
    pub texte: String,
}

/// Corps de `POST /inclusion/dossiers` : ouvre un dossier (un seul ouvert par élève et par piste).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OuvrirDossierDto {
    pub eleve_id: uuid::Uuid,
    pub piste: String,
    pub echeance: Option<chrono::NaiveDate>,
    pub besoin_id: Option<uuid::Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EtapeDossierDto {
    pub etape: String,
    pub le: chrono::DateTime<chrono::Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvisDossierDto {
    pub demande_le: chrono::DateTime<chrono::Utc>,
    #[serde(default)]
    pub sens: Option<String>,
    #[serde(default)]
    pub rendu_le: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionResumeDto {
    pub id: uuid::Uuid,
    pub numero: i32,
    pub cree_le: chrono::DateTime<chrono::Utc>,
    #[serde(default)]
    pub soumise_le: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub abandonnee_le: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub en_vigueur_du: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub en_vigueur_au: Option<chrono::NaiveDate>,
}

/// Dossier d'inclusion (`GET /inclusion/dossiers` : sans détail ; `GET /inclusion/dossiers/{id}` : étapes, avis, versions).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DossierDto {
    pub id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub piste: String,
    pub etape: String,
    #[serde(default)]
    pub echeance: Option<chrono::NaiveDate>,
    pub ouvert_le: chrono::DateTime<chrono::Utc>,
    #[serde(default)]
    pub clos_le: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub motif_fin: Option<String>,
    #[serde(default)]
    pub etapes: Vec<EtapeDossierDto>,
    #[serde(default)]
    pub avis: Vec<AvisDossierDto>,
    #[serde(default)]
    pub versions: Vec<VersionResumeDto>,
}

/// Corps de `POST /inclusion/dossiers/{id}/cloture`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClorerDossierDto {
    pub motif: String,
}

// ── Réunions et bilans (socle 35, W4) ─────────────────────────────────────────────────────────────────────────────

/// Natures de réunion acceptées par le serveur (`ent-db::inclusion_in5a::NATURES`).
pub const NATURES_REUNION: [&str; 4] = ["equipe_educative", "ess", "suivi", "bilan"];
/// Qualités de convoqué (`QUALITES`).
pub const QUALITES_CONVOQUE: [&str; 10] = [
    "famille",
    "eleve",
    "enseignant_referent",
    "professeur",
    "aesh",
    "cpe",
    "infirmiere",
    "psychologue",
    "direction",
    "autre",
];
/// Motifs d'annulation (`MOTIFS_ANNULATION`).
pub const MOTIFS_ANNULATION_REUNION: [&str; 4] =
    ["indisponibilite", "famille_absente", "sans_objet", "autre"];
/// Décisions codées d'un relevé (`DECISIONS`).
pub const DECISIONS_REUNION: [&str; 5] = [
    "mesure_ajoutee",
    "mesure_retiree",
    "demande_mdph",
    "orientation",
    "autre",
];
/// Longueur maximale d'un compte rendu ou d'un bilan, en points de code (`COMPTE_RENDU_MAX`, `BILAN_MAX`).
pub const TEXTE_REUNION_MAX: usize = 4000;

/// Corps de `POST /inclusion/reunions`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanifierReunionDto {
    pub eleve_id: uuid::Uuid,
    pub nature: String,
    pub jour: chrono::NaiveDate,
    #[serde(default)]
    pub heure: Option<chrono::NaiveTime>,
    #[serde(default)]
    pub lieu: Option<String>,
    #[serde(default)]
    pub dossier_id: Option<uuid::Uuid>,
}

/// Corps de `POST /inclusion/reunions/{id}/report`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReporterReunionDto {
    pub jour: chrono::NaiveDate,
    #[serde(default)]
    pub heure: Option<chrono::NaiveTime>,
}

/// Corps de `POST /inclusion/reunions/{id}/annulation`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnulerReunionDto {
    pub motif: String,
}

/// Corps de `POST /inclusion/reunions/{id}/convoques` : agent avec compte **ou** nom d'un intervenant extérieur pour
/// le personnel ; un compte (`user_id`) pour la famille et l'élève.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AjouterConvoqueDto {
    pub qualite: String,
    #[serde(default)]
    pub agent_id: Option<uuid::Uuid>,
    #[serde(default)]
    pub user_id: Option<uuid::Uuid>,
    #[serde(default)]
    pub nom_externe: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresenceReunionDto {
    pub participant_id: uuid::Uuid,
    pub present: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionSaisieDto {
    pub decision: String,
    #[serde(default)]
    pub mesure_code: Option<String>,
}

/// Corps de `POST /inclusion/reunions/{id}/tenue`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TenirReunionDto {
    #[serde(default)]
    pub presences: Vec<PresenceReunionDto>,
    #[serde(default)]
    pub decisions: Vec<DecisionSaisieDto>,
}

/// Convoqué d'une réunion (`libelle` : agent ou extérieur ; absent pour la famille et l'élève).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConvoqueReunionDto {
    pub id: uuid::Uuid,
    pub qualite: String,
    #[serde(default)]
    pub libelle: Option<String>,
    #[serde(default)]
    pub present: Option<bool>,
}

/// Réunion d'un élève, vue de la gestion (`GET /inclusion/reunions?eleve=`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReunionDto {
    pub id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub nature: String,
    pub jour: chrono::NaiveDate,
    #[serde(default)]
    pub heure: Option<String>,
    #[serde(default)]
    pub lieu: Option<String>,
    pub statut: String,
    #[serde(default)]
    pub annulee_motif: Option<String>,
    #[serde(default)]
    pub reports: i16,
    #[serde(default)]
    pub diffuse_le: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub convoques: Vec<ConvoqueReunionDto>,
    #[serde(default)]
    pub decisions: Vec<DecisionReunionDto>,
}

/// Compte rendu scellé d'une réunion tenue (le premier, puis les compléments).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompteRenduReunionDto {
    pub id: uuid::Uuid,
    pub le: chrono::DateTime<chrono::Utc>,
    pub texte: String,
}

/// Corps de `POST /inclusion/reunions/{id}/comptes-rendus`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouveauCompteRenduDto {
    pub texte: String,
}

/// Réponse (201) de `POST …/comptes-rendus` ; `avertissement` : le texte semble nommer un trouble.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompteRenduAjouteDto {
    pub id: uuid::Uuid,
    #[serde(default)]
    pub avertissement: bool,
}

/// Corps de `POST /inclusion/reunions/{id}/bilans/demande`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemanderBilansDto {
    #[serde(default)]
    pub limite: Option<chrono::NaiveDate>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BilanDemandeDto {
    pub reunion_id: uuid::Uuid,
    #[serde(default)]
    pub limite: Option<chrono::NaiveDate>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BilanReunionDto {
    pub id: uuid::Uuid,
    pub auteur: uuid::Uuid,
    pub matiere: String,
    pub texte: String,
    pub le: chrono::DateTime<chrono::Utc>,
}

/// `GET /inclusion/reunions/{id}/bilans` (gestion ; lecture tracée).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BilansReunionDto {
    #[serde(default)]
    pub demande: Option<BilanDemandeDto>,
    #[serde(default)]
    pub bilans: Vec<BilanReunionDto>,
}

/// Corps de `POST /inclusion/reunions/{id}/bilans`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouveauBilanDto {
    pub matiere: String,
    pub texte: String,
}

/// `GET /inclusion/mes-bilans-a-rediger` : réunions pour lesquelles on me demande un bilan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BilanARedigerDto {
    pub reunion_id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub jour: chrono::NaiveDate,
    #[serde(default)]
    pub limite: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub deja_rediges: Vec<String>,
}
