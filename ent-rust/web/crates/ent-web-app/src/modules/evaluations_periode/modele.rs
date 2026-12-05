//! Logique d'écran pure de la fin de période (sans Leptos ni réseau), testée en natif.
//!
//! Aucune règle métier ici : les droits (direction), les états de la période et de la classe, les publications faites
//! par l'arrêt (R-V9), les bornes d'une réouverture et le contrôle de 3ᵉ sont décidés par le serveur. L'écran dit les
//! états en mots simples, prépare les corps et refuse seulement ce que le serveur refuserait de toute façon. **Les
//! relances sont des faits** (des nombres) : jamais un nom d'élève.

use chrono::{Duration, NaiveDate};
use ent_types::evaluations_v8::{
    ManquesProfesseurDto, RelancerBody, RouvrirBody, MOTIF_REOUVERTURE_MIN, REOUVERTURE_MAX_JOURS,
};
use uuid::Uuid;

pub fn libelle_etat_classe(code: &str) -> String {
    match code {
        "ouverte" => "Notes ouvertes",
        "notes_arretees" => "Notes arrêtées, appréciations ouvertes",
        "appreciations_closes" => "Appréciations closes",
        "conseil_tenu" => "Conseil tenu",
        "close" => "Période close",
        autre => return autre.to_string(),
    }
    .to_string()
}

/// Ton d'un état : `ok`, `info`, `avertissement` ou `neutre`.
pub fn ton_etat_classe(code: &str) -> &'static str {
    match code {
        "ouverte" => "avertissement",
        "notes_arretees" => "info",
        "appreciations_closes" | "conseil_tenu" | "close" => "ok",
        _ => "neutre",
    }
}

/// Le geste d'arrêt des notes n'a de sens que sur une classe encore ouverte (le serveur refuse sinon).
pub fn peut_arreter(etat: &str) -> bool {
    etat == "ouverte"
}

/// La clôture des appréciations n'a de sens qu'une fois les notes arrêtées.
pub fn peut_clore_appreciations(etat: &str) -> bool {
    etat == "notes_arretees"
}

/// Phrase sur les jours restants avant l'arrêt (négatif : passé).
pub fn phrase_jours_avant_arret(jours: Option<i64>) -> String {
    match jours {
        None => "Aucune date d'arrêt fixée".to_string(),
        Some(0) => "L'arrêt des notes est aujourd'hui".to_string(),
        Some(1) => "L'arrêt des notes est demain".to_string(),
        Some(j) if j > 1 => format!("L'arrêt des notes est dans {j} jours"),
        Some(-1) => "La date d'arrêt est passée depuis 1 jour".to_string(),
        Some(j) => format!("La date d'arrêt est passée depuis {} jours", -j),
    }
}

/// Phrase sur ce qui manque à un professeur (des nombres, jamais un élève).
pub fn phrase_manques(m: &ManquesProfesseurDto) -> String {
    let mut v = Vec::new();
    if m.non_publiees > 0 {
        v.push(format!("{} évaluation(s) non publiée(s)", m.non_publiees));
    }
    if m.cases_vides > 0 {
        v.push(format!("{} case(s) vide(s)", m.cases_vides));
    }
    if m.cours_sans_evaluation > 0 {
        v.push(format!("{} cours sans évaluation", m.cours_sans_evaluation));
    }
    if m.appreciations_manquantes > 0 {
        v.push(format!(
            "{} appréciation(s) manquante(s)",
            m.appreciations_manquantes
        ));
    }
    if v.is_empty() {
        "Rien ne manque".to_string()
    } else {
        v.join(" · ")
    }
}

/// Relance : tous les professeurs à qui il manque quelque chose (liste vide, comme le serveur), message prérempli.
pub fn corps_relance(professeurs: Vec<Uuid>) -> RelancerBody {
    RelancerBody {
        professeurs,
        message: None,
    }
}

fn date(brut: &str) -> Result<NaiveDate, &'static str> {
    NaiveDate::parse_from_str(brut.trim(), "%Y-%m-%d").map_err(|_| "Date invalide.")
}

pub fn date_arret(brut: &str) -> Result<NaiveDate, &'static str> {
    if brut.trim().is_empty() {
        return Err("Indiquez la date d'arrêt.");
    }
    date(brut)
}

/// Réouverture : motif écrit (au moins 10 caractères), durée bornée à un mois, état visé ; le serveur juge le reste.
pub fn corps_reouverture(
    classe: Uuid,
    motif: &str,
    jusqu_au: &str,
    vers: &str,
    aujourdhui: NaiveDate,
) -> Result<RouvrirBody, String> {
    let m = motif.trim();
    if m.chars().count() < MOTIF_REOUVERTURE_MIN {
        return Err(format!(
            "Le motif doit faire au moins {MOTIF_REOUVERTURE_MIN} caractères."
        ));
    }
    if jusqu_au.trim().is_empty() {
        return Err("Indiquez le dernier jour de la réouverture.".to_string());
    }
    let fin = date(jusqu_au).map_err(str::to_string)?;
    if fin < aujourdhui {
        return Err("Le dernier jour ne peut pas être passé.".to_string());
    }
    if fin > aujourdhui + Duration::days(REOUVERTURE_MAX_JOURS) {
        return Err(format!(
            "Une réouverture dure {REOUVERTURE_MAX_JOURS} jours au plus."
        ));
    }
    Ok(RouvrirBody {
        classes: vec![classe],
        motif: m.to_string(),
        jusqu_au: fin,
        vers: (!vers.is_empty()).then(|| vers.to_string()),
    })
}

pub const VERS_REOUVERTURE: &[(&str, &str)] = &[
    ("ouverte", "Notes ouvertes (saisie des notes)"),
    ("notes_arretees", "Appréciations seulement"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn d(a: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, j).unwrap()
    }

    #[test]
    fn gestes_selon_etat() {
        assert!(peut_arreter("ouverte"));
        assert!(!peut_arreter("notes_arretees"));
        assert!(peut_clore_appreciations("notes_arretees"));
        assert!(!peut_clore_appreciations("ouverte"));
        assert_eq!(libelle_etat_classe("inconnu"), "inconnu");
    }

    #[test]
    fn jours_avant_arret_en_mots() {
        assert_eq!(phrase_jours_avant_arret(None), "Aucune date d'arrêt fixée");
        assert!(phrase_jours_avant_arret(Some(0)).contains("aujourd'hui"));
        assert!(phrase_jours_avant_arret(Some(1)).contains("demain"));
        assert!(phrase_jours_avant_arret(Some(5)).contains("5 jours"));
        assert!(phrase_jours_avant_arret(Some(-3)).contains("depuis 3 jours"));
    }

    #[test]
    fn manques_en_nombres() {
        let m = ManquesProfesseurDto {
            prof_user_id: Uuid::nil(),
            non_publiees: 2,
            cases_vides: 0,
            cours_sans_evaluation: 1,
            appreciations_manquantes: 0,
            message: String::new(),
            relance_aujourdhui: false,
        };
        assert_eq!(
            phrase_manques(&m),
            "2 évaluation(s) non publiée(s) · 1 cours sans évaluation"
        );
        let rien = ManquesProfesseurDto {
            non_publiees: 0,
            cours_sans_evaluation: 0,
            ..m
        };
        assert_eq!(phrase_manques(&rien), "Rien ne manque");
    }

    #[test]
    fn reouverture_motivee_et_bornee() {
        let c = Uuid::nil();
        let auj = d(2026, 12, 5);
        assert!(corps_reouverture(c, "court", "2026-12-10", "", auj).is_err());
        assert!(corps_reouverture(c, "Erreur de saisie à corriger", "", "", auj).is_err());
        assert!(
            corps_reouverture(c, "Erreur de saisie à corriger", "2026-12-01", "", auj).is_err()
        );
        assert!(
            corps_reouverture(c, "Erreur de saisie à corriger", "2027-03-01", "", auj).is_err()
        );
        let b = corps_reouverture(
            c,
            " Erreur de saisie à corriger ",
            "2026-12-10",
            "ouverte",
            auj,
        )
        .unwrap();
        assert_eq!(b.classes, vec![c]);
        assert_eq!(b.vers.as_deref(), Some("ouverte"));
        assert!(date_arret("").is_err());
        assert!(date_arret("2026-12-20").is_ok());
        assert!(corps_relance(vec![]).professeurs.is_empty());
    }
}
