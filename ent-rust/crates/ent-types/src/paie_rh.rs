//! Types JSON du socle 49 (paie et administration du personnel), lot RH1a : employeur, salariés, IBAN.
//!
//! Aucune règle ici : le serveur décide (droits, validité du NIR et de l'IBAN, validation à deux personnes). **Jamais de
//! `Debug` sur un corps qui porte un NIR ou un IBAN** : une trace ou un message d'erreur ne doit pas pouvoir les afficher.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Corps de `POST /rh/employeurs` (RHP-100).
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclarerEmployeurBody {
    pub raison_sociale: String,
    pub siret: String,
    /// `3218` ou absent (convention EPNL seule, D-048).
    #[serde(default)]
    pub idcc: Option<String>,
    /// `silae`, `sage`, `ebp`, `charlemagne`, `cabinet` ou `autre` (défaut).
    #[serde(default)]
    pub logiciel_paie: Option<String>,
    #[serde(default)]
    pub gestionnaire_etablissement: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmployeurDto {
    pub id: Uuid,
    pub raison_sociale: String,
    pub siret: String,
    pub idcc: Option<String>,
    pub logiciel_paie: String,
    pub gestionnaire_etablissement: bool,
    pub cree_le: DateTime<Utc>,
}

/// Corps de `POST /rh/salaries` : fait d'un agent (socle 6) un salarié d'un employeur.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnrolerSalarieBody {
    pub agent_id: Uuid,
    pub employeur_id: Uuid,
    pub matricule: String,
    /// Numéro de sécurité sociale (15 caractères, clé contrôlée) ; scellé à l'écriture, jamais renvoyé.
    pub nir: String,
}

/// Un salarié tel que le voit la gestion RH : **masques seulement**.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SalarieDto {
    pub id: Uuid,
    pub agent_id: Uuid,
    pub employeur_id: Uuid,
    pub matricule: String,
    pub nir_masque: String,
    pub iban_masque: Option<String>,
    /// Une demande d'IBAN attend sa validation.
    pub iban_en_attente: bool,
    pub opposition_bulletin_electronique: bool,
    pub cree_le: DateTime<Utc>,
}

/// Valeur en clair rendue par un geste qui la demande (journalisé) : NIR ou IBAN.
#[derive(Clone, Serialize, Deserialize)]
pub struct IdentifiantClairDto {
    pub valeur: String,
}

impl std::fmt::Debug for IdentifiantClairDto {
    /// Jamais la valeur : une trace ou un `unwrap` raté ne doit pas afficher un NIR ou un IBAN.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("IdentifiantClairDto { valeur: [masquée] }")
    }
}

/// Corps de `POST /rh/salaries/{id}/iban`.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemanderIbanBody {
    pub iban: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandeIbanDto {
    pub id: Uuid,
    pub salarie_id: Uuid,
    pub iban_masque: String,
    /// `en_attente`, `valide`, `refuse` ou `remplace`.
    pub etat: String,
    pub demande_par_user_id: Uuid,
    pub demande_le: DateTime<Utc>,
    pub decide_le: Option<DateTime<Utc>>,
    pub refus_motif: Option<String>,
}

/// Corps de `POST /rh/iban-demandes/{id}/decision` : accepter ou refuser (motif codé obligatoire au refus).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionIbanBody {
    pub accepter: bool,
    /// `iban_illisible`, `titulaire_different`, `piece_manquante` ou `autre`.
    #[serde(default)]
    pub motif: Option<String>,
}

// ───────────────────────── Lot RH1b : dossier et pièces ─────────────────────────

/// Une pièce attendue (nature et caractère obligatoire).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PieceAttendueDto {
    pub nature_piece: String,
    pub obligatoire: bool,
}

/// Corps de `PUT /rh/pieces-attendues` : remplace la liste d'un type de contrat (`rh.parametrer`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParametrerPiecesBody {
    /// `cdi`, `cdd`, `alternance`, `vacation` ou `autre`.
    pub type_contrat: String,
    pub pieces: Vec<PieceAttendueDto>,
}

/// Corps de `POST /rh/salaries/{id}/pieces` : rattache un document du socle 7 (domaine « rh », sujet = l'agent).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeposerPieceBody {
    pub nature_piece: String,
    pub document_id: Uuid,
    #[serde(default)]
    pub valide_du: Option<NaiveDate>,
    #[serde(default)]
    pub expire_le: Option<NaiveDate>,
}

/// Une pièce active du dossier.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PieceDeposeeDto {
    pub id: Uuid,
    pub nature_piece: String,
    pub document_id: Uuid,
    pub valide_du: Option<NaiveDate>,
    pub expire_le: Option<NaiveDate>,
    pub depose_le: DateTime<Utc>,
}

/// Dossier d'un salarié : pièces actives et complétude pour un type de contrat.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DossierDto {
    pub salarie_id: Uuid,
    pub type_contrat: String,
    pub pieces: Vec<PieceDeposeeDto>,
    /// Pièces obligatoires non déposées.
    pub manquantes: Vec<String>,
    /// Pièces obligatoires déposées mais échues à la date demandée.
    pub expirees: Vec<String>,
    pub complet: bool,
}
