//! Logique d'écran pure du tutorat (sans Leptos ni réseau). Le serveur reste l'autorité (qui désigne, accord des
//! deux familles pour un pair, pas d'auto-tutorat, ajout seul des rencontres) ; l'écran contrôle les saisies comme
//! lui et n'offre que les gestes plausibles. Une rencontre est un fait daté, jamais un jugement sur l'élève.

use chrono::NaiveDate;
use ent_types::inclusion::{
    DesignerTuteurDto, MonTutoratDto, NouvelleRencontreDto, TutoratDto, NOTE_RENCONTRE_MAX,
    OBJECTIF_TUTORAT_MAX,
};
use uuid::Uuid;

pub fn libelle_nature(c: &str) -> &'static str {
    match c {
        "adulte" => "Tuteur adulte",
        "pair" => "Tuteur élève (pair)",
        _ => "Tutorat",
    }
}

/// Un tutorat est clos dès qu'il a une date de fin.
pub fn est_clos(t: &TutoratDto) -> bool {
    t.au.is_some()
}

/// Gestes de la gestion : noter une rencontre et clore tant que le tutorat est ouvert. Un tuteur pair n'écrit pas
/// (le serveur le refuse) mais la gestion peut noter pour lui : on propose le geste pour tous les tutorats ouverts.
pub fn peut_noter(t: &TutoratDto) -> bool {
    !est_clos(t)
}

/// Objectif : trim, 1 à 300 points de code. Le refus d'un diagnostic est jugé par le serveur.
pub fn lire_objectif(saisie: &str) -> Result<String, String> {
    let s = saisie.trim();
    if s.is_empty() {
        return Err("Décrivez ce que le tutorat vise.".into());
    }
    if s.chars().count() > OBJECTIF_TUTORAT_MAX {
        return Err(format!(
            "L'objectif tient en {OBJECTIF_TUTORAT_MAX} caractères au plus."
        ));
    }
    Ok(s.to_string())
}

/// Note facultative : trim, 300 points de code au plus ; vide = aucune.
pub fn lire_note(saisie: &str) -> Result<Option<String>, String> {
    let s = saisie.trim();
    if s.is_empty() {
        return Ok(None);
    }
    if s.chars().count() > NOTE_RENCONTRE_MAX {
        return Err(format!(
            "La note tient en {NOTE_RENCONTRE_MAX} caractères au plus."
        ));
    }
    Ok(Some(s.to_string()))
}

/// Jour de la rencontre : « AAAA-MM-JJ », pas dans le futur, pas avant le début du tutorat (le serveur revérifie).
pub fn lire_rencontre(
    saisie: &str,
    note: &str,
    debut: NaiveDate,
    aujourd_hui: NaiveDate,
) -> Result<NouvelleRencontreDto, (Option<String>, Option<String>)> {
    let jour = match NaiveDate::parse_from_str(saisie.trim(), "%Y-%m-%d") {
        Ok(d) if d < debut => Err(format!(
            "La rencontre a eu lieu à partir du {}.",
            debut.format("%d/%m/%Y")
        )),
        Ok(d) if d > aujourd_hui => {
            Err("La rencontre a eu lieu au plus tard aujourd'hui.".to_string())
        }
        Ok(d) => Ok(d),
        Err(_) => Err("Écrivez la date ainsi : 2027-03-31.".to_string()),
    };
    let note = lire_note(note);
    match (jour, note) {
        (Ok(le), Ok(note)) => Ok(NouvelleRencontreDto { le, note }),
        (j, n) => Err((j.err(), n.err())),
    }
}

/// Désignation d'un tuteur adulte (agent avec compte).
pub fn designer_adulte(
    eleve: Uuid,
    agent: Uuid,
    objectif: &str,
) -> Result<DesignerTuteurDto, String> {
    Ok(DesignerTuteurDto {
        eleve_id: eleve,
        agent_id: Some(agent),
        eleve_pair_id: None,
        accord_famille_eleve: false,
        accord_famille_pair: false,
        objectif: lire_objectif(objectif)?,
    })
}

/// Désignation d'un tuteur pair : accord attesté des **deux** familles, élèves distincts.
pub fn designer_pair(
    eleve: Uuid,
    pair: Uuid,
    accord_eleve: bool,
    accord_pair: bool,
    objectif: &str,
) -> Result<DesignerTuteurDto, String> {
    if eleve == pair {
        return Err("Un élève ne se tutore pas lui-même.".into());
    }
    if !(accord_eleve && accord_pair) {
        return Err("Un tuteur pair exige l'accord des familles des deux élèves.".into());
    }
    Ok(DesignerTuteurDto {
        eleve_id: eleve,
        agent_id: None,
        eleve_pair_id: Some(pair),
        accord_famille_eleve: true,
        accord_famille_pair: true,
        objectif: lire_objectif(objectif)?,
    })
}

/// Phrase de suivi : « 3 rencontres, la dernière le 12/03/2027 » ou « Aucune rencontre notée ».
pub fn phrase_suivi(rencontres: i64, derniere: Option<NaiveDate>) -> String {
    match (rencontres, derniere) {
        (0, _) => "Aucune rencontre notée.".to_string(),
        (1, Some(d)) => format!("1 rencontre, le {}.", d.format("%d/%m/%Y")),
        (n, Some(d)) => format!("{n} rencontres, la dernière le {}.", d.format("%d/%m/%Y")),
        (n, None) => format!("{n} rencontre(s)."),
    }
}

/// Phrase de la famille : nature, objectif, dates ; jamais l'identité d'un pair.
pub fn phrase_famille(t: &MonTutoratDto) -> String {
    let fin =
        t.au.map(|d| format!(" jusqu'au {}", d.format("%d/%m/%Y")))
            .unwrap_or_default();
    format!(
        "{} depuis le {}{fin}",
        libelle_nature(&t.nature),
        t.du.format("%d/%m/%Y")
    )
}

/// Ouverts d'abord, puis clos ; ordre du serveur conservé dans chaque groupe.
pub fn trier(mut l: Vec<TutoratDto>) -> Vec<TutoratDto> {
    l.sort_by_key(est_clos);
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jour(m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, m, j).unwrap()
    }

    fn tutorat(au: Option<NaiveDate>) -> TutoratDto {
        TutoratDto {
            id: Uuid::from_u128(1),
            eleve_id: Uuid::from_u128(2),
            nature: "adulte".into(),
            tuteur_agent_id: Some(Uuid::from_u128(3)),
            tuteur_eleve_id: None,
            objectif: "Aider à s'organiser".into(),
            du: jour(1, 10),
            au,
            rencontres: 0,
            derniere_rencontre: None,
        }
    }

    #[test]
    fn objectif_et_note_en_points_de_code() {
        assert!(lire_objectif("  ").is_err());
        assert_eq!(lire_objectif(" Organiser ").unwrap(), "Organiser");
        assert!(lire_objectif(&"😀".repeat(300)).is_ok());
        assert!(lire_objectif(&"😀".repeat(301)).is_err());
        assert_eq!(lire_note(" "), Ok(None));
        assert!(lire_note(&"a".repeat(301)).is_err());
    }

    #[test]
    fn rencontre_dans_la_fenetre_du_tutorat() {
        let ok = lire_rencontre(
            "2027-02-01",
            " point sur les devoirs ",
            jour(1, 10),
            jour(3, 1),
        )
        .unwrap();
        assert_eq!(ok.note.as_deref(), Some("point sur les devoirs"));
        assert!(lire_rencontre("2027-01-09", "", jour(1, 10), jour(3, 1)).is_err());
        assert!(lire_rencontre("2027-03-02", "", jour(1, 10), jour(3, 1)).is_err());
        let (j, n) = lire_rencontre("x", &"a".repeat(301), jour(1, 10), jour(3, 1)).unwrap_err();
        assert!(j.is_some() && n.is_some());
        assert!(lire_rencontre("2027-03-01", "", jour(1, 10), jour(3, 1)).is_ok());
    }

    #[test]
    fn designation_adulte_et_pair() {
        let (e, a) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let d = designer_adulte(e, a, "Organiser").unwrap();
        assert!(d.agent_id.is_some() && d.eleve_pair_id.is_none() && !d.accord_famille_eleve);
        assert!(designer_adulte(e, a, " ").is_err());
        assert!(designer_pair(e, e, true, true, "x").is_err());
        assert!(designer_pair(e, a, true, false, "x").is_err());
        assert!(designer_pair(e, a, false, true, "x").is_err());
        let p = designer_pair(e, a, true, true, "Entraide en maths").unwrap();
        assert!(p.agent_id.is_none() && p.accord_famille_eleve && p.accord_famille_pair);
    }

    #[test]
    fn suivi_famille_et_tri() {
        assert_eq!(phrase_suivi(0, None), "Aucune rencontre notée.");
        assert_eq!(
            phrase_suivi(1, Some(jour(3, 12))),
            "1 rencontre, le 12/03/2027."
        );
        assert_eq!(
            phrase_suivi(3, Some(jour(3, 12))),
            "3 rencontres, la dernière le 12/03/2027."
        );
        let t = MonTutoratDto {
            nature: "pair".into(),
            objectif: "x".into(),
            du: jour(1, 10),
            au: Some(jour(6, 1)),
            rencontres: vec![],
        };
        assert_eq!(
            phrase_famille(&t),
            "Tuteur élève (pair) depuis le 10/01/2027 jusqu'au 01/06/2027"
        );
        let l = trier(vec![tutorat(Some(jour(2, 1))), tutorat(None)]);
        assert!(!est_clos(&l[0]) && est_clos(&l[1]));
        assert!(peut_noter(&l[0]) && !peut_noter(&l[1]));
        assert_eq!(libelle_nature("pair"), "Tuteur élève (pair)");
    }
}
