//! Discipline (socle 13, lot D7) : effacement des sanctions, gel d'un dossier, demandes d'effacement au changement
//! d'établissement, terme de la scolarité, attestation, archive chiffrée, extraction pour un droit d'accès, journal des
//! accès et contestation des faits. JSON des structures d'`ent-db::discipline_d7` (champs inconnus ignorés, codes en
//! chaînes). Aucune logique métier : les délais, les gels, les droits et les refus sont décidés par le serveur.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GelDto {
    pub id: Uuid,
    pub eleve_id: Uuid,
    pub motif_code: String,
    pub reference: Option<String>,
    pub motivation: String,
    pub debut: NaiveDate,
    pub revue_le: NaiveDate,
    pub pose_le: DateTime<Utc>,
    pub leve_le: Option<DateTime<Utc>>,
    pub levee_motif: Option<String>,
}

/// `POST /discipline/gels`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GelBody {
    pub eleve_id: Uuid,
    pub motif: String,
    pub reference: Option<String>,
    pub motivation: String,
    pub debut: Option<NaiveDate>,
    pub revue_le: Option<NaiveDate>,
}

/// `POST /discipline/gels/{id}` : `revoir` (avec `revue_le`) ou `lever` (avec `motif`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GesteGelBody {
    pub geste: String,
    pub revue_le: Option<NaiveDate>,
    pub motif: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandeEffacementDto {
    pub id: Uuid,
    pub eleve_id: Uuid,
    pub qualite: String,
    pub demandee_le: NaiveDate,
    pub nouvel_etablissement: Option<String>,
    pub reponse_due_le: NaiveDate,
    pub decision: Option<String>,
    pub decision_motif: Option<String>,
    pub decidee_le: Option<DateTime<Utc>>,
    pub executee_le: Option<DateTime<Utc>>,
    pub sanctions_effacees: Option<i16>,
}

/// `POST /discipline/effacement/demandes`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandeEffacementBody {
    pub eleve_id: Option<Uuid>,
    pub qualite: Option<String>,
    pub demandee_le: Option<NaiveDate>,
    pub nouvel_etablissement: Option<String>,
}

/// `POST /discipline/effacement/demandes/{id}/decision`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionDemandeBody {
    pub accepter: bool,
    pub motif: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinScolariteDto {
    pub id: Uuid,
    pub eleve_id: Uuid,
    pub terme_le: NaiveDate,
    pub constatee_le: DateTime<Utc>,
    pub executee_le: Option<DateTime<Utc>>,
    pub sanctions_effacees: Option<i16>,
}

/// `POST /discipline/eleves/{id}/fin-scolarite`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinScolariteBody {
    pub terme_le: NaiveDate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffacementAVenirDto {
    pub sanction_id: Uuid,
    pub eleve_id: Uuid,
    pub categorie: String,
    pub decision_le: NaiveDate,
    pub efface_prevu_le: Option<NaiveDate>,
    pub gele: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffacementFaitDto {
    pub sanction_id: Uuid,
    pub echeance: NaiveDate,
    pub motif: String,
    pub efface_le: DateTime<Utc>,
}

/// `GET /discipline/effacement`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableauEffacementsDto {
    #[serde(default)]
    pub a_venir: Vec<EffacementAVenirDto>,
    #[serde(default)]
    pub faits: Vec<EffacementFaitDto>,
    #[serde(default)]
    pub demandes_ouvertes: Vec<DemandeEffacementDto>,
    #[serde(default)]
    pub gels_actifs: Vec<GelDto>,
    #[serde(default)]
    pub gels_a_revoir: usize,
}

/// `GET /discipline/sanctions/{id}/attestation-effacement`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttestationEffacementDto {
    pub sanction_id: Uuid,
    pub eleve_id: Uuid,
    pub categorie: String,
    pub libelle: String,
    pub decision_le: NaiveDate,
    pub efface_le: DateTime<Utc>,
    pub motif: String,
    pub motif_libelle: String,
    pub texte: String,
}

/// `POST /discipline/eleves/{id}/archive`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchiveBody {
    pub motif: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TexteArchiveDto {
    pub sanction_id: Uuid,
    pub objet_type: String,
    pub objet_id: Uuid,
    pub colonne: String,
    pub texte: Option<String>,
    pub archive_le: DateTime<Utc>,
    pub sort_final_le: NaiveDate,
    pub elimine_le: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccesDossierDto {
    pub cree_le: DateTime<Utc>,
    pub objet_type: String,
    pub action: String,
    pub acteur_user_id: Option<Uuid>,
    pub origine: String,
    pub motif_code: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContestationDto {
    pub id: Uuid,
    pub procedure_id: Uuid,
    pub texte: String,
    pub deposee_le: DateTime<Utc>,
}

/// `POST /discipline/procedures/{id}/contestations`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContestationBody {
    pub texte: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraitObservationDto {
    pub cree_le: DateTime<Utc>,
    pub sens: String,
    pub texte: String,
    pub etat: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraitIncidentDto {
    pub incident_id: Uuid,
    pub numero: String,
    pub survenu_le: DateTime<Utc>,
    pub lieu_type: String,
    pub role: String,
    pub texte_famille: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraitPunitionDto {
    pub numero: String,
    pub nature: String,
    pub motif_famille: String,
    pub etat: String,
    pub donnee_le: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraitSanctionDto {
    pub sanction_id: Uuid,
    pub categorie: String,
    pub decision_le: NaiveDate,
    pub etat: String,
    pub faits_reproches: String,
    pub motivation: Option<String>,
    pub efface_prevu_le: Option<NaiveDate>,
    pub efface_le: Option<DateTime<Utc>>,
}

/// `GET /discipline/eleves/{id}/extraction` : uniquement l'élève, jamais les tiers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraitDossierDto {
    pub eleve_id: Uuid,
    pub extrait_le: DateTime<Utc>,
    #[serde(default)]
    pub observations: Vec<ExtraitObservationDto>,
    #[serde(default)]
    pub incidents: Vec<ExtraitIncidentDto>,
    #[serde(default)]
    pub punitions: Vec<ExtraitPunitionDto>,
    #[serde(default)]
    pub sanctions: Vec<ExtraitSanctionDto>,
    #[serde(default)]
    pub contestations: Vec<ContestationDto>,
    /// Motif, début, levé ou non.
    #[serde(default)]
    pub gels: Vec<(String, NaiveDate, bool)>,
    #[serde(default)]
    pub demandes_effacement: Vec<DemandeEffacementDto>,
}
