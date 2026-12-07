//! Types JSON du socle 23, lot B1 « conseils de classe : modèle et planification ».
//!
//! Aucune règle ici : le serveur décide (droits, machine d'états, refus et avertissements). Aucune donnée d'élève
//! hors l'élève d'un invité « pour un cas » ; aucune mention ni appréciation n'entre dans ces types.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MentionTypeSaisieDto {
    pub code: String,
    pub libelle: String,
    /// `distinction` ou `mise_en_garde` (jamais « avertissement » ni « blâme » : sanctions, R. 511-13).
    pub nature: String,
    #[serde(default = "vrai")]
    pub imprimee: bool,
    #[serde(default)]
    pub ordre: i16,
    #[serde(default)]
    pub regle_moyenne_min: Option<f64>,
    #[serde(default)]
    pub regle_aucune_sous: Option<f64>,
    #[serde(default)]
    pub regle_absences_nj_max: Option<i16>,
}

fn vrai() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MentionTypeDto {
    pub id: Uuid,
    pub code: String,
    pub libelle: String,
    pub nature: String,
    pub imprimee: bool,
    pub ordre: i16,
    pub regle_moyenne_min: Option<f64>,
    pub regle_aucune_sous: Option<f64>,
    pub regle_absences_nj_max: Option<i16>,
    pub archivee: bool,
}

/// Un conseil à planifier. `debut` et `fin` sont des instants UTC ; l'heure locale de l'établissement sert aux
/// avertissements d'horaire.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConseilSaisieDto {
    pub classe_id: Uuid,
    pub periode_id: Uuid,
    #[serde(default)]
    pub serie_id: Option<Uuid>,
    pub debut: DateTime<Utc>,
    #[serde(default)]
    pub fin: Option<DateTime<Utc>>,
    #[serde(default)]
    pub salle_id: Option<Uuid>,
    pub president_user_id: Uuid,
    #[serde(default)]
    pub secretaire_user_id: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClasseDeSerieDto {
    pub classe_id: Uuid,
    pub debut: DateTime<Utc>,
    #[serde(default)]
    pub fin: Option<DateTime<Utc>>,
    #[serde(default)]
    pub salle_id: Option<Uuid>,
}

/// Une série (période, niveau) et les conseils de ses classes (BUL-105).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SerieSaisieDto {
    pub periode_id: Uuid,
    #[serde(default)]
    pub niveau_id: Option<Uuid>,
    pub libelle: String,
    pub president_user_id: Uuid,
    pub classes: Vec<ClasseDeSerieDto>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConseilReportDto {
    pub debut: DateTime<Utc>,
    #[serde(default)]
    pub fin: Option<DateTime<Utc>>,
    #[serde(default)]
    pub salle_id: Option<Uuid>,
    pub motif: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MotifDto {
    pub motif: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DelegationSaisieDto {
    /// Un conseil OU une série, jamais les deux.
    #[serde(default)]
    pub conseil_id: Option<Uuid>,
    #[serde(default)]
    pub serie_id: Option<Uuid>,
    pub delegue_user_id: Uuid,
    pub du: DateTime<Utc>,
    pub au: DateTime<Utc>,
    pub motif: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParticipantSaisieDto {
    pub user_id: Uuid,
    /// `president`, `pp`, `professeur`, `cpe`, `psyen`, `delegue_parents`, `delegue_eleves`, `invite_cas`, `secretaire`.
    pub role: String,
    /// Obligatoire pour `invite_cas` (l'invité n'accède qu'au point de cet élève, R-B6), interdit sinon.
    #[serde(default)]
    pub eleve_cas_id: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParticipantDto {
    pub id: Uuid,
    pub user_id: Uuid,
    pub role: String,
    pub eleve_cas_id: Option<Uuid>,
    pub presence: String,
}

/// Avertissements de planification (code stable, jamais bloquants).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvertissementDto {
    /// `horaire_parents_delegues`, `peu_de_conseils`, `participant_en_conflit`.
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConseilDto {
    pub id: Uuid,
    pub serie_id: Option<Uuid>,
    pub classe_id: Uuid,
    pub periode_id: Uuid,
    pub debut: DateTime<Utc>,
    pub fin: Option<DateTime<Utc>>,
    pub salle_id: Option<Uuid>,
    pub president_user_id: Uuid,
    pub secretaire_user_id: Option<Uuid>,
    pub etat: String,
    pub version: i32,
    #[serde(default)]
    pub avertissements: Vec<AvertissementDto>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SerieDto {
    pub id: Uuid,
    pub libelle: String,
    pub periode_id: Uuid,
    pub niveau_id: Option<Uuid>,
    pub conseils: Vec<ConseilDto>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransitionDto {
    pub de: Option<String>,
    pub vers: String,
    pub par_user_id: Option<Uuid>,
    pub le: DateTime<Utc>,
    pub motif: Option<String>,
}
