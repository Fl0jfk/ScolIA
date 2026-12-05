//! Registre statique des capacités (IA_COEUR §4.3). Compilé : aucune donnée ni aucun modèle n'y ajoute rien.
//!
//! Lot CH1 : les cinq lectures du copilote existant, déclarées par leurs socles. Chaque socle ajoute ses
//! capacités au moment où il est codé (fiche « lecture » et fiche « commande » de IA_COEUR §5).

use ent_auth::Action;

use crate::types::{Capacite, Genre, PorteeCible, Sensibilite};

pub const REGISTRE: &[Capacite] = &[
    Capacite {
        id: "etablissement.effectif.lire",
        genre: Genre::Lecture,
        socle: 2,
        droits: &[Action::ElevesLire],
        portee: PorteeCible::Classe,
        sensibilite: Sensibilite::C1,
        donnees_non_fiables: false,
        volume_max: 1,
        confirmation: None,
        simulation: false,
        description_modele: "Effectif d'une classe de l'année en cours ou effectif total, sous forme de nombre, dans le périmètre de la personne.",
    },
    Capacite {
        id: "absences.non_justifiees.lire",
        genre: Genre::Lecture,
        socle: 12,
        droits: &[Action::AbsencesLire],
        portee: PorteeCible::Classe,
        sensibilite: Sensibilite::C1,
        donnees_non_fiables: false,
        volume_max: 50,
        confirmation: None,
        simulation: false,
        description_modele: "Absences non justifiées des derniers jours, par élève du périmètre de la personne ; 50 élèves au plus, le reste se lit à l'écran des absences.",
    },
    Capacite {
        id: "facturation.impayes.compter",
        genre: Genre::Lecture,
        socle: 24,
        droits: &[Action::FacturationLire],
        portee: PorteeCible::Etablissement,
        sensibilite: Sensibilite::C2,
        donnees_non_fiables: false,
        volume_max: 1,
        confirmation: None,
        simulation: false,
        description_modele: "Nombre de factures non soldées et reste dû total de l'établissement ; aucun nom de famille.",
    },
    Capacite {
        id: "eleves.sans_compte.compter",
        genre: Genre::Lecture,
        socle: 2,
        droits: &[Action::ElevesGerer],
        portee: PorteeCible::Etablissement,
        sensibilite: Sensibilite::C1,
        donnees_non_fiables: false,
        volume_max: 1,
        confirmation: None,
        simulation: false,
        description_modele: "Nombre d'élèves actifs qui n'ont pas encore de compte ENT.",
    },
    Capacite {
        id: "discipline.alertes.compter",
        genre: Genre::Lecture,
        socle: 13,
        droits: &[Action::DisciplineAlertesLire],
        portee: PorteeCible::Etablissement,
        sensibilite: Sensibilite::C2,
        donnees_non_fiables: false,
        volume_max: 1,
        confirmation: None,
        simulation: false,
        description_modele: "Nombre d'alertes de vigilance ouvertes, dans le périmètre de la personne.",
    },
];

/// Capacité par identifiant.
pub fn capacite(id: &str) -> Option<&'static Capacite> {
    REGISTRE.iter().find(|c| c.id == id)
}
