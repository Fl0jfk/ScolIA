//! Logique d'écran pure de « Mes convocations » (sans Leptos ni réseau). Le serveur décide ce que je vois (famille et
//! élève relus à chaque lecture) et joint le modèle traduit ; l'écran met en forme.

use ent_types::inclusion::{DecisionReunionDto, MaConvocationDto};

pub fn libelle_nature(c: &str) -> &'static str {
    match c {
        "equipe_educative" => "Équipe éducative",
        "ess" => "Équipe de suivi de la scolarisation (ESS)",
        "suivi" => "Réunion de suivi",
        "bilan" => "Réunion de bilan",
        _ => "Réunion",
    }
}

pub fn libelle_statut(c: &str) -> &'static str {
    match c {
        "planifiee" => "Prévue",
        "tenue" => "Tenue",
        "annulee" => "Annulée",
        _ => "Statut inconnu",
    }
}

pub fn libelle_qualite(c: &str) -> &'static str {
    match c {
        "famille" => "Vous êtes convoqué comme responsable de l'élève",
        "eleve" => "Vous êtes convoqué comme élève",
        "enseignant_referent" => "Convoqué comme enseignant référent",
        "professeur" => "Convoqué comme professeur",
        "aesh" => "Convoqué comme AESH",
        "cpe" => "Convoqué comme CPE",
        "infirmiere" => "Convoquée comme infirmière",
        "psychologue" => "Convoqué comme psychologue",
        "direction" => "Convoqué comme direction",
        _ => "Convoqué",
    }
}

pub fn libelle_decision(d: &DecisionReunionDto) -> String {
    let base = match d.decision.as_str() {
        "mesure_ajoutee" => "Mesure ajoutée",
        "mesure_retiree" => "Mesure retirée",
        "demande_mdph" => "Demande à la MDPH",
        "orientation" => "Orientation",
        _ => "Autre décision",
    };
    match d.mesure_libelle.as_deref().filter(|l| !l.trim().is_empty()) {
        Some(m) => format!("{base} : {m}"),
        None => base.to_string(),
    }
}

/// « 08:00 » (ou rien) à partir de « 08:00:00 ».
pub fn heure(c: &MaConvocationDto) -> Option<String> {
    c.heure
        .as_deref()
        .map(|h| h.get(..5).unwrap_or(h).to_string())
}

/// Convocations à venir (prévues) d'abord par date croissante, puis les autres par date décroissante : on voit ce
/// qui arrive avant ce qui est passé.
pub fn ordonner(l: &[MaConvocationDto]) -> Vec<&MaConvocationDto> {
    let mut v: Vec<&MaConvocationDto> = l.iter().collect();
    v.sort_by(|a, b| {
        let (pa, pb) = (a.statut == "planifiee", b.statut == "planifiee");
        pb.cmp(&pa).then_with(|| {
            if pa {
                a.jour.cmp(&b.jour)
            } else {
                b.jour.cmp(&a.jour)
            }
        })
    });
    v
}

/// Langue demandée acceptée par le serveur : 2 ou 3 lettres ASCII minuscules, sans trim ni casse. `""` = aucune.
pub fn langue_demandee(saisie: &str) -> Result<Option<String>, String> {
    let s = saisie.trim();
    if s.is_empty() {
        return Ok(None);
    }
    if (2..=3).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase()) {
        Ok(Some(s.to_string()))
    } else {
        Err("Le code de langue a 2 ou 3 lettres minuscules, par exemple ar ou uk.".into())
    }
}

/// Phrase lue par un lecteur d'écran pour une convocation.
pub fn phrase(c: &MaConvocationDto) -> String {
    let h = heure(c).map(|h| format!(" à {h}")).unwrap_or_default();
    format!(
        "{} pour {} {}, le {}{h} : {}",
        libelle_nature(&c.nature),
        c.prenom.trim(),
        c.nom.trim(),
        c.jour.format("%d/%m/%Y"),
        libelle_statut(&c.statut).to_lowercase()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use uuid::Uuid;

    fn conv(jour: (i32, u32, u32), statut: &str) -> MaConvocationDto {
        MaConvocationDto {
            reunion_id: Uuid::from_u128(1),
            eleve_id: Uuid::from_u128(2),
            nom: "Martin".into(),
            prenom: "Léa".into(),
            nature: "ess".into(),
            jour: NaiveDate::from_ymd_opt(jour.0, jour.1, jour.2).unwrap(),
            heure: Some("09:30:00".into()),
            lieu: None,
            statut: statut.into(),
            qualite: "famille".into(),
            releve: None,
            modele_traduit: None,
        }
    }

    #[test]
    fn a_venir_d_abord_puis_passees_recentes_d_abord() {
        let l = vec![
            conv((2026, 10, 1), "tenue"),
            conv((2026, 12, 20), "planifiee"),
            conv((2026, 12, 10), "planifiee"),
            conv((2026, 11, 1), "annulee"),
        ];
        let v: Vec<NaiveDate> = ordonner(&l).into_iter().map(|c| c.jour).collect();
        assert_eq!(
            v,
            vec![
                NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
                NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
                NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
                NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
            ]
        );
    }

    #[test]
    fn langue_comme_le_serveur() {
        assert_eq!(langue_demandee("  "), Ok(None));
        assert_eq!(langue_demandee("ar"), Ok(Some("ar".into())));
        assert!(langue_demandee("AR").is_err());
        assert!(langue_demandee("a").is_err());
        assert!(langue_demandee("arab").is_err());
        assert!(langue_demandee("a1").is_err());
    }

    #[test]
    fn phrase_et_heure_sans_secondes() {
        let c = conv((2026, 12, 10), "planifiee");
        assert_eq!(heure(&c).as_deref(), Some("09:30"));
        assert_eq!(
            phrase(&c),
            "Équipe de suivi de la scolarisation (ESS) pour Léa Martin, le 10/12/2026 à 09:30 : prévue"
        );
    }

    #[test]
    fn decision_avec_ou_sans_mesure() {
        let d = |m: Option<&str>| DecisionReunionDto {
            decision: "mesure_ajoutee".into(),
            mesure_code: None,
            mesure_libelle: m.map(String::from),
        };
        assert_eq!(
            libelle_decision(&d(Some("Tiers temps"))),
            "Mesure ajoutée : Tiers temps"
        );
        assert_eq!(libelle_decision(&d(None)), "Mesure ajoutée");
    }

    #[test]
    fn json_serveur_sans_champs_facultatifs() {
        let j = r#"{"reunion_id":"00000000-0000-0000-0000-000000000001","eleve_id":"00000000-0000-0000-0000-000000000002",
            "nom":"M","prenom":"L","nature":"bilan","jour":"2026-12-10","heure":null,"lieu":null,"statut":"tenue","qualite":"eleve"}"#;
        let c: MaConvocationDto = serde_json::from_str(j).unwrap();
        assert!(c.modele_traduit.is_none() && c.releve.is_none());
        assert_eq!(
            libelle_qualite(&c.qualite),
            "Vous êtes convoqué comme élève"
        );
    }
}
