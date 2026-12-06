//! Types JSON des routes `/accueil/alertes*` du socle 14, lot AC4a « alerte de mise en sûreté et appel d'urgence ».
//!
//! Aucune règle ici : le serveur décide (droits, une alerte à la fois, effectifs). Aucun nom d'élève : les élèves
//! manquants sont des identifiants, résolus à l'écran sous les droits de la personne qui lit.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Déclenchement : `confinement`, `evacuation` ou `intrusion`. La consigne officielle est fixée par le serveur selon le type.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlerteDeclenchementDto {
    #[serde(rename = "type")]
    pub type_alerte: String,
    /// Exercice (vrai) ou événement réel (faux, par défaut : en cas d'oubli, on ne minimise jamais).
    #[serde(default)]
    pub exercice: bool,
    /// Précision de la direction, **visible de tous** (200 caractères : « zone nord seulement », « sortie par la cour B »).
    #[serde(default)]
    pub precision: Option<String>,
}

/// Levée : bilan court, sans nom, qui servira de compte rendu d'exercice (lot AC5).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AlerteLeveeDto {
    #[serde(default)]
    pub bilan: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlerteDto {
    pub id: Uuid,
    #[serde(rename = "type")]
    pub type_alerte: String,
    pub exercice: bool,
    pub consigne: String,
    #[serde(default)]
    pub precision: Option<String>,
    pub declenchee_le: DateTime<Utc>,
    pub declenchee_par: Uuid,
    #[serde(default)]
    pub levee_le: Option<DateTime<Utc>>,
    #[serde(default)]
    pub levee_par: Option<Uuid>,
    #[serde(default)]
    pub bilan: Option<String>,
}

/// L'appel d'urgence d'un adulte : l'effectif de son groupe, les manquants, les blessés, le besoin.
/// `besoin` : `rien`, `aide` ou `secours`. Un nouvel appel du même adulte remplace le précédent à la lecture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppelUrgenceSaisieDto {
    /// Où se trouve le groupe (« 4e B, salle 12 »), 80 caractères au plus.
    pub lieu: String,
    pub nb_presents: i16,
    /// Nombre d'élèves attendus et absents du groupe ; au moins le nombre d'identifiants de `manquants`.
    #[serde(default)]
    pub nb_manquants: i16,
    #[serde(default)]
    pub manquants: Vec<Uuid>,
    #[serde(default)]
    pub nb_blesses: i16,
    #[serde(default = "besoin_rien")]
    pub besoin: String,
}

fn besoin_rien() -> String {
    "rien".into()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppelUrgenceDto {
    pub id: Uuid,
    pub user_id: Uuid,
    pub lieu: String,
    pub nb_presents: i16,
    pub nb_manquants: i16,
    #[serde(default)]
    pub manquants: Vec<Uuid>,
    pub nb_blesses: i16,
    pub besoin: String,
    pub signale_le: DateTime<Utc>,
}

/// Totaux des derniers appels reçus (un par adulte).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AppelsTotauxDto {
    pub adultes_ayant_signale: i32,
    pub presents: i32,
    pub manquants: i32,
    pub blesses: i32,
    /// Groupes demandant du secours.
    pub besoin_secours: i32,
    /// Groupes demandant de l'aide.
    pub besoin_aide: i32,
}

/// Présents de l'internat (port du socle 41, INT-199) : identifiants comptés, aucun nom.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InternatSituationDto {
    pub presents: i32,
    pub a_chercher: i32,
    pub infirmerie: i32,
}

/// La situation en direct d'une alerte ouverte.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlerteSituationDto {
    pub produite_le: DateTime<Utc>,
    pub alerte: AlerteDto,
    pub appels: Vec<AppelUrgenceDto>,
    pub totaux: AppelsTotauxDto,
    /// Visiteurs et accompagnants sur site (R-AC6) ; la liste nominative n'est rendue qu'à qui tient le registre
    /// (`accueil.visiteurs`).
    pub visiteurs_personnes: i32,
    #[serde(default)]
    pub visiteurs: Vec<crate::accueil::VisiteDto>,
    /// Absent si l'internat n'a pas pu être lu (la situation reste rendue).
    #[serde(default)]
    pub internat: Option<InternatSituationDto>,
}

/// Ce que voit tout adulte pendant une alerte : la consigne, et le dernier appel qu'il a lui-même signalé.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MonAppelDto {
    pub alerte: AlerteDto,
    #[serde(default)]
    pub mon_appel: Option<AppelUrgenceDto>,
}
