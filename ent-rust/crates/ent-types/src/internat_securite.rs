//! Types JSON des routes `/internat/securite/*` et de la fiche de nuit du socle 41, palier I5 « Sécurité de nuit » :
//! présents de nuit (INT-196), liste imprimée des présents prévus (INT-122), exercices d'évacuation et de confinement
//! (INT-197), rappels (INT-198), présents par zone pour le PPMS (INT-199), fiche de nuit (INT-127, INT-215).
//!
//! Aucune règle ici : le serveur décide (droits, périmètre, masquage des élèves protégés). **Aucune donnée de santé**
//! (R-IT6) ; un élève protégé (socle 2, E7) n'est jamais nommé à un tiers.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ───────────────────────── Présents de nuit ─────────────────────────

/// Une ligne de la liste des présents de nuit. `etat` : `present` (dernier pointage « présent », « vu » ou « non attendu,
/// présent »), `a_chercher` (attendu sans pointage, ou dernier pointage « absent »), `hors_internat` (dernier pointage
/// « en activité », « retard annoncé » ou « parti » : retour attendu, ne pas chercher dans les chambres),
/// `infirmerie` (renvoi au socle santé, sans motif), `couvert` (retiré de l'attendu : absence annoncée, sortie… ;
/// ne pas le chercher). `nom` et `prenom` sont absents pour un élève protégé (retrouvé par son lit).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PresentNuitDto {
    pub eleve_id: Uuid,
    #[serde(default)]
    pub nom: Option<String>,
    #[serde(default)]
    pub prenom: Option<String>,
    pub protege: bool,
    #[serde(default)]
    pub chambre_code: Option<String>,
    #[serde(default)]
    pub lit_numero: Option<i16>,
    pub etat: String,
    /// Dernière marque de la nuit (code du pointage), s'il y en a une.
    #[serde(default)]
    pub derniere_marque: Option<String>,
    /// Heure du dernier pointage de la nuit (heure du geste).
    #[serde(default)]
    pub dernier_pointage_a: Option<DateTime<Utc>>,
    /// Motif public d'un élève couvert (`absence_annoncee`, `sortie`… ; « santé » devient `excuse`, M2).
    #[serde(default)]
    pub motif_code: Option<String>,
}

/// Une zone (aile) d'un bâtiment, avec ses lignes. Les élèves sans chambre connue sont rangés dans une zone sans
/// identifiant (« sans chambre »).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ZonePresentsDto {
    #[serde(default)]
    pub zone_id: Option<Uuid>,
    #[serde(default)]
    pub zone_libelle: Option<String>,
    #[serde(default)]
    pub batiment_id: Option<Uuid>,
    #[serde(default)]
    pub batiment_libelle: Option<String>,
    pub presents: i32,
    pub a_chercher: i32,
    pub hors_internat: i32,
    pub infirmerie: i32,
    pub couverts: i32,
    /// Internes de la zone à chercher ou à compter mais hors de la portée du demandeur : compteur seul, jamais de nom
    /// ni d'identifiant (E1). Une liste limitée à la portée ne doit jamais paraître complète.
    #[serde(default)]
    pub hors_portee: i32,
    pub lignes: Vec<PresentNuitDto>,
}

/// La liste des présents de nuit, produite en un geste et horodatée (R-IT27).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PresentsNuitDto {
    pub nuit: NaiveDate,
    pub produite_le: DateTime<Utc>,
    #[serde(default)]
    pub batiment_id: Option<Uuid>,
    pub presents: i32,
    pub a_chercher: i32,
    pub hors_internat: i32,
    pub infirmerie: i32,
    pub couverts: i32,
    /// Total des internes hors de la portée du demandeur (compteur seul, E1) ; une zone dont tous les élèves sont hors
    /// portée n'a pas d'en-tête : ce total le dit.
    #[serde(default)]
    pub hors_portee: i32,
    /// Vrai quand la liste est limitée à la portée (restreinte) du demandeur : elle n'est alors pas la liste du bâtiment.
    #[serde(default)]
    pub portee_restreinte: bool,
    pub zones: Vec<ZonePresentsDto>,
}

/// Port du socle 14 (PPMS, INT-199) : présents par zone de confinement, identifiants seulement (aucun nom). Les élèves
/// à l'infirmerie sont rendus à part (ils sont dans l'établissement, souvent dans un autre bâtiment, M4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PresentsZonePpmsDto {
    #[serde(default)]
    pub zone_id: Option<Uuid>,
    #[serde(default)]
    pub batiment_id: Option<Uuid>,
    pub presents: Vec<Uuid>,
    pub a_chercher: Vec<Uuid>,
    #[serde(default)]
    pub infirmerie: Vec<Uuid>,
}

// ───────────────────────── Exercices ─────────────────────────

/// Saisie d'un exercice (INT-197). `appel_id` : appel « rassemblement » de la nuit dont les présents sont comptés ; sans
/// lui, `presents_comptes` est saisi à la main. `remplace_id` + `motif_correction` : correction d'une ligne (ajout seul).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExerciceSaisieDto {
    pub batiment_id: Uuid,
    /// `evacuation`, `confinement` ou `alerte_reelle`.
    pub type_exercice: String,
    pub a: DateTime<Utc>,
    pub duree_secondes: i32,
    #[serde(default)]
    pub appel_id: Option<Uuid>,
    #[serde(default)]
    pub presents_comptes: Option<i32>,
    #[serde(default)]
    pub observations: Option<String>,
    #[serde(default)]
    pub remplace_id: Option<Uuid>,
    #[serde(default)]
    pub motif_correction: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExerciceDto {
    pub id: Uuid,
    pub batiment_id: Uuid,
    #[serde(default)]
    pub batiment_libelle: Option<String>,
    pub type_exercice: String,
    pub a: DateTime<Utc>,
    pub de_nuit: bool,
    pub duree_secondes: i32,
    #[serde(default)]
    pub attendus: Option<i32>,
    #[serde(default)]
    pub presents_comptes: Option<i32>,
    /// Attendus moins présents comptés, quand les deux sont connus. Un écart négatif (plus de présents comptés que
    /// d'attendus) signale un comptage incohérent : il n'est pas ramené à zéro (M1).
    #[serde(default)]
    pub ecart: Option<i32>,
    #[serde(default)]
    pub appel_id: Option<Uuid>,
    #[serde(default)]
    pub observations: Option<String>,
    pub saisi_par: Uuid,
    #[serde(default)]
    pub remplace_id: Option<Uuid>,
    #[serde(default)]
    pub motif_correction: Option<String>,
    /// Vrai si une ligne plus récente remplace celle-ci (elle reste lisible, mais ne compte plus).
    pub remplace: bool,
    pub cree_le: DateTime<Utc>,
}

/// État des obligations d'un bâtiment d'hébergement pour l'année (INT-198, §5.5 sous réserve de §5.9.1) : un exercice
/// d'évacuation de nuit dans le mois qui suit la rentrée, deux exercices d'évacuation de nuit dans l'année.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExercicesAFaireDto {
    pub batiment_id: Uuid,
    #[serde(default)]
    pub batiment_libelle: Option<String>,
    pub annee_id: Uuid,
    pub rentree: NaiveDate,
    /// `fait`, `a_faire` ou `en_retard`.
    pub premier_mois: String,
    pub echeance_premier_mois: NaiveDate,
    pub exercices_de_nuit: i32,
    /// `fait`, `a_faire` ou `en_retard` (deux exercices de nuit avant la fin de l'année).
    pub deux_de_nuit: String,
    pub echeance_deux_de_nuit: NaiveDate,
}

// ───────────────────────── Fiche de nuit ─────────────────────────

/// Numéro d'un titulaire joignable la nuit (socle 4, jamais d'adresse).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContactNuitDto {
    pub personne_id: Uuid,
    pub libelle: String,
    pub numero: String,
}

/// Personne qu'on ne laisse pas sortir avec l'élève (interdiction active), **sans motif** ni fondement (§12.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InterditNuitDto {
    #[serde(default)]
    pub personne_id: Option<Uuid>,
    pub libelle: String,
}

/// Fiche de nuit d'un interne (INT-127, INT-215). Mode santé désactivé (D-034) : `sante_geree` est faux et `consigne_sante`
/// renvoie au classeur de l'infirmerie ; **aucune** donnée de santé n'est recueillie ni rendue en remplacement (R-IT6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FicheNuitDto {
    pub eleve_id: Uuid,
    pub nuit: NaiveDate,
    #[serde(default)]
    pub nom: Option<String>,
    #[serde(default)]
    pub prenom: Option<String>,
    pub protege: bool,
    #[serde(default)]
    pub chambre_code: Option<String>,
    #[serde(default)]
    pub lit_numero: Option<i16>,
    #[serde(default)]
    pub zone_libelle: Option<String>,
    #[serde(default)]
    pub batiment_libelle: Option<String>,
    /// Statut dans l'attendu de la nuit (`attendu`, `ajoute`, `retire`, `non_attendu`) et motif public.
    #[serde(default)]
    pub statut_nuit: Option<String>,
    #[serde(default)]
    pub motif_code: Option<String>,
    pub sante_geree: bool,
    pub consigne_sante: String,
    pub contacts: Vec<ContactNuitDto>,
    /// Vrai quand aucun numéro n'est rendu par prudence (élève protégé, interdiction sans personne identifiée) : la
    /// fiche renvoie alors à la direction ou au CPE d'astreinte.
    pub contacts_masques: bool,
    pub ne_pas_laisser_sortir_avec: Vec<InterditNuitDto>,
}
