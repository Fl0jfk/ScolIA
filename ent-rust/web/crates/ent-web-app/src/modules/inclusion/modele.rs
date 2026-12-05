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
        v.push(("Dispositifs collectifs", "/web/inclusion/collectifs"));
    }
    if acces.lecture_mesures() {
        v.push(("Mes élèves à aménagement", "/web/inclusion/mes-eleves"));
    }
    if acces.famille() || acces.eleve() {
        v.push(("Mes aménagements", "/web/inclusion/mes-amenagements"));
        v.push(("Mes convocations", "/web/inclusion/mes-convocations"));
        v.push(("Demandes d'examens", "/web/inclusion/mes-demandes-examen"));
        v.push(("Dossier de liaison", "/web/inclusion/mes-liaisons"));
        v.push(("Mon PPRE", "/web/inclusion/mon-ppre"));
        v.push(("Tutorat", "/web/inclusion/mon-tutorat"));
        v.push(("Dispositif de l'élève", "/web/inclusion/mon-collectif"));
    }
    if acces.direction() || acces.famille() || acces.eleve() {
        v.push(("À signer", "/web/inclusion/a-signer"));
    }
    if acces.peut_signaler() {
        v.push(("Signaler un besoin", "/web/inclusion/signaler-un-besoin"));
    }
    if acces.medecin() {
        v.push(("Avis à rendre", "/web/inclusion/avis-a-rendre"));
    }
    if acces.accompagnant() {
        v.push(("Mes accompagnés", "/web/inclusion/mes-accompagnes"));
    }
    if acces.lecture_mesures() || acces.gere() {
        v.push(("Mes bilans à rédiger", "/web/inclusion/mes-bilans"));
    }
    if acces.lecture_mesures() || acces.gere() || acces.accompagnant() {
        v.push(("Mes élèves tutorés", "/web/inclusion/mes-tutores"));
    }
    if acces.gere() {
        v.push(("Besoins signalés", "/web/inclusion/besoins"));
        v.push(("Dossiers d'inclusion", "/web/inclusion/dossiers"));
        v.push(("Réunions d'équipe", "/web/inclusion/reunions"));
        v.push(("Pilotage de l'inclusion", "/web/inclusion/pilotage"));
        v.push(("Aménagements d'examens", "/web/inclusion/examens"));
        v.push(("Dossiers de liaison", "/web/inclusion/liaisons"));
        v.push(("Application des mesures", "/web/inclusion/application"));
        v.push(("PPRE", "/web/inclusion/ppre"));
        v.push(("Tutorat", "/web/inclusion/tutorats"));
        v.push(("Intervenants invités", "/web/inclusion/invites"));
        v.push(("Journal des accès", "/web/inclusion/journal"));
        v.push(("Réglages de l'inclusion", "/web/inclusion/parametres"));
        v.push(("Référents de l'inclusion", "/web/inclusion/referents"));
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
        // La gestion ouvre aussi les réglages et les référents ; le coordonnateur seul n'a que les modèles.
        let gestion: Vec<_> = liens(&dto(|d| d.gestion = Some("referent".into())))
            .iter()
            .map(|l| l.1)
            .collect();
        for h in [
            "/web/inclusion/modeles-traduits",
            "/web/inclusion/parametres",
            "/web/inclusion/referents",
            "/web/inclusion/reunions",
            "/web/inclusion/pilotage",
            "/web/inclusion/examens",
            "/web/inclusion/liaisons",
            "/web/inclusion/mes-bilans",
            "/web/inclusion/tutorats",
            "/web/inclusion/ppre",
            "/web/inclusion/application",
            "/web/inclusion/collectifs",
        ] {
            assert!(gestion.contains(&h), "{h}");
        }
        let a = |f: fn(&mut MesAccesInclusionDto)| -> Vec<&'static str> {
            liens(&dto(f)).iter().map(|l| l.1).collect()
        };
        let coordo = a(|d| d.coordonnateur_upe2a = true);
        assert!(
            coordo.contains(&"/web/inclusion/modeles-traduits")
                && coordo.contains(&"/web/inclusion/collectifs")
        );
        let prof = a(|d| d.lecture_mesures = true);
        for h in [
            "/web/inclusion/mes-eleves",
            "/web/inclusion/mes-bilans",
            "/web/inclusion/mes-tutores",
        ] {
            assert!(prof.contains(&h), "{h}");
        }
        // Famille ou élève : convocations, demandes d'examens, dossier de liaison, tutorat, dispositif.
        for h in [a(|d| d.famille = true), a(|d| d.eleve = true)] {
            for l in [
                "/web/inclusion/mes-amenagements",
                "/web/inclusion/mes-convocations",
                "/web/inclusion/mes-demandes-examen",
                "/web/inclusion/mes-liaisons",
                "/web/inclusion/mon-tutorat",
                "/web/inclusion/mon-ppre",
                "/web/inclusion/mon-collectif",
            ] {
                assert!(h.contains(&l), "{l}");
            }
        }
        let acc = a(|d| d.accompagnant = true);
        assert!(
            acc.contains(&"/web/inclusion/mes-accompagnes")
                && acc.contains(&"/web/inclusion/mes-tutores")
        );
        assert!(liens(&AccesInclusion::default()).is_empty());
    }
}
