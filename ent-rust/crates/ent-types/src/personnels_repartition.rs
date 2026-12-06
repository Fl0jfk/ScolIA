//! Personnels (socle 6, lot P8) : préparation de la répartition de l'année suivante (`docs/socles/06_PERSONNELS.md`
//! §8.5, PRS-50, PRS-52). Routes `ent-api/src/personnels_repartition.rs`. Aucune logique métier.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

fn vrai() -> bool {
    true
}

/// `POST /personnels/repartition/reconduction` (PRS-50). Sans `services`, tous les services reconductibles.
#[derive(Clone, Debug, Deserialize)]
pub struct ReconduireRepartitionBody {
    pub source_annee_id: Uuid,
    pub cible_annee_id: Uuid,
    /// Sous-ensemble de services de l'année source (les autres sont laissés de côté).
    #[serde(default)]
    pub services: Option<Vec<Uuid>>,
    /// Reconduire aussi le titulaire (défaut : oui, s'il a encore un engagement à la rentrée).
    #[serde(default = "vrai")]
    pub avec_titulaires: bool,
}

/// Une ligne d'aperçu ou de résultat : un service de l'année source.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LigneReconductionDto {
    pub service_id: Uuid,
    pub classe_code: Option<String>,
    pub groupe_code: Option<String>,
    pub matiere: String,
    pub modalite: String,
    pub code: Option<String>,
    pub heures_hebdo: Option<f64>,
    pub titulaire_agent_id: Option<Uuid>,
    /// `reconductible`, `reconduit`, `deja_present`, `sans_cible` (aucune classe ou groupe de même code l'an prochain)
    /// ou `laisse_de_cote` (hors de la sélection).
    pub decision: String,
    /// `aucun` (pas de titulaire), `reconductible`, `reconduit`, `indisponible` (plus d'engagement à la rentrée)
    /// ou `non_demande`.
    pub titulaire: String,
    pub nouveau_service_id: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReconductionDto {
    pub source_annee_id: Uuid,
    pub cible_annee_id: Uuid,
    /// `false` pour un aperçu : rien n'est écrit.
    pub appliquee: bool,
    pub lignes: Vec<LigneReconductionDto>,
    pub reconduits: i64,
    pub deja_presents: i64,
    pub sans_cible: i64,
    pub titulaires_reconduits: i64,
    pub titulaires_indisponibles: i64,
}

/// Une ligne par agent : ce qu'il assure l'année source et ce qui lui est prévu l'année cible.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LigneAgentComparaisonDto {
    pub agent_id: Uuid,
    pub services_source: i64,
    pub heures_source: f64,
    pub services_cible: i64,
    pub heures_cible: f64,
}

/// `GET /personnels/repartition/comparaison` (PRS-50) : comparaison N / N+1, sans nom.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComparaisonRepartitionDto {
    pub source_annee_id: Uuid,
    pub cible_annee_id: Uuid,
    pub services_source: i64,
    pub services_cible: i64,
    /// Services de l'année cible sans titulaire.
    pub vacants_cible: i64,
    /// Services de l'année source sans équivalent l'année cible.
    pub non_reconduits: i64,
    /// Services de l'année cible sans équivalent l'année source.
    pub nouveaux: i64,
    pub agents: Vec<LigneAgentComparaisonDto>,
}

/// `POST /personnels/repartition/ouverture` (PRS-52).
#[derive(Clone, Debug, Deserialize)]
pub struct OuvrirRepartitionBody {
    pub annee_id: Uuid,
    /// Sous-ensemble de services prévus ; sans cela, tous.
    #[serde(default)]
    pub services: Option<Vec<Uuid>>,
    /// Confirmation humaine obligatoire : l'ouverture rend les titulaires visibles des lecteurs historiques.
    #[serde(default)]
    pub confirmer: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OuvertureRepartitionDto {
    pub annee_id: Uuid,
    pub le: NaiveDate,
    pub ouverts: i64,
    pub vacants: i64,
    /// Services demandés qui n'étaient pas des services prévus de cette année.
    pub ignores: i64,
}
