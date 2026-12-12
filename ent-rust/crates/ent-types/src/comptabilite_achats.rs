//! Types JSON du socle 48 (comptabilité), lots CG5 à CG7a : fournisseurs, demandes d'achat, commandes, réceptions, factures
//! fournisseurs et lots de paiement.
//!
//! Aucune règle ici : le serveur décide (droits, séparation des tâches, seuils, rapprochement). Montants en centimes (R-CG5), jamais
//! de flottant. **Aucun IBAN en clair** : un IBAN ne sort que masqué (`FR•• •••• •••• 0189`) ; son clair ne sert qu'au fichier de
//! virement. Un fournisseur se désigne par son numéro (`F000012`).

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ───────────────────────── CG5 : réglages, catégories, fournisseurs ─────────────────────────

/// Réglages des achats d'une entité (S-4808 à S-4816).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AchatParametreDto {
    pub seuil_devis_centimes: i64,
    pub seuil_direction_centimes: i64,
    pub tolerance_ecart_centimes: i64,
    /// Points de base (200 = 2 %).
    pub tolerance_ecart_pct_bp: i32,
    pub carence_iban_jours: i32,
    pub delai_reglement_defaut_jours: i32,
    pub horizon_lot_jours: i32,
    pub seuil_lot_double_centimes: i64,
}

/// Corps de `PUT /comptabilite/achats/parametres` (`comptabilite.parametrer`) : seuls les champs présents changent.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModifierAchatParametreBody {
    #[serde(default)]
    pub seuil_devis_centimes: Option<i64>,
    #[serde(default)]
    pub seuil_direction_centimes: Option<i64>,
    #[serde(default)]
    pub tolerance_ecart_centimes: Option<i64>,
    #[serde(default)]
    pub tolerance_ecart_pct_bp: Option<i32>,
    #[serde(default)]
    pub carence_iban_jours: Option<i32>,
    #[serde(default)]
    pub delai_reglement_defaut_jours: Option<i32>,
    #[serde(default)]
    pub horizon_lot_jours: Option<i32>,
    #[serde(default)]
    pub seuil_lot_double_centimes: Option<i64>,
}

/// Catégorie d'achat : un compte de charge (classe 6) ou d'immobilisation (classe 2) par défaut.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategorieAchatDto {
    pub id: Uuid,
    pub code: String,
    pub libelle: String,
    pub compte_numero: String,
    pub immobilisation: bool,
    pub actif: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreerCategorieAchatBody {
    pub code: String,
    pub libelle: String,
    pub compte_numero: String,
}

/// Fiche d'un fournisseur (sans ses coordonnées bancaires, qui ont leur propre vue).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FournisseurDto {
    pub id: Uuid,
    pub numero: String,
    pub raison_sociale: String,
    pub siren: Option<String>,
    pub siret: Option<String>,
    pub tva_intracom: Option<String>,
    pub adresse: Option<String>,
    pub code_postal: Option<String>,
    pub ville: Option<String>,
    pub pays: String,
    pub courriel: Option<String>,
    pub telephone: Option<String>,
    pub delai_reglement_jours: i32,
    pub fin_de_mois: bool,
    pub categorie_id: Option<Uuid>,
    pub categorie_code: Option<String>,
    /// `actif`, `bloque`, `archive` ou `fusionne`.
    pub etat: String,
    pub bloque_motif: Option<String>,
    pub fusionne_dans_id: Option<Uuid>,
    /// IBAN validé, masqué ; `None` tant qu'aucun IBAN n'est validé.
    pub iban_valide_masque: Option<String>,
    /// Fin de la carence de l'IBAN validé : avant ce jour, aucun paiement.
    pub iban_carence_fin: Option<NaiveDate>,
    /// Un IBAN attend sa décision.
    pub iban_en_attente: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreerFournisseurBody {
    pub raison_sociale: String,
    #[serde(default)]
    pub siren: Option<String>,
    #[serde(default)]
    pub siret: Option<String>,
    #[serde(default)]
    pub tva_intracom: Option<String>,
    #[serde(default)]
    pub adresse: Option<String>,
    #[serde(default)]
    pub code_postal: Option<String>,
    #[serde(default)]
    pub ville: Option<String>,
    #[serde(default)]
    pub pays: Option<String>,
    #[serde(default)]
    pub courriel: Option<String>,
    #[serde(default)]
    pub telephone: Option<String>,
    #[serde(default)]
    pub delai_reglement_jours: Option<i32>,
    #[serde(default)]
    pub fin_de_mois: bool,
    #[serde(default)]
    pub categorie_code: Option<String>,
    /// Crée malgré un doublon probable (même SIREN ou même nom), après vérification humaine.
    #[serde(default)]
    pub ignorer_doublon: bool,
}

/// Corps de `PUT /comptabilite/fournisseurs/{id}` : seuls les champs présents changent (une chaîne vide efface).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModifierFournisseurBody {
    #[serde(default)]
    pub raison_sociale: Option<String>,
    #[serde(default)]
    pub siren: Option<String>,
    #[serde(default)]
    pub siret: Option<String>,
    #[serde(default)]
    pub tva_intracom: Option<String>,
    #[serde(default)]
    pub adresse: Option<String>,
    #[serde(default)]
    pub code_postal: Option<String>,
    #[serde(default)]
    pub ville: Option<String>,
    #[serde(default)]
    pub courriel: Option<String>,
    #[serde(default)]
    pub telephone: Option<String>,
    #[serde(default)]
    pub delai_reglement_jours: Option<i32>,
    #[serde(default)]
    pub fin_de_mois: Option<bool>,
    #[serde(default)]
    pub categorie_code: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotifBody {
    pub motif: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FiltreFournisseurs {
    #[serde(default)]
    pub etat: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactFournisseurDto {
    pub id: Uuid,
    pub nom: String,
    pub fonction: Option<String>,
    pub courriel: Option<String>,
    pub telephone: Option<String>,
    pub principal: bool,
    pub actif: bool,
    pub cree_le: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AjouterContactBody {
    pub nom: String,
    #[serde(default)]
    pub fonction: Option<String>,
    #[serde(default)]
    pub courriel: Option<String>,
    #[serde(default)]
    pub telephone: Option<String>,
    #[serde(default)]
    pub principal: bool,
}

/// Une ligne de coordonnées bancaires, IBAN masqué.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BanqueFournisseurDto {
    pub id: Uuid,
    pub iban_masque: String,
    /// `en_attente`, `valide`, `refuse` ou `remplace`.
    pub etat: String,
    pub rib_reference: Option<String>,
    pub propose_par_user_id: Uuid,
    pub propose_le: DateTime<Utc>,
    pub contre_appel_le: Option<DateTime<Utc>>,
    pub contre_appel_par_user_id: Option<Uuid>,
    pub contre_appel_note: Option<String>,
    pub decide_par_user_id: Option<Uuid>,
    pub decide_le: Option<DateTime<Utc>>,
    pub motif_decision: Option<String>,
    pub carence_fin: Option<NaiveDate>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposerIbanBody {
    pub iban: String,
    #[serde(default)]
    pub bic: Option<String>,
    pub titulaire: String,
    /// Référence du RIB signé joint (pièce du coffre).
    #[serde(default)]
    pub rib_reference: Option<String>,
}

/// Réponse à une proposition d'IBAN : la ligne, et les alertes à lire (IBAN déjà connu chez un autre fournisseur).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropositionIbanDto {
    pub banque: BanqueFournisseurDto,
    pub alertes: Vec<String>,
}

/// Corps de `POST .../iban/{id}/contre-appel` : le numéro appelé doit être celui d'un contact enregistré AVANT la proposition.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContreAppelBody {
    pub numero: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VigilanceDto {
    pub id: Uuid,
    pub fournisseur_id: Uuid,
    pub fournisseur_numero: String,
    /// `urssaf`, `fiscale`, `kbis`, `assurance` ou `autre`.
    pub type_attestation: String,
    pub emise_le: NaiveDate,
    pub echeance: NaiveDate,
    pub reference: Option<String>,
    pub expiree: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaisirVigilanceBody {
    pub type_attestation: String,
    pub emise_le: NaiveDate,
    pub echeance: NaiveDate,
    #[serde(default)]
    pub reference: Option<String>,
}

/// Fournisseur probablement en double d'un autre.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoublonFournisseurDto {
    pub fournisseur_id: Uuid,
    pub numero: String,
    pub raison_sociale: String,
    /// `siren`, `nom` ou `iban`.
    pub critere: String,
}

/// Fiche complète : fiche, contacts, coordonnées bancaires (masquées), vigilance, doublons probables.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FournisseurDetailDto {
    pub fournisseur: FournisseurDto,
    pub contacts: Vec<ContactFournisseurDto>,
    pub banques: Vec<BanqueFournisseurDto>,
    pub vigilances: Vec<VigilanceDto>,
    pub doublons: Vec<DoublonFournisseurDto>,
}
