//! Contrôles de cohérence du registre et du catalogue de tâches (IA_COEUR §5.4). Appelés par les tests
//! de ce crate et par ceux des socles qui déclarent une capacité.

use std::collections::HashSet;

use crate::registre::{capacite, REGISTRE};
use crate::taches::TACHES;
use crate::types::{Capacite, Genre, Sensibilite};

/// Défauts d'une capacité (liste vide = conforme).
pub fn defauts_capacite(c: &Capacite) -> Vec<String> {
    let mut d = Vec::new();
    if c.droits.is_empty() {
        d.push(format!("{} : aucun droit (capacité sans droit interdite)", c.id));
    }
    let format_ok = !c.id.is_empty()
        && c.id.split('.').count() >= 3
        && c.id
            .chars()
            .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == '.' || x == '_');
    if !format_ok {
        d.push(format!("{} : identifiant hors format domaine.objet.verbe", c.id));
    }
    if c.description_modele.trim().is_empty() || c.description_modele.chars().count() > 300 {
        d.push(format!("{} : description absente ou de plus de 300 caractères", c.id));
    }
    if c.volume_max == 0 {
        d.push(format!("{} : volume maximal nul", c.id));
    }
    match c.genre {
        Genre::Lecture => {
            if c.confirmation.is_some() || c.simulation {
                d.push(format!("{} : une lecture n'a ni confirmation ni simulation", c.id));
            }
        }
        Genre::Commande => {
            if !c.simulation {
                d.push(format!("{} : commande sans simulation", c.id));
            }
            if c.confirmation.is_none() {
                d.push(format!("{} : commande sans niveau de confirmation", c.id));
            }
        }
    }
    if c.sensibilite == Sensibilite::C4 {
        d.push(format!("{} : une vue C4 n'est jamais exposée à l'assistant", c.id));
    }
    d
}

/// Défauts de l'ensemble : unicité, tâches qui citent une capacité inconnue, tâche sans modèle qui reçoit C3.
pub fn defauts_registre() -> Vec<String> {
    let mut d: Vec<String> = REGISTRE.iter().flat_map(defauts_capacite).collect();
    let mut vus = HashSet::new();
    for c in REGISTRE {
        if !vus.insert(c.id) {
            d.push(format!("{} : identifiant en double", c.id));
        }
    }
    let mut codes = HashSet::new();
    for t in TACHES {
        if !codes.insert(t.code) {
            d.push(format!("tâche {} : code en double", t.code));
        }
        for id in t.capacites {
            match capacite(id) {
                None => d.push(format!("tâche {} : capacité inconnue {id}", t.code)),
                Some(c) => {
                    if c.sensibilite > t.classe.sensibilite_max() {
                        d.push(format!(
                            "tâche {} : la capacité {} ({}) dépasse la classe de traitement",
                            t.code,
                            c.id,
                            c.sensibilite.code()
                        ));
                    }
                }
            }
        }
        if !t.avec_modele && t.classe != crate::types::ClasseTraitement::Local {
            d.push(format!("tâche {} : sans modèle mais classe non locale", t.code));
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Capacite, NiveauConfirmation, PorteeCible};
    use ent_auth::Action;

    const BONNE: Capacite = Capacite {
        id: "essai.objet.lire",
        genre: Genre::Lecture,
        socle: 99,
        droits: &[Action::ElevesLire],
        portee: PorteeCible::Eleve,
        sensibilite: Sensibilite::C1,
        donnees_non_fiables: false,
        volume_max: 1,
        confirmation: None,
        simulation: false,
        description_modele: "Essai.",
    };

    #[test]
    fn le_registre_livre_est_conforme() {
        assert_eq!(defauts_registre(), Vec::<String>::new());
    }

    #[test]
    fn une_capacite_conforme_ne_donne_aucun_defaut() {
        assert!(defauts_capacite(&BONNE).is_empty());
    }

    #[test]
    fn une_capacite_sans_droit_est_refusee() {
        let c = Capacite { droits: &[], ..BONNE };
        assert!(defauts_capacite(&c).iter().any(|x| x.contains("aucun droit")));
    }

    #[test]
    fn une_commande_sans_simulation_est_refusee() {
        let c = Capacite {
            genre: Genre::Commande,
            confirmation: Some(NiveauConfirmation::N2),
            simulation: false,
            ..BONNE
        };
        assert!(defauts_capacite(&c).iter().any(|x| x.contains("sans simulation")));
        let sans_niveau = Capacite {
            genre: Genre::Commande,
            simulation: true,
            confirmation: None,
            ..BONNE
        };
        assert!(defauts_capacite(&sans_niveau).iter().any(|x| x.contains("niveau de confirmation")));
        let ok = Capacite {
            genre: Genre::Commande,
            simulation: true,
            confirmation: Some(NiveauConfirmation::N1),
            ..BONNE
        };
        assert!(defauts_capacite(&ok).is_empty());
    }

    #[test]
    fn une_vue_secrete_ou_un_mauvais_identifiant_est_refuse() {
        let c = Capacite { sensibilite: Sensibilite::C4, ..BONNE };
        assert!(defauts_capacite(&c).iter().any(|x| x.contains("C4")));
        let c = Capacite { id: "Mauvais Id", ..BONNE };
        assert!(defauts_capacite(&c).iter().any(|x| x.contains("format")));
        let c = Capacite { description_modele: "", ..BONNE };
        assert!(!defauts_capacite(&c).is_empty());
    }

    #[test]
    fn aucune_dependance_reseau() {
        let toml = include_str!("../Cargo.toml");
        for interdit in ["reqwest", "hyper", "sqlx", "tokio", "ureq", "isahc", "surf", "axum"] {
            assert!(
                !toml.lines().any(|l| l.trim_start().starts_with(interdit)),
                "ent-ia ne dépend pas de {interdit} : aucun réseau, aucune base"
            );
        }
    }
}
