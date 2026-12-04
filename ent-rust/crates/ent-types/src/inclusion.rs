//! Inclusion (socle 35) : types partagés avec le web. Routes `ent-api/src/inclusion_in1.rs`. Aucune logique métier.

use serde::{Deserialize, Serialize};

/// Capacités de l'appelant dans l'inclusion (`GET /inclusion/mes-acces`) : sert à composer le menu, jamais à
/// décider (chaque route revérifie). `gestion` vaut `droit` (direction), `referent` ou rien.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MesAccesInclusionDto {
    #[serde(default)]
    pub gestion: Option<String>,
    #[serde(default)]
    pub coordonnateur_upe2a: bool,
    #[serde(default)]
    pub accompagnant: bool,
    #[serde(default)]
    pub lecture_mesures: bool,
    #[serde(default)]
    pub famille: bool,
    #[serde(default)]
    pub eleve: bool,
}
