//! Cahier de textes, lot C10 : **exercices à correction automatique** (`20_CAHIER_DE_TEXTES.md` §15, CC-64 à CC-67, CC-85).
//!
//! Contrat JSON des routes `/cahier/c10/*` d'`ent-api`.
//!
//! * Côté professeur : banque d'exercices (privée ou partagée à la discipline), éditeur, versions (un exercice joint à un
//!   travail publié est **figé** : le modifier crée une nouvelle version), correction d'un corrigé faux (scores proposés
//!   recalculés, journal), statistiques par question et par élève du cours.
//! * Côté élève : passation. Le sujet servi ne porte **jamais** les réponses attendues, la propriété `correct` des choix, les
//!   appariements ni les explications avant l'heure de correction (R-C31) ; la correction est faite par le serveur.
//! * Aucune note : un score est une **proposition** (R-C20). Les points sont des nombres décimaux à deux chiffres.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Types de question (§15).
pub const TYPES_QUESTION: [&str; 8] = [
    "choix_unique",
    "choix_multiple",
    "vrai_faux",
    "courte",
    "numerique",
    "association",
    "ordre",
    "trous",
];

/// Moments où la correction est montrée à l'élève.
pub const MODES_CORRECTION: [&str; 4] = ["question", "remise", "echeance", "jamais"];

// ───────────────────────────── éditeur (professeur) ─────────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChoixBody {
    pub libelle: String,
    /// Choix unique ou multiple : bonne réponse.
    #[serde(default)]
    pub correct: bool,
    /// Association : l'élément apparié (colonne de droite).
    #[serde(default)]
    pub apparie: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReponseAttendueBody {
    /// Numéro du trou (texte à trous) ; 1 pour une réponse courte ou numérique.
    #[serde(default = "un")]
    pub trou: i16,
    pub valeur: String,
}

fn un() -> i16 {
    1
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuestionBody {
    #[serde(rename = "type")]
    pub type_question: String,
    /// Texte à trous : les trous s'écrivent `[[1]]`, `[[2]]`… dans l'énoncé.
    pub enonce: String,
    #[serde(default = "point_un")]
    pub points: f64,
    #[serde(default)]
    pub explication: Option<String>,
    #[serde(default)]
    pub facultative: bool,
    /// Choix (choix unique ou multiple), éléments à apparier (association), éléments dans l'ordre attendu (ordre). Vrai/faux :
    /// laisser vide et renseigner `vrai`.
    #[serde(default)]
    pub choix: Vec<ChoixBody>,
    /// Vrai/faux : la bonne réponse.
    #[serde(default)]
    pub vrai: Option<bool>,
    /// Réponse courte, numérique, trous.
    #[serde(default)]
    pub reponses: Vec<ReponseAttendueBody>,
    /// Numérique : écart toléré.
    #[serde(default)]
    pub tolerance: Option<f64>,
    /// Réponse courte et trous : la casse compte.
    #[serde(default)]
    pub casse: bool,
    /// Réponse courte et trous : les accents comptent.
    #[serde(default)]
    pub accents: bool,
}

fn point_un() -> f64 {
    1.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExerciceBody {
    pub titre: String,
    #[serde(default)]
    pub consigne: String,
    #[serde(default)]
    pub matiere_id: Option<Uuid>,
    /// `prive` (défaut) ou `discipline` (exige `matiere_id`).
    #[serde(default = "prive")]
    pub partage: String,
    #[serde(default = "tentative_une")]
    pub tentatives_max: i16,
    #[serde(default)]
    pub melange: bool,
    /// `question`, `remise` (défaut), `echeance`, `jamais`.
    #[serde(default = "remise")]
    pub correction: String,
    /// Temps limité, en minutes (seulement si le professeur le veut).
    #[serde(default)]
    pub duree_limite_min: Option<i16>,
    pub questions: Vec<QuestionBody>,
}

fn prive() -> String {
    "prive".into()
}
fn remise() -> String {
    "remise".into()
}
fn tentative_une() -> i16 {
    1
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChoixDto {
    pub id: Uuid,
    pub ordre: i16,
    pub libelle: String,
    pub correct: bool,
    pub apparie: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReponseAttendueDto {
    pub trou: i16,
    pub valeur: String,
}

/// Question complète, avec son corrigé (professeur seulement).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuestionDto {
    pub id: Uuid,
    pub ordre: i16,
    #[serde(rename = "type")]
    pub type_question: String,
    pub enonce: String,
    pub points: f64,
    pub explication: Option<String>,
    pub facultative: bool,
    pub choix: Vec<ChoixDto>,
    pub reponses: Vec<ReponseAttendueDto>,
    pub tolerance: Option<f64>,
    pub casse: bool,
    pub accents: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExerciceResumeDto {
    pub id: Uuid,
    pub titre: String,
    pub matiere_id: Option<Uuid>,
    pub partage: String,
    pub version: i32,
    pub fige: bool,
    pub nb_questions: i32,
    pub bareme: f64,
    pub mien: bool,
    /// Nom d'affichage de l'auteur (banque de la discipline : l'auteur reste affiché).
    pub auteur: String,
    pub modifie_le: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExerciceDto {
    pub resume: ExerciceResumeDto,
    pub consigne: String,
    pub tentatives_max: i16,
    pub melange: bool,
    pub correction: String,
    pub duree_limite_min: Option<i16>,
    pub racine_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub copie_de_id: Option<Uuid>,
    pub version_corrige: i32,
    /// Vrai quand la modification demandée a créé une nouvelle version (l'exercice d'origine était figé).
    pub nouvelle_version: bool,
    pub questions: Vec<QuestionDto>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BanqueDto {
    pub mes: Vec<ExerciceResumeDto>,
    pub discipline: Vec<ExerciceResumeDto>,
}

// ───────────────────────────── correction d'un corrigé (CC-64) ─────────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CorrigeChoixBody {
    pub choix_id: Uuid,
    #[serde(default)]
    pub correct: bool,
    #[serde(default)]
    pub apparie: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CorrigeQuestionBody {
    pub question_id: Uuid,
    /// Choix : remplace `correct` et `apparie` des choix cités (les autres ne changent pas).
    #[serde(default)]
    pub choix: Vec<CorrigeChoixBody>,
    /// Vrai/faux : la bonne réponse rectifiée.
    #[serde(default)]
    pub vrai: Option<bool>,
    /// Réponses acceptées : si présentes, remplacent toutes celles de la question.
    #[serde(default)]
    pub reponses: Option<Vec<ReponseAttendueBody>>,
    #[serde(default)]
    pub tolerance: Option<f64>,
    #[serde(default)]
    pub casse: Option<bool>,
    #[serde(default)]
    pub accents: Option<bool>,
    #[serde(default)]
    pub explication: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CorrectionBody {
    pub motif: String,
    pub questions: Vec<CorrigeQuestionBody>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CorrectionDto {
    pub exercice_id: Uuid,
    pub version_corrige: i32,
    pub tentatives_recalculees: i32,
    /// Tentatives dont le score proposé a changé (le professeur décide s'il reporte le changement là où il l'a versé).
    pub scores_changes: i32,
}

// ───────────────────────────── jonction à un travail ─────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoindreBody {
    /// Liste complète et ordonnée des exercices du travail (20 au plus). Un exercice déjà passé par un élève ne se retire pas.
    pub exercice_ids: Vec<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExerciceJointDto {
    pub exercice_id: Uuid,
    pub ordre: i16,
    pub titre: String,
    pub version: i32,
    pub fige: bool,
    pub nb_tentatives: i32,
}

// ───────────────────────────── statistiques (CDT-198) ─────────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReponseFrequenteDto {
    pub reponse: String,
    pub nombre: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StatQuestionDto {
    pub question_id: Uuid,
    pub ordre: i16,
    pub enonce: String,
    pub repondues: i32,
    pub reussies: i32,
    /// Taux de réussite en pour cent (sur les tentatives terminées qui ont répondu).
    pub taux_reussite: Option<f64>,
    /// Cinq réponses les plus fréquentes, sans nom d'élève.
    pub frequentes: Vec<ReponseFrequenteDto>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StatEleveDto {
    pub eleve_id: Uuid,
    pub nom: String,
    pub prenom: String,
    pub tentatives: i32,
    pub en_cours: bool,
    pub meilleur_score: Option<f64>,
    pub dernier_score: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StatistiquesDto {
    pub travail_id: Uuid,
    pub exercice_id: Uuid,
    pub bareme: f64,
    pub tentatives_terminees: i32,
    pub score_moyen: Option<f64>,
    pub questions: Vec<StatQuestionDto>,
    /// Élèves du public du travail (aucun indicateur cumulé dans le temps, R-C43).
    pub eleves: Vec<StatEleveDto>,
}

// ───────────────────────────── passation (élève) ─────────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExerciceEleveDto {
    pub exercice_id: Uuid,
    pub ordre: i16,
    pub titre: String,
    pub consigne: String,
    pub nb_questions: i32,
    pub bareme: f64,
    pub tentatives_max: i16,
    pub tentatives_faites: i32,
    /// Durée accordée à l'élève (majoration comprise, sans motif), si l'exercice est chronométré.
    pub duree_accordee_min: Option<i16>,
    pub correction: String,
    pub tentative_ouverte_id: Option<Uuid>,
    pub dernier_score: Option<f64>,
    pub peut_commencer: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppareilBody {
    /// Jeton de l'appareil (tiré au hasard par le client, gardé pour la durée de la tentative).
    pub appareil: Uuid,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ElementBody {
    #[serde(default = "un")]
    pub rang: i16,
    #[serde(default)]
    pub choix_id: Option<Uuid>,
    #[serde(default)]
    pub valeur: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReponseBody {
    pub appareil: Uuid,
    pub elements: Vec<ElementBody>,
}

/// Choix tel que vu par l'élève : jamais `correct`, jamais `apparie`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoixSujetDto {
    pub id: Uuid,
    pub libelle: String,
}

/// Question telle que vue par l'élève (R-C31).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuestionSujetDto {
    pub id: Uuid,
    pub rang: i32,
    #[serde(rename = "type")]
    pub type_question: String,
    pub enonce: String,
    pub points: f64,
    pub choix: Vec<ChoixSujetDto>,
    /// Association : éléments de la colonne de droite, triés (aucun ordre révélateur).
    pub propositions: Vec<String>,
    /// Texte à trous : nombre de trous.
    pub nb_trous: i16,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ElementDto {
    pub rang: i16,
    pub choix_id: Option<Uuid>,
    pub valeur: Option<String>,
}

/// Correction d'une question, servie seulement à l'heure permise par le mode de correction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CorrectionQuestionDto {
    pub question_id: Uuid,
    pub correcte: bool,
    pub points: f64,
    pub choix_corrects: Vec<Uuid>,
    /// Association : `choix_id` ↔ élément attendu.
    pub appariements: Vec<ElementDto>,
    /// Ordre : les choix dans l'ordre attendu.
    pub ordre_attendu: Vec<Uuid>,
    pub reponses_acceptees: Vec<ReponseAttendueDto>,
    pub explication: Option<String>,
    /// `false` : seul le verdict (`correcte`, `points`) est servi, sans corrigé (bons choix, appariements, ordre, réponses
    /// acceptées, explication), parce que l'élève peut encore passer l'exercice (une autre tentative, contre-revue M1).
    #[serde(default)]
    pub complete: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReponseEnregistreeDto {
    pub question_id: Uuid,
    pub enregistree_le: DateTime<Utc>,
    /// Mode « après chaque question » (CC-85) : la correction de cette question seule.
    pub correction: Option<CorrectionQuestionDto>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReponseSaisieDto {
    pub question_id: Uuid,
    pub elements: Vec<ElementDto>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TentativeEleveDto {
    pub id: Uuid,
    pub travail_id: Uuid,
    pub exercice_id: Uuid,
    pub titre: String,
    pub consigne: String,
    pub numero: i16,
    pub commencee_le: DateTime<Utc>,
    pub terminee_le: Option<DateTime<Utc>>,
    pub terminee_par: Option<String>,
    pub fin_prevue_le: Option<DateTime<Utc>>,
    pub secondes_restantes: Option<i64>,
    /// Vrai quand cet appel a repris la tentative sur un autre appareil (l'ancien ne peut plus enregistrer).
    pub reprise: bool,
    pub questions: Vec<QuestionSujetDto>,
    pub reponses: Vec<ReponseSaisieDto>,
    pub score_propose: Option<f64>,
    pub bareme: f64,
    pub correction: String,
    /// Corrections permises à cet instant (vide avant l'heure de correction, R-C31).
    pub corrections: Vec<CorrectionQuestionDto>,
}

// ───────────────────────────── vue du professeur sur un élève ─────────────────────────────

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TentativeProfDto {
    pub id: Uuid,
    pub numero: i16,
    pub commencee_le: DateTime<Utc>,
    pub terminee_le: Option<DateTime<Utc>>,
    pub terminee_par: Option<String>,
    pub duree_accordee_min: Option<i16>,
    pub score_propose: Option<f64>,
    pub bareme: Option<f64>,
    pub version_corrige: Option<i32>,
    pub reponses: Vec<ReponseSaisieDto>,
    pub corrections: Vec<CorrectionQuestionDto>,
}
