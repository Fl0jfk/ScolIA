//! Validation de la sortie d'un modèle (non fiable) et pseudonymisation de l'entrée.
//!
//! Règles : un **nombre** absent des sources est rejeté (jamais d'invention de chiffre) ; un **jeton** de pseudonyme inconnu
//! est rejeté ; un **lien externe** est supprimé. Seuls les liens relatifs de l'ENT (`/…`) sont conservés.

use std::collections::{HashMap, HashSet};

/// Table de pseudonymes d'une requête : `[P1]`… ↔ valeur réelle. Vit le temps de la requête, jamais stockée.
#[derive(Debug, Default)]
pub struct Pseudonymes {
    vers_jeton: HashMap<String, String>,
    vers_valeur: HashMap<String, String>,
}

impl Pseudonymes {
    pub fn jeton(&mut self, valeur: &str) -> String {
        if let Some(j) = self.vers_jeton.get(valeur) {
            return j.clone();
        }
        let j = format!("[P{}]", self.vers_jeton.len() + 1);
        self.vers_jeton.insert(valeur.to_string(), j.clone());
        self.vers_valeur.insert(j.clone(), valeur.to_string());
        j
    }

    pub fn connait(&self, jeton: &str) -> bool {
        self.vers_valeur.contains_key(jeton)
    }

    /// Remplace les jetons par les valeurs réelles, pour l'affichage à la personne autorisée seulement.
    pub fn restituer(&self, texte: &str) -> String {
        self.vers_valeur.iter().fold(texte.to_string(), |t, (j, v)| t.replace(j, v))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RejetSortie {
    NombreInconnu(String),
    JetonInconnu(String),
}

fn nombres(t: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in t.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || ((c == ',' || c == '.') && !cur.is_empty()) {
            cur.push(c);
        } else {
            let n = cur.trim_end_matches([',', '.']).replace(',', ".");
            if !n.is_empty() {
                out.push(n);
            }
            cur.clear();
        }
    }
    out
}

fn jetons(t: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut reste = t;
    while let Some(d) = reste.find("[P") {
        let suite = &reste[d..];
        match suite.find(']') {
            Some(f) if suite[2..f].chars().all(|c| c.is_ascii_digit()) && f > 2 => {
                out.push(suite[..=f].to_string());
                reste = &suite[f + 1..];
            }
            _ => reste = &suite[2..],
        }
    }
    out
}

/// Supprime les liens externes (`http(s)://…`, `www.…`) ; garde les liens relatifs.
pub fn sans_liens_externes(t: &str) -> String {
    t.split(' ')
        .map(|m| {
            let b = m.trim_start_matches(['(', '<', '[']).to_ascii_lowercase();
            if b.starts_with("http://") || b.starts_with("https://") || b.starts_with("www.") || b.starts_with("//") {
                "[lien retiré]"
            } else {
                m
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Valide une sortie : les nombres doivent figurer dans `sources`, les jetons doivent exister.
pub fn valider(sortie: &str, sources: &[&str], pseudos: &Pseudonymes) -> Result<String, RejetSortie> {
    let connus: HashSet<String> = sources.iter().flat_map(|s| nombres(s)).collect();
    for n in nombres(&jetons_retires(sortie)) {
        if !connus.contains(&n) {
            return Err(RejetSortie::NombreInconnu(n));
        }
    }
    for j in jetons(sortie) {
        if !pseudos.connait(&j) {
            return Err(RejetSortie::JetonInconnu(j));
        }
    }
    Ok(sans_liens_externes(sortie))
}

fn jetons_retires(t: &str) -> String {
    jetons(t).iter().fold(t.to_string(), |a, j| a.replace(j, " "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pseudonymes_stables_et_restitution() {
        let mut p = Pseudonymes::default();
        let a = p.jeton("Léa Martin");
        assert_eq!(a, p.jeton("Léa Martin"));
        assert_ne!(a, p.jeton("Tom"));
        assert_eq!(p.restituer(&format!("Bonjour {a}")), "Bonjour Léa Martin");
    }

    #[test]
    fn nombre_absent_des_sources_rejete() {
        let p = Pseudonymes::default();
        assert!(valider("12 absents", &["Effectif : 12"], &p).is_ok());
        assert_eq!(valider("13 absents", &["Effectif : 12"], &p), Err(RejetSortie::NombreInconnu("13".into())));
        assert!(valider("moyenne 12,5", &["12.5"], &p).is_ok());
    }

    #[test]
    fn jeton_inconnu_rejete_et_jeton_connu_accepte() {
        let mut p = Pseudonymes::default();
        let j = p.jeton("Léa");
        assert!(valider(&format!("{j} est absente"), &[], &p).is_ok());
        assert_eq!(valider("[P9] est absente", &[], &p), Err(RejetSortie::JetonInconnu("[P9]".into())));
    }

    #[test]
    fn liens_externes_retires_liens_relatifs_gardes() {
        let p = Pseudonymes::default();
        let s = valider("Voir https://exemple.org ou /eleves/fiche", &[], &p).unwrap();
        assert!(!s.contains("exemple.org") && s.contains("/eleves/fiche"));
    }
}
