//! Discipline (socle 13, lot D1) : incidents à plusieurs personnes, file de traitement, retour au déclarant. JSON des
//! structures d'`ent-db::discipline_d1` et d'`ent-discipline` (champs inconnus ignorés, codes en chaînes). Aucune
//! logique métier : les listes fermées et les droits restent au serveur.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Catégorie de faits de l'établissement ; les drapeaux légaux sont déduits du code par le serveur (R-DS11).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategorieFaitDto {
    pub id: Uuid,
    pub code_scolia: String,
    pub libelle: String,
    pub actif: bool,
    #[serde(default)]
    pub ordre: i16,
    #[serde(default)]
    pub engagement_obligatoire: bool,
    #[serde(default)]
    pub saisine_conseil_obligatoire: bool,
}

/// Une personne citée dans une déclaration : exactement un de `eleve_id`, `personne_id`, `externe`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonneDeclareeBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eleve_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub personne_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub externe: Option<String>,
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anonymat_motif: Option<String>,
}

/// `POST /discipline/incidents`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclarationIncidentBody {
    pub survenu_le: DateTime<Utc>,
    pub precision: String,
    pub lieu_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lieu_texte: Option<String>,
    pub faits_internes: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mesures_immediates: Option<String>,
    pub gravite: String,
    pub categories: Vec<Uuid>,
    pub personnes: Vec<PersonneDeclareeBody>,
}

/// Réponse de la déclaration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncidentDeclareDto {
    pub id: Uuid,
    pub numero: String,
    pub etat: String,
    pub gravite: String,
    pub fait_constate: bool,
    pub engagement_obligatoire: bool,
    #[serde(default)]
    pub alertes_texte_interne: Vec<String>,
}

/// Ligne de la file de traitement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LigneFileDto {
    pub id: Uuid,
    pub numero: String,
    pub survenu_le: DateTime<Utc>,
    pub lieu_type: String,
    pub gravite: String,
    pub etat: String,
    pub fait_constate: bool,
    pub pris_en_charge_par: Option<Uuid>,
    pub eleves: i64,
    pub eleves_sans_suite: i64,
    pub rapports_attendus: i64,
    pub engagement_obligatoire: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuiteCouranteDto {
    pub nature: String,
    pub motif: Option<String>,
    pub decidee_par: Uuid,
    pub decidee_le: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpliqueDto {
    pub id: Uuid,
    pub eleve_id: Option<Uuid>,
    pub personne_id: Option<Uuid>,
    pub designation: String,
    pub role: String,
    pub temoin_anonyme_familles: bool,
    pub actif: bool,
    pub debut_le: DateTime<Utc>,
    pub fin_le: Option<DateTime<Utc>>,
    pub pris_en_charge_le: Option<DateTime<Utc>>,
    pub suite: Option<SuiteCouranteDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PieceIncidentDto {
    pub id: Uuid,
    pub document_id: Uuid,
    pub nature: String,
    pub gele: bool,
    pub cree_le: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RapportIncidentDto {
    pub id: Uuid,
    pub agent_user_id: Uuid,
    pub echeance: NaiveDate,
    pub rendu_le: Option<DateTime<Utc>>,
    pub texte: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TexteFamilleDto {
    pub id: Uuid,
    pub implique_id: Option<Uuid>,
    pub version: i16,
    pub texte: String,
    pub valide_le: DateTime<Utc>,
}

/// Fiche d'un incident ; `vue_declarant` : version réduite (déclarant sans droit de traitement).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncidentDto {
    pub id: Uuid,
    pub numero: String,
    pub survenu_le: DateTime<Utc>,
    pub precision: String,
    pub lieu_type: String,
    pub lieu_texte: Option<String>,
    pub faits_internes: String,
    #[serde(default)]
    pub controle_interne: String,
    pub mesures_immediates: Option<String>,
    pub gravite: String,
    pub declare_par_user_id: Uuid,
    pub fait_constate: bool,
    pub etat: String,
    pub pris_en_charge_par: Option<Uuid>,
    pub pris_en_charge_le: Option<DateTime<Utc>>,
    pub termine_le: Option<DateTime<Utc>>,
    pub classement_motif: Option<String>,
    pub fusionne_dans: Option<Uuid>,
    pub cree_le: DateTime<Utc>,
    #[serde(default)]
    pub categories: Vec<CategorieFaitDto>,
    #[serde(default)]
    pub impliques: Vec<ImpliqueDto>,
    #[serde(default)]
    pub pieces: Vec<PieceIncidentDto>,
    #[serde(default)]
    pub rapports: Vec<RapportIncidentDto>,
    #[serde(default)]
    pub textes_famille: Vec<TexteFamilleDto>,
    #[serde(default)]
    pub vue_declarant: bool,
}

/// Retour au déclarant : l'état et la suite en un mot, jamais le détail (R-DS21).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetourDeclarantDto {
    pub incident_id: Uuid,
    pub numero: String,
    pub survenu_le: DateTime<Utc>,
    pub etat: String,
    pub etat_libelle: String,
    pub pris_en_charge: bool,
    pub pris_en_charge_le: Option<DateTime<Utc>>,
    #[serde(default)]
    pub suites: Vec<String>,
    pub termine_le: Option<DateTime<Utc>>,
}

/// Rapport qu'un agent doit rendre.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RapportAttenduDto {
    pub id: Uuid,
    pub incident_id: Uuid,
    pub numero: String,
    pub echeance: NaiveDate,
}

/// `POST /discipline/impliques/{id}/suites`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuiteBody {
    pub nature: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motif: Option<String>,
}
