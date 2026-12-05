//! Écoles (socle 50) : présentation pure des profils d'école, testée sans navigateur.

use chrono::{NaiveTime, Timelike};
use ent_web_api::{EcoleProfilApi, EleveClasseApi, JoursEcoleApi, LigneAppelSaisieApi};
use uuid::Uuid;

pub const STATUTS_APPEL: [(&str, &str); 3] = [
    ("present", "Présent"),
    ("absent", "Absent"),
    ("retard", "En retard"),
];
pub const LIBELLE_RETARD_FORMAT: &str = "Heure d'arrivée";

/// Demi-journée proposée par défaut : le matin avant 12 h 30, l'après-midi ensuite.
pub fn demi_journee_par_defaut(h: NaiveTime) -> &'static str {
    if h.hour() * 60 + h.minute() < 12 * 60 + 30 {
        "matin"
    } else {
        "apres_midi"
    }
}

/// « NOM Prénom » d'un élève de la classe, ou un libellé neutre s'il n'est pas dans la liste.
pub fn nom_eleve(eleves: &[EleveClasseApi], id: &Uuid) -> String {
    eleves
        .iter()
        .find(|e| e.id == *id)
        .map(|e| format!("{} {}", e.nom.to_uppercase(), e.prenom))
        .unwrap_or_else(|| "Élève".to_string())
}

/// Lignes à envoyer : un retard exige son heure d'arrivée (`HH:MM`) ; les autres statuts n'en portent pas.
pub fn lignes_a_envoyer(
    entrees: &[(Uuid, String, String)],
) -> Result<Vec<LigneAppelSaisieApi>, String> {
    entrees
        .iter()
        .map(|(e, statut, heure)| {
            let heure_arrivee = if statut == "retard" {
                let h = NaiveTime::parse_from_str(heure.trim(), "%H:%M")
                    .map_err(|_| "Un retard porte son heure d'arrivée (HH:MM).".to_string())?;
                Some(h)
            } else {
                None
            };
            Ok(LigneAppelSaisieApi {
                eleve_id: *e,
                statut: statut.clone(),
                heure_arrivee,
                motif: None,
            })
        })
        .collect()
}

pub fn libelle_type(t: &str) -> &'static str {
    match t {
        "maternelle" => "Maternelle",
        "elementaire" => "Élémentaire",
        "primaire" => "Primaire",
        _ => "École",
    }
}

/// « lun, mar, jeu, ven » : les jours de classe, dans l'ordre de la semaine.
pub fn libelle_jours(j: &JoursEcoleApi) -> String {
    let jours = [
        (j.lun, "lun"),
        (j.mar, "mar"),
        (j.mer, "mer"),
        (j.jeu, "jeu"),
        (j.ven, "ven"),
        (j.sam, "sam"),
        (j.dim, "dim"),
    ];
    let v: Vec<&str> = jours.iter().filter(|(a, _)| *a).map(|(_, n)| *n).collect();
    if v.is_empty() {
        "—".to_string()
    } else {
        v.join(", ")
    }
}

pub fn libelle_seuil(e: &EcoleProfilApi) -> String {
    let mois = if e.mois_signalement == "glissant" {
        "sur 30 jours glissants"
    } else {
        "par mois civil"
    };
    let n = e.seuil_signalement;
    format!("{n} demi-journée{} {mois}", if n > 1 { "s" } else { "" })
}

pub fn libelle_uai(e: &EcoleProfilApi) -> String {
    e.uai_ecole.clone().unwrap_or_else(|| "—".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn ecole(seuil: i16, mois: &str, uai: Option<&str>) -> EcoleProfilApi {
        EcoleProfilApi {
            id: Uuid::nil(),
            site_id: Uuid::nil(),
            type_ecole: "elementaire".into(),
            uai_ecole: uai.map(str::to_string),
            directeur_user_id: None,
            jours: JoursEcoleApi {
                lun: true,
                mar: true,
                mer: false,
                jeu: true,
                ven: true,
                sam: false,
                dim: false,
            },
            seuil_signalement: seuil,
            mois_signalement: mois.into(),
        }
    }

    #[test]
    fn appel_helpers() {
        let t = |h, m| NaiveTime::from_hms_opt(h, m, 0).unwrap();
        assert_eq!(demi_journee_par_defaut(t(8, 30)), "matin");
        assert_eq!(demi_journee_par_defaut(t(12, 29)), "matin");
        assert_eq!(demi_journee_par_defaut(t(12, 30)), "apres_midi");
        let a = Uuid::from_u128(1);
        let ok = lignes_a_envoyer(&[
            (a, "present".into(), String::new()),
            (a, "retard".into(), "09:05".into()),
        ])
        .unwrap();
        assert_eq!(ok[0].heure_arrivee, None);
        assert_eq!(ok[1].heure_arrivee, Some(t(9, 5)));
        assert!(lignes_a_envoyer(&[(a, "retard".into(), String::new())]).is_err());
        assert!(lignes_a_envoyer(&[(a, "retard".into(), "9h".into())]).is_err());
        assert_eq!(nom_eleve(&[], &a), "Élève");
    }

    #[test]
    fn presentation() {
        let e = ecole(4, "civil", Some("0761234A"));
        assert_eq!(libelle_jours(&e.jours), "lun, mar, jeu, ven");
        assert_eq!(libelle_seuil(&e), "4 demi-journées par mois civil");
        assert_eq!(
            libelle_seuil(&ecole(1, "glissant", None)),
            "1 demi-journée sur 30 jours glissants"
        );
        assert_eq!(libelle_uai(&ecole(4, "civil", None)), "—");
        assert_eq!(libelle_type("maternelle"), "Maternelle");
        assert_eq!(libelle_type("?"), "École");
    }
}
