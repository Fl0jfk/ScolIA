//! Discipline (socle 13, lots D5 et D6) : conseil de discipline (membres, séances, composition, convocations,
//! ouverture et quorum, report, auditions, votes, décision, procès-verbal, copie au recteur, dossier des membres),
//! conseil consultatif du privé (avis, décision après avis) et recours. JSON des structures d'`ent-db::discipline_d5`
//! et `discipline_d6` (champs inconnus ignorés, codes en chaînes). Aucune logique métier : le quorum, la composition,
//! les incompatibilités, les délais de convocation, la voix prépondérante, les droits et les refus sont décidés par le
//! serveur. Les votes sont des **comptes**, jamais nominatifs.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::discipline_d3::{
    AlerteDecisionDto, DecisionBody, ExemplaireDto, ProcedureDto, SanctionDto,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MembreDto {
    pub id: Uuid,
    pub user_id: Uuid,
    pub nom: Option<String>,
    pub qualite: String,
    pub titulaire: bool,
    pub suppleant_de: Option<Uuid>,
    pub debut: NaiveDate,
    pub fin: Option<NaiveDate>,
}

/// `POST /discipline/conseil/membres`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MembreBody {
    pub user_id: Uuid,
    pub qualite: String,
    pub suppleant_de: Option<Uuid>,
    pub debut: Option<NaiveDate>,
    pub fin: Option<NaiveDate>,
}

/// `POST /discipline/conseil/membres/{id}/fin`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinMembreBody {
    pub fin: NaiveDate,
    pub motif: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeanceConseilDto {
    pub id: Uuid,
    pub numero: String,
    pub instance: String,
    pub formation: String,
    pub debut: DateTime<Utc>,
    pub lieu: String,
    pub delocalisee: bool,
    pub delocalisation_motif: Option<String>,
    pub president_user_id: Uuid,
    pub secretaire_user_id: Option<Uuid>,
    pub seconde_reunion: bool,
    pub report_de: Option<Uuid>,
    pub urgence_motif: Option<String>,
    pub etat: String,
    pub etat_motif: Option<String>,
    pub presents: Option<i16>,
    pub quorum_atteint: Option<bool>,
    pub ouverte_le: Option<DateTime<Utc>>,
    pub tenue_le: Option<DateTime<Utc>>,
    pub pv_texte: Option<String>,
    pub pv_president_le: Option<DateTime<Utc>>,
    pub pv_secretaire_le: Option<DateTime<Utc>>,
    pub copie_recteur_due_le: Option<NaiveDate>,
    pub copie_recteur_le: Option<DateTime<Utc>>,
}

/// `POST /discipline/conseil/seances`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeanceConseilBody {
    pub instance: String,
    pub formation: String,
    pub debut: DateTime<Utc>,
    pub lieu: String,
    pub delocalisation_motif: Option<String>,
    pub procedures: Vec<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InscriptionConseilDto {
    pub procedure_id: Uuid,
    pub numero: String,
    pub eleve_id: Uuid,
    pub ordre: i16,
    pub issue: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiegeDto {
    pub id: Uuid,
    pub membre_id: Uuid,
    pub user_id: Uuid,
    pub nom: Option<String>,
    pub qualite: String,
    pub remplace_membre_id: Option<Uuid>,
    pub deport_motif: Option<String>,
    pub deport_detail: Option<String>,
    pub deport_propose: bool,
    pub present: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiegeVacantDto {
    pub qualite: String,
    pub attendus: u8,
    pub pourvus: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditionDto {
    pub id: Uuid,
    pub procedure_id: Uuid,
    pub qualite: String,
    pub user_id: Option<Uuid>,
    pub nom: Option<String>,
    pub resume: Option<String>,
    pub silence: bool,
    pub saisie_le: DateTime<Utc>,
}

/// Un vote : des comptes (pour, contre, blancs ou nuls), jamais nominatif.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoteDto {
    pub id: Uuid,
    pub procedure_id: Uuid,
    pub tour: i16,
    pub categorie: String,
    pub duree_jours: Option<i16>,
    pub avec_sursis: bool,
    pub proposition: String,
    pub pour: i16,
    pub contre: i16,
    pub blancs_nuls: i16,
    pub preponderante: bool,
    pub adoptee: bool,
}

/// `GET /discipline/conseil/seances/{id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeanceDetailDto {
    pub seance: SeanceConseilDto,
    pub quorum: u8,
    /// Privé (lot D6) : le conseil rend un avis.
    pub consultatif: bool,
    pub composition_complete: bool,
    #[serde(default)]
    pub procedures: Vec<InscriptionConseilDto>,
    #[serde(default)]
    pub sieges: Vec<SiegeDto>,
    #[serde(default)]
    pub sieges_vacants: Vec<SiegeVacantDto>,
    #[serde(default)]
    pub convocations: Vec<ExemplaireDto>,
    #[serde(default)]
    pub convocations_a_temps_manquantes: Vec<Uuid>,
    #[serde(default)]
    pub auditions: Vec<AuditionDto>,
    #[serde(default)]
    pub votes: Vec<VoteDto>,
}

/// Un siège de la composition : déport facultatif (les incompatibilités du code sont proposées par le serveur).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiegeBody {
    pub membre_id: Uuid,
    pub deport: Option<String>,
    pub deport_detail: Option<String>,
}

/// `POST /discipline/conseil/seances/{id}/composition`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompositionBody {
    pub sieges: Vec<SiegeBody>,
}

/// `POST /discipline/conseil/seances/{id}/convocations`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConvocationBody {
    pub procedure_id: Uuid,
    pub mode_parties: String,
    pub mode_membres: String,
    #[serde(default)]
    pub temoins: Vec<Uuid>,
}

/// `POST /discipline/conseil/seances/{id}/ouverture`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OuvertureBody {
    pub secretaire_user_id: Uuid,
    pub presents: Vec<Uuid>,
}

/// `POST /discipline/conseil/seances/{id}/report` : `quorum` ou `autre`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportBody {
    pub motif: String,
    pub detail: String,
    pub debut: DateTime<Utc>,
    pub lieu: Option<String>,
    #[serde(default)]
    pub presents: Vec<Uuid>,
    pub urgence_motif: Option<String>,
}

/// `POST /discipline/conseil/seances/{id}/annulation`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MotifBody {
    pub motif: String,
}

/// `POST /discipline/conseil/seances/{id}/auditions`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditionBody {
    pub procedure_id: Uuid,
    pub qualite: String,
    pub user_id: Option<Uuid>,
    pub libelle: Option<String>,
    pub resume: Option<String>,
    #[serde(default)]
    pub silence: bool,
}

/// `POST /discipline/conseil/seances/{id}/votes`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoteBody {
    pub procedure_id: Uuid,
    pub categorie: String,
    pub duree_jours: Option<i16>,
    #[serde(default)]
    pub avec_sursis: bool,
    pub pour: i16,
    pub contre: i16,
    #[serde(default)]
    pub blancs_nuls: i16,
    pub preponderante_pour: Option<bool>,
}

/// `POST /discipline/conseil/seances/{id}/decisions`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionConseilBody {
    pub procedure_id: Uuid,
    pub vote_id: Option<Uuid>,
    pub sanction: Option<DecisionBody>,
    pub motif_sans_sanction: Option<String>,
    #[serde(default)]
    pub remise_en_seance: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionConseilDto {
    pub procedure_id: Uuid,
    pub sanction: Option<SanctionDto>,
    #[serde(default)]
    pub alertes: Vec<AlerteDecisionDto>,
    #[serde(default)]
    pub exemplaires: Vec<ExemplaireDto>,
    pub autorite_a_informer: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PieceMembreDto {
    pub id: Uuid,
    pub nature: String,
    pub contenu: String,
    pub emise_le: DateTime<Utc>,
    pub sanction_id: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AntecedentDto {
    pub categorie: String,
    pub decision_le: NaiveDate,
    pub sursis: String,
}

/// `GET /discipline/conseil/seances/{id}/procedures/{pid}/dossier` : le dossier lu par un membre.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DossierMembreDto {
    pub procedure_id: Uuid,
    pub numero: String,
    pub faits_reproches: String,
    #[serde(default)]
    pub pieces: Vec<PieceMembreDto>,
    #[serde(default)]
    pub defenses_ecrites: Vec<String>,
    #[serde(default)]
    pub antecedents: Vec<AntecedentDto>,
    pub accessible_jusqu_au: NaiveDate,
}

/// `GET /discipline/conseil/taches`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TachesConseilDto {
    #[serde(default)]
    pub seances_a_venir: Vec<SeanceConseilDto>,
    #[serde(default)]
    pub copies_recteur_dues: Vec<SeanceConseilDto>,
    #[serde(default)]
    pub recours_a_trancher: Vec<RecoursDto>,
}

// ─── D6 : conseil consultatif du privé ───

/// `POST /discipline/conseil/seances/{id}/avis`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvisBody {
    pub procedure_id: Uuid,
    pub vote_id: Option<Uuid>,
    pub motif_sans_sanction: Option<String>,
}

/// L'avis rendu, tel que le chef le lit avant de décider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvisDto {
    pub procedure_id: Uuid,
    pub seance_id: Uuid,
    pub seance_numero: String,
    pub rendu_le: NaiveDate,
    pub vote: Option<VoteDto>,
    pub motif_sans_sanction: Option<String>,
    pub decision_attendue: bool,
}

/// `POST /discipline/procedures/{id}/decision-apres-avis`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionApresAvisBody {
    pub sanction: Option<DecisionBody>,
    pub motif_sans_sanction: Option<String>,
    pub motif_ecart: Option<String>,
    #[serde(default)]
    pub remise_main_propre: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionApresAvisDto {
    pub decision: DecisionConseilDto,
    pub ecart_avis: bool,
}

// ─── Recours ───

/// `POST /discipline/sanctions/{id}/recours`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoursBody {
    pub nature: String,
    pub auteur: String,
    pub forme_le: NaiveDate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoursDto {
    pub id: Uuid,
    pub sanction_id: Uuid,
    pub eleve_id: Uuid,
    pub nature: String,
    pub auteur: String,
    pub forme_le: NaiveDate,
    pub au_plus_tard: Option<NaiveDate>,
    pub dans_le_delai: bool,
    pub decision_due_le: Option<NaiveDate>,
    pub gel_id: Option<Uuid>,
    pub issue: Option<String>,
    pub issue_le: Option<NaiveDate>,
    pub issue_motif: Option<String>,
    pub sanction_nouvelle_id: Option<Uuid>,
}

/// `POST /discipline/recours/{id}/issue`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueRecoursBody {
    pub issue: String,
    pub issue_le: NaiveDate,
    pub motif: String,
    pub reforme: Option<DecisionBody>,
}

/// `GET /discipline/sanctions/{id}/dossier-appel`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DossierAppelDto {
    pub sanction: SanctionDto,
    pub procedure: ProcedureDto,
    #[serde(default)]
    pub seances: Vec<SeanceConseilDto>,
    #[serde(default)]
    pub votes: Vec<VoteDto>,
    #[serde(default)]
    pub auditions: Vec<AuditionDto>,
    #[serde(default)]
    pub recours: Vec<RecoursDto>,
}
