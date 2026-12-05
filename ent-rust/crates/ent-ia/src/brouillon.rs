//! Brouillons d'action (IA_COEUR §6.1, `30_ASSISTANT_IA.md` §11.1) : partie pure, sans base.
//!
//! Un brouillon est une commande préparée avec son aperçu. Il porte une **empreinte** (SHA-256 canonique de l'établissement,
//! de l'auteur, de la commande, de ses paramètres typés et de ses éléments) : la confirmation s'applique à cet état exact, et
//! un autre jeu de paramètres ne se confirme jamais sous l'empreinte d'un premier (DI-17 de Next.js impossible par construction).

use sha2::{Digest, Sha256};

/// Durée de vie par défaut d'un brouillon proposé (IA_COEUR §6.1).
pub const EXPIRATION_MINUTES: i64 = 15;
/// Éléments décochables d'un lot, au plus.
pub const ELEMENTS_MAX: usize = 50;

/// Valeur typée d'un paramètre : une seule variante, jamais de JSON libre.
#[derive(Debug, Clone, PartialEq)]
pub enum Valeur {
    Uuid(String),
    Date(String),
    Instant(String),
    Entier(i64),
    /// Décimal en texte canonique (quatre décimales au plus).
    Decimal(String),
    Texte(String),
    Code(String),
    Booleen(bool),
}

impl Valeur {
    pub fn type_code(&self) -> &'static str {
        match self {
            Self::Uuid(_) => "uuid",
            Self::Date(_) => "date",
            Self::Instant(_) => "instant",
            Self::Entier(_) => "entier",
            Self::Decimal(_) => "decimal",
            Self::Texte(_) => "texte_court",
            Self::Code(_) => "code",
            Self::Booleen(_) => "booleen",
        }
    }

    fn canonique(&self) -> String {
        match self {
            Self::Uuid(v) | Self::Date(v) | Self::Instant(v) | Self::Decimal(v) | Self::Texte(v) | Self::Code(v) => v.clone(),
            Self::Entier(v) => v.to_string(),
            Self::Booleen(v) => v.to_string(),
        }
    }
}

/// Paramètre nommé d'une commande.
#[derive(Debug, Clone, PartialEq)]
pub struct Parametre {
    pub nom: String,
    pub valeur: Valeur,
}

/// Élément d'un lot : objet visé et choix de le retenir.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub objet_type: String,
    pub objet_id: String,
}

fn ajouter(h: &mut Sha256, champ: &str) {
    // Longueur d'abord : « ab » + « c » ne se confond jamais avec « a » + « bc ».
    h.update((champ.len() as u64).to_be_bytes());
    h.update(champ.as_bytes());
}

/// Empreinte canonique (hexadécimal minuscule, 64 caractères). L'ordre des paramètres n'a pas d'effet ; l'ordre des éléments
/// (leur rang) en a un.
pub fn empreinte(etablissement_id: &str, auteur: &str, commande: &str, parametres: &[Parametre], elements: &[Element]) -> String {
    let mut h = Sha256::new();
    ajouter(&mut h, "scolia.brouillon.v1");
    ajouter(&mut h, etablissement_id);
    ajouter(&mut h, auteur);
    ajouter(&mut h, commande);
    let mut tries: Vec<&Parametre> = parametres.iter().collect();
    tries.sort_by(|a, b| a.nom.cmp(&b.nom));
    h.update((tries.len() as u64).to_be_bytes());
    for p in tries {
        ajouter(&mut h, &p.nom);
        ajouter(&mut h, p.valeur.type_code());
        ajouter(&mut h, &p.valeur.canonique());
    }
    h.update((elements.len() as u64).to_be_bytes());
    for e in elements {
        ajouter(&mut h, &e.objet_type);
        ajouter(&mut h, &e.objet_id);
    }
    h.finalize().iter().map(|o| format!("{o:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(nom: &str, v: Valeur) -> Parametre {
        Parametre { nom: nom.into(), valeur: v }
    }

    #[test]
    fn l_empreinte_est_stable_et_independante_de_l_ordre_des_parametres() {
        let a = [p("a", Valeur::Entier(1)), p("b", Valeur::Code("x".into()))];
        let b = [p("b", Valeur::Code("x".into())), p("a", Valeur::Entier(1))];
        let e1 = empreinte("E", "U", "cmd", &a, &[]);
        assert_eq!(e1, empreinte("E", "U", "cmd", &b, &[]));
        assert_eq!(e1.len(), 64);
        assert!(e1.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    }

    #[test]
    fn tout_changement_change_l_empreinte() {
        let base = empreinte("E", "U", "cmd", &[p("a", Valeur::Entier(1))], &[]);
        assert_ne!(base, empreinte("E2", "U", "cmd", &[p("a", Valeur::Entier(1))], &[]));
        assert_ne!(base, empreinte("E", "U2", "cmd", &[p("a", Valeur::Entier(1))], &[]));
        assert_ne!(base, empreinte("E", "U", "cmd2", &[p("a", Valeur::Entier(1))], &[]));
        assert_ne!(base, empreinte("E", "U", "cmd", &[p("a", Valeur::Entier(2))], &[]));
        assert_ne!(base, empreinte("E", "U", "cmd", &[p("a", Valeur::Code("1".into()))], &[]), "le type compte");
        assert_ne!(base, empreinte("E", "U", "cmd", &[p("a", Valeur::Entier(1))], &[Element { objet_type: "absence".into(), objet_id: "1".into() }]));
    }

    #[test]
    fn deux_champs_accoles_ne_se_confondent_pas() {
        assert_ne!(empreinte("ab", "c", "x", &[], &[]), empreinte("a", "bc", "x", &[], &[]));
    }
}
