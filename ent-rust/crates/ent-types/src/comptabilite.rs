//! Types JSON du socle 48 (comptabilité), lot CG1 : entité, exercices, plan, tiers, écritures.
//!
//! Aucune règle ici : le serveur décide (droits, équilibre, période ouverte, immuabilité). Montants en centimes (R-CG5), jamais
//! de flottant. **Aucun nom d'élève ni de famille** (R-CG21) : un tiers « famille » se désigne par son numéro (`C000123`).

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Corps de `POST /comptabilite/entite` (`comptabilite.parametrer`) : crée l'entité de l'établissement, son plan ANC 2018-06,
/// ses journaux et ses schémas livrés.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreerEntiteBody {
    pub raison_sociale: String,
    #[serde(default)]
    pub siren: Option<String>,
    /// `prive_sous_contrat` (défaut), `prive_hors_contrat`, `public_eple` ou `autre`.
    #[serde(default)]
    pub regime: Option<String>,
    /// Seuil de double validation d'une opération diverse (centimes) ; absent : aucun seuil.
    #[serde(default)]
    pub seuil_double_validation_centimes: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntiteDto {
    pub id: Uuid,
    pub raison_sociale: String,
    pub siren: Option<String>,
    pub regime: String,
    pub tva_regime: String,
    pub seuil_double_validation_centimes: Option<i64>,
    pub nb_comptes: i64,
    pub nb_journaux: i64,
    pub nb_schemas: i64,
}

/// Corps de `POST /comptabilite/exercices` (`comptabilite.parametrer`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OuvrirExerciceBody {
    pub du: NaiveDate,
    pub au: NaiveDate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeriodeDto {
    pub id: Uuid,
    pub debut: NaiveDate,
    pub fin: NaiveDate,
    /// `ouverte` ou `close`.
    pub etat: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExerciceDto {
    pub id: Uuid,
    pub du: NaiveDate,
    pub au: NaiveDate,
    /// `ouvert`, `en_cloture` ou `clos`.
    pub etat: String,
    pub periodes: Vec<PeriodeDto>,
}

/// Corps de `POST /comptabilite/comptes` : un **sous-compte** d'un compte du plan livré (D-048).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AjouterCompteBody {
    pub numero: String,
    pub libelle: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompteDto {
    pub id: Uuid,
    pub numero: String,
    pub libelle: String,
    pub classe: i16,
    /// `general` ou `tiers_collectif`.
    pub nature: String,
    pub parent_numero: Option<String>,
    pub actif: bool,
    pub sensible: bool,
}

/// Corps de `POST /comptabilite/tiers` (`comptabilite.parametrer`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreerTiersBody {
    /// `famille`, `fournisseur`, `client`, `personnel`, `financeur` ou `autre`.
    pub type_tiers: String,
    /// Compte payeur du socle 24 : exigé pour une famille, refusé sinon.
    #[serde(default)]
    pub fin_compte_id: Option<Uuid>,
    /// Compte collectif ; par défaut 411 (famille, client), 401 (fournisseur), 421 (personnel), 441 (financeur), 467 (autre).
    #[serde(default)]
    pub compte_collectif_numero: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TiersDto {
    pub id: Uuid,
    pub numero: String,
    pub type_tiers: String,
    pub compte_collectif_numero: String,
}

/// Une imputation d'un fait : un montant, son rôle dans le schéma, et si le schéma le demande le compte et le tiers.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImputationFait {
    /// Rôle du montant dans le schéma : `ttc`, `produit`, `reduction`, `tva`, `montant`…
    pub role: String,
    pub montant_centimes: i64,
    /// Compte demandé par une ligne de source `fait` (produit d'un article, catégorie d'achat).
    #[serde(default)]
    pub compte_numero: Option<String>,
    /// Tiers de la ligne, si le schéma l'exige (source `tiers`).
    #[serde(default)]
    pub tiers_id: Option<Uuid>,
}

/// Un fait comptabilisable (R-CG1) : l'écriture naît du fait par le schéma de son type, en brouillard, de façon idempotente par
/// (type, identifiant, version).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaitComptable {
    pub type_fait: String,
    pub fait_id: Uuid,
    pub version: i32,
    pub date_fait: NaiveDate,
    #[serde(default)]
    pub date_piece: Option<NaiveDate>,
    #[serde(default)]
    pub piece_ref: Option<String>,
    pub libelle: String,
    /// Code de journal imposé (sinon le premier journal du type du schéma).
    #[serde(default)]
    pub journal_code: Option<String>,
    #[serde(default)]
    pub parallele: bool,
    pub imputations: Vec<ImputationFait>,
}

/// Ligne d'une opération diverse (`POST /comptabilite/operations-diverses`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LigneOdBody {
    pub compte_numero: String,
    /// Section de l'axe « activité » pour une ligne de charge ou de produit (classes 6 et 7) : répartition entière sur cette section.
    #[serde(default)]
    pub section_activite_id: Option<Uuid>,
    #[serde(default)]
    pub tiers_id: Option<Uuid>,
    #[serde(default)]
    pub libelle: Option<String>,
    #[serde(default)]
    pub debit_centimes: i64,
    #[serde(default)]
    pub credit_centimes: i64,
    #[serde(default)]
    pub echeance: Option<NaiveDate>,
}

/// Corps de `POST /comptabilite/operations-diverses` (`comptabilite.saisir`) : crée un brouillard, jamais une écriture validée.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaisirOdBody {
    /// Journal de saisie ; `OD` par défaut.
    #[serde(default)]
    pub journal_code: Option<String>,
    pub date_ecriture: NaiveDate,
    #[serde(default)]
    pub date_piece: Option<NaiveDate>,
    /// Pièce obligatoire (R-CG13) sauf dans le journal des à-nouveaux.
    #[serde(default)]
    pub piece_ref: Option<String>,
    pub libelle: String,
    pub lignes: Vec<LigneOdBody>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LigneEcritureDto {
    pub id: Uuid,
    pub ordre: i16,
    pub compte_numero: String,
    pub compte_libelle: String,
    pub tiers_numero: Option<String>,
    pub libelle: Option<String>,
    pub debit_centimes: i64,
    pub credit_centimes: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EcritureDto {
    pub id: Uuid,
    pub journal_code: String,
    /// `brouillard` ou `validee`.
    pub etat: String,
    pub numero: Option<i64>,
    pub date_ecriture: NaiveDate,
    pub date_piece: Option<NaiveDate>,
    pub piece_ref: Option<String>,
    pub libelle: String,
    pub origine_type: Option<String>,
    pub saisie_manuelle: bool,
    pub contrepasse_ecriture_id: Option<Uuid>,
    pub total_centimes: i64,
    pub empreinte: Option<String>,
    pub valide_le: Option<DateTime<Utc>>,
    pub lignes: Vec<LigneEcritureDto>,
}

/// Corps de `POST /comptabilite/ecritures/valider` (`comptabilite.valider`) : tout ou rien.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValiderBody {
    pub ecriture_ids: Vec<Uuid>,
}

/// Corps de `POST /comptabilite/ecritures/{id}/contrepasser` (`comptabilite.valider`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContrepasserBody {
    pub motif: String,
    /// Date de la contrepassation ; absente : le jour (Europe/Paris), ou la première période ouverte (R-CG8).
    #[serde(default)]
    pub date: Option<NaiveDate>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalanceLigneDto {
    pub compte_numero: String,
    pub compte_libelle: String,
    pub debit_centimes: i64,
    pub credit_centimes: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnomalieDto {
    /// `trou_numerotation`, `empreinte_invalide`, `chainage_rompu`, `desequilibre`.
    pub code: String,
    pub journal_code: String,
    pub numero: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegriteDto {
    pub exercice_id: Uuid,
    pub ecritures_controlees: i64,
    pub anomalies: Vec<AnomalieDto>,
}

/// Corps de `POST /comptabilite/faits/finances` (`comptabilite.saisir`) : comptabilise, en brouillard, les faits des socles 24 et 25
/// de la période (factures et avoirs émis, règlements, rejets de prélèvement) qui n'ont pas encore d'écriture. Rejouable sans effet.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComptabiliserFinancesBody {
    pub du: NaiveDate,
    pub au: NaiveDate,
}

/// Un fait que le moteur n'a pas pu comptabiliser : il reste à traiter, rien n'est écrit pour lui.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaitRefuseDto {
    pub type_fait: String,
    /// Numéro de la pièce (facture, avoir ou facture réglée) ; jamais un nom.
    pub piece: String,
    pub motif: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RapportFaitsDto {
    pub factures: i64,
    pub avoirs: i64,
    pub encaissements: i64,
    pub rejets: i64,
    pub refuses: Vec<FaitRefuseDto>,
}

/// Fichier des écritures comptables d'un exercice (FEC, article A47 A-1 du LPF), produit à la demande (`comptabilite.exporter`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FecDto {
    /// `SirenFECAAAAMMJJ` (date de fin d'exercice), extension `.txt`.
    pub nom_fichier: String,
    /// Exercice non clos : fichier provisoire.
    pub provisoire: bool,
    pub nb_ecritures: i64,
    pub nb_lignes: i64,
    /// Anomalies relevées par le validateur de format (vide : aucune). Le fichier est remis tel quel, anomalies comprises.
    pub controles: Vec<String>,
    /// Contenu : en-tête puis une ligne par ligne d'écriture, champs séparés par une tabulation, UTF-8.
    pub contenu: String,
}

/// Une section d'un axe analytique (une activité, un séjour, un pôle, un site).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectionDto {
    pub id: Uuid,
    pub code: String,
    pub libelle: String,
    pub actif: bool,
    /// Section née d'un autre socle (un séjour du socle 42), sinon absente.
    pub source_type: Option<String>,
}

/// Un axe analytique fixe et ses sections (D-048 : activité, séjour, pôle ou discipline, site).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AxeDto {
    pub id: Uuid,
    pub code: String,
    pub libelle: String,
    pub sections: Vec<SectionDto>,
}

/// Corps de `POST /comptabilite/analytique/sections` (`comptabilite.parametrer`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreerSectionBody {
    pub axe_code: String,
    pub code: String,
    pub libelle: String,
}

/// Part d'une ligne d'écriture sur une section.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartAnalytiqueBody {
    pub section_id: Uuid,
    pub montant_centimes: i64,
}

/// Corps de `PUT /comptabilite/analytique/lignes/{id}` (`comptabilite.saisir`) : remplace la répartition de la ligne sur l'axe des
/// sections citées. Le total des parts égale le montant de la ligne ; écriture en brouillard seulement.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepartirLigneBody {
    pub parts: Vec<PartAnalytiqueBody>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealiseSectionDto {
    pub section_code: String,
    pub section_libelle: String,
    /// Charges (classe 6) nettes, en centimes.
    pub charges_centimes: i64,
    /// Produits (classe 7) nets, en centimes.
    pub produits_centimes: i64,
}

/// Réalisé d'un exercice par section d'un axe, sur les écritures **validées** (`comptabilite::realise`, §7.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealiseDto {
    pub axe_code: String,
    pub sections: Vec<RealiseSectionDto>,
    /// Charges et produits des écritures validées qui n'ont pas de section sur cet axe.
    pub charges_non_reparties_centimes: i64,
    pub produits_non_repartis_centimes: i64,
}

// ── Budget (lot CG2, §10) ───────────────────────────────────────────────────────────────────────────────────────

/// Corps de `POST /comptabilite/budgets` (`budget.preparer`) : crée la première version d'un exercice, ou une **décision modificative**
/// (nouvelle version copiée de la dernière version votée) quand l'exercice a déjà un budget voté.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreerBudgetBody {
    pub exercice_id: Uuid,
    pub libelle: String,
    /// Première version seulement : copier le réalisé de l'exercice précédent (comptes de charge et de produit) comme point de départ.
    #[serde(default)]
    pub partir_du_realise_precedent: bool,
}

/// Corps de `PUT /comptabilite/budgets/{id}/lignes` (`budget.preparer`) : fixe le montant d'un compte (0 retire la ligne).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LigneBudgetBody {
    pub compte_numero: String,
    pub montant_centimes: i64,
    #[serde(default)]
    pub commentaire: Option<String>,
}

/// Corps de `POST /comptabilite/budgets/{id}/voter` (`budget.voter`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoterBudgetBody {
    pub date_vote: NaiveDate,
    /// Instance qui a voté (conseil d'administration de l'OGEC, de l'EPLE…).
    pub instance: String,
    /// Référence de la délibération (socle 46), facultative.
    #[serde(default)]
    pub deliberation_ref: Option<String>,
}

/// Une version de budget, sans ses lignes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetDto {
    pub id: Uuid,
    pub exercice_id: Uuid,
    pub version: i32,
    /// `initial` ou `rectificatif`.
    pub nature: String,
    /// `brouillon`, `propose` ou `vote`.
    pub etat: String,
    pub libelle: String,
    pub date_vote: Option<NaiveDate>,
    pub instance: Option<String>,
    pub deliberation_ref: Option<String>,
    pub total_charges_centimes: i64,
    pub total_produits_centimes: i64,
}

/// Ligne d'un budget : un compte de charge ou de produit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LigneBudgetDto {
    pub compte_numero: String,
    pub compte_libelle: String,
    pub classe: i16,
    pub montant_centimes: i64,
    pub commentaire: Option<String>,
}

/// Une version et ses lignes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetDetailDto {
    pub budget: BudgetDto,
    pub lignes: Vec<LigneBudgetDto>,
}

/// Suivi d'un compte : budget voté, réalisé sur les écritures **validées**, disponible, taux et alerte (80 % puis 100 %).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuiviBudgetLigneDto {
    pub compte_numero: String,
    pub compte_libelle: String,
    pub classe: i16,
    pub vote_centimes: i64,
    pub realise_centimes: i64,
    /// Voté − réalisé (négatif : dépassement).
    pub disponible_centimes: i64,
    /// Réalisé / voté en pour cent entier ; `None` sans montant voté.
    pub taux_pour_cent: Option<i64>,
    /// `ok`, `alerte_80` (au moins 80 %), `depasse` (au moins 100 %) ou `hors_budget` (réalisé sans ligne votée).
    pub niveau: String,
}

/// Suivi d'un exercice sur son budget courant (dernière version votée).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuiviBudgetDto {
    pub budget: Option<BudgetDto>,
    pub lignes: Vec<SuiviBudgetLigneDto>,
    pub vote_charges_centimes: i64,
    pub realise_charges_centimes: i64,
    pub vote_produits_centimes: i64,
    pub realise_produits_centimes: i64,
}

// ── États de contrôle (lot CG9, §21.7 : CGA-236 et CGA-237) ─────────────────────────────────────────────────────

/// Une ligne du grand livre d'un compte (écritures **validées** seulement).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrandLivreLigneDto {
    pub date_ecriture: NaiveDate,
    pub journal_code: String,
    pub numero: Option<i64>,
    pub piece_ref: Option<String>,
    pub libelle: String,
    /// Numéro du tiers (`C000123`), jamais un nom (R-CG21).
    pub tiers_numero: Option<String>,
    pub debit_centimes: i64,
    pub credit_centimes: i64,
    /// Solde progressif après la ligne (débit − crédit), report de début de période compris.
    pub solde_centimes: i64,
}

/// Grand livre d'un compte sur une période.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrandLivreDto {
    pub compte_numero: String,
    pub compte_libelle: String,
    /// Solde (débit − crédit) des écritures validées antérieures au début de la période.
    pub report_centimes: i64,
    pub lignes: Vec<GrandLivreLigneDto>,
    pub total_debit_centimes: i64,
    pub total_credit_centimes: i64,
    pub solde_centimes: i64,
}

/// Récapitulatif d'un journal sur une période.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalRecapDto {
    pub journal_code: String,
    pub journal_libelle: String,
    pub nb_ecritures: i64,
    pub premier_numero: Option<i64>,
    pub dernier_numero: Option<i64>,
    pub debit_centimes: i64,
    pub credit_centimes: i64,
}

/// Une ligne de la balance détaillée, à une date.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalanceDetailLigneDto {
    pub compte_numero: String,
    pub compte_libelle: String,
    pub debit_centimes: i64,
    pub credit_centimes: i64,
    pub solde_debiteur_centimes: i64,
    pub solde_crediteur_centimes: i64,
}

/// Balance à la date `au` (toute l'ouverture de l'exercice si absente) : totaux et soldes par compte.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalanceDetailleeDto {
    pub au: Option<NaiveDate>,
    pub lignes: Vec<BalanceDetailLigneDto>,
    pub total_debit_centimes: i64,
    pub total_credit_centimes: i64,
}

/// Solde d'un tiers par ancienneté (échéance, à défaut date d'écriture) ; les montants non lettrés les plus anciens sont réglés en premier.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalanceAgeeLigneDto {
    pub tiers_numero: String,
    pub type_tiers: String,
    pub non_echu_centimes: i64,
    pub jusqu_a_30_centimes: i64,
    pub de_31_a_60_centimes: i64,
    pub de_61_a_90_centimes: i64,
    pub plus_de_90_centimes: i64,
    /// Règlements reçus ou versés en avance, au-delà de ce qui était dû.
    pub avance_centimes: i64,
    pub total_centimes: i64,
}

/// Balance âgée : créances (familles, clients, financeurs, personnel) et dettes (fournisseurs), par numéro de tiers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalanceAgeeDto {
    pub au: NaiveDate,
    pub creances: Vec<BalanceAgeeLigneDto>,
    pub dettes: Vec<BalanceAgeeLigneDto>,
    pub total_creances_centimes: i64,
    pub total_dettes_centimes: i64,
}

// ── Lettrage des comptes de tiers (lot CG9, CGA-229) ────────────────────────────────────────────────────────────

/// Une ligne de tiers validée et non lettrée, à lettrer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LigneALettrerDto {
    pub ligne_id: Uuid,
    pub date_ecriture: NaiveDate,
    pub journal_code: String,
    pub numero: Option<i64>,
    pub piece_ref: Option<String>,
    pub libelle: String,
    pub compte_numero: String,
    /// Numéro du tiers, jamais un nom (R-CG21).
    pub tiers_numero: String,
    pub debit_centimes: i64,
    pub credit_centimes: i64,
}

/// Corps de `POST /comptabilite/lettrage` (`comptabilite.saisir`) : lettre des lignes d'un même tiers et d'un même compte dont les débits
/// égalent les crédits.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LettrerBody {
    pub ligne_ids: Vec<Uuid>,
}

/// Corps de `POST /comptabilite/lettrage/annuler` : défait le lettrage auquel appartient la ligne.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DelettrerBody {
    pub ligne_id: Uuid,
}

/// Un lettrage posé ou proposé.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LettrageDto {
    /// Code posé (`A`, `B`… `AA`) ; vide pour une proposition.
    pub code: String,
    pub tiers_numero: String,
    pub compte_numero: String,
    pub ligne_ids: Vec<Uuid>,
    pub montant_centimes: i64,
}

/// Résultat du lettrage automatique : débits et crédits de même montant, même tiers, même compte.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RapportLettrageDto {
    pub lettrages: i64,
    pub lignes: i64,
}
