//! Publications de l'établissement (socle 17, lots AN1a et AN1b) : brouillon, aperçu, publication, retrait, fil du
//! destinataire. JSON des structures d'`ent-db::publications` (champs inconnus ignorés). Aucune logique métier.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Un critère d'audience : `sens` = `inclure` | `exclure`, `type` = `etablissement` | `niveau` | `classe` | `groupe`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CritereAudienceDto {
    pub sens: String,
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(default)]
    pub cible_id: Option<Uuid>,
}

/// `GET /publications`, `GET /publications/{id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicationDto {
    pub id: Uuid,
    pub nature: String,
    pub statut: String,
    #[serde(default)]
    pub rubrique: Option<String>,
    pub titre: String,
    #[serde(default)]
    pub chapeau: Option<String>,
    pub corps: String,
    pub public_vise: String,
    pub importance: String,
    #[serde(default)]
    pub justification_importance: Option<String>,
    #[serde(default)]
    pub affiche_jusqu_au: Option<NaiveDate>,
    #[serde(default)]
    pub soumise_le: Option<DateTime<Utc>>,
    #[serde(default)]
    pub programmee_le: Option<DateTime<Utc>>,
    #[serde(default)]
    pub epinglee_jusqu_au: Option<NaiveDate>,
    #[serde(default)]
    pub prise_connaissance_requise: bool,
    #[serde(default)]
    pub prise_connaissance_echeance: Option<NaiveDate>,
    #[serde(default)]
    pub validee_par_user_id: Option<Uuid>,
    /// Commentaire du valideur quand la publication a été renvoyée.
    #[serde(default)]
    pub renvoi_commentaire: Option<String>,
    pub version: i32,
    pub auteur_user_id: Uuid,
    #[serde(default)]
    pub criteres: Vec<CritereAudienceDto>,
    pub cree_le: DateTime<Utc>,
    #[serde(default)]
    pub publiee_le: Option<DateTime<Utc>>,
    pub nb_destinataires: i64,
    pub nb_lues: i64,
}

/// `POST /publications`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NouvellePublicationBody {
    pub nature: String,
    #[serde(default)]
    pub rubrique: Option<String>,
    pub titre: String,
    #[serde(default)]
    pub chapeau: Option<String>,
    pub corps: String,
    pub public_vise: String,
    pub importance: String,
    #[serde(default)]
    pub justification_importance: Option<String>,
    #[serde(default)]
    pub affiche_jusqu_au: Option<NaiveDate>,
    pub criteres: Vec<CritereAudienceDto>,
}

/// `POST /publications/{id}/apercu` : ce qui partirait, et l'empreinte à renvoyer à la publication.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApercuPublicationDto {
    pub publication_id: Uuid,
    pub nb_eleves: usize,
    pub nb_destinataires: usize,
    pub nb_eleves_sans_destinataire: usize,
    pub empreinte: String,
    /// Une autre personne doit valider avant publication.
    #[serde(default)]
    pub validation_requise: bool,
    /// Invitations à relire (minimisation) : jamais bloquantes.
    #[serde(default)]
    pub avertissements: Vec<String>,
}

/// `POST /publications/{id}/publier`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmationPublicationBody {
    pub empreinte: String,
    pub nb_destinataires: usize,
}

/// `GET /publications/fil` : une publication telle que la voit son destinataire.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicationFilDto {
    pub id: Uuid,
    pub nature: String,
    pub importance: String,
    pub titre: String,
    #[serde(default)]
    pub chapeau: Option<String>,
    pub corps: String,
    #[serde(default)]
    pub publiee_le: Option<DateTime<Utc>>,
    #[serde(default)]
    pub eleve_id: Option<Uuid>,
    pub lue: bool,
    /// Numéro de version : plus de 1 = corrigée depuis sa publication.
    #[serde(default)]
    pub version: i32,
    /// L'auteur demande un geste explicite « j'ai pris connaissance ».
    #[serde(default)]
    pub prise_connaissance_requise: bool,
    #[serde(default)]
    pub prise_connaissance_echeance: Option<NaiveDate>,
    #[serde(default)]
    pub pris_connaissance: bool,
    /// Épinglée : en tête du fil jusqu'à sa date de fin.
    #[serde(default)]
    pub epinglee: bool,
}

/// `GET /publications/rubriques`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RubriquePublicationDto {
    pub id: Uuid,
    pub code: String,
    pub libelle: String,
    pub ordre: i16,
    pub actif: bool,
}

/// `GET /publications/{id}/pourquoi/{eleve_id}` : une ligne par critère, sans rien du dossier de l'élève.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaisonAudienceDto {
    pub sens: String,
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(default)]
    pub cible_id: Option<Uuid>,
    pub correspond: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplicationAudienceDto {
    pub eleve_id: Uuid,
    pub retenu: bool,
    pub raisons: Vec<RaisonAudienceDto>,
    pub nb_destinataires: usize,
}

/// `GET /publications/{id}/versions` : une version, la plus récente d'abord.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionPublicationDto {
    pub numero: i32,
    pub titre: String,
    #[serde(default)]
    pub chapeau: Option<String>,
    pub corps: String,
    #[serde(default)]
    pub type_correction: Option<String>,
    #[serde(default)]
    pub motif: Option<String>,
    pub cree_par_user_id: Uuid,
    pub cree_le: DateTime<Utc>,
}

/// `POST /publications/{id}/corriger`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorrectionPublicationBody {
    pub titre: String,
    #[serde(default)]
    pub chapeau: Option<String>,
    pub corps: String,
    /// `forme` | `fond`.
    pub type_correction: String,
    pub motif: String,
}

/// `GET /publications/{id}/suivi`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuiviPublicationDto {
    pub publication_id: Uuid,
    pub nb_eleves: i64,
    pub touches: i64,
    pub pleinement: i64,
    pub non_touches: i64,
    pub nb_destinataires: i64,
    pub nb_lues: i64,
    #[serde(default)]
    pub nb_prises_de_connaissance: Option<i64>,
    pub par_classe: Vec<SuiviClasseDto>,
    pub non_lecteurs: Vec<NonLecteurDto>,
    pub relances_faites: i16,
    pub relance_possible: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuiviClasseDto {
    pub classe: String,
    pub eleves: i64,
    pub touches: i64,
    pub pleinement: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NonLecteurDto {
    pub eleve_id: Uuid,
    pub prenom: String,
    pub nom: String,
    #[serde(default)]
    pub classe: Option<String>,
}

/// `POST /publications/{id}/relance-apercu`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApercuRelanceDto {
    pub publication_id: Uuid,
    pub numero: i16,
    pub nb_destinataires: usize,
    pub empreinte: String,
}

/// `GET /publications/{id}/attentes` : une attente de formulaire et son état (jamais le contenu d'une réponse).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttenteDto {
    pub id: Uuid,
    pub publication_id: Uuid,
    pub type_attente: String,
    pub formulaire_id: Uuid,
    pub libelle: String,
    pub echeance: String,
    pub prolongations: i16,
    #[serde(default)]
    pub cloturee_le: Option<String>,
    pub ouverte: bool,
    pub nb_cibles: i64,
    pub nb_repondu: i64,
    pub nb_non_repondu: i64,
    pub par_classe: Vec<AttenteClasseDto>,
    pub non_repondants: Vec<NonLecteurDto>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttenteClasseDto {
    pub classe: String,
    pub cibles: i64,
    pub repondu: i64,
}
