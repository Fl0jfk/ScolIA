//! Logique d'écran de l'internat (socle 41, lots I1 et I2) : libellés, regroupement par chambre,
//! décompte des pointages, composition des corps envoyés. Pure : ni Leptos ni réseau. Les règles
//! (périmètre, élève protégé, correction d'un appel clos, urgence) restent côté serveur.

use chrono::NaiveDate;
use ent_types::internat::{PlanChambreDto, PlanDto};
use ent_types::internat_nuit::{
    AppelDto, AppelLigneDto, AppelOuvertureDto, CasIssueSaisieDto, PointageSaisieDto,
};
use ent_web_ui::TonEtat;
use uuid::Uuid;

/// Erreur de saisie : (identifiant du champ, message).
pub type ErreurChamp = (String, String);

/// Marques de pointage proposées sur l'écran, dans l'ordre des gestes les plus fréquents.
pub const MARQUES: [(&str, &str); 7] = [
    ("present", "Présent"),
    ("absent", "Absent"),
    ("activite", "En activité"),
    ("infirmerie", "À l'infirmerie"),
    ("parti", "Parti"),
    ("retard", "En retard"),
    ("vu", "Vu"),
];

pub const TYPES_APPEL: [(&str, &str); 7] = [
    ("soir", "Appel du soir"),
    ("arrivee", "Arrivée"),
    ("etude", "Étude"),
    ("extinction", "Extinction des feux"),
    ("ronde", "Ronde de nuit"),
    ("matin", "Appel du matin"),
    ("rassemblement", "Rassemblement"),
];

pub const MOTIFS_CORRECTION: [(&str, &str); 5] = [
    ("oubli", "Oubli"),
    ("erreur_saisie", "Erreur de saisie"),
    ("information_tardive", "Information tardive"),
    ("rattrapage", "Rattrapage"),
    ("autre", "Autre"),
];

pub const ISSUES_CAS: [(&str, &str); 4] = [
    ("retrouve", "Élève retrouvé"),
    ("rentre_famille", "Rentré en famille"),
    ("autorite_saisie", "Autorités saisies"),
    ("annule_erreur", "Annulé (erreur)"),
];

pub const LIEUX: [(&str, &str); 6] = [
    ("chambre", "Chambre"),
    ("sanitaires", "Sanitaires"),
    ("etude", "Étude"),
    ("infirmerie", "Infirmerie"),
    ("autre_zone", "Autre zone"),
    ("exterieur", "Extérieur"),
];

fn chercher(table: &[(&str, &str)], code: &str) -> String {
    table
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, l)| (*l).to_string())
        .unwrap_or_else(|| code.replace('_', " "))
}

pub fn libelle_marque(code: &str) -> String {
    match code {
        "non_attendu_present" => "Présent (non attendu)".to_string(),
        _ => chercher(&MARQUES, code),
    }
}

pub fn libelle_type_appel(code: &str) -> String {
    chercher(&TYPES_APPEL, code)
}

pub fn libelle_etat_appel(code: &str) -> &'static str {
    match code {
        "ouvert" => "Ouvert",
        "clos" => "Clos",
        "valide" => "Validé",
        _ => "État inconnu",
    }
}

pub fn ton_etat_appel(code: &str) -> TonEtat {
    match code {
        "ouvert" => TonEtat::Avertissement,
        "valide" => TonEtat::Ok,
        _ => TonEtat::Neutre,
    }
}

pub fn libelle_statut_attendu(code: &str) -> &'static str {
    match code {
        "attendu" => "Attendu",
        "ajoute" => "Nuit exceptionnelle",
        "retire" => "Retiré de l'attendu",
        "non_attendu" => "Hors rythme",
        _ => "Statut inconnu",
    }
}

pub fn libelle_nature_cas(code: &str) -> &'static str {
    match code {
        "non_retrouve" => "Élève non retrouvé",
        "non_rentre" => "Élève non rentré",
        "non_recupere" => "Élève non récupéré",
        "retard_retour" => "Retard au retour",
        "non_couvert" => "Attendu non couvert par un appel",
        _ => "Cas à qualifier",
    }
}

pub fn libelle_issue_cas(code: &str) -> String {
    chercher(&ISSUES_CAS, code)
}

pub fn libelle_lieu(code: &str) -> String {
    chercher(&LIEUX, code)
}

pub fn ton_marque(marque: Option<&str>) -> TonEtat {
    match marque {
        Some("present") | Some("non_attendu_present") | Some("vu") => TonEtat::Ok,
        Some("absent") | Some("parti") => TonEtat::Mal,
        Some("retard") | Some("infirmerie") | Some("activite") => TonEtat::Avertissement,
        _ => TonEtat::Neutre,
    }
}

/// Nom affiché d'une ligne : jamais le nom d'un élève protégé (le serveur ne l'envoie pas).
pub fn nom_ligne(prenom: &Option<String>, nom: &Option<String>, protege: bool) -> String {
    if protege {
        return "Élève protégé (nom masqué)".to_string();
    }
    match (prenom, nom) {
        (Some(p), Some(n)) => format!("{p} {n}"),
        (None, Some(n)) => n.clone(),
        (Some(p), None) => p.clone(),
        (None, None) => "Élève".to_string(),
    }
}

/// Emplacement : « Chambre 12 · lit 2 ».
pub fn emplacement(chambre: &Option<String>, lit: Option<i16>) -> String {
    match (chambre, lit) {
        (Some(c), Some(l)) => format!("Chambre {c} · lit {l}"),
        (Some(c), None) => format!("Chambre {c}"),
        (None, _) => "Sans chambre".to_string(),
    }
}

/// Lignes regroupées par chambre (ordre d'apparition conservé, lignes sans chambre à la fin).
pub fn regrouper_par_chambre(
    lignes: &[AppelLigneDto],
) -> Vec<(Option<String>, Vec<AppelLigneDto>)> {
    let mut groupes: Vec<(Option<String>, Vec<AppelLigneDto>)> = Vec::new();
    for l in lignes {
        match groupes.iter_mut().find(|(c, _)| *c == l.chambre_code) {
            Some((_, v)) => v.push(l.clone()),
            None => groupes.push((l.chambre_code.clone(), vec![l.clone()])),
        }
    }
    groupes.sort_by(|a, b| match (&a.0, &b.0) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, _) => std::cmp::Ordering::Greater,
        (_, None) => std::cmp::Ordering::Less,
        (Some(x), Some(y)) => x.cmp(y),
    });
    groupes
}

/// (pointés, restants à pointer, en conflit) d'un appel.
pub fn decompte(lignes: &[AppelLigneDto]) -> (usize, usize, usize) {
    let pointes = lignes.iter().filter(|l| l.marque.is_some()).count();
    let conflits = lignes.iter().filter(|l| l.conflit).count();
    (pointes, lignes.len() - pointes, conflits)
}

/// Texte de progression annoncé aux lecteurs d'écran.
pub fn texte_progression(lignes: &[AppelLigneDto]) -> String {
    let (p, r, c) = decompte(lignes);
    let base = format!("{p} pointé(s) sur {} ; {r} restant(s).", lignes.len());
    if c > 0 {
        format!("{base} {c} conflit(s) à arbitrer.")
    } else {
        base
    }
}

/// Un appel ouvert accepte les pointages libres ; clos ou validé, chaque geste est une correction
/// qui exige un motif (R-IT17, vérifié aussi par le serveur).
pub fn est_correction(appel: &AppelDto) -> bool {
    appel.etat != "ouvert"
}

/// La clôture n'est proposée que sur un appel ouvert ; la validation que sur un appel clos.
pub fn peut_cloturer(appel: &AppelDto) -> bool {
    appel.etat == "ouvert"
}

pub fn peut_valider(appel: &AppelDto) -> bool {
    appel.etat == "clos"
}

/// Libellé d'un appel dans la liste du soir.
pub fn titre_appel(appel: &AppelDto) -> String {
    let base = libelle_type_appel(&appel.type_appel);
    let base = if appel.complement > 0 {
        format!("{base} (complément {})", appel.complement)
    } else {
        base
    };
    if appel.a_posteriori {
        format!("{base} · saisi après la nuit")
    } else {
        base
    }
}

pub fn composer_ouverture(
    nuit: NaiveDate,
    type_appel: &str,
) -> Result<AppelOuvertureDto, Vec<ErreurChamp>> {
    if !TYPES_APPEL.iter().any(|(c, _)| *c == type_appel) {
        return Err(vec![(
            "int-type".to_string(),
            "Choisissez le type d'appel.".to_string(),
        )]);
    }
    Ok(AppelOuvertureDto {
        nuit: Some(nuit),
        type_appel: type_appel.to_string(),
        perimetre: "internat".to_string(),
        batiment_id: None,
        zone_id: None,
        liste_id: None,
        complementaire: false,
    })
}

pub fn composer_pointage(
    eleve: Uuid,
    marque: &str,
    appel: &AppelDto,
    motif_correction: &str,
) -> Result<PointageSaisieDto, Vec<ErreurChamp>> {
    if !MARQUES.iter().any(|(c, _)| *c == marque) {
        return Err(vec![(
            "int-marque".to_string(),
            "Marque de pointage inconnue.".to_string(),
        )]);
    }
    let motif = motif_correction.trim();
    let correction = est_correction(appel);
    if correction && !MOTIFS_CORRECTION.iter().any(|(c, _)| *c == motif) {
        return Err(vec![(
            "int-motif".to_string(),
            "Un appel clos ou validé ne se corrige qu'avec un motif.".to_string(),
        )]);
    }
    Ok(PointageSaisieDto {
        eleve_id: eleve,
        marque: marque.to_string(),
        note: None,
        retour_attendu: None,
        a: None,
        appareil_id: None,
        motif_correction_code: correction.then(|| motif.to_string()),
        motif_correction_texte: None,
    })
}

pub fn composer_issue(
    issue: &str,
    lieu: &str,
    note: &str,
) -> Result<CasIssueSaisieDto, Vec<ErreurChamp>> {
    if !ISSUES_CAS.iter().any(|(c, _)| *c == issue) {
        return Err(vec![(
            "cas-issue".to_string(),
            "Choisissez l'issue du cas.".to_string(),
        )]);
    }
    if issue == "retrouve" && !LIEUX.iter().any(|(c, _)| *c == lieu) {
        return Err(vec![(
            "cas-lieu".to_string(),
            "Indiquez où l'élève a été retrouvé.".to_string(),
        )]);
    }
    let note = note.trim();
    if issue == "annule_erreur" && note.is_empty() {
        return Err(vec![(
            "cas-note".to_string(),
            "Expliquez pourquoi le cas est annulé.".to_string(),
        )]);
    }
    if note.chars().count() > 2000 {
        return Err(vec![(
            "cas-note".to_string(),
            "Note trop longue (2 000 caractères au plus).".to_string(),
        )]);
    }
    Ok(CasIssueSaisieDto {
        issue: issue.to_string(),
        lieu_code: (issue == "retrouve").then(|| lieu.to_string()),
        confirme_par_personne_id: None,
        numero_intervention: None,
        note: (!note.is_empty()).then(|| note.to_string()),
        a: None,
    })
}

// ───────────────────────── Plan ─────────────────────────

pub fn libelle_public(code: Option<&str>) -> &'static str {
    match code {
        Some("filles") => "Filles",
        Some("garcons") => "Garçons",
        Some("commun") => "Parties communes",
        _ => "Public non précisé",
    }
}

pub fn libelle_etat_lit(code: &str) -> &'static str {
    match code {
        "libre" => "libre",
        "occupe" => "occupé",
        "neutralise" => "neutralisé",
        _ => "inconnu",
    }
}

/// Taux d'occupation en pourcentage entier (lits neutralisés exclus du total).
pub fn taux_occupation(plan: &PlanDto) -> u32 {
    let total = plan.lits_libres + plan.lits_occupes;
    if total <= 0 {
        return 0;
    }
    ((plan.lits_occupes * 100 + total / 2) / total) as u32
}

pub fn chambre_en_alerte(c: &PlanChambreDto) -> bool {
    c.surcapacite || !c.occupants_sans_lit.is_empty()
}

pub fn resume_chambre(c: &PlanChambreDto) -> String {
    let occupes = c.lits.iter().filter(|l| l.etat == "occupe").count();
    format!("{occupes}/{} lits occupés", c.capacite)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Utc};
    use ent_types::internat::{PlanLitDto, ZoneDto};
    use std::sync::atomic::{AtomicU64, Ordering};

    fn id() -> Uuid {
        static N: AtomicU64 = AtomicU64::new(1);
        Uuid::from_u128(u128::from(N.fetch_add(1, Ordering::Relaxed)))
    }

    fn ligne(chambre: Option<&str>, marque: Option<&str>, conflit: bool) -> AppelLigneDto {
        AppelLigneDto {
            eleve_id: id(),
            nom: Some("Durand".into()),
            prenom: Some("Léa".into()),
            protege: false,
            chambre_code: chambre.map(str::to_string),
            lit_numero: Some(1),
            statut: "attendu".into(),
            motif_code: None,
            marque: marque.map(str::to_string),
            marque_a: None,
            marque_par_user_id: None,
            retour_attendu: None,
            conflit,
            marques_en_conflit: vec![],
            renvoi_infirmerie: false,
            corrige: false,
        }
    }

    fn appel(etat: &str) -> AppelDto {
        AppelDto {
            id: id(),
            nuit: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            type_appel: "soir".into(),
            perimetre: "internat".into(),
            batiment_id: None,
            zone_id: None,
            liste_id: None,
            etat: etat.into(),
            a_posteriori: false,
            ouvert_le: DateTime::<Utc>::default(),
            clos_le: None,
            valide_le: None,
            nb_attendus: 3,
            nb_ecarts: None,
            complement: 0,
        }
    }

    #[test]
    fn un_eleve_protege_n_est_jamais_nomme() {
        let n = nom_ligne(&Some("Léa".into()), &Some("Durand".into()), true);
        assert!(!n.contains("Durand") && !n.contains("Léa"));
        assert_eq!(nom_ligne(&None, &None, false), "Élève");
    }

    #[test]
    fn regroupement_par_chambre_et_sans_chambre_a_la_fin() {
        let g = regrouper_par_chambre(&[
            ligne(None, None, false),
            ligne(Some("B2"), None, false),
            ligne(Some("A1"), None, false),
            ligne(Some("B2"), None, false),
        ]);
        assert_eq!(g.len(), 3);
        assert_eq!(g[0].0.as_deref(), Some("A1"));
        assert_eq!(g[1].1.len(), 2);
        assert_eq!(g[2].0, None);
    }

    #[test]
    fn decompte_et_progression() {
        let l = vec![
            ligne(Some("A1"), Some("present"), false),
            ligne(Some("A1"), Some("absent"), true),
            ligne(Some("A2"), None, false),
        ];
        assert_eq!(decompte(&l), (2, 1, 1));
        let t = texte_progression(&l);
        assert!(t.contains("2 pointé(s) sur 3") && t.contains("1 conflit"));
    }

    #[test]
    fn cloture_puis_validation() {
        assert!(peut_cloturer(&appel("ouvert")) && !peut_valider(&appel("ouvert")));
        assert!(!peut_cloturer(&appel("clos")) && peut_valider(&appel("clos")));
        assert!(!peut_cloturer(&appel("valide")) && !peut_valider(&appel("valide")));
    }

    #[test]
    fn pointage_libre_sur_appel_ouvert_sans_motif() {
        let p = composer_pointage(id(), "present", &appel("ouvert"), "").unwrap();
        assert_eq!(p.marque, "present");
        assert!(p.motif_correction_code.is_none());
    }

    #[test]
    fn correction_exige_un_motif_connu() {
        let a = appel("clos");
        assert!(composer_pointage(id(), "absent", &a, "").is_err());
        assert!(composer_pointage(id(), "absent", &a, "n'importe quoi").is_err());
        let p = composer_pointage(id(), "absent", &a, "oubli").unwrap();
        assert_eq!(p.motif_correction_code.as_deref(), Some("oubli"));
        assert!(composer_pointage(id(), "dormeur", &a, "oubli").is_err());
    }

    #[test]
    fn ouverture_refuse_un_type_inconnu() {
        let nuit = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        assert!(composer_ouverture(nuit, "").is_err());
        let o = composer_ouverture(nuit, "soir").unwrap();
        assert_eq!(o.perimetre, "internat");
        assert_eq!(o.nuit, Some(nuit));
    }

    #[test]
    fn issue_de_cas_regles_de_forme() {
        assert!(composer_issue("", "", "").is_err());
        assert!(composer_issue("retrouve", "", "").is_err());
        assert_eq!(
            composer_issue("retrouve", "etude", "")
                .unwrap()
                .lieu_code
                .as_deref(),
            Some("etude")
        );
        assert!(composer_issue("annule_erreur", "", "  ").is_err());
        assert!(composer_issue("annule_erreur", "etude", "doublon")
            .unwrap()
            .lieu_code
            .is_none());
        assert!(composer_issue("rentre_famille", "", "").is_ok());
    }

    #[test]
    fn titres_et_libelles() {
        let mut a = appel("ouvert");
        a.complement = 2;
        a.a_posteriori = true;
        assert_eq!(
            titre_appel(&a),
            "Appel du soir (complément 2) · saisi après la nuit"
        );
        assert_eq!(
            libelle_marque("non_attendu_present"),
            "Présent (non attendu)"
        );
        assert_eq!(libelle_marque("inconnue_x"), "inconnue x");
        assert_eq!(
            emplacement(&Some("12".into()), Some(2)),
            "Chambre 12 · lit 2"
        );
        assert_eq!(emplacement(&None, Some(2)), "Sans chambre");
    }

    #[test]
    fn plan_taux_et_alertes() {
        let zone = ZoneDto {
            id: id(),
            batiment_id: id(),
            code: "A".into(),
            libelle: "Aile A".into(),
            public: "filles".into(),
            ordre: 1,
            ferme_du: None,
            ferme_au: None,
        };
        let _ = zone;
        let plan = PlanDto {
            jour: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            zones: vec![],
            chambres_sans_zone: vec![],
            lits_libres: 1,
            lits_occupes: 2,
            lits_neutralises: 4,
        };
        assert_eq!(taux_occupation(&plan), 67);
        let vide = PlanDto {
            lits_libres: 0,
            lits_occupes: 0,
            ..plan
        };
        assert_eq!(taux_occupation(&vide), 0);
        let c = PlanChambreDto {
            id: id(),
            batiment: "A".into(),
            etage: 1,
            code: "12".into(),
            public: Some("filles".into()),
            accessible_pmr: false,
            etat: "active".into(),
            capacite: 2,
            lits: vec![
                PlanLitDto {
                    lit_id: id(),
                    numero: 1,
                    etat: "occupe".into(),
                    eleve_id: Some(id()),
                },
                PlanLitDto {
                    lit_id: id(),
                    numero: 2,
                    etat: "libre".into(),
                    eleve_id: None,
                },
            ],
            occupants_sans_lit: vec![],
            surcapacite: false,
        };
        assert!(!chambre_en_alerte(&c));
        assert_eq!(resume_chambre(&c), "1/2 lits occupés");
        let mut s = c.clone();
        s.surcapacite = true;
        assert!(chambre_en_alerte(&s));
        assert_eq!(libelle_public(Some("garcons")), "Garçons");
    }
}
