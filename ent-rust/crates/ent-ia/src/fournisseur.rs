//! Fournisseurs de modèle : **nul** (aucun modèle, réponse déterministe seulement) et **simulé** (réponses scriptées pour les
//! tests et les évaluations en CI). Aucun réseau ici : un fournisseur réel est un autre crate (CH8), après la revue contractuelle.

use crate::types::ClasseTraitement;

/// Demande déjà minimisée et pseudonymisée par l'appelant : jamais de nom, d'adresse ni de contact en clair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemandeModele {
    pub tache_code: String,
    /// Consigne du système (fixe, jamais fournie par l'utilisateur).
    pub consigne: String,
    /// Données utiles, pseudonymisées.
    pub donnees: String,
    pub classe: ClasseTraitement,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReponseModele {
    /// Texte rendu par le modèle : **non fiable**, à passer par `sortie::valider`.
    Texte(String),
    /// Aucun modèle disponible : l'appelant répond sans modèle et renvoie aux écrans.
    Indisponible,
}

pub trait Fournisseur {
    fn code(&self) -> &'static str;
    fn appeler(&self, demande: &DemandeModele) -> ReponseModele;
}

/// Fournisseur par défaut de tous les établissements (AST-262).
#[derive(Debug, Default, Clone, Copy)]
pub struct Nul;

impl Fournisseur for Nul {
    fn code(&self) -> &'static str {
        "nul"
    }
    fn appeler(&self, _: &DemandeModele) -> ReponseModele {
        ReponseModele::Indisponible
    }
}

/// Réponses scriptées, dans l'ordre ; indisponible une fois épuisées.
#[derive(Debug, Default)]
pub struct Simule {
    reponses: std::sync::Mutex<std::collections::VecDeque<String>>,
}

impl Simule {
    pub fn avec(reponses: &[&str]) -> Self {
        Self { reponses: std::sync::Mutex::new(reponses.iter().map(|s| s.to_string()).collect()) }
    }
}

impl Fournisseur for Simule {
    fn code(&self) -> &'static str {
        "simule"
    }
    fn appeler(&self, _: &DemandeModele) -> ReponseModele {
        match self.reponses.lock().ok().and_then(|mut r| r.pop_front()) {
            Some(t) => ReponseModele::Texte(t),
            None => ReponseModele::Indisponible,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d() -> DemandeModele {
        DemandeModele { tache_code: "texte.reformuler".into(), consigne: "c".into(), donnees: "d".into(), classe: ClasseTraitement::Local }
    }

    #[test]
    fn nul_est_toujours_indisponible() {
        assert_eq!(Nul.appeler(&d()), ReponseModele::Indisponible);
    }

    #[test]
    fn simule_rejoue_dans_l_ordre_puis_s_epuise() {
        let s = Simule::avec(&["a", "b"]);
        assert_eq!(s.appeler(&d()), ReponseModele::Texte("a".into()));
        assert_eq!(s.appeler(&d()), ReponseModele::Texte("b".into()));
        assert_eq!(s.appeler(&d()), ReponseModele::Indisponible);
    }
}
