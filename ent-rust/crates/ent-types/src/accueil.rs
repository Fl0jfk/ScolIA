//! Types JSON des routes `/accueil/visites*` du socle 14, lot AC0 « registre des visiteurs ».
//!
//! Aucune règle ici : le serveur décide (droits, bornes, anonymisation). Aucune donnée d'élève ; la pièce d'identité
//! n'est jamais conservée (R-AC2 : « vue » oui / non).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Arrivée d'un visiteur. L'heure d'arrivée est celle du serveur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VisiteSaisieDto {
    pub nom: String,
    pub prenom: String,
    #[serde(default)]
    pub organisme: Option<String>,
    /// `rendez_vous`, `parent`, `candidat_famille`, `livraison`, `prestataire`, `intervenant`, `inspection`,
    /// `officiel`, `autre`.
    pub motif: String,
    /// Personne du personnel visitée (membre de l'établissement) ; au moins elle ou `service_visite`.
    #[serde(default)]
    pub visite_user_id: Option<Uuid>,
    #[serde(default)]
    pub service_visite: Option<String>,
    #[serde(default)]
    pub badge_numero: Option<String>,
    #[serde(default)]
    pub piece_verifiee: bool,
    #[serde(default)]
    pub nb_accompagnants: i16,
}

/// Départ : l'heure par défaut est celle du serveur ; une régularisation peut donner une heure entre l'arrivée et
/// maintenant.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VisiteDepartDto {
    #[serde(default)]
    pub depart_a: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VisiteDto {
    pub id: Uuid,
    /// Absents une fois la visite anonymisée (6 mois).
    #[serde(default)]
    pub nom: Option<String>,
    #[serde(default)]
    pub prenom: Option<String>,
    #[serde(default)]
    pub organisme: Option<String>,
    pub motif: String,
    #[serde(default)]
    pub visite_user_id: Option<Uuid>,
    #[serde(default)]
    pub service_visite: Option<String>,
    #[serde(default)]
    pub badge_numero: Option<String>,
    pub piece_verifiee: bool,
    pub nb_accompagnants: i16,
    pub arrivee_le: DateTime<Utc>,
    #[serde(default)]
    pub depart_le: Option<DateTime<Utc>>,
    pub anonymisee: bool,
}

/// Visiteurs actuellement dans l'établissement. Une visite ouverte depuis plus de 18 h n'est plus comptée « sur site » :
/// elle figure dans `depart_non_enregistre` (à régulariser par l'accueil).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VisiteursPresentsDto {
    pub produite_le: DateTime<Utc>,
    /// Visiteurs plus accompagnants.
    pub personnes: i32,
    pub visites: Vec<VisiteDto>,
    pub depart_non_enregistre: Vec<VisiteDto>,
}
