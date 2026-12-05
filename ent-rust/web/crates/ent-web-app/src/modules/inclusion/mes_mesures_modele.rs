//! Logique d'écran pure de « Mes aménagements » (sans Leptos ni réseau). Le serveur ne rend l'avis qu'à l'élève
//! lui-même : l'écran ne montre les touches d'avis que dans ce cas, et le serveur revérifie.

use ent_types::inclusion::MaMesureDto;

pub const AVIS: [&str; 3] = ["aide", "gene", "ne_sait_pas"];

pub fn libelle_avis(a: &str) -> &'static str {
    match a {
        "aide" => "Ça m'aide",
        "gene" => "Ça me gêne",
        "ne_sait_pas" => "Je ne sais pas",
        _ => "Avis inconnu",
    }
}

/// Phrase de l'avis courant, jamais la couleur seule.
pub fn phrase_avis(avis: Option<&str>) -> String {
    match avis {
        Some(a) => format!("Votre avis : {}.", libelle_avis(a).to_lowercase()),
        None => "Vous n'avez pas encore donné votre avis.".to_string(),
    }
}

/// Mesures triées par libellé (le serveur trie par code ; le libellé est ce que la personne lit).
pub fn trier(l: &[MaMesureDto]) -> Vec<&MaMesureDto> {
    let mut v: Vec<&MaMesureDto> = l.iter().collect();
    v.sort_by_key(|a| a.libelle.to_lowercase());
    v
}

/// Avis affiché : celui qui vient d'être donné sur cet écran, sinon celui du serveur.
pub fn avis_affiche(m: &MaMesureDto, donnes: &[(String, String)]) -> Option<String> {
    donnes
        .iter()
        .rev()
        .find(|(c, _)| *c == m.code)
        .map(|(_, a)| a.clone())
        .or_else(|| m.avis.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(code: &str, libelle: &str, avis: Option<&str>) -> MaMesureDto {
        MaMesureDto {
            code: code.into(),
            libelle: libelle.into(),
            explication: "x".into(),
            avis: avis.map(String::from),
        }
    }

    #[test]
    fn avis_courant_en_toutes_lettres() {
        assert_eq!(phrase_avis(Some("gene")), "Votre avis : ça me gêne.");
        assert_eq!(
            phrase_avis(None),
            "Vous n'avez pas encore donné votre avis."
        );
        assert_eq!(AVIS.len(), 3);
    }

    #[test]
    fn dernier_avis_donne_sur_l_ecran_l_emporte() {
        let mes = m("tiers_temps", "Tiers temps", Some("aide"));
        assert_eq!(avis_affiche(&mes, &[]).as_deref(), Some("aide"));
        let donnes = vec![
            ("tiers_temps".to_string(), "gene".to_string()),
            ("tiers_temps".to_string(), "ne_sait_pas".to_string()),
            ("autre".to_string(), "aide".to_string()),
        ];
        assert_eq!(avis_affiche(&mes, &donnes).as_deref(), Some("ne_sait_pas"));
    }

    #[test]
    fn tri_par_libelle_sans_casse() {
        let l = vec![
            m("b", "ordinateur", None),
            m("a", "Tiers temps", None),
            m("c", "Agrandissement", None),
        ];
        let v: Vec<&str> = trier(&l).into_iter().map(|x| x.code.as_str()).collect();
        assert_eq!(v, vec!["c", "b", "a"]);
    }

    #[test]
    fn json_serveur_avec_ou_sans_avis() {
        let a: MaMesureDto =
            serde_json::from_str(r#"{"code":"c","libelle":"L","explication":"E","avis":null}"#)
                .unwrap();
        let b: MaMesureDto =
            serde_json::from_str(r#"{"code":"c","libelle":"L","explication":"E"}"#).unwrap();
        assert_eq!(a, b);
    }
}
