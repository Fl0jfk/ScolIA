//! Logique d'écran pure du pilotage de l'inclusion (sans Leptos ni réseau) : libellés, regroupements et phrases des
//! trois lectures (cycle, statistiques anonymes, conformité d'un élève). Aucun calcul de droit ni de statistique :
//! le serveur compte, masque les petites cellules et juge ; l'écran affiche et n'invente aucun total.

use ent_types::inclusion::{
    CelluleStatDto, ConformiteDossierDto, TableauCycleDto, SEUIL_MASQUAGE_STATS,
};

use super::accompagnes_modele::libelle_type;
use super::dossiers_modele::{libelle_etape, libelle_piste};

/// Rubriques des statistiques dans l'ordre d'affichage : (code, titre).
pub const RUBRIQUES: [(&str, &str); 4] = [
    ("dossiers_ouverts", "Élèves avec un dossier ouvert"),
    ("en_vigueur", "Élèves avec un dossier en vigueur"),
    ("mesures_diffusees", "Élèves par mesure diffusée"),
    ("accompagnements", "Élèves accompagnés"),
];

/// Libellé d'une clé de statistique : piste, type d'accompagnement ou mesure (libellé du catalogue si connu).
pub fn libelle_cle(rubrique: &str, cle: &str, catalogue: &[(String, String)]) -> String {
    match rubrique {
        "dossiers_ouverts" | "en_vigueur" => libelle_piste(cle).to_string(),
        "accompagnements" => libelle_type(cle).to_string(),
        "mesures_diffusees" => catalogue
            .iter()
            .find(|(c, _)| c == cle)
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| cle.to_string()),
        _ => cle.to_string(),
    }
}

/// Un nombre masqué n'est jamais affiché comme un zéro ni deviné.
pub fn libelle_nombre(n: Option<i64>) -> String {
    match n {
        Some(n) => n.to_string(),
        None => format!("moins de {SEUIL_MASQUAGE_STATS}"),
    }
}

/// Cellules d'une rubrique, dans l'ordre du serveur.
pub fn cellules<'a>(l: &'a [CelluleStatDto], rubrique: &str) -> Vec<&'a CelluleStatDto> {
    l.iter().filter(|c| c.rubrique == rubrique).collect()
}

/// Rubriques connues qui ont au moins une cellule (une rubrique vide n'est pas affichée) ; les rubriques inconnues
/// d'un serveur plus récent sont ignorées plutôt que montrées sans titre.
pub fn rubriques_presentes(l: &[CelluleStatDto]) -> Vec<(&'static str, &'static str)> {
    RUBRIQUES
        .iter()
        .filter(|(c, _)| l.iter().any(|x| x.rubrique == *c))
        .copied()
        .collect()
}

/// Un indicateur du tableau du cycle : libellé, valeur, et s'il demande une action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Indicateur {
    pub libelle: &'static str,
    pub valeur: i64,
    pub a_traiter: bool,
}

pub fn indicateurs(c: &TableauCycleDto) -> Vec<Indicateur> {
    let i = |libelle, valeur: i64, a_traiter| Indicateur {
        libelle,
        valeur,
        a_traiter: a_traiter && valeur > 0,
    };
    vec![
        i("Versions à signer", c.versions_a_signer, true),
        i("Besoins signalés en attente", c.besoins_en_attente, true),
        i("Signalements ouverts", c.signalements_ouverts, true),
        i(
            "Mesures non lues par les professeurs",
            c.mesures_non_lues,
            true,
        ),
        i("Mesures à relancer", c.mesures_a_relancer, true),
        i(
            "Réunions tenues à clore (relevé non diffusé)",
            c.reunions_a_clore,
            true,
        ),
        i(
            "Réunions dans les 30 prochains jours",
            c.reunions_a_venir_30j,
            false,
        ),
        i(
            "Accompagnements en cours",
            c.accompagnements_en_cours,
            false,
        ),
        i(
            "Accompagnements sans plage horaire",
            c.accompagnements_sans_plage,
            true,
        ),
    ]
}

/// Heures et minutes : « 12 h 30 » ; les minutes notifiées et planifiées sont des cumuls de la semaine type.
pub fn libelle_minutes(m: i64) -> String {
    let m = m.max(0);
    format!("{} h {:02}", m / 60, m % 60)
}

/// Phrase sur le volume notifié et planifié (jamais un « manque » déduit : deux chiffres, une différence).
pub fn phrase_minutes(c: &TableauCycleDto) -> String {
    let ecart = c.minutes_notifiees - c.minutes_planifiees;
    let fin = match ecart {
        0 => "Le volume planifié correspond au volume notifié.".to_string(),
        e if e > 0 => format!("Il reste {} à planifier.", libelle_minutes(e)),
        e => format!("{} planifiées de plus que notifiées.", libelle_minutes(-e)),
    };
    format!(
        "Volume notifié : {} ; volume planifié : {}. {fin}",
        libelle_minutes(c.minutes_notifiees),
        libelle_minutes(c.minutes_planifiees)
    )
}

/// Dossiers par piste et étape, regroupés par piste (ordre du serveur conservé) : (piste, [(étape, nombre)]).
pub fn dossiers_par_piste(c: &TableauCycleDto) -> Vec<(String, Vec<(String, i64)>)> {
    let mut v: Vec<(String, Vec<(String, i64)>)> = Vec::new();
    for x in &c.dossiers {
        match v.iter_mut().find(|(p, _)| *p == x.piste) {
            Some((_, e)) => e.push((x.etape.clone(), x.nombre)),
            None => v.push((x.piste.clone(), vec![(x.etape.clone(), x.nombre)])),
        }
    }
    v
}

pub fn phrase_etape(piste: &str, etape: &str, n: i64) -> String {
    format!("{} : {} — {n}", libelle_piste(piste), libelle_etape(etape))
}

pub fn libelle_partie(p: &str) -> &'static str {
    match p {
        "chef" => "Chef d'établissement",
        "titulaire" => "Titulaire de l'autorité parentale",
        "eleve" => "Élève",
        _ => "Partie",
    }
}

/// Signatures d'un dossier : « Chef d'établissement, Titulaire de l'autorité parentale (2) » (une entrée par signature).
pub fn phrase_signatures(d: &ConformiteDossierDto) -> String {
    if d.signatures.is_empty() {
        return "Aucune signature".to_string();
    }
    let mut groupes: Vec<(&str, usize)> = Vec::new();
    for s in &d.signatures {
        match groupes.iter_mut().find(|(p, _)| p == s) {
            Some((_, n)) => *n += 1,
            None => groupes.push((s.as_str(), 1)),
        }
    }
    groupes
        .into_iter()
        .map(|(p, n)| {
            if n > 1 {
                format!("{} ({n})", libelle_partie(p))
            } else {
                libelle_partie(p).to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn phrase_version(d: &ConformiteDossierDto) -> String {
    match (d.numero_version, d.en_vigueur, d.en_vigueur_du) {
        (Some(n), true, Some(du)) => {
            format!("Version {n} en vigueur depuis le {}", du.format("%d/%m/%Y"))
        }
        (Some(n), true, None) => format!("Version {n} en vigueur"),
        (Some(n), false, _) => format!("Version {n} pas encore en vigueur"),
        (None, ..) => "Aucune version".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ent_types::inclusion::CompteEtapeDto;
    use uuid::Uuid;

    fn cell(r: &str, c: &str, n: Option<i64>) -> CelluleStatDto {
        CelluleStatDto {
            rubrique: r.into(),
            cle: c.into(),
            nombre: n,
        }
    }

    #[test]
    fn un_nombre_masque_est_dit_et_jamais_devine() {
        assert_eq!(libelle_nombre(Some(12)), "12");
        assert_eq!(libelle_nombre(Some(0)), "0");
        assert_eq!(libelle_nombre(None), "moins de 5");
    }

    #[test]
    fn libelles_de_cle() {
        let cat = vec![("tiers_temps".to_string(), "Tiers-temps".to_string())];
        assert_eq!(
            libelle_cle("mesures_diffusees", "tiers_temps", &cat),
            "Tiers-temps"
        );
        assert_eq!(
            libelle_cle("mesures_diffusees", "inconnue", &cat),
            "inconnue"
        );
        assert_eq!(
            libelle_cle("accompagnements", "mutualisee", &cat),
            "Accompagnement mutualisé"
        );
        assert!(libelle_cle("dossiers_ouverts", "pap", &cat).starts_with("PAP"));
    }

    #[test]
    fn rubriques_connues_et_non_vides_seulement() {
        let l = vec![
            cell("accompagnements", "individuelle", Some(9)),
            cell("nouvelle_rubrique", "x", Some(7)),
            cell("dossiers_ouverts", "pap", None),
        ];
        let r: Vec<&str> = rubriques_presentes(&l).iter().map(|(c, _)| *c).collect();
        assert_eq!(r, vec!["dossiers_ouverts", "accompagnements"]);
        assert_eq!(cellules(&l, "accompagnements").len(), 1);
    }

    #[test]
    fn indicateurs_a_traiter_seulement_si_positifs() {
        let c = TableauCycleDto {
            versions_a_signer: 3,
            besoins_en_attente: 0,
            accompagnements_en_cours: 12,
            ..Default::default()
        };
        let v = indicateurs(&c);
        assert!(
            v.iter()
                .find(|i| i.libelle == "Versions à signer")
                .unwrap()
                .a_traiter
        );
        assert!(
            !v.iter()
                .find(|i| i.libelle == "Besoins signalés en attente")
                .unwrap()
                .a_traiter
        );
        assert!(
            !v.iter()
                .find(|i| i.libelle == "Accompagnements en cours")
                .unwrap()
                .a_traiter
        );
        assert_eq!(v.len(), 9);
    }

    #[test]
    fn minutes_en_heures() {
        assert_eq!(libelle_minutes(150), "2 h 30");
        assert_eq!(libelle_minutes(-5), "0 h 00");
        let mut c = TableauCycleDto {
            minutes_notifiees: 600,
            minutes_planifiees: 450,
            ..Default::default()
        };
        assert!(phrase_minutes(&c).ends_with("Il reste 2 h 30 à planifier."));
        c.minutes_planifiees = 660;
        assert!(phrase_minutes(&c).ends_with("1 h 00 planifiées de plus que notifiées."));
        c.minutes_planifiees = 600;
        assert!(phrase_minutes(&c).ends_with("correspond au volume notifié."));
    }

    #[test]
    fn dossiers_regroupes_par_piste() {
        let c = TableauCycleDto {
            dossiers: vec![
                CompteEtapeDto {
                    piste: "pap".into(),
                    etape: "avis".into(),
                    nombre: 2,
                },
                CompteEtapeDto {
                    piste: "ppre".into(),
                    etape: "redaction".into(),
                    nombre: 1,
                },
                CompteEtapeDto {
                    piste: "pap".into(),
                    etape: "signature".into(),
                    nombre: 4,
                },
            ],
            ..Default::default()
        };
        let g = dossiers_par_piste(&c);
        assert_eq!(g.len(), 2);
        assert_eq!(
            g[0].1,
            vec![("avis".to_string(), 2), ("signature".to_string(), 4)]
        );
        assert_eq!(
            phrase_etape("pap", "avis", 2),
            "PAP (plan d'accompagnement personnalisé) : Avis du médecin demandé — 2"
        );
    }

    #[test]
    fn conformite_en_phrases() {
        let mut d = ConformiteDossierDto {
            dossier_id: Uuid::from_u128(1),
            piste: "pap".into(),
            etape: "en_vigueur".into(),
            echeance: None,
            numero_version: Some(2),
            en_vigueur: true,
            en_vigueur_du: chrono::NaiveDate::from_ymd_opt(2026, 9, 1),
            revision_en_cours: None,
            signatures: vec!["chef".into(), "titulaire".into(), "titulaire".into()],
            lectures: 4,
        };
        assert_eq!(
            phrase_signatures(&d),
            "Chef d'établissement, Titulaire de l'autorité parentale (2)"
        );
        assert_eq!(
            phrase_version(&d),
            "Version 2 en vigueur depuis le 01/09/2026"
        );
        d.signatures.clear();
        d.en_vigueur = false;
        assert_eq!(phrase_signatures(&d), "Aucune signature");
        assert_eq!(phrase_version(&d), "Version 2 pas encore en vigueur");
        d.numero_version = None;
        assert_eq!(phrase_version(&d), "Aucune version");
    }
}
