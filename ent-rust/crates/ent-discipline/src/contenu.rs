//! Contrôle de contenu (R-DS6, 07 R-D11, §8.1) : **bloquant** pour un texte destiné à une famille, **avertissement**
//! pour un texte interne. Trois familles de motifs :
//! 1. le **nom d'un autre élève** (impliqué dans le fait, ou tout élève de l'établissement cité en « Prénom Nom ») ;
//! 2. une **donnée de santé** apparente (R-DS7 : aucune donnée de santé dans le socle 13) ;
//! 3. un **propos injurieux recopié sans guillemets** (une citation entre guillemets reste permise dans les faits).
//!
//! Le contrôle est lexical et volontairement prudent : il ne prétend pas tout trouver, il évite les fuites les plus
//! fréquentes [H, usage]. Il ne renvoie jamais le mot trouvé (le message d'erreur ne doit pas recopier un nom).

use crate::regles::Refus;
use serde::Serialize;

/// Ce que le contrôle a trouvé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Alerte {
    NomEleve,
    Sante,
    Insulte,
}

impl Alerte {
    pub fn refus(self) -> Refus {
        match self {
            Self::NomEleve => Refus::TexteFamilleNomEleve,
            Self::Sante => Refus::TexteFamilleSante,
            Self::Insulte => Refus::TexteFamilleInsulte,
        }
    }
}

/// Un nom à ne pas citer : prénom et nom d'un élève.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NomProtege {
    pub prenom: String,
    pub nom: String,
    /// Vrai pour un élève impliqué dans le fait : son prénom **ou** son nom seul suffit. Faux pour un élève
    /// quelconque de l'établissement : seule la forme complète est cherchée (« Prénom Nom » ou « Nom Prénom »), pour
    /// ne pas bloquer un texte qui contient un mot courant homonyme d'un prénom.
    pub implique: bool,
}

/// Radicaux de santé (après mise en minuscules et retrait des accents). Comparés au **début** des mots.
const SANTE: &[&str] = &[
    "asthm",
    "epilep",
    "diabet",
    "handicap",
    "medicament",
    "ritaline",
    "tdah",
    "autis",
    "dyslex",
    "dyspra",
    "psychiatr",
    "hopita",
    "hospitalis",
    "maladie",
    "enceinte",
    "grossesse",
    "depressi",
    "suicid",
    "anorex",
    "boulimi",
    "allergi",
    "traitement medical",
    "pai ",
    "mdph",
    "pps ",
];

/// Injures fréquentes (forme normalisée). Comparées aux mots entiers, hors des passages entre guillemets.
const INJURES: &[&str] = &[
    "connard",
    "connasse",
    "salope",
    "pute",
    "putain",
    "encule",
    "batard",
    "nique",
    "niquer",
    "fdp",
    "pd",
    "negre",
    "bougnoule",
    "youpin",
    "bicot",
    "tapette",
    "pedale",
    "gouine",
    "enfoire",
    "abruti",
    "debile",
    "triso",
    "mongol",
    "fils de pute",
    "ta gueule",
    "ferme ta gueule",
];

/// Minuscules sans accents, ponctuation remplacée par des espaces, espaces simples, bordé d'un espace de chaque côté
/// (pour chercher des mots entiers avec `contains(" mot ")`).
pub fn normaliser(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push(' ');
    let mut espace = true;
    for c in s.chars().flat_map(char::to_lowercase) {
        let c = sans_accent(c);
        if c.is_alphanumeric() {
            out.push(c);
            espace = false;
        } else if !espace {
            out.push(' ');
            espace = true;
        }
    }
    if !espace {
        out.push(' ');
    }
    out
}

fn sans_accent(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        'œ' => 'o',
        'æ' => 'a',
        // Traits d'union et apostrophes deviennent des séparateurs.
        _ => c,
    }
}

/// Le texte **hors** des passages entre guillemets (« … », "…", “…”).
fn hors_citations(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut dans = false;
    for c in s.chars() {
        match c {
            '«' | '“' => dans = true,
            '»' | '”' => dans = false,
            '"' => dans = !dans,
            _ if !dans => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

fn contient_mot(texte_norm: &str, mot: &str) -> bool {
    let m = normaliser(mot);
    m.trim().chars().count() >= 2 && texte_norm.contains(&m)
}

/// Le nom est-il cité ?
fn cite(texte_norm: &str, n: &NomProtege) -> bool {
    let (p, nom) = (normaliser(&n.prenom), normaliser(&n.nom));
    let (p, nom) = (p.trim(), nom.trim());
    let complet = |a: &str, b: &str| {
        !a.is_empty() && !b.is_empty() && texte_norm.contains(&format!(" {a} {b} "))
    };
    if complet(p, nom) || complet(nom, p) {
        return true;
    }
    if !n.implique {
        return false;
    }
    // Un prénom ou un nom de moins de trois lettres (« Al », « Li ») serait trouvé partout : forme complète seule.
    let seul = |x: &str| x.chars().count() >= 3 && texte_norm.contains(&format!(" {x} "));
    seul(p) || seul(nom)
}

/// Contrôle d'un texte. `noms` : élèves à ne pas citer (déjà privés de l'élève à qui le texte est destiné).
pub fn controler(texte: &str, noms: &[NomProtege]) -> Vec<Alerte> {
    let norm = normaliser(texte);
    let mut alertes = Vec::new();
    if noms.iter().any(|n| cite(&norm, n)) {
        alertes.push(Alerte::NomEleve);
    }
    if SANTE.iter().any(|r| norm.contains(&format!(" {r}"))) {
        alertes.push(Alerte::Sante);
    }
    let hors = normaliser(&hors_citations(texte));
    if INJURES.iter().any(|m| contient_mot(&hors, m)) {
        alertes.push(Alerte::Insulte);
    }
    alertes
}

/// Texte famille : le premier motif trouvé refuse l'enregistrement.
pub fn exiger_texte_famille(texte: &str, noms: &[NomProtege]) -> Result<(), Refus> {
    match controler(texte, noms).first() {
        Some(a) => Err(a.refus()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(p: &str, nom: &str, implique: bool) -> NomProtege {
        NomProtege {
            prenom: p.into(),
            nom: nom.into(),
            implique,
        }
    }

    #[test]
    fn normalisation() {
        assert_eq!(
            normaliser("Élève : Hélène-Marie, l'été !"),
            " eleve helene marie l ete "
        );
    }

    #[test]
    fn nom_d_un_implique_prenom_ou_nom_seul() {
        let noms = [n("Hermione", "Granger", true)];
        assert_eq!(
            controler("Altercation avec HERMIONE dans la cour", &noms),
            vec![Alerte::NomEleve]
        );
        assert_eq!(
            controler("Altercation avec Mlle Granger", &noms),
            vec![Alerte::NomEleve]
        );
        assert!(controler("Altercation avec une camarade dans la cour", &noms).is_empty());
        // Nom court : forme complète seule.
        let court = [n("Al", "Li", true)];
        assert!(controler("Il a fallu aller lire le règlement", &court).is_empty());
        assert_eq!(
            controler("Dispute avec Al Li", &court),
            vec![Alerte::NomEleve]
        );
    }

    #[test]
    fn eleve_de_l_etablissement_forme_complete_seule() {
        let noms = [n("Rose", "Martin", false)];
        assert!(controler("Il a offert une rose", &noms).is_empty());
        assert_eq!(
            controler("Il a frappé Rose Martin", &noms),
            vec![Alerte::NomEleve]
        );
        assert_eq!(
            controler("Il a frappé MARTIN Rose", &noms),
            vec![Alerte::NomEleve]
        );
    }

    #[test]
    fn sante() {
        assert_eq!(
            controler("Crise d'asthme pendant la récréation", &[]),
            vec![Alerte::Sante]
        );
        assert_eq!(
            controler("Il prend un traitement médical", &[]),
            vec![Alerte::Sante]
        );
        assert!(controler("Accompagné à la vie scolaire", &[]).is_empty());
    }

    #[test]
    fn insulte_hors_guillemets_seulement() {
        assert_eq!(
            controler("Il a traité son camarade de connard", &[]),
            vec![Alerte::Insulte]
        );
        assert!(controler("Il a dit « connard » à un camarade", &[]).is_empty());
        assert!(controler("Il a dit \"ferme ta gueule\" au surveillant", &[]).is_empty());
        assert_eq!(
            controler("Il a dit ferme ta gueule au surveillant", &[]),
            vec![Alerte::Insulte]
        );
    }

    #[test]
    fn texte_famille_bloque_le_premier_motif() {
        let noms = [n("Draco", "Malefoy", true)];
        assert_eq!(
            exiger_texte_famille("Bousculade avec Draco", &noms),
            Err(Refus::TexteFamilleNomEleve)
        );
        assert!(exiger_texte_famille(
            "Votre enfant a bousculé un camarade dans le couloir.",
            &noms
        )
        .is_ok());
        // Le message ne recopie jamais le nom.
        assert!(!Refus::TexteFamilleNomEleve.message().contains("Draco"));
    }
}
