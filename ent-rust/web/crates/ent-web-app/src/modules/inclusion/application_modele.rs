//! Logique pure de l'application des mesures (socle 35, W7) : motifs, réponses, validation d'une note, libellés des
//! signalements et de la synthèse. Testée en natif ; le serveur reste l'autorité (une note par mesure, élève et jour).

use ent_types::inclusion::{
    EleveAmenageDto, SignalementDto, SyntheseApplicationDto, VersionSansLectureDto,
    MOTIFS_NON_APPLICATION, REPONSES_SIGNALEMENT,
};

pub fn libelle_motif(code: &str) -> &'static str {
    match code {
        "materiel" => "Matériel manquant",
        "temps" => "Manque de temps",
        "absence_accompagnant" => "Accompagnant absent",
        "autre" => "Autre raison",
        _ => "Motif inconnu",
    }
}

pub fn motifs() -> Vec<(String, String)> {
    MOTIFS_NON_APPLICATION
        .iter()
        .map(|c| (c.to_string(), libelle_motif(c).to_string()))
        .collect()
}

pub fn libelle_reponse(code: &str) -> &'static str {
    match code {
        "corrigee" => "Corrigée : la mesure est maintenant appliquée",
        "expliquee" => "Expliquée : la mesure est appliquée comme prévu",
        "sans_suite" => "Classée sans suite",
        _ => "Réponse inconnue",
    }
}

pub fn reponses() -> Vec<(String, String)> {
    REPONSES_SIGNALEMENT
        .iter()
        .map(|c| (c.to_string(), libelle_reponse(c).to_string()))
        .collect()
}

pub fn libelle_origine(o: &str) -> &'static str {
    match o {
        "famille" => "Signalé par la famille",
        "eleve" => "Signalé par l'élève",
        _ => "Signalé",
    }
}

/// Note d'application : « appliquée » sans motif, « impossible » avec un motif de la liste fermée.
pub fn verifier_note(statut: &str, motif: &str) -> Result<(String, Option<String>), String> {
    match statut {
        "appliquee" => Ok(("appliquee".to_string(), None)),
        "impossible" if MOTIFS_NON_APPLICATION.contains(&motif) => {
            Ok(("impossible".to_string(), Some(motif.to_string())))
        }
        "impossible" => Err("Choisissez le motif qui a empêché d'appliquer la mesure.".to_string()),
        _ => Err("Statut inconnu.".to_string()),
    }
}

/// Après un accusé de lecture, l'élève passe à « lu » sans relire la liste (une relecture serait tracée pour rien).
pub fn marquer_lu(l: &mut [EleveAmenageDto], eleve: uuid::Uuid) {
    if let Some(e) = l.iter_mut().find(|e| e.eleve_id == eleve) {
        e.lu = true;
    }
}

/// Signalements les plus anciens d'abord : ce sont ceux qui attendent depuis le plus longtemps.
pub fn trier_signalements(l: &[SignalementDto]) -> Vec<&SignalementDto> {
    let mut v: Vec<&SignalementDto> = l.iter().collect();
    v.sort_by_key(|s| s.signale_le);
    v
}

/// Versions à relancer d'abord (les plus anciennes en tête), les autres ensuite.
pub fn trier_non_lues(l: &[VersionSansLectureDto]) -> Vec<&VersionSansLectureDto> {
    let mut v: Vec<&VersionSansLectureDto> = l.iter().collect();
    v.sort_by(|a, b| b.a_relancer.cmp(&a.a_relancer).then(b.jours.cmp(&a.jours)));
    v
}

pub fn phrase_non_lue(v: &VersionSansLectureDto) -> String {
    format!(
        "{} {} : en vigueur depuis {} jour{}, aucune lecture{}.",
        v.prenom.trim(),
        v.nom.trim(),
        v.jours,
        if v.jours > 1 { "s" } else { "" },
        if v.a_relancer { " (à relancer)" } else { "" }
    )
}

/// « 4 appliquées, 1 impossible » ; part d'impossibilités en pourcentage entier si des notes existent.
pub fn phrase_synthese(s: &SyntheseApplicationDto) -> String {
    let total = s.appliquees + s.impossibles;
    let part = if total > 0 {
        format!(" ({} % impossibles)", s.impossibles * 100 / total)
    } else {
        String::new()
    };
    format!(
        "{} appliquée{}, {} impossible{}{part}",
        s.appliquees,
        if s.appliquees > 1 { "s" } else { "" },
        s.impossibles,
        if s.impossibles > 1 { "s" } else { "" },
    )
}

/// Mesures les plus souvent impossibles d'abord ; l'ordre est stable pour les égalités.
pub fn trier_synthese(l: &[SyntheseApplicationDto]) -> Vec<&SyntheseApplicationDto> {
    let mut v: Vec<&SyntheseApplicationDto> = l.iter().collect();
    v.sort_by_key(|s| std::cmp::Reverse(s.impossibles));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    fn signalement(n: u128, jour: u32) -> SignalementDto {
        SignalementDto {
            id: Uuid::from_u128(n),
            eleve_id: Uuid::from_u128(9),
            nom: "Durand".into(),
            prenom: "Léa".into(),
            code: "tiers_temps".into(),
            libelle: "Tiers temps".into(),
            origine: "famille".into(),
            signale_le: Utc.with_ymd_and_hms(2027, 3, jour, 8, 0, 0).unwrap(),
        }
    }

    #[test]
    fn une_note_impossible_exige_un_motif_de_la_liste() {
        assert_eq!(
            verifier_note("appliquee", "").unwrap(),
            ("appliquee".into(), None)
        );
        assert!(verifier_note("impossible", "").is_err());
        assert!(verifier_note("impossible", "paresse").is_err());
        assert_eq!(
            verifier_note("impossible", "temps").unwrap(),
            ("impossible".into(), Some("temps".into()))
        );
        assert!(verifier_note("autre", "temps").is_err());
    }

    #[test]
    fn les_listes_fermees_ont_un_libelle() {
        assert_eq!(motifs().len(), 4);
        assert_eq!(reponses().len(), 3);
        assert!(motifs().iter().all(|(c, l)| libelle_motif(c) == l));
        assert!(reponses().iter().all(|(c, l)| libelle_reponse(c) == l));
        assert_eq!(libelle_motif("zzz"), "Motif inconnu");
    }

    #[test]
    fn le_marquage_lu_touche_le_bon_eleve() {
        let e = |n: u128| EleveAmenageDto {
            eleve_id: Uuid::from_u128(n),
            nom: "A".into(),
            prenom: "B".into(),
            classe: None,
            mesures: vec![],
            lu: false,
        };
        let mut l = vec![e(1), e(2)];
        marquer_lu(&mut l, Uuid::from_u128(2));
        assert!(!l[0].lu && l[1].lu);
        marquer_lu(&mut l, Uuid::from_u128(7));
        assert!(!l[0].lu);
    }

    #[test]
    fn les_signalements_anciens_passent_en_premier() {
        let l = vec![signalement(1, 9), signalement(2, 3), signalement(3, 5)];
        let ids: Vec<u128> = trier_signalements(&l)
            .iter()
            .map(|s| s.id.as_u128())
            .collect();
        assert_eq!(ids, vec![2, 3, 1]);
    }

    #[test]
    fn les_versions_a_relancer_viennent_d_abord() {
        let v = |n: u128, jours: i32, rel: bool| VersionSansLectureDto {
            version_id: Uuid::from_u128(n),
            eleve_id: Uuid::from_u128(n),
            nom: "N".into(),
            prenom: "P".into(),
            en_vigueur_du: chrono::NaiveDate::from_ymd_opt(2027, 3, 1).unwrap(),
            jours,
            a_relancer: rel,
        };
        let l = vec![v(1, 3, false), v(2, 8, true), v(3, 12, true)];
        let ids: Vec<u128> = trier_non_lues(&l)
            .iter()
            .map(|s| s.version_id.as_u128())
            .collect();
        assert_eq!(ids, vec![3, 2, 1]);
        assert!(
            phrase_non_lue(&l[1]).contains("8 jours")
                && phrase_non_lue(&l[1]).contains("à relancer")
        );
        assert!(phrase_non_lue(&v(4, 1, false)).contains("1 jour,"));
    }

    #[test]
    fn la_synthese_est_lisible() {
        let s = |a: i64, i: i64| SyntheseApplicationDto {
            eleve_id: Uuid::from_u128(1),
            nom: "N".into(),
            prenom: "P".into(),
            code: "c".into(),
            libelle: "L".into(),
            appliquees: a,
            impossibles: i,
        };
        assert_eq!(
            phrase_synthese(&s(3, 1)),
            "3 appliquées, 1 impossible (25 % impossibles)"
        );
        assert_eq!(phrase_synthese(&s(0, 0)), "0 appliquée, 0 impossible");
        let l = vec![s(5, 0), s(1, 4)];
        assert_eq!(trier_synthese(&l)[0].impossibles, 4);
    }

    #[test]
    fn l_origine_a_un_libelle() {
        assert_eq!(libelle_origine("eleve"), "Signalé par l'élève");
        assert_eq!(libelle_origine("x"), "Signalé");
    }
}
