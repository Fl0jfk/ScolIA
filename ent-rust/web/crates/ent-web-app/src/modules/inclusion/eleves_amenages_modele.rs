//! Logique d'écran pure de « Mes élèves à aménagement » (sans Leptos ni réseau). Le serveur décide qui je peux voir
//! (portée, droit de lecture) et l'ordre (non lus d'abord) ; l'écran filtre localement ce qu'il a reçu.

use ent_types::inclusion::EleveAmenageDto;

/// « Prénom Nom ».
pub fn nom_eleve(e: &EleveAmenageDto) -> String {
    format!("{} {}", e.prenom.trim(), e.nom.trim())
        .trim()
        .to_string()
}

fn sans_accent(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            autre => autre,
        })
        .collect()
}

/// Filtres locaux : recherche sur le nom (sans accent ni casse), classe (`""` = toutes), « à lire seulement ».
/// L'ordre reçu du serveur (non lus d'abord) est conservé : le filtre ne trie pas.
pub fn filtrer<'a>(
    l: &'a [EleveAmenageDto],
    recherche: &str,
    classe: &str,
    a_lire_seulement: bool,
) -> Vec<&'a EleveAmenageDto> {
    let q = sans_accent(recherche.trim());
    l.iter()
        .filter(|e| {
            q.is_empty()
                || sans_accent(&nom_eleve(e)).contains(&q)
                || sans_accent(&format!("{} {}", e.nom, e.prenom)).contains(&q)
        })
        .filter(|e| classe.is_empty() || e.classe.as_deref() == Some(classe))
        .filter(|e| !a_lire_seulement || !e.lu)
        .collect()
}

/// Classes présentes (choix du filtre), triées, sans doublon ; les élèves sans classe n'en ajoutent pas.
pub fn classes(l: &[EleveAmenageDto]) -> Vec<String> {
    let mut v: Vec<String> = l.iter().filter_map(|e| e.classe.clone()).collect();
    v.sort();
    v.dedup();
    v
}

/// Nombre d'élèves dont une version n'est pas encore lue.
pub fn nombre_a_lire(l: &[EleveAmenageDto]) -> usize {
    l.iter().filter(|e| !e.lu).count()
}

/// Libellé d'état : jamais la couleur seule.
pub fn etat(e: &EleveAmenageDto) -> &'static str {
    if e.lu {
        "Mesures lues"
    } else {
        "À lire"
    }
}

/// Phrase lue par un lecteur d'écran pour une ligne.
pub fn phrase_ligne(e: &EleveAmenageDto) -> String {
    let classe = e
        .classe
        .as_deref()
        .map(|c| format!(", classe {c}"))
        .unwrap_or_default();
    let n = e.mesures.len();
    format!(
        "{}{classe} : {n} mesure{} en vigueur, {}",
        nom_eleve(e),
        if n > 1 { "s" } else { "" },
        etat(e).to_lowercase()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ent_types::inclusion::MesureServieDto;
    use uuid::Uuid;

    fn eleve(
        n: u128,
        prenom: &str,
        nom: &str,
        classe: Option<&str>,
        lu: bool,
        mesures: usize,
    ) -> EleveAmenageDto {
        EleveAmenageDto {
            eleve_id: Uuid::from_u128(n),
            nom: nom.into(),
            prenom: prenom.into(),
            classe: classe.map(String::from),
            mesures: (0..mesures)
                .map(|i| MesureServieDto {
                    code: format!("m{i}"),
                    libelle: format!("Mesure {i}"),
                })
                .collect(),
            lu,
        }
    }

    fn liste() -> Vec<EleveAmenageDto> {
        vec![
            eleve(1, "Zoé", "Évrard", Some("6A"), false, 2),
            eleve(2, "Léa", "Martin", Some("6B"), true, 1),
            eleve(3, "Paul", "Durand", None, false, 1),
        ]
    }

    #[test]
    fn l_ordre_du_serveur_est_conserve() {
        let l = liste();
        let v = filtrer(&l, "", "", false);
        assert_eq!(
            v.iter().map(|e| e.nom.as_str()).collect::<Vec<_>>(),
            vec!["Évrard", "Martin", "Durand"]
        );
    }

    #[test]
    fn recherche_sans_accent_dans_les_deux_sens_du_nom() {
        let l = liste();
        assert_eq!(filtrer(&l, "evrard", "", false).len(), 1);
        assert_eq!(filtrer(&l, "  ZOE ", "", false).len(), 1);
        // « Prénom Nom » comme « Nom Prénom » : recherche par sous-chaîne dans les deux ordres.
        assert_eq!(filtrer(&l, "martin lea", "", false).len(), 1);
        assert_eq!(filtrer(&l, "lea mar", "", false).len(), 1);
        assert_eq!(filtrer(&l, "martin", "", false).len(), 1);
    }

    #[test]
    fn filtres_classe_et_a_lire() {
        let l = liste();
        assert_eq!(filtrer(&l, "", "6B", false).len(), 1);
        assert_eq!(filtrer(&l, "", "", true).len(), 2);
        assert_eq!(filtrer(&l, "", "6A", true).len(), 1);
        assert_eq!(filtrer(&l, "", "6B", true).len(), 0);
        assert_eq!(classes(&l), vec!["6A".to_string(), "6B".to_string()]);
        assert_eq!(nombre_a_lire(&l), 2);
    }

    #[test]
    fn phrase_lue_sans_couleur() {
        let l = liste();
        assert_eq!(
            phrase_ligne(&l[0]),
            "Zoé Évrard, classe 6A : 2 mesures en vigueur, à lire"
        );
        assert_eq!(
            phrase_ligne(&l[2]),
            "Paul Durand : 1 mesure en vigueur, à lire"
        );
        assert_eq!(
            phrase_ligne(&l[1]),
            "Léa Martin, classe 6B : 1 mesure en vigueur, mesures lues"
        );
    }
}
