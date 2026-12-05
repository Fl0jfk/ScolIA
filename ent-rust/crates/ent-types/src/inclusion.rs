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
    /// Peut signaler un besoin (indice de menu : le serveur juge élève par élève).
    #[serde(default)]
    pub signalement: bool,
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
