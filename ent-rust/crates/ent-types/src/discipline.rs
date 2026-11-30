//! Assiduité (socle 2, lot S2-4) : signalements d'assiduité, décompte en demi-journées. JSON des structures
//! d'`ent-db` (champs inconnus ignorés). Aucune logique métier. Les punitions, sanctions et procédures de l'ancienne
//! génération sont retirées (socle 13, lot D14).

use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Signalement d'assiduité (`propose` → `valide` → `emis`, ou `refuse`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignalementDto {
    pub id: Uuid,
    pub eleve_id: Uuid,
    pub mois: NaiveDate,
    pub demi_journees: i32,
    pub seuil: i32,
    pub statut: String,
    #[serde(default)]
    pub dossier: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecompteEleveDto {
    pub eleve_id: Uuid,
    pub nom: String,
    pub prenom: String,
    pub demi_journees_comptees: i64,
    pub demi_journees_non_justifiees: i64,
    pub seuil_atteint: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecompteMoisDto {
    pub mois: NaiveDate,
    pub seuil_signalement: i32,
    pub eleves: Vec<DecompteEleveDto>,
    /// Le mois est arrêté (AS4) : chiffres figés, corrections postérieures listées à part.
    #[serde(default)]
    pub arrete: bool,
}

/// Règle d'assiduité de l'établissement (hypothèses de travail paramétrables).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegleAssiduiteDto {
    pub heure_coupure: NaiveTime,
    pub seuil_minutes: i32,
    pub seuil_signalement: i32,
    pub delai_verification_minutes: i32,
}

/// Demi-journée d'absence d'un élève, dérivée par le serveur des absences à la séance
/// (`GET /eleves/{id}/demi-journees`). Le client n'en recalcule jamais les règles.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemiJourneeDto {
    pub jour: NaiveDate,
    /// `matin` | `apres_midi`.
    pub periode: String,
    pub minutes: i64,
    pub minutes_non_justifiees: i64,
    /// La demi-journée compte (seuil de minutes atteint).
    pub comptee: bool,
    pub non_justifiee: bool,
    /// Pourquoi la demi-journée compte ou non (liste fermée du serveur, AS4).
    #[serde(default)]
    pub raison: String,
    /// Phrase tirée des seuls champs codés (jamais le motif ni la note interne).
    #[serde(default)]
    pub explication: String,
}
