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
    /// Médecin du cercle de soin : peut rendre l'avis d'un dossier PAP (indice de menu, la route juge).
    #[serde(default)]
    pub medecin: bool,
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

/// Nombre maximal de mesures dans une version (comme `ent-db::inclusion_in2b::MESURES_MAX`).
pub const MESURES_VERSION_MAX: usize = 30;

/// Catalogue des mesures proposables (code, libellé), le même que `ent-db::accompagnement::CATALOGUE_AMENAGEMENTS`
/// (parité testée dans `ent-db`). Aucun libellé ne nomme un trouble ou un diagnostic.
pub const CATALOGUE_MESURES: [(&str, &str); 14] = [
    ("tiers_temps", "Tiers-temps"),
    ("police_adaptee", "Police de caractères adaptée"),
    ("agrandissement_sujets", "Sujets agrandis"),
    ("place_premier_rang", "Place au premier rang"),
    ("ordinateur", "Ordinateur pour écrire"),
    ("secretaire", "Secrétaire d'examen"),
    ("lecteur", "Consignes lues à voix haute"),
    ("salle_separee", "Salle séparée"),
    ("pauses_surveillees", "Pauses surveillées"),
    ("consignes_reformulees", "Consignes reformulées"),
    ("calculatrice", "Calculatrice autorisée"),
    ("polycopies_fournis", "Cours polycopiés fournis"),
    ("evaluation_orale", "Évaluation à l'oral possible"),
    ("mise_en_page_aeree", "Évaluations en mise en page aérée"),
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignatureVersionDto {
    pub partie: String,
    pub signe_le: chrono::DateTime<chrono::Utc>,
}

/// Version d'un dossier (`GET /inclusion/versions/{id}`, `GET /inclusion/a-signer`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionDto {
    pub id: uuid::Uuid,
    pub dossier_id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub piste: String,
    pub numero: i32,
    pub empreinte: String,
    #[serde(default)]
    pub soumise_le: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub abandonnee_le: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub en_vigueur_du: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub en_vigueur_au: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub mesures: Vec<MesureServieDto>,
    #[serde(default)]
    pub signatures: Vec<SignatureVersionDto>,
    #[serde(default)]
    pub parties_manquantes: Vec<String>,
    #[serde(default)]
    pub vous_avez_signe: bool,
}

/// Corps de `POST /inclusion/dossiers/{id}/versions`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreerVersionDto {
    pub codes: Vec<String>,
}

/// Corps de `POST /inclusion/versions/{id}/signature` : la partie du signataire et l'empreinte qu'il a lue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignerVersionDto {
    pub partie: String,
    pub empreinte: String,
}

/// Ligne du journal des accès à l'inclusion (`GET /inclusion/journal`, 200 au plus, récentes d'abord).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LigneJournalDto {
    pub id: uuid::Uuid,
    pub le: chrono::DateTime<chrono::Utc>,
    pub acteur_user_id: uuid::Uuid,
    pub acteur_role: String,
    #[serde(default)]
    pub eleve_id: Option<uuid::Uuid>,
    pub objet: String,
    pub action: String,
}

/// Intervenant invité (`GET /inclusion/invites`) ; `etat` : `active`, `a_venir`, `expiree` ou `revoquee`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteDto {
    pub id: uuid::Uuid,
    pub personne_id: uuid::Uuid,
    pub nom: String,
    #[serde(default)]
    pub prenom: Option<String>,
    pub qualite: String,
    pub du: chrono::NaiveDate,
    pub au: chrono::NaiveDate,
    #[serde(default)]
    pub revoque_le: Option<chrono::DateTime<chrono::Utc>>,
    pub nb_eleves: i64,
    #[serde(default)]
    pub etat: String,
}

/// Demande d'avis que voit le médecin : l'élève et la date, jamais la piste ni le besoin (`GET /inclusion/avis-a-rendre`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvisARendreDto {
    pub dossier_id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub demande_le: chrono::DateTime<chrono::Utc>,
}

/// Personne qu'on peut inviter (`GET /inclusion/personnes-invitables?q=`) : nom et prénom seulement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonneInvitableDto {
    pub personne_id: uuid::Uuid,
    pub nom: String,
    #[serde(default)]
    pub prenom: Option<String>,
}

/// Corps de `POST /inclusion/invites` : invite une personne à voir des élèves précis, pour une durée bornée.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouvelleInvitationDto {
    pub personne_id: uuid::Uuid,
    pub qualite: String,
    pub du: Option<chrono::NaiveDate>,
    pub au: chrono::NaiveDate,
    pub eleves: Vec<uuid::Uuid>,
}

/// Nombre maximal d'élèves par invitation et durée maximale en jours (comme `ent-db::inclusion_in1`).
pub const ELEVES_MAX_PAR_INVITATION: usize = 50;
pub const DUREE_MAX_INVITATION_JOURS: i64 = 366;

/// Longueur maximale du texte d'un besoin signalé, en points de code (comme `ent-db::inclusion_in2::TEXTE_MAX`).
pub const BESOIN_TEXTE_MAX: usize = 300;

/// Corps de `POST /inclusion/besoins` : un besoin observé en classe, sans trouble ni diagnostic nommé.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouveauBesoinDto {
    pub eleve_id: uuid::Uuid,
    pub texte: String,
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

/// Élément de `GET /inclusion/reunions/{id}/convocables` : compte famille ou élève que l'on peut convoquer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConvocableDto {
    pub user_id: uuid::Uuid,
    pub qualite: String,
    #[serde(default)]
    pub libelle: Option<String>,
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

// ── Pilotage (socle 35, W5a) ──────────────────────────────────────────────────────────────────────────────────────

/// Seuil de masquage des statistiques (`ent-db::inclusion_in11a::SEUIL_MASQUAGE`).
pub const SEUIL_MASQUAGE_STATS: i64 = 5;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompteEtapeDto {
    pub piste: String,
    pub etape: String,
    pub nombre: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EcheanceDto {
    pub dossier_id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub piste: String,
    pub etape: String,
    pub echeance: chrono::NaiveDate,
    #[serde(default)]
    pub en_retard: bool,
}

/// `GET /inclusion/pilotage/cycle` (gestion) : seules les échéances sont nominatives (et tracées).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableauCycleDto {
    #[serde(default)]
    pub dossiers: Vec<CompteEtapeDto>,
    #[serde(default)]
    pub echeances: Vec<EcheanceDto>,
    #[serde(default)]
    pub echeances_tronquees: bool,
    #[serde(default)]
    pub versions_a_signer: i64,
    #[serde(default)]
    pub mesures_non_lues: i64,
    #[serde(default)]
    pub mesures_a_relancer: i64,
    #[serde(default)]
    pub besoins_en_attente: i64,
    #[serde(default)]
    pub signalements_ouverts: i64,
    #[serde(default)]
    pub reunions_a_clore: i64,
    #[serde(default)]
    pub reunions_a_venir_30j: i64,
    #[serde(default)]
    pub accompagnements_en_cours: i64,
    #[serde(default)]
    pub accompagnements_sans_plage: i64,
    #[serde(default)]
    pub minutes_notifiees: i64,
    #[serde(default)]
    pub minutes_planifiees: i64,
}

/// Cellule des statistiques anonymes : `nombre` absent quand elle compte moins de 5 élèves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CelluleStatDto {
    pub rubrique: String,
    pub cle: String,
    #[serde(default)]
    pub nombre: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConformiteDossierDto {
    pub dossier_id: uuid::Uuid,
    pub piste: String,
    pub etape: String,
    #[serde(default)]
    pub echeance: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub numero_version: Option<i32>,
    #[serde(default)]
    pub en_vigueur: bool,
    #[serde(default)]
    pub en_vigueur_du: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub revision_en_cours: Option<i32>,
    #[serde(default)]
    pub signatures: Vec<String>,
    #[serde(default)]
    pub lectures: i64,
}

/// `GET /inclusion/pilotage/conformite?eleve=` : sans aucun contenu (ni texte, ni décision).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConformiteEleveDto {
    pub eleve_id: uuid::Uuid,
    #[serde(default)]
    pub dossiers: Vec<ConformiteDossierDto>,
    #[serde(default)]
    pub reunions_tenues: i64,
    #[serde(default)]
    pub derniere_reunion: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub accompagnements_en_cours: i64,
    #[serde(default)]
    pub signalements_ouverts: i64,
}

// ── Aménagements d'examens (socle 35, W5b) ────────────────────────────────────────────────────────────────────────

/// Examens acceptés par le serveur (`ent-db::inclusion_in6::EXAMENS`).
pub const EXAMENS: [&str; 5] = ["dnb", "bac", "cap", "bts", "autre"];
/// Longueur maximale du libellé d'une campagne, en points de code (`LIBELLE_MAX`).
pub const LIBELLE_SESSION_MAX: usize = 120;

/// Corps de `POST /inclusion/examens/sessions`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouvelleSessionExamenDto {
    pub examen: String,
    pub libelle: String,
    pub date_limite: chrono::NaiveDate,
    #[serde(default)]
    pub date_examen: Option<chrono::NaiveDate>,
}

/// Réponse (201) de `POST /inclusion/examens/sessions`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionCreeeDto {
    pub id: uuid::Uuid,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionExamenDto {
    pub id: uuid::Uuid,
    pub examen: String,
    pub libelle: String,
    pub date_limite: chrono::NaiveDate,
    #[serde(default)]
    pub date_examen: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub ferme_le: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub demandes_vivantes: i64,
    #[serde(default)]
    pub jours_avant_limite: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidatExamenDto {
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    #[serde(default)]
    pub mesures: i64,
}

/// Corps de `POST /inclusion/examens/sessions/{id}/demandes` ; `reconduire_de` : demande décidée d'un examen antérieur.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreparerDemandeExamenDto {
    pub eleve_id: uuid::Uuid,
    #[serde(default)]
    pub reconduire_de: Option<uuid::Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MesureExamenDto {
    pub code: String,
    /// Absent tant que la décision n'est pas enregistrée.
    #[serde(default)]
    pub accordee: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandeExamenDto {
    pub id: uuid::Uuid,
    pub session_id: uuid::Uuid,
    pub examen: String,
    pub libelle: String,
    pub date_limite: chrono::NaiveDate,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    /// `simplifiee` (toutes les mesures viennent d'une version signée) ou `complete`.
    pub procedure: String,
    /// `preparee`, `signee`, `deposee`, `decidee` (les abandonnées ne sont pas servies).
    pub statut: String,
    #[serde(default)]
    pub reconduite: bool,
    pub empreinte: String,
    #[serde(default)]
    pub mesures: Vec<MesureExamenDto>,
    #[serde(default)]
    pub signee_partie: Option<String>,
    #[serde(default)]
    pub depose_le: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub decision_le: Option<chrono::NaiveDate>,
    /// Famille et élève : cette demande attend leur signature.
    #[serde(default)]
    pub a_signer: bool,
}

/// Corps de `POST /inclusion/examens/demandes/{id}/signature` : l'empreinte **lue** par le signataire.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignerDemandeExamenDto {
    pub empreinte: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionMesureExamenDto {
    pub code: String,
    pub accordee: bool,
}

/// Corps de `POST /inclusion/examens/demandes/{id}/decision` : une réponse par mesure demandée, une seule fois.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionDemandeExamenDto {
    pub mesures: Vec<DecisionMesureExamenDto>,
}

/// Port vers le socle 38 : ce qui est accordé à un élève pour une campagne.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccordeExamenDto {
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    #[serde(default)]
    pub codes_accordes: Vec<String>,
}

/// `GET /inclusion/examens/a-faire` : `motif` = `sans_demande`, `a_signer` ou `a_deposer`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AFaireExamenDto {
    pub session_id: uuid::Uuid,
    pub libelle: String,
    pub date_limite: chrono::NaiveDate,
    #[serde(default)]
    pub jours_avant_limite: i64,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub motif: String,
}

// ── Dossier de liaison entre établissements (socle 35, W5c) ───────────────────────────────────────────────────────

/// Longueur maximale du nom de l'établissement correspondant, en points de code (`CORRESPONDANT_MAX`).
pub const CORRESPONDANT_LIAISON_MAX: usize = 120;
/// Modes de transmission d'un dossier de départ.
pub const MODES_TRANSMISSION: [&str; 2] = ["papier", "lien"];
/// Nombre maximal de mesures d'un dossier reçu (`ent-db::inclusion_in2b::MESURES_MAX`).
pub const MESURES_LIAISON_MAX: usize = 30;

/// Corps de `POST /inclusion/liaisons` (départ).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposerLiaisonDto {
    pub eleve_id: uuid::Uuid,
    pub correspondant: String,
}

/// Corps de `POST /inclusion/liaisons/arrivee`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecevoirLiaisonDto {
    pub eleve_id: uuid::Uuid,
    pub correspondant: String,
    pub codes: Vec<String>,
}

/// Corps de `POST /inclusion/liaisons/{id}/reponse` : `accord` ou `opposition`, sur l'empreinte lue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReponseLiaisonDto {
    pub reponse: String,
    pub empreinte: String,
}

/// Corps de `POST /inclusion/liaisons/{id}/transmission`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransmettreLiaisonDto {
    pub mode: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReponseLiaisonVueDto {
    pub partie: String,
    pub reponse: String,
}

/// Dossier de liaison. `sens` : `depart` ou `arrivee` ; `statut` : `proposee`, `accordee`, `opposee`, `transmise`,
/// `abandonnee` (départ) ; `recue`, `relue` (arrivée).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiaisonDto {
    pub id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub sens: String,
    pub correspondant: String,
    pub statut: String,
    pub empreinte: String,
    #[serde(default)]
    pub mesures: Vec<String>,
    #[serde(default)]
    pub mode_transmission: Option<String>,
    #[serde(default)]
    pub transmise_le: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub relue_le: Option<chrono::NaiveDate>,
    /// Gestion seulement.
    #[serde(default)]
    pub reponses: Vec<ReponseLiaisonVueDto>,
    /// Famille et élève majeur : une réponse est attendue de vous.
    #[serde(default)]
    pub a_repondre: bool,
}

// ── Tutorat (socle 35, W5d) ───────────────────────────────────────────────────────────────────────────────────────

/// Longueur maximale de l'objectif d'un tutorat et de la note d'une rencontre, en points de code.
pub const OBJECTIF_TUTORAT_MAX: usize = 300;
pub const NOTE_RENCONTRE_MAX: usize = 300;

/// Réponse (201) de `POST /inclusion/tutorats` et `POST …/rencontres`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdCreeDto {
    pub id: uuid::Uuid,
}

/// Corps de `POST /inclusion/tutorats` : un agent avec compte **ou** un élève pair (et l'accord attesté des deux familles).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignerTuteurDto {
    pub eleve_id: uuid::Uuid,
    #[serde(default)]
    pub agent_id: Option<uuid::Uuid>,
    #[serde(default)]
    pub eleve_pair_id: Option<uuid::Uuid>,
    #[serde(default)]
    pub accord_famille_eleve: bool,
    #[serde(default)]
    pub accord_famille_pair: bool,
    pub objectif: String,
}

/// Corps de `POST /inclusion/tutorats/{id}/rencontres`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouvelleRencontreDto {
    pub le: chrono::NaiveDate,
    #[serde(default)]
    pub note: Option<String>,
}

/// Tutorat d'un élève, vu de la gestion. `nature` : `adulte` ou `pair`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TutoratDto {
    pub id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nature: String,
    #[serde(default)]
    pub tuteur_agent_id: Option<uuid::Uuid>,
    #[serde(default)]
    pub tuteur_eleve_id: Option<uuid::Uuid>,
    pub objectif: String,
    pub du: chrono::NaiveDate,
    #[serde(default)]
    pub au: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub rencontres: i64,
    #[serde(default)]
    pub derniere_rencontre: Option<chrono::NaiveDate>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RencontreDto {
    pub id: uuid::Uuid,
    pub le: chrono::NaiveDate,
    #[serde(default)]
    pub note: Option<String>,
    pub cree_le: chrono::DateTime<chrono::Utc>,
}

/// `GET /inclusion/mes-tutores` : les élèves que je tutore (tuteur adulte).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonTutoreDto {
    pub tutorat_id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub objectif: String,
    pub du: chrono::NaiveDate,
    #[serde(default)]
    pub derniere_rencontre: Option<chrono::NaiveDate>,
}

/// `GET /inclusion/mon-tutorat?eleve=` : vue de la famille (jamais l'identité du tuteur pair, jamais les notes).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonTutoratDto {
    pub nature: String,
    pub objectif: String,
    pub du: chrono::NaiveDate,
    #[serde(default)]
    pub au: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub rencontres: Vec<chrono::NaiveDate>,
}

// ── Dispositifs collectifs : ULIS, UPE2A, SEGPA (socle 35, W5e) ───────────────────────────────────────────────────

pub const NATURES_COLLECTIF: [&str; 3] = ["ulis", "upe2a", "segpa"];
pub const COMPETENCES_UPE2A: [&str; 4] = [
    "comprehension_orale",
    "expression_orale",
    "comprehension_ecrite",
    "expression_ecrite",
];
/// Niveaux du CECRL (`ent-db::inclusion_in8a::NIVEAUX`).
pub const NIVEAUX_CECRL: [&str; 6] = ["pre_a1", "a1", "a2", "b1", "b2", "c1"];
pub const LIBELLE_COLLECTIF_MAX: usize = 120;
pub const MATIERE_INCLUSION_MAX: usize = 80;
pub const PERIODE_BILAN_MAX: usize = 40;
pub const TEXTE_BILAN_COLLECTIF_MAX: usize = 4000;

/// Corps de `POST /inclusion/collectifs`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouveauCollectifDto {
    pub nature: String,
    pub libelle: String,
    #[serde(default)]
    pub coordonnateur_agent_id: Option<uuid::Uuid>,
}

/// Corps de `PUT /inclusion/collectifs/{id}/coordonnateur` (`null` : retirer).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoordonnateurDto {
    pub agent_id: Option<uuid::Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectifDto {
    pub id: uuid::Uuid,
    pub nature: String,
    pub libelle: String,
    #[serde(default)]
    pub coordonnateur_agent_id: Option<uuid::Uuid>,
    #[serde(default)]
    pub ferme_le: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub eleves_en_cours: i64,
}

/// Corps de `POST /inclusion/collectifs/{id}/eleves`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntreeCollectifDto {
    pub eleve_id: uuid::Uuid,
}

/// Corps de `POST /inclusion/collectif-eleves/{id}/sortie` : bilan de sortie facultatif, scellé.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortieCollectifDto {
    #[serde(default)]
    pub bilan: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InclusionCollectifDto {
    pub id: uuid::Uuid,
    pub matiere: String,
    pub du: chrono::NaiveDate,
    #[serde(default)]
    pub au: Option<chrono::NaiveDate>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MembreCollectifDto {
    pub id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub du: chrono::NaiveDate,
    #[serde(default)]
    pub au: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub inclusions: Vec<InclusionCollectifDto>,
}

/// Corps de `POST /inclusion/collectif-eleves/{id}/inclusions`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouvelleInclusionDto {
    pub matiere: String,
    #[serde(default)]
    pub classe_accueil_id: Option<uuid::Uuid>,
}

/// Réponse (201) de la planification : `professeurs_prevenus` = 0 quand personne n'a été trouvé.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InclusionPlanifieeDto {
    pub id: uuid::Uuid,
    #[serde(default)]
    pub professeurs_prevenus: usize,
}

/// Corps de `POST /inclusion/collectif-eleves/{id}/bilans`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouveauBilanCollectifDto {
    pub periode: String,
    pub texte: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BilanCollectifDto {
    pub id: uuid::Uuid,
    pub periode: String,
    pub texte: String,
    pub cree_le: chrono::DateTime<chrono::Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NiveauCompetenceDto {
    pub competence: String,
    pub niveau: String,
}

/// Corps de `POST /inclusion/collectif-eleves/{id}/positionnements` (UPE2A) : jamais de nationalité ni de pays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouveauPositionnementDto {
    pub le: chrono::NaiveDate,
    pub langue_scolarisation: String,
    pub niveaux: Vec<NiveauCompetenceDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PositionnementDto {
    pub le: chrono::NaiveDate,
    pub langue_scolarisation: String,
    pub competence: String,
    pub niveau: String,
}

/// `GET /inclusion/upe2a/echeances` : durée d'accueil usuelle de 12 mois, renouvelable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EcheanceUpe2aDto {
    pub membre_id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub du: chrono::NaiveDate,
    pub echeance: chrono::NaiveDate,
    /// Négatif quand l'échéance est dépassée.
    #[serde(default)]
    pub jours_restants: i64,
}

/// `GET /inclusion/mon-collectif?eleve=` : l'appartenance et les matières d'inclusion, jamais les bilans.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonCollectifDto {
    pub nature: String,
    pub du: chrono::NaiveDate,
    #[serde(default)]
    pub au: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub matieres: Vec<String>,
}

// ── PPRE : objectifs et bilans (IN7a, INC-150 à INC-153) ──

/// Bilans possibles d'un objectif de PPRE.
pub const BILANS_OBJECTIF: [&str; 3] = ["atteint", "en_progres", "non_atteint"];
/// Longueur maximale du texte et de l'action d'un objectif (points de code).
pub const TEXTE_OBJECTIF_MAX: usize = 300;
/// Longueur maximale de la compétence visée.
pub const COMPETENCE_OBJECTIF_MAX: usize = 40;
/// Objectifs actifs (sans bilan, non retirés) au plus par PPRE.
pub const OBJECTIFS_ACTIFS_MAX: usize = 8;

/// Corps de `POST /inclusion/ppre` : un PPRE par élève à la fois.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OuvrirPpreDto {
    pub eleve_id: uuid::Uuid,
    #[serde(default)]
    pub echeance: Option<chrono::NaiveDate>,
}

/// Corps de `POST /inclusion/ppre/{dossier}/objectifs`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouvelObjectifPpreDto {
    #[serde(default)]
    pub competence: Option<String>,
    pub texte: String,
    #[serde(default)]
    pub action: Option<String>,
    pub echeance: chrono::NaiveDate,
}

/// Corps de `POST /inclusion/ppre/objectifs/{id}/bilan`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BilanObjectifPpreDto {
    pub bilan: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectifPpreDto {
    pub id: uuid::Uuid,
    #[serde(default)]
    pub competence: Option<String>,
    pub texte: String,
    #[serde(default)]
    pub action: Option<String>,
    pub echeance: chrono::NaiveDate,
    #[serde(default)]
    pub bilan: Option<String>,
    #[serde(default)]
    pub bilan_le: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub retire: bool,
}

/// PPRE d'un élève : objectifs et bilans (`GET /inclusion/ppre/{dossier}/objectifs`, `GET /inclusion/mon-ppre`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PpreDto {
    pub dossier_id: uuid::Uuid,
    #[serde(default)]
    pub clos: bool,
    #[serde(default)]
    pub echeance: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub objectifs: Vec<ObjectifPpreDto>,
}

// ── Application des mesures : accusé de lecture, application, signalements (IN3b, INC-160 à INC-166) ──

/// Motifs d'impossibilité d'appliquer une mesure.
pub const MOTIFS_NON_APPLICATION: [&str; 4] = ["materiel", "temps", "absence_accompagnant", "autre"];
/// Réponses de la gestion à un signalement.
pub const REPONSES_SIGNALEMENT: [&str; 3] = ["corrigee", "expliquee", "sans_suite"];

/// Corps de `POST /inclusion/mesures/lecture` : j'ai lu les mesures en vigueur de cet élève.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccuserLectureDto {
    pub eleve_id: uuid::Uuid,
}

/// Corps de `POST /inclusion/mesures/application` : `statut` = `appliquee` ou `impossible` (motif obligatoire).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoterApplicationDto {
    pub eleve_id: uuid::Uuid,
    pub code: String,
    pub statut: String,
    #[serde(default)]
    pub motif: Option<String>,
}

/// Corps de `POST /inclusion/mesures/signalements` : la famille ou l'élève signale une mesure non appliquée.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalerNonApplicationDto {
    pub eleve_id: uuid::Uuid,
    pub code: String,
}

/// Corps de `POST /inclusion/mesures/signalements/{id}/reponse`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraiterSignalementDto {
    pub reponse: String,
}

/// Version de mesures en vigueur sans aucune lecture (`GET /inclusion/mesures/non-lues`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionSansLectureDto {
    pub version_id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub en_vigueur_du: chrono::NaiveDate,
    pub jours: i32,
    #[serde(default)]
    pub a_relancer: bool,
}

/// Synthèse d'application par élève et par mesure (`GET /inclusion/mesures/application/synthese`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntheseApplicationDto {
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub code: String,
    pub libelle: String,
    pub appliquees: i64,
    pub impossibles: i64,
}

/// Signalement à traiter (`GET /inclusion/mesures/signalements`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalementDto {
    pub id: uuid::Uuid,
    pub eleve_id: uuid::Uuid,
    pub nom: String,
    pub prenom: String,
    pub code: String,
    pub libelle: String,
    pub origine: String,
    pub signale_le: chrono::DateTime<chrono::Utc>,
}

/// Mes signalements, vus de la famille ou de l'élève (`GET /inclusion/mesures/mes-signalements`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonSignalementDto {
    pub id: uuid::Uuid,
    pub code: String,
    pub libelle: String,
    pub signale_le: chrono::DateTime<chrono::Utc>,
    #[serde(default)]
    pub traite_le: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default)]
    pub reponse: Option<String>,
}
