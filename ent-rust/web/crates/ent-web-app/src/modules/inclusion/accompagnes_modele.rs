//! Logique d'écran pure de « Mes accompagnés » (sans Leptos ni réseau). Le serveur décide qui j'accompagne et
//! ce que je peux lire ; l'écran met en forme et contrôle la note comme le serveur (`ent-db::inclusion_in4a`).

use ent_types::inclusion::{MonAccompagneDto, PlageAccompagnementDto, NOTE_ACCOMPAGNEMENT_MAX};

/// « Prénom Nom ».
pub fn nom_accompagne(a: &MonAccompagneDto) -> String {
    format!("{} {}", a.prenom.trim(), a.nom.trim())
        .trim()
        .to_string()
}

pub fn libelle_type(code: &str) -> &'static str {
    match code {
        "individuelle" => "Accompagnement individuel",
        "mutualisee" => "Accompagnement mutualisé",
        "collective" => "Accompagnement collectif",
        _ => "Accompagnement",
    }
}

pub fn libelle_nature(code: &str) -> &'static str {
    match code {
        "cours" => "En cours",
        "pause_meridienne" => "Pause méridienne",
        _ => "Plage",
    }
}

/// 1 = lundi … 7 = dimanche ; une valeur hors bornes n'est pas devinée.
pub fn nom_jour_semaine(j: i16) -> &'static str {
    match j {
        1 => "Lundi",
        2 => "Mardi",
        3 => "Mercredi",
        4 => "Jeudi",
        5 => "Vendredi",
        6 => "Samedi",
        7 => "Dimanche",
        _ => "Jour inconnu",
    }
}

fn heure(h: &str) -> &str {
    h.get(..5).unwrap_or(h)
}

/// « Lundi, de 08:00 à 10:00, en cours » (lue telle quelle par un lecteur d'écran).
pub fn phrase_plage(p: &PlageAccompagnementDto) -> String {
    format!(
        "{}, de {} à {}, {}",
        nom_jour_semaine(p.jour_semaine),
        heure(&p.debut),
        heure(&p.fin),
        libelle_nature(&p.nature).to_lowercase()
    )
}

/// Plages triées par jour puis heure de début (le serveur trie déjà ; l'écran ne s'y fie pas).
pub fn plages_triees(a: &MonAccompagneDto) -> Vec<&PlageAccompagnementDto> {
    let mut v: Vec<&PlageAccompagnementDto> = a.plages.iter().collect();
    v.sort_by(|x, y| {
        x.jour_semaine
            .cmp(&y.jour_semaine)
            .then_with(|| x.debut.cmp(&y.debut))
    });
    v
}

/// Élèves triés par nom puis prénom, comme on les cherche.
pub fn trier(l: &[MonAccompagneDto]) -> Vec<&MonAccompagneDto> {
    let mut v: Vec<&MonAccompagneDto> = l.iter().collect();
    v.sort_by(|a, b| {
        a.nom
            .to_lowercase()
            .cmp(&b.nom.to_lowercase())
            .then_with(|| a.prenom.to_lowercase().cmp(&b.prenom.to_lowercase()))
    });
    v
}

/// Points de code de la note telle qu'elle sera envoyée (après trim).
pub fn longueur_note(t: &str) -> usize {
    t.trim().chars().count()
}

pub fn compteur_note(t: &str) -> String {
    format!(
        "{} / {} caractères",
        longueur_note(t),
        NOTE_ACCOMPAGNEMENT_MAX
    )
}

/// Contrôle local aligné sur le serveur : 1 à 600 points de code après trim. Le serveur refuse en plus tout texte
/// qui nomme un trouble ou un diagnostic : on le rappelle à la saisie, sans prétendre le détecter.
pub fn verifier_note(t: &str) -> Result<String, String> {
    let n = longueur_note(t);
    if n == 0 {
        Err("La note est vide.".into())
    } else if n > NOTE_ACCOMPAGNEMENT_MAX {
        Err(format!(
            "La note dépasse {NOTE_ACCOMPAGNEMENT_MAX} caractères ({n})."
        ))
    } else {
        Ok(t.trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn plage(j: i16, d: &str, f: &str, n: &str) -> PlageAccompagnementDto {
        PlageAccompagnementDto {
            nature: n.into(),
            jour_semaine: j,
            debut: d.into(),
            fin: f.into(),
        }
    }

    fn eleve(nom: &str, prenom: &str) -> MonAccompagneDto {
        MonAccompagneDto {
            accompagnement_id: Uuid::from_u128(1),
            eleve_id: Uuid::from_u128(2),
            nom: nom.into(),
            prenom: prenom.into(),
            type_accompagnement: "individuelle".into(),
            plages: vec![],
            mesures: vec![],
        }
    }

    #[test]
    fn phrase_de_plage_lisible() {
        assert_eq!(
            phrase_plage(&plage(1, "08:00:00", "10:00:00", "cours")),
            "Lundi, de 08:00 à 10:00, en cours"
        );
        assert_eq!(
            phrase_plage(&plage(9, "12:00", "13:00", "pause_meridienne")),
            "Jour inconnu, de 12:00 à 13:00, pause méridienne"
        );
    }

    #[test]
    fn plages_par_jour_puis_heure() {
        let mut a = eleve("Martin", "Léa");
        a.plages = vec![
            plage(3, "10:00:00", "11:00:00", "cours"),
            plage(1, "14:00:00", "15:00:00", "cours"),
            plage(1, "08:00:00", "09:00:00", "cours"),
        ];
        let v: Vec<(i16, &str)> = plages_triees(&a)
            .into_iter()
            .map(|p| (p.jour_semaine, p.debut.as_str()))
            .collect();
        assert_eq!(v, vec![(1, "08:00:00"), (1, "14:00:00"), (3, "10:00:00")]);
    }

    #[test]
    fn eleves_tries_sans_casse() {
        let l = vec![
            eleve("martin", "Zoé"),
            eleve("Durand", "Paul"),
            eleve("Martin", "Léa"),
        ];
        let v: Vec<String> = trier(&l).into_iter().map(nom_accompagne).collect();
        assert_eq!(v, vec!["Paul Durand", "Léa Martin", "Zoé martin"]);
    }

    #[test]
    fn note_controlee_comme_le_serveur() {
        assert_eq!(verifier_note("   ").unwrap_err(), "La note est vide.");
        assert_eq!(
            verifier_note("  Aide à la relecture. ").unwrap(),
            "Aide à la relecture."
        );
        assert!(verifier_note(&"é".repeat(600)).is_ok());
        assert!(verifier_note(&"é".repeat(601)).is_err());
        // Points de code, pas octets : 600 « é » (1 200 octets) passent.
        assert_eq!(longueur_note(&format!(" {} ", "é".repeat(5))), 5);
        assert_eq!(compteur_note("abc"), "3 / 600 caractères");
    }

    #[test]
    fn json_du_serveur_avec_heures_secondes() {
        let j = r#"{"accompagnement_id":"00000000-0000-0000-0000-000000000001","eleve_id":"00000000-0000-0000-0000-000000000002",
            "nom":"M","prenom":"L","type_accompagnement":"mutualisee",
            "plages":[{"nature":"cours","jour_semaine":2,"debut":"08:00:00","fin":"09:30:00"}],
            "mesures":[{"code":"tiers_temps","libelle":"Tiers temps"}]}"#;
        let a: MonAccompagneDto = serde_json::from_str(j).unwrap();
        assert_eq!(
            libelle_type(&a.type_accompagnement),
            "Accompagnement mutualisé"
        );
        assert_eq!(a.mesures.len(), 1);
        assert_eq!(
            phrase_plage(&a.plages[0]),
            "Mardi, de 08:00 à 09:30, en cours"
        );
    }
}
