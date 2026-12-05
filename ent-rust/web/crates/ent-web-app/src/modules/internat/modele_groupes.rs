//! Logique d'écran des sorties de groupe de l'internat (socle 41, lot I4) : états, actions
//! proposées selon l'état, élèves à pointer au départ et au retour, résumé des appels, composition
//! des décisions. Pure : ni Leptos ni réseau. L'accord de chaque titulaire, les interdictions et
//! l'encadrement restent décidés par le serveur.

use chrono::NaiveDateTime;
use ent_types::internat_vie::{
    AnnulationGroupeDto, AppelGroupeDto, ClotureGroupeDto, DecisionGroupeDto, ParticipantGroupeDto,
    ResultatAppelDto, SortieGroupeDto, SortieGroupeSaisieDto,
};
use ent_web_ui::TonEtat;
use uuid::Uuid;

use super::modele::{nom_ligne, ErreurChamp};
use crate::noyau::temps::paris_vers_utc;

pub const MOTIFS_REFUS: [(&str, &str); 5] = [
    ("securite", "Sécurité"),
    ("encadrement", "Encadrement insuffisant"),
    ("calendrier", "Calendrier"),
    ("reglement", "Règlement"),
    ("autre", "Autre"),
];
pub const MOTIFS_ANNULATION: [(&str, &str); 5] = [
    ("meteo", "Météo"),
    ("encadrement", "Encadrement"),
    ("organisateur", "Organisateur"),
    ("securite", "Sécurité"),
    ("autre", "Autre"),
];
pub const BILANS: [(&str, &str); 3] = [
    ("sans_incident", "Sans incident"),
    ("retard", "Retard au retour"),
    ("incident", "Incident"),
];

fn libelle(table: &[(&str, &str)], code: &str) -> String {
    table
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, l)| (*l).to_string())
        .unwrap_or_else(|| code.replace('_', " "))
}

pub fn libelle_motif_refus(code: &str) -> String {
    libelle(&MOTIFS_REFUS, code)
}

pub fn libelle_bilan(code: &str) -> String {
    libelle(&BILANS, code)
}

pub fn libelle_statut_groupe(code: &str) -> &'static str {
    match code {
        "brouillon" => "Brouillon",
        "soumise" => "En attente de la direction",
        "acceptee" => "Acceptée",
        "refusee" => "Refusée",
        "annulee" => "Annulée",
        "close" => "Close",
        _ => "État inconnu",
    }
}

pub fn ton_statut_groupe(code: &str) -> TonEtat {
    match code {
        "acceptee" => TonEtat::Ok,
        "refusee" | "annulee" => TonEtat::Mal,
        "soumise" => TonEtat::Avertissement,
        _ => TonEtat::Neutre,
    }
}

pub fn libelle_etat_participant(code: &str) -> &'static str {
    match code {
        "invite" => "Invité",
        "en_attente" => "Réponse attendue",
        "autorise" => "Autorisé",
        "refuse" => "Refusé",
        "non_autorise" => "Non autorisé",
        "parti" => "Parti",
        "rentre" => "Rentré",
        "retire" => "Retiré",
        _ => "État inconnu",
    }
}

pub fn ton_etat_participant(code: &str) -> TonEtat {
    match code {
        "autorise" | "rentre" => TonEtat::Ok,
        "refuse" | "non_autorise" => TonEtat::Mal,
        "en_attente" | "invite" | "parti" => TonEtat::Avertissement,
        _ => TonEtat::Neutre,
    }
}

pub fn libelle_motif_ecart(code: &str) -> &'static str {
    match code {
        "plus_interne" => "n'est plus interne",
        "inconnu" => "élève inconnu",
        _ => "écarté",
    }
}

pub fn libelle_resultat(code: &str) -> &'static str {
    match code {
        "ok" => "Pointé",
        "non_autorise" => "Non autorisé : ne part pas",
        "accord_tombe" => "L'accord a été retiré",
        "pas_invite" => "N'était pas invité",
        "deja_parti" => "Déjà parti",
        "pas_parti" => "N'était pas parti",
        _ => "Refusé",
    }
}

/// Ce que l'écran propose selon l'état de la sortie.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Actions {
    pub soumettre: bool,
    pub decider: bool,
    pub inviter: bool,
    pub depart: bool,
    pub retour: bool,
    pub clore: bool,
    pub annuler: bool,
}

pub fn actions_possibles(g: &SortieGroupeDto) -> Actions {
    let partis = g.participants.iter().any(|p| p.etat == "parti");
    match g.statut.as_str() {
        "brouillon" => Actions {
            soumettre: true,
            inviter: true,
            annuler: true,
            ..Actions::default()
        },
        "soumise" => Actions {
            decider: true,
            inviter: true,
            annuler: true,
            ..Actions::default()
        },
        "acceptee" => Actions {
            inviter: true,
            depart: g.participants.iter().any(|p| p.etat == "autorise"),
            retour: partis,
            clore: !partis && g.participants.iter().any(|p| p.etat == "rentre"),
            annuler: !partis,
            ..Actions::default()
        },
        _ => Actions::default(),
    }
}

pub fn eleves_au_depart(g: &SortieGroupeDto) -> Vec<Uuid> {
    g.participants
        .iter()
        .filter(|p| p.etat == "autorise")
        .map(|p| p.eleve_id)
        .collect()
}

pub fn eleves_au_retour(g: &SortieGroupeDto) -> Vec<Uuid> {
    g.participants
        .iter()
        .filter(|p| p.etat == "parti")
        .map(|p| p.eleve_id)
        .collect()
}

pub fn appel_depart(g: &SortieGroupeDto) -> AppelGroupeDto {
    AppelGroupeDto {
        eleves: eleves_au_depart(g),
        encadrants_presents: Vec::new(),
    }
}

pub fn appel_retour(g: &SortieGroupeDto) -> AppelGroupeDto {
    AppelGroupeDto {
        eleves: eleves_au_retour(g),
        encadrants_presents: Vec::new(),
    }
}

/// Résumé d'un appel : « 11 pointés, 1 refusé (non autorisé) » ; les refus ne sont jamais passés sous silence.
pub fn resume_appel(r: &[ResultatAppelDto]) -> String {
    let ok = r.iter().filter(|x| x.resultat == "ok").count();
    let refus: Vec<&str> = r
        .iter()
        .filter(|x| x.resultat != "ok")
        .map(|x| libelle_resultat(&x.resultat))
        .collect();
    if refus.is_empty() {
        format!("{ok} élève(s) pointé(s).")
    } else {
        format!(
            "{ok} pointé(s), {} refusé(s) : {}.",
            refus.len(),
            refus.join(" ; ")
        )
    }
}

/// (autorisés, en attente, refusés ou non autorisés) : les réponses des familles.
pub fn decompte_reponses(g: &SortieGroupeDto) -> (usize, usize, usize) {
    let c =
        |f: &dyn Fn(&ParticipantGroupeDto) -> bool| g.participants.iter().filter(|p| f(p)).count();
    (
        c(&|p| p.etat == "autorise"),
        c(&|p| p.etat == "invite" || p.etat == "en_attente"),
        c(&|p| p.etat == "refuse" || p.etat == "non_autorise"),
    )
}

pub fn nom_participant(p: &ParticipantGroupeDto) -> String {
    nom_ligne(&p.prenom, &p.nom, p.protege)
}

#[derive(Clone, Debug, Default)]
pub struct SaisieGroupe {
    pub titre: String,
    pub lieu: String,
    pub debut: String,
    pub fin: String,
}

pub fn composer_groupe(s: &SaisieGroupe) -> Result<SortieGroupeSaisieDto, Vec<ErreurChamp>> {
    let err = |champ: &str, m: &str| Err(vec![(champ.to_string(), m.to_string())]);
    let (titre, lieu) = (s.titre.trim(), s.lieu.trim());
    if titre.is_empty() || titre.chars().count() > 100 {
        return err("grp-titre", "Un titre de 1 à 100 caractères est requis.");
    }
    if lieu.is_empty() || lieu.chars().count() > 100 {
        return err("grp-lieu", "Un lieu de 1 à 100 caractères est requis.");
    }
    let lire = |t: &str| NaiveDateTime::parse_from_str(t.trim(), "%Y-%m-%dT%H:%M");
    let Ok(debut) = lire(&s.debut) else {
        return err("grp-debut", "Indiquez le début.");
    };
    let Ok(fin) = lire(&s.fin) else {
        return err("grp-fin", "Indiquez la fin.");
    };
    if fin <= debut {
        return err("grp-fin", "La fin doit suivre le début.");
    }
    Ok(SortieGroupeSaisieDto {
        titre: titre.to_string(),
        lieu: lieu.to_string(),
        debut: paris_vers_utc(debut),
        fin: paris_vers_utc(fin),
        encadrants: Vec::new(),
        eleves: Vec::new(),
    })
}

pub fn composer_acceptation() -> DecisionGroupeDto {
    DecisionGroupeDto {
        accepte: true,
        motif_code: None,
    }
}

pub fn composer_refus(motif: &str) -> Result<DecisionGroupeDto, Vec<ErreurChamp>> {
    if !MOTIFS_REFUS.iter().any(|(c, _)| *c == motif) {
        return Err(vec![(
            "grp-motif".to_string(),
            "Un refus s'écrit avec un motif.".to_string(),
        )]);
    }
    Ok(DecisionGroupeDto {
        accepte: false,
        motif_code: Some(motif.to_string()),
    })
}

pub fn composer_annulation(motif: &str) -> Result<AnnulationGroupeDto, Vec<ErreurChamp>> {
    if !MOTIFS_ANNULATION.iter().any(|(c, _)| *c == motif) {
        return Err(vec![(
            "grp-motif".to_string(),
            "Une annulation s'écrit avec un motif.".to_string(),
        )]);
    }
    Ok(AnnulationGroupeDto {
        motif_code: motif.to_string(),
    })
}

pub fn composer_cloture(bilan: &str) -> Result<ClotureGroupeDto, Vec<ErreurChamp>> {
    if !BILANS.iter().any(|(c, _)| *c == bilan) {
        return Err(vec![(
            "grp-bilan".to_string(),
            "Choisissez le bilan de la sortie.".to_string(),
        )]);
    }
    Ok(ClotureGroupeDto {
        bilan_code: bilan.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Utc};

    fn participant(n: u128, etat: &str) -> ParticipantGroupeDto {
        ParticipantGroupeDto {
            eleve_id: Uuid::from_u128(n),
            nom: Some("Durand".into()),
            prenom: Some("Léa".into()),
            protege: false,
            etat: etat.into(),
            reponse_qualite: None,
            reponse_le: None,
            motif: None,
            parti_le: None,
            rentre_le: None,
        }
    }

    fn groupe(statut: &str, etats: &[&str]) -> SortieGroupeDto {
        SortieGroupeDto {
            id: Uuid::from_u128(1),
            titre: "Cinéma".into(),
            lieu: "Rouen".into(),
            debut: DateTime::<Utc>::default(),
            fin: DateTime::<Utc>::default(),
            statut: statut.into(),
            cree_par_user_id: Uuid::from_u128(2),
            decide_par_user_id: None,
            decide_le: None,
            decision_motif_code: None,
            annule_motif_code: None,
            bilan_code: None,
            modele_id: None,
            encadrants: vec![],
            participants: etats
                .iter()
                .enumerate()
                .map(|(i, e)| participant(10 + i as u128, e))
                .collect(),
            ecartes: vec![],
        }
    }

    #[test]
    fn actions_selon_l_etat() {
        let a = actions_possibles(&groupe("brouillon", &[]));
        assert!(a.soumettre && a.inviter && a.annuler && !a.decider && !a.depart);
        assert!(actions_possibles(&groupe("soumise", &[])).decider);
        let a = actions_possibles(&groupe("acceptee", &["autorise", "refuse"]));
        assert!(a.depart && !a.retour && !a.clore && a.annuler);
        let a = actions_possibles(&groupe("acceptee", &["parti", "rentre"]));
        assert!(a.retour && !a.clore && !a.annuler);
        let a = actions_possibles(&groupe("acceptee", &["rentre"]));
        assert!(a.clore && !a.depart);
        assert_eq!(actions_possibles(&groupe("close", &[])), Actions::default());
        assert_eq!(
            actions_possibles(&groupe("refusee", &["autorise"])),
            Actions::default()
        );
    }

    #[test]
    fn appels_ne_prennent_que_les_bons_eleves() {
        let g = groupe("acceptee", &["autorise", "refuse", "parti", "autorise"]);
        assert_eq!(
            appel_depart(&g).eleves,
            vec![Uuid::from_u128(10), Uuid::from_u128(13)]
        );
        assert_eq!(appel_retour(&g).eleves, vec![Uuid::from_u128(12)]);
        assert!(appel_depart(&g).encadrants_presents.is_empty());
    }

    #[test]
    fn resume_des_appels_ne_cache_aucun_refus() {
        let r = |e: u128, s: &str| ResultatAppelDto {
            eleve_id: Uuid::from_u128(e),
            resultat: s.into(),
        };
        assert_eq!(
            resume_appel(&[r(1, "ok"), r(2, "ok")]),
            "2 élève(s) pointé(s)."
        );
        let t = resume_appel(&[r(1, "ok"), r(2, "non_autorise"), r(3, "accord_tombe")]);
        assert!(
            t.contains("1 pointé(s), 2 refusé(s)")
                && t.contains("ne part pas")
                && t.contains("accord")
        );
    }

    #[test]
    fn reponses_des_familles() {
        let g = groupe(
            "soumise",
            &[
                "autorise",
                "invite",
                "en_attente",
                "refuse",
                "non_autorise",
                "retire",
            ],
        );
        assert_eq!(decompte_reponses(&g), (1, 2, 2));
    }

    #[test]
    fn protege_jamais_nomme() {
        let mut p = participant(1, "autorise");
        p.protege = true;
        assert!(!nom_participant(&p).contains("Durand"));
        assert_eq!(nom_participant(&participant(1, "autorise")), "Léa Durand");
    }

    fn saisie() -> SaisieGroupe {
        SaisieGroupe {
            titre: "Cinéma".into(),
            lieu: "Rouen".into(),
            debut: "2026-12-12T14:00".into(),
            fin: "2026-12-12T18:00".into(),
        }
    }

    #[test]
    fn creation_valide_et_refus_de_saisies_incoherentes() {
        let g = composer_groupe(&saisie()).unwrap();
        assert_eq!(g.debut.format("%H:%M").to_string(), "13:00");
        assert!(g.eleves.is_empty());
        for (champ, s) in [
            (
                "grp-titre",
                SaisieGroupe {
                    titre: " ".into(),
                    ..saisie()
                },
            ),
            (
                "grp-lieu",
                SaisieGroupe {
                    lieu: "".into(),
                    ..saisie()
                },
            ),
            (
                "grp-debut",
                SaisieGroupe {
                    debut: "".into(),
                    ..saisie()
                },
            ),
            (
                "grp-fin",
                SaisieGroupe {
                    fin: "2026-12-12T13:00".into(),
                    ..saisie()
                },
            ),
        ] {
            assert_eq!(composer_groupe(&s).unwrap_err()[0].0, champ);
        }
    }

    #[test]
    fn decisions_motivees() {
        assert!(composer_acceptation().accepte);
        assert!(composer_refus("").is_err());
        assert!(composer_refus("caprice").is_err());
        assert_eq!(
            composer_refus("securite").unwrap().motif_code.as_deref(),
            Some("securite")
        );
        assert!(composer_annulation("").is_err());
        assert_eq!(composer_annulation("meteo").unwrap().motif_code, "meteo");
        assert!(composer_cloture("super").is_err());
        assert_eq!(composer_cloture("retard").unwrap().bilan_code, "retard");
        assert_eq!(libelle_bilan("sans_incident"), "Sans incident");
        assert_eq!(libelle_motif_ecart("plus_interne"), "n'est plus interne");
    }
}
