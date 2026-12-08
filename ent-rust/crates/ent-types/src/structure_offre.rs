//! Matières et offre d'enseignements (socle 5, lot S5) : JSON des routes `/structure/matieres` et
//! `/structure/offres` d'`ent-api` (types serveur : `ent-db::structure_offre`). Les droits
//! (`referentiel.lire` / `referentiel.gerer`) et toutes les validations restent côté serveur.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Une matière du référentiel de l'établissement.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct MatiereDto {
    pub id: Uuid,
    pub code: String,
    pub libelle: String,
    #[serde(default)]
    pub libelle_court: Option<String>,
    #[serde(default)]
    pub couleur: Option<String>,
    #[serde(default)]
    pub famille: Option<String>,
    #[serde(default)]
    pub parent_id: Option<Uuid>,
    #[serde(default)]
    pub code_national: Option<String>,
    #[serde(default)]
    pub source_nomenclature: Option<String>,
    #[serde(default)]
    pub archivee_le: Option<DateTime<Utc>>,
}

/// Création d'une matière (`POST /structure/matieres`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MatiereSaisieDto {
    pub code: String,
    pub libelle: String,
    pub libelle_court: Option<String>,
    pub couleur: Option<String>,
    pub famille: Option<String>,
    pub code_national: Option<String>,
}

/// Modification (`PUT /structure/matieres/{id}`) : champ absent = inchangé, chaîne vide = effacer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct MatiereModifDto {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub libelle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub libelle_court: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub couleur: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub famille: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code_national: Option<String>,
}

/// Prérequis d'une offre.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PrerequisDto {
    pub id: Uuid,
    pub r#type: String,
    #[serde(default)]
    pub prerequis_offre_id: Option<Uuid>,
    #[serde(default)]
    pub prerequis_matiere_id: Option<Uuid>,
    pub bloquant: bool,
}

/// Une offre d'enseignement d'une année scolaire.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct OffreDto {
    pub id: Uuid,
    pub annee_id: Uuid,
    pub code: String,
    pub libelle: String,
    #[serde(default)]
    pub matiere_id: Option<Uuid>,
    pub modalite: String,
    #[serde(default)]
    pub code_modalite_election: Option<String>,
    pub admission: String,
    pub hors_contrat: bool,
    #[serde(default)]
    pub capacite: Option<i32>,
    pub ouvert_aux_voeux: bool,
    pub public_type: String,
    #[serde(default)]
    pub date_limite_choix: Option<NaiveDate>,
    pub ordre: i16,
    pub source: String,
    #[serde(default)]
    pub ferme_le: Option<DateTime<Utc>>,
    #[serde(default)]
    pub ferme_motif: Option<String>,
    #[serde(default)]
    pub niveau_ids: Vec<Uuid>,
    #[serde(default)]
    pub mef_ids: Vec<Uuid>,
    #[serde(default)]
    pub groupe_ids: Vec<Uuid>,
    #[serde(default)]
    pub prerequis: Vec<PrerequisDto>,
    /// Enseignements acceptés et toujours suivis.
    pub nb_suivis: i64,
    /// Choix en attente de décision.
    pub nb_en_attente: i64,
}

/// Corps de `POST /structure/offres/{id}/fermer` : sans `confirmer`, aperçu seulement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FermetureOffreDto {
    pub motif: String,
    pub effet: Option<NaiveDate>,
    pub confirmer: bool,
}

/// Réponse de la fermeture : aperçu (`ferme = false`) ou effet. La liste des élèves touchés, que le
/// serveur réserve à qui ferme, n'est volontairement pas reprise : l'écran n'affiche que des nombres.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ApercuFermetureDto {
    pub offre_id: Uuid,
    pub ferme: bool,
    pub nb_acceptes: i64,
    pub nb_en_attente: i64,
}
