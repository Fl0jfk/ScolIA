//! Socle 47 (pilotage), lot P0 — catalogue des indicateurs d'établissement et règles pures.
//!
//! Un **indicateur** est un agrégat : jamais une personne (R-PI1). Ce module ne lit rien en base ;
//! il fixe le vocabulaire, le masquage des petits effectifs (R-PI2, R-PI3, R-PI5) et la comparaison
//! d'une année sur l'autre (R-PI6). À ne pas confondre avec les pastilles d'une fiche élève
//! (`indicateur.rs`, socle 2).
//! Conception : `docs/socles/47_PILOTAGE.md`.

use serde::Serialize;

/// Seuil de petit effectif par défaut (R-PI2).
pub const SEUIL_DEFAUT: u32 = 5;
/// Seuil renforcé pour la santé et l'inclusion (R-PI5).
pub const SEUIL_SENSIBLE: u32 = 10;

/// Périmètre d'une valeur. Fermé : aucune variante « personne » (R-PI1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Perimetre {
    Etablissement,
    Niveau,
    Classe,
    Groupe,
}

impl Perimetre {
    pub fn code(self) -> &'static str {
        match self {
            Self::Etablissement => "etablissement",
            Self::Niveau => "niveau",
            Self::Classe => "classe",
            Self::Groupe => "groupe",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        [
            Self::Etablissement,
            Self::Niveau,
            Self::Classe,
            Self::Groupe,
        ]
        .into_iter()
        .find(|p| p.code() == s)
    }
}

/// Périodicité d'un indicateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Periodicite {
    Jour,
    Mois,
    AnneeScolaire,
}

/// Nature de la source : conditionne le seuil et les périmètres permis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Eleves,
    /// Heures, absences de personnel : service ou établissement seulement (R-PI4).
    Personnels,
    /// Santé, inclusion : agrégat de toute la structure, seuil renforcé (R-PI5).
    Sensible,
    Finances,
}

/// Déclaration d'un indicateur par son socle propriétaire.
#[derive(Debug, Clone, Copy)]
pub struct DefIndicateur {
    pub code: &'static str,
    pub domaine: &'static str,
    pub libelle: &'static str,
    pub unite: &'static str,
    pub periodicite: Periodicite,
    pub source: Source,
    /// Action D-017 qui autorise la lecture (R-PI1) ; jamais vide.
    pub action: &'static str,
    pub perimetres: &'static [Perimetre],
}

const TOUS: &[Perimetre] = &[
    Perimetre::Etablissement,
    Perimetre::Niveau,
    Perimetre::Classe,
    Perimetre::Groupe,
];
const STRUCTURE: &[Perimetre] = &[Perimetre::Etablissement];

/// Catalogue de départ (P0) ; les socles propriétaires y ajoutent les leurs aux lots P2 et P6.
pub const CATALOGUE: &[DefIndicateur] = &[
    DefIndicateur {
        code: "effectif_eleves",
        domaine: "eleve",
        libelle: "Effectif d'élèves",
        unite: "élèves",
        periodicite: Periodicite::Jour,
        source: Source::Eleves,
        action: "pilotage.lire",
        perimetres: TOUS,
    },
    DefIndicateur {
        code: "taux_absence_non_justifiee",
        domaine: "assiduite",
        libelle: "Taux d'absence non justifiée",
        unite: "%",
        periodicite: Periodicite::Mois,
        source: Source::Eleves,
        action: "pilotage.lire",
        perimetres: TOUS,
    },
    DefIndicateur {
        code: "faits_discipline",
        domaine: "discipline",
        libelle: "Faits de discipline",
        unite: "faits",
        periodicite: Periodicite::Mois,
        source: Source::Eleves,
        action: "pilotage.lire",
        perimetres: TOUS,
    },
    DefIndicateur {
        code: "heures_absence_personnel",
        domaine: "personnels",
        libelle: "Heures d'absence du personnel",
        unite: "heures",
        periodicite: Periodicite::Mois,
        source: Source::Personnels,
        action: "pilotage.lire_personnels",
        perimetres: STRUCTURE,
    },
    DefIndicateur {
        code: "eleves_avec_pai",
        domaine: "sante",
        libelle: "Élèves avec un PAI",
        unite: "élèves",
        periodicite: Periodicite::AnneeScolaire,
        source: Source::Sensible,
        action: "pilotage.lire_sensible",
        perimetres: STRUCTURE,
    },
    DefIndicateur {
        code: "reste_a_recouvrer",
        domaine: "finances",
        libelle: "Reste à recouvrer",
        unite: "€",
        periodicite: Periodicite::Mois,
        source: Source::Finances,
        action: "pilotage.lire_finances",
        perimetres: STRUCTURE,
    },
];

pub fn trouver(code: &str) -> Option<&'static DefIndicateur> {
    CATALOGUE.iter().find(|d| d.code == code)
}

/// Seuil applicable : le réglage de l'établissement ne descend jamais sous le plancher de la source.
pub fn seuil_effectif(source: Source, reglage: Option<u32>) -> u32 {
    let plancher = match source {
        Source::Sensible => SEUIL_SENSIBLE,
        _ => SEUIL_DEFAUT,
    };
    reglage.unwrap_or(plancher).max(plancher)
}

/// Un périmètre est permis pour un indicateur du catalogue (R-PI1, R-PI4, R-PI5).
pub fn perimetre_permis(def: &DefIndicateur, p: Perimetre) -> bool {
    def.perimetres.contains(&p)
}

/// Valeur d'un indicateur, déjà passée au masquage.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ValeurMasquee {
    /// `None` quand la valeur est masquée : le nombre n'est jamais conservé (conception §4).
    pub valeur: Option<f64>,
    pub effectif: u32,
    pub masquee: bool,
    pub raison: Option<&'static str>,
}

/// Masquage primaire (R-PI2) : un effectif sous le seuil masque la valeur, avec sa raison.
pub fn masquer(valeur: f64, effectif: u32, seuil: u32) -> ValeurMasquee {
    if effectif < seuil {
        ValeurMasquee {
            valeur: None,
            effectif,
            masquee: true,
            raison: Some("petit_effectif"),
        }
    } else {
        ValeurMasquee {
            valeur: Some(valeur),
            effectif,
            masquee: false,
            raison: None,
        }
    }
}

/// Masquage secondaire (R-PI3) : si, dans un ensemble dont le total est publié, **une seule**
/// valeur est masquée, on la retrouverait par soustraction ; on masque alors la plus petite valeur
/// encore visible. Retourne le nombre de valeurs masquées en plus.
pub fn masquage_secondaire(valeurs: &mut [ValeurMasquee], total_publie: bool) -> usize {
    if !total_publie || valeurs.iter().filter(|v| v.masquee).count() != 1 {
        return 0;
    }
    let cible = valeurs
        .iter()
        .enumerate()
        .filter(|(_, v)| !v.masquee)
        .min_by_key(|(_, v)| v.effectif)
        .map(|(i, _)| i);
    match cible {
        Some(i) => {
            let v = &mut valeurs[i];
            v.valeur = None;
            v.masquee = true;
            v.raison = Some("masquage_secondaire");
            1
        }
        None => 0,
    }
}

/// Variation entre deux valeurs figées de même périmètre (R-PI6).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Variation {
    pub absolue: Option<f64>,
    /// Relative, en %, `None` si la base est nulle.
    pub relative: Option<f64>,
    pub masquee: bool,
}

pub fn variation(avant: &ValeurMasquee, apres: &ValeurMasquee) -> Variation {
    match (avant.valeur, apres.valeur) {
        (Some(a), Some(b)) => Variation {
            absolue: Some(b - a),
            relative: if a == 0.0 {
                None
            } else {
                Some((b - a) / a * 100.0)
            },
            masquee: false,
        },
        _ => Variation {
            absolue: None,
            relative: None,
            masquee: true,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_codes_uniques_et_actions_declarees() {
        let mut codes: Vec<_> = CATALOGUE.iter().map(|d| d.code).collect();
        codes.sort();
        let n = codes.len();
        codes.dedup();
        assert_eq!(n, codes.len());
        for d in CATALOGUE {
            assert!(d.action.starts_with("pilotage."), "{}", d.code);
            assert!(!d.perimetres.is_empty(), "{}", d.code);
        }
    }

    #[test]
    fn personnels_et_sensible_restent_agreges() {
        for d in CATALOGUE {
            if matches!(d.source, Source::Personnels | Source::Sensible) {
                assert_eq!(
                    d.perimetres, STRUCTURE,
                    "{} doit rester à l'échelle de la structure",
                    d.code
                );
            }
        }
        let d = trouver("heures_absence_personnel").unwrap();
        assert!(!perimetre_permis(d, Perimetre::Classe));
        assert!(perimetre_permis(
            trouver("effectif_eleves").unwrap(),
            Perimetre::Classe
        ));
    }

    #[test]
    fn perimetre_sans_personne() {
        assert!(Perimetre::parse("personne").is_none());
        assert!(Perimetre::parse("eleve").is_none());
        assert_eq!(Perimetre::parse("classe"), Some(Perimetre::Classe));
    }

    #[test]
    fn seuil_ne_descend_jamais_sous_le_plancher() {
        assert_eq!(seuil_effectif(Source::Eleves, None), 5);
        assert_eq!(seuil_effectif(Source::Eleves, Some(2)), 5);
        assert_eq!(seuil_effectif(Source::Eleves, Some(8)), 8);
        assert_eq!(seuil_effectif(Source::Sensible, Some(6)), 10);
    }

    #[test]
    fn petit_effectif_masque_sans_zero() {
        let v = masquer(3.0, 4, 5);
        assert!(v.masquee);
        assert_eq!(v.valeur, None);
        assert_eq!(v.raison, Some("petit_effectif"));
        let w = masquer(3.0, 5, 5);
        assert!(!w.masquee);
        assert_eq!(w.valeur, Some(3.0));
    }

    #[test]
    fn masquage_secondaire_evite_la_soustraction() {
        let mut v = vec![
            masquer(2.0, 2, 5),
            masquer(10.0, 10, 5),
            masquer(30.0, 30, 5),
        ];
        assert_eq!(masquage_secondaire(&mut v, true), 1);
        assert!(v[1].masquee && !v[2].masquee);
        assert_eq!(v[1].raison, Some("masquage_secondaire"));
        // Sans total publié, ou avec deux valeurs déjà masquées : rien de plus.
        let mut w = vec![masquer(2.0, 2, 5), masquer(10.0, 10, 5)];
        assert_eq!(masquage_secondaire(&mut w, false), 0);
        let mut x = vec![masquer(2.0, 2, 5), masquer(1.0, 1, 5), masquer(10.0, 10, 5)];
        assert_eq!(masquage_secondaire(&mut x, true), 0);
    }

    #[test]
    fn variation_annuelle() {
        let a = masquer(50.0, 50, 5);
        let b = masquer(60.0, 60, 5);
        let v = variation(&a, &b);
        assert_eq!(v.absolue, Some(10.0));
        assert_eq!(v.relative, Some(20.0));
        let z = masquer(0.0, 10, 5);
        assert_eq!(variation(&z, &b).relative, None);
        let m = masquer(1.0, 1, 5);
        assert!(variation(&m, &b).masquee);
    }
}
