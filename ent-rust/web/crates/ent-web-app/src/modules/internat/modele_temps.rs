//! Logique d'écran des études et activités du soir (socle 41, lot I4) : composition d'un temps,
//! noms des inscrits, décompte du pointage. Pure : ni Leptos ni réseau. Les droits, les places et
//! le masquage des élèves protégés restent côté serveur.

use std::collections::HashMap;

use chrono::NaiveDateTime;
use ent_types::internat_nuit::AttenduDto;
use ent_types::internat_vie::{PointageInscritDto, TempsDto, TempsSaisieDto};
use ent_web_ui::TonEtat;
use uuid::Uuid;

use super::modele::{nom_ligne, ErreurChamp};
use crate::noyau::temps::paris_vers_utc;

pub const NATURES_TEMPS: [(&str, &str); 2] = [("etude", "Étude"), ("activite", "Activité")];

pub fn libelle_nature_temps(code: &str) -> &'static str {
    match code {
        "etude" => "Étude",
        "activite" => "Activité",
        _ => "Temps du soir",
    }
}

pub fn libelle_pointage(code: Option<&str>) -> &'static str {
    match code {
        Some("present") => "Présent",
        Some("absent") => "Absent",
        Some("rentre") => "Rentré à l'internat",
        _ => "Pas encore pointé",
    }
}

pub fn ton_pointage(code: Option<&str>) -> TonEtat {
    match code {
        Some("present") | Some("rentre") => TonEtat::Ok,
        Some("absent") => TonEtat::Mal,
        _ => TonEtat::Neutre,
    }
}

/// Pointages proposés : « rentré » n'existe que pour une activité (retour à l'internat).
pub fn pointages_possibles(nature: &str) -> Vec<(&'static str, &'static str)> {
    let mut v = vec![("present", "Présent"), ("absent", "Absent")];
    if nature == "activite" {
        v.push(("rentre", "Rentré"));
    }
    v
}

/// Noms des internes de la nuit (attendu), pour afficher les inscrits qui ne portent qu'un identifiant.
pub fn noms_depuis_attendu(a: &AttenduDto) -> HashMap<Uuid, String> {
    a.lignes
        .iter()
        .map(|l| (l.eleve_id, nom_ligne(&l.prenom, &l.nom, l.protege)))
        .collect()
}

/// Nom d'un inscrit : « Élève protégé » si le pointage le dit, sinon le nom connu, sinon un libellé neutre.
pub fn nom_inscrit(p: &PointageInscritDto, noms: &HashMap<Uuid, String>) -> String {
    if p.protege {
        return "Élève protégé (nom masqué)".to_string();
    }
    noms.get(&p.eleve_id)
        .cloned()
        .unwrap_or_else(|| "Élève hors de votre liste".to_string())
}

/// (présents, absents, non pointés, signalés) d'un temps.
pub fn decompte(t: &TempsDto) -> (usize, usize, usize, usize) {
    let present =
        |p: &PointageInscritDto| matches!(p.pointage.as_deref(), Some("present") | Some("rentre"));
    let p = t.pointages.iter().filter(|x| present(x)).count();
    let a = t
        .pointages
        .iter()
        .filter(|x| x.pointage.as_deref() == Some("absent"))
        .count();
    let n = t.pointages.iter().filter(|x| x.pointage.is_none()).count();
    let s = t.pointages.iter().filter(|x| x.signale).count();
    (p, a, n, s)
}

/// Capacité : « 12 inscrits sur 20 places » (réservé au personnel : le serveur n'envoie rien à un élève).
pub fn texte_places(t: &TempsDto) -> Option<String> {
    match (t.nb_inscrits, t.places) {
        (Some(n), Some(p)) => Some(format!("{n} inscrit(s) sur {p} place(s)")),
        (Some(n), None) => Some(format!("{n} inscrit(s)")),
        _ => None,
    }
}

#[derive(Clone, Debug, Default)]
pub struct SaisieTemps {
    pub nature: String,
    pub libelle: String,
    pub lieu: String,
    pub debut: String,
    pub fin: String,
    pub places: String,
}

pub fn composer_temps(s: &SaisieTemps) -> Result<TempsSaisieDto, Vec<ErreurChamp>> {
    let err = |champ: &str, m: &str| Err(vec![(champ.to_string(), m.to_string())]);
    if !NATURES_TEMPS.iter().any(|(c, _)| *c == s.nature) {
        return err("tps-nature", "Choisissez étude ou activité.");
    }
    let libelle = s.libelle.trim();
    if libelle.is_empty() || libelle.chars().count() > 80 {
        return err("tps-libelle", "Un libellé de 1 à 80 caractères est requis.");
    }
    let lire = |t: &str| NaiveDateTime::parse_from_str(t.trim(), "%Y-%m-%dT%H:%M");
    let Ok(debut) = lire(&s.debut) else {
        return err("tps-debut", "Indiquez la date et l'heure de début.");
    };
    let Ok(fin) = lire(&s.fin) else {
        return err("tps-fin", "Indiquez la date et l'heure de fin.");
    };
    if fin <= debut {
        return err("tps-fin", "La fin doit suivre le début.");
    }
    let places = match s.places.trim() {
        "" => None,
        t => match t.parse::<i16>() {
            Ok(n) if (1..=500).contains(&n) => Some(n),
            _ => return err("tps-places", "Nombre de places de 1 à 500."),
        },
    };
    let lieu = s.lieu.trim();
    if lieu.chars().count() > 80 {
        return err("tps-lieu", "Lieu trop long (80 caractères au plus).");
    }
    Ok(TempsSaisieDto {
        nature: s.nature.clone(),
        libelle: libelle.to_string(),
        lieu: (!lieu.is_empty()).then(|| lieu.to_string()),
        debut: paris_vers_utc(debut),
        fin: paris_vers_utc(fin),
        encadrant_user_id: None,
        places,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, NaiveDate, Utc};
    use ent_types::internat_nuit::AttenduLigneDto;

    fn pointage(id: u128, p: Option<&str>, signale: bool, protege: bool) -> PointageInscritDto {
        PointageInscritDto {
            eleve_id: Uuid::from_u128(id),
            pointage: p.map(str::to_string),
            rentre_le: None,
            signale,
            protege,
        }
    }

    fn temps(pointages: Vec<PointageInscritDto>) -> TempsDto {
        TempsDto {
            id: Uuid::from_u128(1),
            nature: "etude".into(),
            libelle: "Étude".into(),
            lieu: None,
            debut: DateTime::<Utc>::default(),
            fin: DateTime::<Utc>::default(),
            encadrant_user_id: None,
            places: Some(20),
            statut: "ouvert".into(),
            nb_inscrits: Some(pointages.len() as i64),
            inscrits: vec![],
            pointages,
        }
    }

    fn saisie() -> SaisieTemps {
        SaisieTemps {
            nature: "etude".into(),
            libelle: "Étude du soir".into(),
            lieu: "Salle 3".into(),
            debut: "2026-12-08T18:00".into(),
            fin: "2026-12-08T19:30".into(),
            places: "20".into(),
        }
    }

    #[test]
    fn decompte_des_pointages() {
        let t = temps(vec![
            pointage(1, Some("present"), false, false),
            pointage(2, Some("rentre"), false, false),
            pointage(3, Some("absent"), false, false),
            pointage(4, None, true, false),
        ]);
        assert_eq!(decompte(&t), (2, 1, 1, 1));
        assert_eq!(texte_places(&t).unwrap(), "4 inscrit(s) sur 20 place(s)");
    }

    #[test]
    fn pointages_selon_la_nature() {
        assert_eq!(pointages_possibles("etude").len(), 2);
        assert_eq!(pointages_possibles("activite").last().unwrap().0, "rentre");
        assert_eq!(libelle_pointage(None), "Pas encore pointé");
    }

    #[test]
    fn noms_des_inscrits_sans_devoiler_un_eleve_protege() {
        let a = AttenduDto {
            nuit: NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
            calcule_le: DateTime::<Utc>::default(),
            lignes: vec![AttenduLigneDto {
                eleve_id: Uuid::from_u128(1),
                nom: Some("Durand".into()),
                prenom: Some("Léa".into()),
                protege: false,
                chambre_code: None,
                lit_numero: None,
                statut: "attendu".into(),
                motif_code: None,
            }],
        };
        let noms = noms_depuis_attendu(&a);
        assert_eq!(
            nom_inscrit(&pointage(1, None, false, false), &noms),
            "Léa Durand"
        );
        assert!(nom_inscrit(&pointage(1, None, false, true), &noms).contains("protégé"));
        assert!(
            nom_inscrit(&pointage(9, None, false, false), &noms).contains("hors de votre liste")
        );
    }

    #[test]
    fn creation_d_un_temps_valide_converti_en_utc() {
        let t = composer_temps(&saisie()).unwrap();
        assert_eq!(t.places, Some(20));
        assert_eq!(t.lieu.as_deref(), Some("Salle 3"));
        assert_eq!(t.debut.format("%H:%M").to_string(), "17:00");
        assert!(composer_temps(&SaisieTemps {
            places: String::new(),
            lieu: String::new(),
            ..saisie()
        })
        .map(|t| t.places.is_none() && t.lieu.is_none())
        .unwrap());
    }

    #[test]
    fn creation_refuse_les_saisies_incoherentes() {
        for (champ, s) in [
            (
                "tps-nature",
                SaisieTemps {
                    nature: "sieste".into(),
                    ..saisie()
                },
            ),
            (
                "tps-libelle",
                SaisieTemps {
                    libelle: " ".into(),
                    ..saisie()
                },
            ),
            (
                "tps-libelle",
                SaisieTemps {
                    libelle: "x".repeat(81),
                    ..saisie()
                },
            ),
            (
                "tps-debut",
                SaisieTemps {
                    debut: "".into(),
                    ..saisie()
                },
            ),
            (
                "tps-fin",
                SaisieTemps {
                    fin: "2026-12-08T17:00".into(),
                    ..saisie()
                },
            ),
            (
                "tps-fin",
                SaisieTemps {
                    fin: "2026-12-08T18:00".into(),
                    ..saisie()
                },
            ),
            (
                "tps-places",
                SaisieTemps {
                    places: "0".into(),
                    ..saisie()
                },
            ),
            (
                "tps-lieu",
                SaisieTemps {
                    lieu: "x".repeat(81),
                    ..saisie()
                },
            ),
        ] {
            assert_eq!(composer_temps(&s).unwrap_err()[0].0, champ);
        }
    }
}
