//! Évaluations, lot V16 « enseignements externes et contrôle du baccalauréat » (socle 21). Compile pour `wasm32`
//! (aucune dépendance serveur).
//!
//! * **Moyennes externes attendues** (EVA-242, CE-67, CE-68) : pour une classe et une période, chaque enseignement suivi
//!   hors de l'établissement par un élève de la classe, sa moyenne (saisie, en attente, manquante), la date d'arrêt de la
//!   classe et la dernière relance de l'organisme. **À relancer** dès J-15 avant l'arrêt tant que rien n'est saisi.
//! * **Relance** : ScolIA n'écrit jamais à l'organisme (D-013) ; le message est **préparé** (état civil de l'élève, pas le
//!   prénom d'usage : document pour un tiers, R-V36), relu, envoyé par la personne, puis **tracé** (canal, auteur, jour).
//! * **Contrôle du baccalauréat** (EVA-280, R-V45, R-29, CE-91) : sur la dernière période de 1ʳᵉ et de terminale, les
//!   élèves et enseignements sans moyenne annuelle chiffrée, hors dispense ; l'évaluation de remplacement déjà convoquée
//!   (V4) est indiquée. Une lecture : le contrôle ne bloque rien (le remède est l'évaluation de remplacement, R-29).

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Canaux par lesquels la personne a relancé l'organisme (liste fermée, identique à la contrainte de la base).
pub const CANAUX_RELANCE: [&str; 4] = ["courriel", "telephone", "courrier", "autre"];

/// Nombre de jours avant l'arrêt des notes de la classe à partir duquel un enseignement externe sans moyenne est « à
/// relancer » (EVA-242 : J-15).
pub const JOURS_AVANT_ARRET_RELANCE: i64 = 15;

/// État de la moyenne externe d'un enseignement pour la période.
/// * `saisie` : une moyenne (ou, pour la direction seule, une dispense) est saisie ;
/// * `en_attente` : l'organisme n'a pas encore rendu sa moyenne (statut « en attente » saisi) ;
/// * `manquante` : rien n'est saisi.
pub const ETATS_MOYENNE_ATTENDUE: [&str; 3] = ["saisie", "en_attente", "manquante"];

/// Une moyenne externe attendue pour une période.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoyenneAttendueDto {
    pub enseignement_externe_id: Uuid,
    pub eleve_id: Uuid,
    /// État civil (la relance part vers un tiers, R-V36).
    pub eleve_nom: String,
    pub eleve_prenom: String,
    pub matiere_id: Uuid,
    pub matiere: String,
    pub organisme: String,
    pub organisme_libelle: Option<String>,
    pub referent: Option<String>,
    /// La direction a déclaré que la moyenne externe vaut moyenne de matière (R-V38).
    pub compte_moyenne_generale: bool,
    /// Voir [`ETATS_MOYENNE_ATTENDUE`].
    pub etat: String,
    /// Statut exact (`moyenne`, `en_attente`, `dispense`) : servi à la direction seule ; `None` pour tout autre lecteur
    /// (jamais d'indice de santé hors direction).
    pub statut: Option<String>,
    pub publiee: bool,
    /// Dernière relance de l'organisme pour cette période.
    pub derniere_relance_le: Option<DateTime<Utc>>,
    pub derniere_relance_canal: Option<String>,
    pub relances: i64,
    /// Rien n'est saisi (ou « en attente »), la classe est ouverte, on est à J-15 ou moins de l'arrêt et aucune relance
    /// n'a été tracée depuis le début de cette fenêtre.
    pub a_relancer: bool,
    /// L'arrêt est passé (ou la classe arrêtée) et la moyenne n'est toujours pas saisie.
    pub en_retard: bool,
}

/// Moyennes externes attendues d'une classe pour une période.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoyennesAttenduesDto {
    pub periode_id: Uuid,
    pub classe_id: Uuid,
    /// Date d'arrêt effective de la classe (à défaut, celle de la période) ; `None` si aucune n'est fixée.
    pub date_arret: Option<NaiveDate>,
    /// État de la classe pour la période (`ouverte`, `notes_arretees`…).
    pub etat_classe: String,
    /// Jours restants avant l'arrêt (négatif s'il est passé).
    pub jours_avant_arret: Option<i64>,
    pub attendues: Vec<MoyenneAttendueDto>,
    pub a_relancer: usize,
    pub manquantes: usize,
}

/// Message de relance préparé pour un enseignement et une période (à relire avant envoi).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelancePrepareeDto {
    pub enseignement_externe_id: Uuid,
    pub periode_id: Uuid,
    pub classe_id: Uuid,
    pub echeance: NaiveDate,
    pub destinataire: Option<String>,
    pub objet: String,
    pub message: String,
}

/// Tracer la relance d'un organisme (après l'avoir faite).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TracerRelanceBody {
    pub periode_id: Uuid,
    /// Voir [`CANAUX_RELANCE`].
    pub canal: String,
    /// Message réellement envoyé (3 à 2 000 caractères) ; à défaut, le message préparé est gardé.
    #[serde(default)]
    pub message: Option<String>,
}

/// Une relance tracée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelanceExterneDto {
    pub id: Uuid,
    pub enseignement_externe_id: Uuid,
    pub periode_id: Uuid,
    pub classe_id: Uuid,
    pub jour: NaiveDate,
    pub echeance: NaiveDate,
    pub canal: String,
    pub message: String,
    pub par: Uuid,
    pub le: DateTime<Utc>,
}

/// Faire évoluer un enseignement externe : clôture (`au`), libellé de l'organisme, référent. Seuls ces champs changent
/// (garde de 477) ; un champ absent reste tel quel ; `effacer_*` vide un champ facultatif. Motif de 3 à 500 caractères.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ModifierEnseignementExterneBody {
    #[serde(default)]
    pub au: Option<NaiveDate>,
    /// Rouvre un enseignement clos (`au` à vide).
    #[serde(default)]
    pub rouvrir: bool,
    #[serde(default)]
    pub organisme_libelle: Option<String>,
    #[serde(default)]
    pub referent: Option<String>,
    #[serde(default)]
    pub effacer_referent: bool,
    pub motif: String,
}

/// Une ligne du journal d'un enseignement externe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEnseignementExterneDto {
    pub id: Uuid,
    pub au_avant: Option<NaiveDate>,
    pub au_apres: Option<NaiveDate>,
    pub organisme_libelle_avant: Option<String>,
    pub organisme_libelle_apres: Option<String>,
    pub referent_avant: Option<String>,
    pub referent_apres: Option<String>,
    pub motif: String,
    pub par: Uuid,
    pub le: DateTime<Utc>,
}

/// Niveau du baccalauréat d'une classe.
pub const NIVEAUX_BAC: [&str; 2] = ["premiere", "terminale"];

/// Un enseignement du baccalauréat sans moyenne annuelle chiffrée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManqueBacDto {
    pub eleve_id: Uuid,
    pub matiere_id: Uuid,
    pub matiere: String,
    /// Option facultative : sans moyenne annuelle, elle ne compte simplement pas (information, pas une alerte).
    pub facultatif: bool,
    /// L'enseignement est suivi hors de l'établissement : la moyenne est à obtenir de l'organisme (relance).
    pub externe: bool,
    /// État de la dernière convocation à l'évaluation de remplacement de l'année dans cette matière (`convoque`,
    /// `passe`, `absent_justifie`, `absent_non_justifie`), ou `None` si aucune n'est convoquée (R-29 : à proposer).
    pub remplacement: Option<String>,
}

/// Contrôle des moyennes annuelles des enseignements du baccalauréat (EVA-280).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControleBacDto {
    pub periode_id: Uuid,
    pub classe_id: Uuid,
    /// Classe de 1ʳᵉ ou de terminale (voie générale ou technologique) ET dernière période de l'année.
    pub applicable: bool,
    /// Voir [`NIVEAUX_BAC`] ; `None` hors 1ʳᵉ et terminale.
    pub niveau: Option<String>,
    pub derniere_periode: bool,
    pub manques: Vec<ManqueBacDto>,
    /// Manques d'enseignements non facultatifs sans évaluation de remplacement convoquée.
    pub sans_remplacement: usize,
}
