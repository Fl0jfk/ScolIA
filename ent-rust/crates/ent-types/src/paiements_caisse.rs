//! Paiements (socle 25, lot P1a) : caisses, sessions, mouvements et clôture (`docs/socles/25_PAIEMENTS.md` §8, §15.5 ;
//! PAY-158, PAY-159, PAY-161, PAY-166). Routes `ent-api/src/paiements_caisse.rs`. Aucune logique métier.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// `POST /paiements/caisses`.
#[derive(Clone, Debug, Deserialize)]
pub struct CreerCaisseBody {
    pub libelle: String,
    #[serde(default)]
    pub lieu: Option<String>,
    /// `permanente` (défaut) ou `temporaire` (par exemple un voyage).
    #[serde(default)]
    pub nature: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaisseDto {
    pub id: Uuid,
    pub libelle: String,
    pub lieu: Option<String>,
    pub nature: String,
    /// `active` ou `archivee`.
    pub etat: String,
    /// Session ouverte, s'il y en a une.
    pub session_ouverte_id: Option<Uuid>,
    /// Solde théorique de la session ouverte (fond + mouvements).
    pub solde_theorique_centimes: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionDto {
    pub id: Uuid,
    pub caisse_id: Uuid,
    /// `ouverte` ou `close`.
    pub statut: String,
    pub fond_ouverture_centimes: i64,
    pub ouverte_le: DateTime<Utc>,
    pub close_le: Option<DateTime<Utc>>,
    pub solde_theorique_centimes: i64,
    pub compte_centimes: Option<i64>,
    pub ecart_centimes: Option<i64>,
    pub motif_ecart: Option<String>,
    pub double_comptage: Option<bool>,
}

/// `POST /paiements/caisses/{id}/mouvements`. Nature : `encaissement` (avec `reglement_id`, espèces seulement),
/// `apport`, `retrait` (avec `motif`), `remise_banque` (avec `reference` du bordereau). Le montant est positif :
/// le sens vient de la nature.
#[derive(Clone, Debug, Deserialize)]
pub struct MouvementBody {
    pub nature: String,
    #[serde(default)]
    pub montant_centimes: Option<i64>,
    #[serde(default)]
    pub reglement_id: Option<Uuid>,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub motif: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MouvementDto {
    pub id: Uuid,
    pub session_id: Uuid,
    pub nature: String,
    /// Signé : positif entre en caisse, négatif en sort.
    pub montant_centimes: i64,
    pub reglement_id: Option<Uuid>,
    pub contre_passe_id: Option<Uuid>,
    pub reference: Option<String>,
    pub motif: Option<String>,
    pub cree_le: DateTime<Utc>,
}

/// `POST /paiements/mouvements/{id}/contre-passation`.
#[derive(Clone, Debug, Deserialize)]
pub struct ContrePasserBody {
    pub motif: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct LigneComptage {
    pub coupure_centimes: i32,
    pub quantite: i32,
}

/// `POST /paiements/sessions/{id}/cloture`.
#[derive(Clone, Debug, Deserialize)]
pub struct CloturerBody {
    pub comptage: Vec<LigneComptage>,
    /// Second comptage, exigé au-delà du seuil (S-170) ; il doit donner le même total.
    #[serde(default)]
    pub second_comptage: Option<Vec<LigneComptage>>,
    /// Exigé quand le comptage diffère du solde théorique.
    #[serde(default)]
    pub motif_ecart: Option<String>,
}
