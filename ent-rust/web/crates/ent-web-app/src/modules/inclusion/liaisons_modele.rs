//! Logique d'écran pure des dossiers de liaison entre établissements (sans Leptos ni réseau). Le serveur reste
//! l'autorité (accord avant transmission, opposition définitive, empreinte lue, un dossier en cours par élève) ;
//! l'écran n'offre que les gestes plausibles et contrôle les saisies comme lui.

use ent_types::inclusion::{
    LiaisonDto, CORRESPONDANT_LIAISON_MAX, MESURES_LIAISON_MAX, MODES_TRANSMISSION,
};

pub fn libelle_sens(c: &str) -> &'static str {
    match c {
        "depart" => "Départ vers un autre établissement",
        "arrivee" => "Arrivée depuis un autre établissement",
        _ => "Dossier de liaison",
    }
}

pub fn libelle_statut(c: &str) -> &'static str {
    match c {
        "proposee" => "En attente de la réponse de la famille",
        "accordee" => "Accord reçu, à transmettre",
        "opposee" => "Opposition : ne sera pas transmis",
        "transmise" => "Transmis",
        "abandonnee" => "Abandonné",
        "recue" => "Reçu, à relire",
        "relue" => "Relu : mesures appliquées",
        _ => "Statut inconnu",
    }
}

pub fn libelle_mode(c: &str) -> &'static str {
    match c {
        "papier" => "Remis sur papier",
        "lien" => "Envoyé par lien",
        _ => "Mode inconnu",
    }
}

pub fn modes() -> Vec<(String, String)> {
    MODES_TRANSMISSION
        .iter()
        .map(|c| (c.to_string(), libelle_mode(c).to_string()))
        .collect()
}

pub fn libelle_reponse(c: &str) -> &'static str {
    match c {
        "accord" => "accord",
        "opposition" => "opposition",
        _ => "réponse",
    }
}

pub fn libelle_partie(c: &str) -> &'static str {
    match c {
        "titulaire" => "Titulaire de l'autorité parentale",
        "eleve" => "Élève majeur",
        _ => "Signataire",
    }
}

pub fn nom_eleve(l: &LiaisonDto) -> String {
    format!("{} {}", l.prenom.trim(), l.nom.trim())
        .trim()
        .to_string()
}

/// Nom de l'établissement correspondant : trim, une ligne, 1 à 120 points de code (comme le serveur).
pub fn lire_correspondant(saisie: &str) -> Result<String, String> {
    let s = saisie.trim();
    if s.is_empty() {
        return Err("Indiquez le nom de l'établissement.".into());
    }
    if s.chars().count() > CORRESPONDANT_LIAISON_MAX || s.contains(['\r', '\n']) {
        return Err(format!(
            "Le nom tient en {CORRESPONDANT_LIAISON_MAX} caractères au plus, sur une seule ligne."
        ));
    }
    Ok(s.to_string())
}

/// Mesures reçues : 1 à 30 codes distincts (le serveur contrôle l'appartenance au catalogue).
pub fn verifier_codes(codes: &[String]) -> Result<Vec<String>, String> {
    if codes.is_empty() || codes.len() > MESURES_LIAISON_MAX {
        return Err(format!("Cochez de 1 à {MESURES_LIAISON_MAX} mesures."));
    }
    let mut v = codes.to_vec();
    v.sort();
    v.dedup();
    if v.len() != codes.len() {
        return Err("Une mesure ne peut figurer qu'une fois.".into());
    }
    Ok(v)
}

/// Gestes de la gestion selon le statut (le serveur revérifie).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gestes {
    pub transmettre: bool,
    pub relire: bool,
    pub abandonner: bool,
}

pub fn gestes(l: &LiaisonDto) -> Gestes {
    match (l.sens.as_str(), l.statut.as_str()) {
        ("depart", "proposee") => Gestes {
            abandonner: true,
            ..Default::default()
        },
        ("depart", "accordee") => Gestes {
            transmettre: true,
            abandonner: true,
            relire: false,
        },
        ("arrivee", "recue") => Gestes {
            relire: true,
            abandonner: true,
            transmettre: false,
        },
        _ => Gestes::default(),
    }
}

/// Réponses recueillies, en phrase : « Titulaire de l'autorité parentale : accord ; Élève majeur : opposition ».
pub fn phrase_reponses(l: &LiaisonDto) -> String {
    if l.reponses.is_empty() {
        return "Aucune réponse pour l'instant.".to_string();
    }
    l.reponses
        .iter()
        .map(|r| {
            format!(
                "{} : {}",
                libelle_partie(&r.partie),
                libelle_reponse(&r.reponse)
            )
        })
        .collect::<Vec<_>>()
        .join(" ; ")
}

/// Dossiers qui demandent une action de la gestion d'abord (à transmettre, à relire), puis le reste ; ordre stable.
pub fn trier(mut l: Vec<LiaisonDto>) -> Vec<LiaisonDto> {
    l.sort_by_key(|x| {
        let g = gestes(x);
        !(g.transmettre || g.relire)
    });
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use ent_types::inclusion::ReponseLiaisonVueDto;
    use uuid::Uuid;

    fn liaison(sens: &str, statut: &str) -> LiaisonDto {
        LiaisonDto {
            id: Uuid::from_u128(1),
            eleve_id: Uuid::from_u128(2),
            nom: "Martin".into(),
            prenom: "Léa".into(),
            sens: sens.into(),
            correspondant: "Collège Pasteur".into(),
            statut: statut.into(),
            empreinte: "abc".into(),
            mesures: vec![],
            mode_transmission: None,
            transmise_le: None,
            relue_le: None,
            reponses: vec![],
            a_repondre: false,
        }
    }

    #[test]
    fn libelles_complets() {
        for s in [
            "proposee",
            "accordee",
            "opposee",
            "transmise",
            "abandonnee",
            "recue",
            "relue",
        ] {
            assert_ne!(libelle_statut(s), "Statut inconnu", "{s}");
        }
        assert_eq!(modes().len(), 2);
        assert!(modes().iter().all(|(_, l)| l != "Mode inconnu"));
    }

    #[test]
    fn correspondant_comme_le_serveur() {
        assert!(lire_correspondant("  ").is_err());
        assert_eq!(
            lire_correspondant(" Collège Pasteur "),
            Ok("Collège Pasteur".into())
        );
        assert!(lire_correspondant("a\nb").is_err());
        assert!(lire_correspondant(&"é".repeat(121)).is_err());
        assert!(lire_correspondant(&"é".repeat(120)).is_ok());
    }

    #[test]
    fn mesures_recues() {
        assert!(verifier_codes(&[]).is_err());
        assert_eq!(
            verifier_codes(&["b".into(), "a".into()]),
            Ok(vec!["a".to_string(), "b".to_string()])
        );
        assert!(verifier_codes(&["a".into(), "a".into()]).is_err());
        let trop: Vec<String> = (0..31).map(|i| format!("m{i}")).collect();
        assert!(verifier_codes(&trop).is_err());
    }

    #[test]
    fn gestes_par_sens_et_statut() {
        assert_eq!(
            gestes(&liaison("depart", "proposee")),
            Gestes {
                abandonner: true,
                ..Default::default()
            }
        );
        assert!(gestes(&liaison("depart", "accordee")).transmettre);
        assert!(!gestes(&liaison("depart", "opposee")).abandonner);
        assert!(gestes(&liaison("arrivee", "recue")).relire);
        assert_eq!(gestes(&liaison("arrivee", "relue")), Gestes::default());
        assert_eq!(gestes(&liaison("depart", "transmise")), Gestes::default());
    }

    #[test]
    fn reponses_en_phrase_et_tri() {
        let mut l = liaison("depart", "accordee");
        assert_eq!(phrase_reponses(&l), "Aucune réponse pour l'instant.");
        l.reponses = vec![
            ReponseLiaisonVueDto {
                partie: "titulaire".into(),
                reponse: "accord".into(),
            },
            ReponseLiaisonVueDto {
                partie: "eleve".into(),
                reponse: "opposition".into(),
            },
        ];
        assert_eq!(
            phrase_reponses(&l),
            "Titulaire de l'autorité parentale : accord ; Élève majeur : opposition"
        );
        let t = trier(vec![
            liaison("depart", "transmise"),
            liaison("arrivee", "recue"),
            liaison("depart", "proposee"),
        ]);
        assert_eq!(t[0].statut, "recue");
        assert_eq!(nom_eleve(&t[0]), "Léa Martin");
    }
}
