//! Logique d'écran pure de l'accueil de l'inclusion (sans Leptos ni réseau) : quoi dire selon les capacités que le
//! serveur a données. Aucune règle de droit ici : le serveur décide, l'écran explique.

use crate::noyau::acces_inclusion::AccesInclusion;

/// Ce que l'accueil affiche pour des capacités données.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Accueil {
    /// Aucune capacité : message d'information, jamais une page vide ni une erreur.
    Aucun,
    /// Les capacités, une phrase chacune.
    Capacites(Vec<&'static str>),
}

pub fn accueil(acces: &AccesInclusion) -> Accueil {
    let phrases = acces.phrases();
    if phrases.is_empty() {
        Accueil::Aucun
    } else {
        Accueil::Capacites(phrases)
    }
}

/// Écrans ouverts depuis l'accueil, selon les capacités (aucun lien vers un écran qui n'existe pas encore).
pub fn liens(acces: &AccesInclusion) -> Vec<(&'static str, &'static str)> {
    let mut v = Vec::new();
    if acces.gere() || acces.coordonnateur_upe2a() {
        v.push((
            "Modèles de documents traduits",
            "/web/inclusion/modeles-traduits",
        ));
    }
    if acces.lecture_mesures() {
        v.push(("Mes élèves à aménagement", "/web/inclusion/mes-eleves"));
    }
    if acces.accompagnant() {
        v.push(("Mes accompagnés", "/web/inclusion/mes-accompagnes"));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use ent_types::inclusion::MesAccesInclusionDto;

    #[test]
    fn sans_capacite_on_le_dit() {
        assert_eq!(accueil(&AccesInclusion::default()), Accueil::Aucun);
    }

    #[test]
    fn avec_capacites_une_phrase_chacune() {
        let a = AccesInclusion::new(MesAccesInclusionDto {
            gestion: Some("droit".into()),
            famille: true,
            ..Default::default()
        });
        match accueil(&a) {
            Accueil::Capacites(v) => assert_eq!(v.len(), 2),
            autre => panic!("{autre:?}"),
        }
    }

    #[test]
    fn les_modeles_traduits_suivent_la_gestion_ou_la_coordination() {
        let dto = |f: fn(&mut MesAccesInclusionDto)| {
            let mut d = MesAccesInclusionDto::default();
            f(&mut d);
            AccesInclusion::new(d)
        };
        assert!(liens(&dto(|d| d.gestion = Some("referent".into()))).len() == 1);
        assert!(liens(&dto(|d| d.coordonnateur_upe2a = true)).len() == 1);
        assert!(liens(&dto(|d| d.famille = true)).is_empty());
        assert!(liens(&AccesInclusion::default()).is_empty());
    }

    #[test]
    fn les_ecrans_quotidiens_suivent_les_capacites() {
        let dto = |f: fn(&mut MesAccesInclusionDto)| {
            let mut d = MesAccesInclusionDto::default();
            f(&mut d);
            AccesInclusion::new(d)
        };
        let l = liens(&dto(|d| d.lecture_mesures = true));
        assert_eq!(
            l,
            vec![("Mes élèves à aménagement", "/web/inclusion/mes-eleves")]
        );
        let l = liens(&dto(|d| d.accompagnant = true));
        assert_eq!(
            l,
            vec![("Mes accompagnés", "/web/inclusion/mes-accompagnes")]
        );
        // La famille et l'élève n'ont pas ces écrans (les leurs arrivent avec « mes aménagements »).
        assert!(liens(&dto(|d| {
            d.famille = true;
            d.eleve = true;
        }))
        .is_empty());
    }
}
