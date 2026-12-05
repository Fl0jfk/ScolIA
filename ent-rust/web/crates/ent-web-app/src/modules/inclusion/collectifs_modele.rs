//! Logique d'écran pure des dispositifs collectifs (ULIS, UPE2A, SEGPA) : sans Leptos ni réseau. Le serveur reste
//! l'autorité (un dispositif de chaque nature par élève, sortie avant fermeture, bilans et positionnements en ajout
//! seul) ; l'écran contrôle les saisies comme lui. Un positionnement ne porte **ni nationalité ni pays d'origine**.

use chrono::NaiveDate;
use ent_types::inclusion::{
    CollectifDto, EcheanceUpe2aDto, MembreCollectifDto, NiveauCompetenceDto,
    NouveauBilanCollectifDto, NouveauCollectifDto, NouveauPositionnementDto, NouvelleInclusionDto,
    COMPETENCES_UPE2A, LIBELLE_COLLECTIF_MAX, MATIERE_INCLUSION_MAX, NATURES_COLLECTIF,
    NIVEAUX_CECRL, PERIODE_BILAN_MAX, TEXTE_BILAN_COLLECTIF_MAX,
};
use uuid::Uuid;

pub fn libelle_nature(c: &str) -> &'static str {
    match c {
        "ulis" => "ULIS (unité localisée pour l'inclusion scolaire)",
        "upe2a" => "UPE2A (élèves allophones nouvellement arrivés)",
        "segpa" => "SEGPA (section d'enseignement général et professionnel adapté)",
        _ => "Dispositif",
    }
}

pub fn natures() -> Vec<(String, String)> {
    NATURES_COLLECTIF
        .iter()
        .map(|c| (c.to_string(), libelle_nature(c).to_string()))
        .collect()
}

pub fn libelle_competence(c: &str) -> &'static str {
    match c {
        "comprehension_orale" => "Compréhension de l'oral",
        "expression_orale" => "Expression orale",
        "comprehension_ecrite" => "Compréhension de l'écrit",
        "expression_ecrite" => "Expression écrite",
        _ => "Compétence",
    }
}

pub fn libelle_niveau(c: &str) -> &'static str {
    match c {
        "pre_a1" => "Avant A1",
        "a1" => "A1",
        "a2" => "A2",
        "b1" => "B1",
        "b2" => "B2",
        "c1" => "C1",
        _ => "Niveau",
    }
}

pub fn competences() -> Vec<&'static str> {
    COMPETENCES_UPE2A.to_vec()
}

pub fn niveaux() -> Vec<(String, String)> {
    NIVEAUX_CECRL
        .iter()
        .map(|c| (c.to_string(), libelle_niveau(c).to_string()))
        .collect()
}

pub fn est_ferme(c: &CollectifDto) -> bool {
    c.ferme_le.is_some()
}

/// Un membre a quitté le dispositif dès qu'il a une date de fin.
pub fn est_sorti(m: &MembreCollectifDto) -> bool {
    m.au.is_some()
}

/// Libellé du dispositif : trim, 1 à 120 points de code. Création : nature de la liste fermée.
pub fn verifier_collectif(
    nature: &str,
    libelle: &str,
    coordonnateur: Option<Uuid>,
) -> Result<NouveauCollectifDto, Vec<(&'static str, String)>> {
    let mut e = Vec::new();
    if !NATURES_COLLECTIF.contains(&nature) {
        e.push(("nature", "Choisissez la nature du dispositif.".to_string()));
    }
    let l = libelle.trim();
    if l.is_empty() || l.chars().count() > LIBELLE_COLLECTIF_MAX {
        e.push((
            "libelle",
            format!("Le libellé compte de 1 à {LIBELLE_COLLECTIF_MAX} caractères."),
        ));
    }
    if !e.is_empty() {
        return Err(e);
    }
    Ok(NouveauCollectifDto {
        nature: nature.to_string(),
        libelle: l.to_string(),
        coordonnateur_agent_id: coordonnateur,
    })
}

/// Matière d'inclusion : trim, 1 à 80 points de code ; classe d'accueil facultative (texte vide = aucune), qui doit
/// être un identifiant valide (le serveur contrôle qu'elle existe et que l'année n'est pas clôturée).
pub fn verifier_inclusion(matiere: &str, classe: &str) -> Result<NouvelleInclusionDto, String> {
    let m = matiere.trim();
    if m.is_empty() || m.chars().count() > MATIERE_INCLUSION_MAX {
        return Err(format!(
            "La matière compte de 1 à {MATIERE_INCLUSION_MAX} caractères."
        ));
    }
    let classe = classe.trim();
    let classe_accueil_id = if classe.is_empty() {
        None
    } else {
        Some(classe.parse::<uuid::Uuid>().map_err(|_| {
            "Classe d'accueil invalide : choisissez-en une dans la liste.".to_string()
        })?)
    };
    Ok(NouvelleInclusionDto {
        matiere: m.to_string(),
        classe_accueil_id,
    })
}

/// Bilan de période : période 1 à 40 points de code, texte 1 à 4000 (trim des deux).
pub fn verifier_bilan(
    periode: &str,
    texte: &str,
) -> Result<NouveauBilanCollectifDto, (Option<String>, Option<String>)> {
    let p = periode.trim();
    let t = texte.trim();
    let e_p = (p.is_empty() || p.chars().count() > PERIODE_BILAN_MAX).then(|| {
        format!("La période compte de 1 à {PERIODE_BILAN_MAX} caractères (ex. « Trimestre 1 »).")
    });
    let n = t.chars().count();
    let e_t = if n == 0 {
        Some("Le texte est vide.".to_string())
    } else if n > TEXTE_BILAN_COLLECTIF_MAX {
        Some(format!(
            "Le bilan tient en {TEXTE_BILAN_COLLECTIF_MAX} caractères au plus ({n} saisis)."
        ))
    } else {
        None
    };
    match (e_p, e_t) {
        (None, None) => Ok(NouveauBilanCollectifDto {
            periode: p.to_string(),
            texte: t.to_string(),
        }),
        (a, b) => Err((a, b)),
    }
}

/// Bilan de sortie facultatif : vide = aucun ; sinon 4000 points de code au plus.
pub fn verifier_bilan_sortie(texte: &str) -> Result<Option<String>, String> {
    let t = texte.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if t.chars().count() > TEXTE_BILAN_COLLECTIF_MAX {
        return Err(format!(
            "Le bilan tient en {TEXTE_BILAN_COLLECTIF_MAX} caractères au plus."
        ));
    }
    Ok(Some(t.to_string()))
}

/// Langue de scolarisation antérieure : code de 2 ou 3 lettres (le serveur passe en minuscules après trim).
/// Un nom de pays ou de nationalité n'a pas la forme d'un code et est refusé.
pub fn lire_langue(saisie: &str) -> Result<String, String> {
    let l = saisie.trim().to_lowercase();
    if (2..=3).contains(&l.len()) && l.chars().all(|c| c.is_ascii_lowercase()) {
        Ok(l)
    } else {
        Err(
            "Indiquez la langue par son code (fr, ar, uk…), jamais un pays ni une nationalité."
                .to_string(),
        )
    }
}

/// Positionnement : date au plus aujourd'hui, langue, 1 à 4 niveaux distincts (`choix` : niveau par compétence).
pub fn verifier_positionnement(
    le: &str,
    langue: &str,
    choix: &[(&str, String)],
    aujourd_hui: NaiveDate,
) -> Result<NouveauPositionnementDto, Vec<(&'static str, String)>> {
    let mut e = Vec::new();
    let jour = match NaiveDate::parse_from_str(le.trim(), "%Y-%m-%d") {
        Ok(d) if d > aujourd_hui => {
            e.push((
                "le",
                "Le positionnement ne peut pas être daté du futur.".to_string(),
            ));
            None
        }
        Ok(d) => Some(d),
        Err(_) => {
            e.push(("le", "Écrivez la date ainsi : 2027-03-31.".to_string()));
            None
        }
    };
    let langue = match lire_langue(langue) {
        Ok(l) => Some(l),
        Err(m) => {
            e.push(("langue", m));
            None
        }
    };
    let niveaux: Vec<NiveauCompetenceDto> = choix
        .iter()
        .filter(|(_, n)| !n.is_empty())
        .map(|(c, n)| NiveauCompetenceDto {
            competence: c.to_string(),
            niveau: n.clone(),
        })
        .collect();
    if niveaux.is_empty() {
        e.push((
            "niveaux",
            "Indiquez le niveau d'au moins une compétence.".to_string(),
        ));
    }
    match (jour, langue, e.is_empty()) {
        (Some(le), Some(langue_scolarisation), true) => Ok(NouveauPositionnementDto {
            le,
            langue_scolarisation,
            niveaux,
        }),
        _ => Err(e),
    }
}

/// Phrase d'échéance UPE2A : « dans 12 jours », « dépassée de 3 jours ».
pub fn phrase_echeance(e: &EcheanceUpe2aDto) -> String {
    let nom = format!("{} {}", e.prenom.trim(), e.nom.trim());
    let quand = match e.jours_restants {
        0 => "aujourd'hui".to_string(),
        1 => "demain".to_string(),
        n if n > 1 => format!("dans {n} jours"),
        -1 => "dépassée d'un jour".to_string(),
        n => format!("dépassée de {} jours", -n),
    };
    format!(
        "{nom} : durée d'accueil d'un an atteinte {quand} ({})",
        e.echeance.format("%d/%m/%Y")
    )
}

/// Délai d'alerte : 0 à 366 jours.
pub fn lire_jours(saisie: &str) -> Result<i64, String> {
    match saisie.trim().parse::<i64>() {
        Ok(n) if (0..=366).contains(&n) => Ok(n),
        _ => Err("Indiquez un nombre de jours de 0 à 366.".to_string()),
    }
}

/// Membres présents d'abord, puis sortis ; ordre du serveur conservé dans chaque groupe.
pub fn trier_membres(mut l: Vec<MembreCollectifDto>) -> Vec<MembreCollectifDto> {
    l.sort_by_key(est_sorti);
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use ent_types::inclusion::InclusionCollectifDto;

    fn jour(m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, m, j).unwrap()
    }

    fn membre(au: Option<NaiveDate>) -> MembreCollectifDto {
        MembreCollectifDto {
            id: Uuid::from_u128(1),
            eleve_id: Uuid::from_u128(2),
            nom: "Martin".into(),
            prenom: "Léa".into(),
            du: jour(1, 5),
            au,
            inclusions: vec![InclusionCollectifDto {
                id: Uuid::from_u128(3),
                matiere: "EPS".into(),
                du: jour(1, 6),
                au: None,
            }],
        }
    }

    #[test]
    fn listes_fermees() {
        assert_eq!(natures().len(), 3);
        assert_eq!(niveaux().len(), 6);
        assert!(natures().iter().all(|(_, l)| l != "Dispositif"));
        assert!(competences()
            .iter()
            .all(|c| libelle_competence(c) != "Compétence"));
        assert!(niveaux().iter().all(|(_, l)| l != "Niveau"));
    }

    #[test]
    fn creation_de_dispositif() {
        let ok = verifier_collectif("ulis", "  ULIS collège ", None).unwrap();
        assert_eq!(ok.libelle, "ULIS collège");
        let e = verifier_collectif("xx", " ", None).unwrap_err();
        assert_eq!(
            e.iter().map(|(c, _)| *c).collect::<Vec<_>>(),
            vec!["nature", "libelle"]
        );
        assert!(verifier_collectif("segpa", &"é".repeat(121), None).is_err());
    }

    #[test]
    fn inclusion_et_bilans() {
        assert_eq!(verifier_inclusion(" EPS ", "").unwrap().matiere, "EPS");
        assert!(verifier_inclusion(" EPS ", "")
            .unwrap()
            .classe_accueil_id
            .is_none());
        assert!(verifier_inclusion(" ", "").is_err());
        assert!(verifier_inclusion(&"m".repeat(81), "").is_err());
        let c = uuid::Uuid::from_u128(5);
        assert_eq!(
            verifier_inclusion("EPS", &format!(" {c} "))
                .unwrap()
                .classe_accueil_id,
            Some(c)
        );
        assert!(verifier_inclusion("EPS", "pas-un-id").is_err());
        assert!(verifier_bilan("Trimestre 1", "Bonne progression").is_ok());
        let (p, t) = verifier_bilan(&"p".repeat(41), "  ").unwrap_err();
        assert!(p.is_some() && t.as_deref() == Some("Le texte est vide."));
        assert!(verifier_bilan("T1", &"😀".repeat(4001)).is_err());
        assert_eq!(verifier_bilan_sortie("  "), Ok(None));
        assert_eq!(verifier_bilan_sortie(" fin "), Ok(Some("fin".into())));
        assert!(verifier_bilan_sortie(&"a".repeat(4001)).is_err());
    }

    #[test]
    fn langue_jamais_un_pays() {
        assert_eq!(lire_langue(" UK "), Ok("uk".into()));
        assert_eq!(lire_langue("ara"), Ok("ara".into()));
        assert!(lire_langue("Ukraine").is_err());
        assert!(lire_langue("f").is_err());
        assert!(lire_langue("f1").is_err());
        assert!(lire_langue("").is_err());
    }

    #[test]
    fn positionnement() {
        let auj = jour(3, 1);
        let choix = vec![
            ("comprehension_orale", "a1".to_string()),
            ("expression_orale", String::new()),
            ("expression_ecrite", "a2".to_string()),
        ];
        let ok = verifier_positionnement("2027-02-20", "uk", &choix, auj).unwrap();
        assert_eq!(ok.niveaux.len(), 2);
        assert_eq!(ok.langue_scolarisation, "uk");
        let e = verifier_positionnement(
            "2027-03-02",
            "Ukraine",
            &[("expression_orale", String::new())],
            auj,
        )
        .unwrap_err();
        assert_eq!(
            e.iter().map(|(c, _)| *c).collect::<Vec<_>>(),
            vec!["le", "langue", "niveaux"]
        );
        assert!(verifier_positionnement("x", "uk", &choix, auj).is_err());
    }

    #[test]
    fn echeances_et_tri() {
        let mut e = EcheanceUpe2aDto {
            membre_id: Uuid::from_u128(1),
            eleve_id: Uuid::from_u128(2),
            nom: "Martin".into(),
            prenom: "Léa".into(),
            du: jour(1, 5),
            echeance: jour(12, 5),
            jours_restants: 12,
        };
        assert!(phrase_echeance(&e).contains("dans 12 jours"));
        e.jours_restants = -3;
        assert!(phrase_echeance(&e).contains("dépassée de 3 jours"));
        e.jours_restants = 0;
        assert!(phrase_echeance(&e).contains("aujourd'hui"));
        assert_eq!(lire_jours(" 60 "), Ok(60));
        assert!(lire_jours("367").is_err());
        assert!(lire_jours("-1").is_err());
        assert!(lire_jours("abc").is_err());
        let l = trier_membres(vec![membre(Some(jour(2, 1))), membre(None)]);
        assert!(!est_sorti(&l[0]) && est_sorti(&l[1]));
    }
}
