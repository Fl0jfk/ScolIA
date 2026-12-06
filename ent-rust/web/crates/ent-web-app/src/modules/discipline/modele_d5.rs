//! Discipline, lots D5 et D6 : conseil de discipline, conseil consultatif du privé, recours (logique pure de l'écran).
//!
//! L'écran ne juge ni le quorum, ni la composition, ni les incompatibilités, ni les délais, ni la voix
//! prépondérante : il lit les saisies et le serveur motive ses refus. Les votes sont des **comptes**, jamais
//! nominatifs.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use ent_types::discipline_d3::DecisionBody;
use ent_types::discipline_d5::{
    AuditionBody, AvisBody, CompositionBody, ConvocationBody, DecisionApresAvisBody,
    DecisionConseilBody, FinMembreBody, IssueRecoursBody, MembreBody, MotifBody, OuvertureBody,
    RecoursBody, ReportBody, SeanceConseilBody, SiegeBody, VoteBody,
};
use uuid::Uuid;

use super::modele_d3::{corps_decision, SaisieDecision};
use crate::noyau::temps::paris_vers_utc;

pub const QUALITES_MEMBRE: &[(&str, &str)] = &[
    ("president", "Chef d'établissement (président)"),
    ("adjoint", "Adjoint"),
    ("cpe", "Conseiller principal d'éducation"),
    ("gestionnaire", "Gestionnaire"),
    (
        "personnel_enseignement",
        "Personnel d'enseignement ou d'éducation",
    ),
    (
        "personnel_atss",
        "Personnel administratif, social ou de santé",
    ),
    ("parent", "Représentant des parents"),
    ("eleve", "Représentant des élèves"),
];
pub const INSTANCES: &[(&str, &str)] = &[
    ("conseil", "Conseil de discipline de l'établissement"),
    (
        "conseil_departemental",
        "Conseil de discipline départemental",
    ),
];
pub const FORMATIONS: &[(&str, &str)] = &[("college", "Collège"), ("lycee", "Lycée")];
pub const MOTIFS_DEPORT: &[(&str, &str)] = &[
    ("lien_personnel", "Lien personnel avec l'élève"),
    ("parent_eleve_concerne", "Parent de l'élève concerné"),
    ("eleve_sous_procedure", "Élève sous procédure"),
    ("eleve_exclu", "Élève exclu"),
    ("demandeur", "Auteur de la demande de saisine"),
    ("victime_temoin", "Victime ou témoin des faits"),
    ("autre", "Autre motif"),
];
pub const QUALITES_AUDITION: &[(&str, &str)] = &[
    ("eleve", "Élève"),
    ("representant_legal", "Représentant légal"),
    ("personne_assistante", "Personne qui assiste l'élève"),
    ("professeur", "Professeur"),
    ("delegue", "Délégué"),
    ("temoin", "Témoin"),
    ("autre", "Autre"),
];
pub const NATURES_RECOURS: &[(&str, &str)] = &[
    ("gracieux", "Recours gracieux"),
    ("hierarchique", "Recours hiérarchique"),
    ("appel_recteur", "Appel devant le recteur"),
    ("interne_prive", "Recours interne (privé)"),
    ("mediation_tutelle", "Médiation de la tutelle"),
    ("contentieux_administratif", "Contentieux administratif"),
    ("contentieux_judiciaire", "Contentieux judiciaire"),
];
pub const AUTEURS_RECOURS: &[(&str, &str)] = &[
    ("eleve_majeur", "L'élève majeur"),
    ("representant", "Un représentant légal"),
    ("chef", "Le chef d'établissement"),
];
pub const ISSUES_RECOURS: &[(&str, &str)] = &[
    ("confirmee", "Sanction confirmée"),
    ("reformee", "Sanction réformée"),
    ("annulee", "Sanction annulée"),
    ("irrecevable", "Recours irrecevable"),
    ("desistement", "Désistement"),
];
pub const MODES_CONVOCATION: &[(&str, &str)] = &[
    ("coffre", "Coffre numérique"),
    ("remise_main_propre", "Remise en main propre"),
    ("recommande", "Lettre recommandée"),
    ("courrier_simple", "Courrier simple"),
    ("courriel", "Courriel"),
];
pub const MOTIFS_REPORT: &[(&str, &str)] =
    &[("quorum", "Quorum non atteint"), ("autre", "Autre motif")];

fn libelle_dans(liste: &[(&str, &str)], code: &str) -> String {
    liste
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, l)| l.to_string())
        .unwrap_or_else(|| code.to_string())
}

pub fn libelle_qualite_membre(c: &str) -> String {
    libelle_dans(QUALITES_MEMBRE, c)
}
pub fn libelle_instance_conseil(c: &str) -> String {
    libelle_dans(INSTANCES, c)
}
pub fn libelle_formation(c: &str) -> String {
    libelle_dans(FORMATIONS, c)
}
pub fn libelle_deport(c: &str) -> String {
    libelle_dans(MOTIFS_DEPORT, c)
}
pub fn libelle_qualite_audition(c: &str) -> String {
    libelle_dans(QUALITES_AUDITION, c)
}
pub fn libelle_nature_recours(c: &str) -> String {
    libelle_dans(NATURES_RECOURS, c)
}
pub fn libelle_issue_recours(c: &str) -> String {
    libelle_dans(ISSUES_RECOURS, c)
}
pub fn libelle_auteur_recours(c: &str) -> String {
    libelle_dans(AUTEURS_RECOURS, c)
}

pub fn libelle_etat_seance(c: &str) -> String {
    match c {
        "planifiee" => "Planifiée",
        "ouverte" => "Ouverte",
        "tenue" => "Tenue",
        "reportee" => "Reportée",
        "annulee" => "Annulée",
        autre => return autre.to_string(),
    }
    .to_string()
}

pub fn ton_etat_seance(c: &str) -> &'static str {
    match c {
        "planifiee" => "info",
        "ouverte" => "avertissement",
        "tenue" => "ok",
        _ => "neutre",
    }
}

/// Les gestes de séance proposés selon son état (le serveur refuse tout geste hors de propos).
pub fn seance_modifiable(etat: &str) -> bool {
    matches!(etat, "planifiee" | "ouverte")
}

pub fn texte(brut: &str) -> Option<String> {
    let t = brut.trim();
    (!t.is_empty()).then(|| t.to_string())
}

fn texte_requis(brut: &str, nom: &str) -> Result<String, String> {
    texte(brut).ok_or_else(|| format!("{nom} : champ obligatoire."))
}

pub fn date_requise(brut: &str, nom: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(brut.trim(), "%Y-%m-%d")
        .map_err(|_| format!("{nom} : date invalide."))
}

fn date_facultative(brut: &str, nom: &str) -> Result<Option<NaiveDate>, String> {
    if brut.trim().is_empty() {
        Ok(None)
    } else {
        date_requise(brut, nom).map(Some)
    }
}

fn entier(brut: &str, nom: &str) -> Result<i16, String> {
    let t = brut.trim();
    if t.is_empty() {
        return Ok(0);
    }
    t.parse::<i16>()
        .ok()
        .filter(|n| *n >= 0)
        .ok_or_else(|| format!("{nom} : nombre invalide."))
}

/// Jour et heure de Paris saisis → instant UTC.
pub fn instant(
    jour: &str,
    heure: &str,
    nom: &str,
) -> Result<chrono::DateTime<chrono::Utc>, String> {
    let d = date_requise(jour, nom)?;
    let t = NaiveTime::parse_from_str(heure.trim(), "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(heure.trim(), "%H:%M:%S"))
        .map_err(|_| format!("{nom} : heure invalide."))?;
    Ok(paris_vers_utc(NaiveDateTime::new(d, t)))
}

pub fn corps_membre(
    user: Option<Uuid>,
    qualite: &str,
    suppleant_de: &str,
    debut: &str,
    fin: &str,
) -> Result<MembreBody, String> {
    let user_id = user.ok_or("Choisissez la personne dans l'annuaire.")?;
    if qualite.is_empty() {
        return Err("Choisissez la qualité du membre.".into());
    }
    let suppleant_de = match suppleant_de.trim() {
        "" => None,
        s => Some(
            s.parse::<Uuid>()
                .map_err(|_| "Titulaire remplacé invalide.")?,
        ),
    };
    Ok(MembreBody {
        user_id,
        qualite: qualite.to_string(),
        suppleant_de,
        debut: date_facultative(debut, "Début")?,
        fin: date_facultative(fin, "Fin")?,
    })
}

pub fn corps_fin_membre(fin: &str, motif: &str) -> Result<FinMembreBody, String> {
    Ok(FinMembreBody {
        fin: date_requise(fin, "Fin")?,
        motif: texte_requis(motif, "Motif")?,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn corps_seance(
    instance: &str,
    formation: &str,
    jour: &str,
    heure: &str,
    lieu: &str,
    delocalisation: &str,
    procedures: Vec<Uuid>,
) -> Result<SeanceConseilBody, String> {
    if instance.is_empty() || formation.is_empty() {
        return Err("Choisissez l'instance et la formation.".into());
    }
    if procedures.is_empty() {
        return Err("Choisissez au moins une procédure à examiner.".into());
    }
    Ok(SeanceConseilBody {
        instance: instance.to_string(),
        formation: formation.to_string(),
        debut: instant(jour, heure, "Séance")?,
        lieu: texte_requis(lieu, "Lieu")?,
        delocalisation_motif: texte(delocalisation),
        procedures,
    })
}

/// Un siège coché : le membre et, le cas échéant, son motif de déport.
pub fn corps_composition(sieges: Vec<(Uuid, String, String)>) -> Result<CompositionBody, String> {
    if sieges.is_empty() {
        return Err("Cochez au moins un membre.".into());
    }
    Ok(CompositionBody {
        sieges: sieges
            .into_iter()
            .map(|(membre_id, deport, detail)| SiegeBody {
                membre_id,
                deport: texte(&deport),
                deport_detail: texte(&detail),
            })
            .collect(),
    })
}

pub fn corps_convocation(
    procedure: Option<Uuid>,
    mode_parties: &str,
    mode_membres: &str,
) -> Result<ConvocationBody, String> {
    if mode_parties.is_empty() || mode_membres.is_empty() {
        return Err("Choisissez le mode de convocation des parties et des membres.".into());
    }
    Ok(ConvocationBody {
        procedure_id: procedure.ok_or("Choisissez la procédure.")?,
        mode_parties: mode_parties.to_string(),
        mode_membres: mode_membres.to_string(),
        temoins: Vec::new(),
    })
}

pub fn corps_ouverture(
    secretaire: Option<Uuid>,
    presents: Vec<Uuid>,
) -> Result<OuvertureBody, String> {
    if presents.is_empty() {
        return Err("Cochez les membres présents.".into());
    }
    Ok(OuvertureBody {
        secretaire_user_id: secretaire.ok_or("Choisissez le secrétaire de séance.")?,
        presents,
    })
}

pub fn corps_report(
    motif: &str,
    detail: &str,
    jour: &str,
    heure: &str,
    lieu: &str,
    urgence: &str,
    presents: Vec<Uuid>,
) -> Result<ReportBody, String> {
    if motif.is_empty() {
        return Err("Choisissez le motif du report.".into());
    }
    Ok(ReportBody {
        motif: motif.to_string(),
        detail: texte_requis(detail, "Précisions")?,
        debut: instant(jour, heure, "Nouvelle séance")?,
        lieu: texte(lieu),
        presents,
        urgence_motif: texte(urgence),
    })
}

pub fn corps_motif(motif: &str) -> Result<MotifBody, String> {
    Ok(MotifBody {
        motif: texte_requis(motif, "Motif")?,
    })
}

pub fn corps_audition(
    procedure: Option<Uuid>,
    qualite: &str,
    user: Option<Uuid>,
    libelle: &str,
    resume: &str,
    silence: bool,
) -> Result<AuditionBody, String> {
    if qualite.is_empty() {
        return Err("Choisissez la qualité de la personne entendue.".into());
    }
    let resume = texte(resume);
    if !silence && resume.is_none() {
        return Err("Résumez ce qui a été dit, ou cochez « n'a rien dit ».".into());
    }
    Ok(AuditionBody {
        procedure_id: procedure.ok_or("Choisissez la procédure.")?,
        qualite: qualite.to_string(),
        user_id: user,
        libelle: texte(libelle),
        resume,
        silence,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn corps_vote(
    procedure: Option<Uuid>,
    categorie: &str,
    duree: &str,
    sursis: bool,
    pour: &str,
    contre: &str,
    blancs: &str,
    preponderante: &str,
) -> Result<VoteBody, String> {
    if categorie.is_empty() {
        return Err("Choisissez la proposition soumise au vote.".into());
    }
    let duree_jours = match duree.trim() {
        "" => None,
        d => Some(entier(d, "Durée")?),
    };
    Ok(VoteBody {
        procedure_id: procedure.ok_or("Choisissez la procédure.")?,
        categorie: categorie.to_string(),
        duree_jours,
        avec_sursis: sursis,
        pour: entier(pour, "Pour")?,
        contre: entier(contre, "Contre")?,
        blancs_nuls: entier(blancs, "Blancs ou nuls")?,
        preponderante_pour: match preponderante {
            "pour" => Some(true),
            "contre" => Some(false),
            _ => None,
        },
    })
}

pub fn corps_decision_conseil(
    procedure: Option<Uuid>,
    vote: &str,
    sanction: Option<DecisionBody>,
    sans_sanction: &str,
    remise_en_seance: bool,
) -> Result<DecisionConseilBody, String> {
    let vote_id = match vote.trim() {
        "" => None,
        v => Some(v.parse::<Uuid>().map_err(|_| "Vote invalide.")?),
    };
    let motif = texte(sans_sanction);
    if sanction.is_none() && motif.is_none() {
        return Err("Prononcez une sanction ou indiquez le motif de l'absence de sanction.".into());
    }
    Ok(DecisionConseilBody {
        procedure_id: procedure.ok_or("Choisissez la procédure.")?,
        vote_id,
        sanction,
        motif_sans_sanction: motif,
        remise_en_seance,
    })
}

/// Sanction saisie à l'écran, ou `None` si la catégorie est vide (décision sans sanction).
pub fn sanction_saisie(s: &SaisieDecision) -> Result<Option<DecisionBody>, String> {
    if s.categorie.is_empty() {
        return Ok(None);
    }
    corps_decision(s).map(Some).map_err(str::to_string)
}

pub fn corps_avis(
    procedure: Option<Uuid>,
    vote: &str,
    sans_sanction: &str,
) -> Result<AvisBody, String> {
    let vote_id = match vote.trim() {
        "" => None,
        v => Some(v.parse::<Uuid>().map_err(|_| "Vote invalide.")?),
    };
    let motif = texte(sans_sanction);
    if vote_id.is_none() && motif.is_none() {
        return Err("Choisissez le vote retenu ou le motif d'un avis sans sanction.".into());
    }
    Ok(AvisBody {
        procedure_id: procedure.ok_or("Choisissez la procédure.")?,
        vote_id,
        motif_sans_sanction: motif,
    })
}

pub fn corps_apres_avis(
    sanction: Option<DecisionBody>,
    sans_sanction: &str,
    ecart: &str,
    main_propre: bool,
) -> Result<DecisionApresAvisBody, String> {
    let motif = texte(sans_sanction);
    if sanction.is_none() && motif.is_none() {
        return Err("Prononcez une sanction ou indiquez le motif de l'absence de sanction.".into());
    }
    Ok(DecisionApresAvisBody {
        sanction,
        motif_sans_sanction: motif,
        motif_ecart: texte(ecart),
        remise_main_propre: main_propre,
    })
}

pub fn corps_recours(nature: &str, auteur: &str, forme_le: &str) -> Result<RecoursBody, String> {
    if nature.is_empty() || auteur.is_empty() {
        return Err("Choisissez la nature du recours et son auteur.".into());
    }
    Ok(RecoursBody {
        nature: nature.to_string(),
        auteur: auteur.to_string(),
        forme_le: date_requise(forme_le, "Date du recours")?,
    })
}

pub fn corps_issue_recours(
    issue: &str,
    issue_le: &str,
    motif: &str,
    reforme: Option<DecisionBody>,
) -> Result<IssueRecoursBody, String> {
    if issue.is_empty() {
        return Err("Choisissez l'issue du recours.".into());
    }
    if issue == "reformee" && reforme.is_none() {
        return Err("Une sanction réformée demande la nouvelle sanction.".into());
    }
    Ok(IssueRecoursBody {
        issue: issue.to_string(),
        issue_le: date_requise(issue_le, "Date de l'issue")?,
        motif: texte_requis(motif, "Motif")?,
        reforme,
    })
}

/// « 5 pour, 2 contre, 1 blanc ou nul » (comptes uniquement).
pub fn resume_vote(pour: i16, contre: i16, blancs: i16) -> String {
    let b = if blancs > 1 {
        "blancs ou nuls"
    } else {
        "blanc ou nul"
    };
    format!("{pour} pour, {contre} contre, {blancs} {b}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_membre_demande_une_personne_et_une_qualite() {
        assert!(corps_membre(None, "parent", "", "", "").is_err());
        assert!(corps_membre(Some(Uuid::nil()), "", "", "", "").is_err());
        let m = corps_membre(Some(Uuid::nil()), "parent", "", "2026-09-01", "").unwrap();
        assert_eq!(m.debut, NaiveDate::from_ymd_opt(2026, 9, 1));
        assert!(m.suppleant_de.is_none());
    }

    #[test]
    fn la_seance_demande_des_procedures_et_un_lieu() {
        let p = vec![Uuid::nil()];
        assert!(corps_seance(
            "conseil",
            "college",
            "2026-12-10",
            "17:30",
            "",
            "",
            p.clone()
        )
        .is_err());
        assert!(corps_seance(
            "conseil",
            "college",
            "2026-12-10",
            "17:30",
            "Salle A",
            "",
            vec![]
        )
        .is_err());
        let s = corps_seance("conseil", "lycee", "2026-12-10", "17:30", "Salle A", "", p).unwrap();
        assert_eq!(s.lieu, "Salle A");
        assert!(s.delocalisation_motif.is_none());
    }

    #[test]
    fn heure_de_paris_convertie_en_utc() {
        let i = instant("2026-12-10", "17:30", "x").unwrap();
        assert_eq!(i.format("%H:%M").to_string(), "16:30");
        assert!(instant("2026-12-10", "25:00", "x").is_err());
    }

    #[test]
    fn la_composition_garde_les_deports() {
        assert!(corps_composition(vec![]).is_err());
        let c =
            corps_composition(vec![(Uuid::nil(), "lien_personnel".into(), " ".into())]).unwrap();
        assert_eq!(c.sieges[0].deport.as_deref(), Some("lien_personnel"));
        assert!(c.sieges[0].deport_detail.is_none());
    }

    #[test]
    fn l_audition_exige_un_resume_ou_le_silence() {
        let p = Some(Uuid::nil());
        assert!(corps_audition(p, "eleve", None, "", "", false).is_err());
        assert!(corps_audition(p, "eleve", None, "", "", true).is_ok());
        assert!(corps_audition(p, "", None, "", "dit", false).is_err());
    }

    #[test]
    fn le_vote_est_un_compte() {
        let p = Some(Uuid::nil());
        let v = corps_vote(p, "exclusion_definitive", "", false, "5", "2", "", "pour").unwrap();
        assert_eq!((v.pour, v.contre, v.blancs_nuls), (5, 2, 0));
        assert_eq!(v.preponderante_pour, Some(true));
        assert!(corps_vote(p, "exclusion_definitive", "", false, "-1", "2", "", "").is_err());
        assert!(corps_vote(p, "", "", false, "1", "1", "", "").is_err());
        assert_eq!(resume_vote(5, 2, 1), "5 pour, 2 contre, 1 blanc ou nul");
    }

    #[test]
    fn la_decision_exige_une_sanction_ou_un_motif() {
        let p = Some(Uuid::nil());
        assert!(corps_decision_conseil(p, "", None, "", false).is_err());
        assert!(corps_decision_conseil(p, "", None, "Faits non établis", false).is_ok());
        assert!(corps_decision_conseil(p, "pas-un-uuid", None, "x", false).is_err());
    }

    #[test]
    fn la_sanction_vide_n_est_pas_une_sanction() {
        assert!(sanction_saisie(&SaisieDecision::default())
            .unwrap()
            .is_none());
        let s = SaisieDecision {
            categorie: "exclusion_definitive".into(),
            motivation: "Motivée".into(),
            ..Default::default()
        };
        assert!(sanction_saisie(&s).unwrap().is_some());
        let sans = SaisieDecision {
            categorie: "exclusion_definitive".into(),
            ..Default::default()
        };
        assert!(sanction_saisie(&sans).is_err());
    }

    #[test]
    fn l_avis_demande_un_vote_ou_un_motif() {
        let p = Some(Uuid::nil());
        assert!(corps_avis(p, "", "").is_err());
        assert!(corps_avis(p, "", "Pas de sanction").is_ok());
    }

    #[test]
    fn le_recours_et_son_issue() {
        assert!(corps_recours("", "chef", "2026-12-01").is_err());
        assert!(corps_recours("gracieux", "representant", "demain").is_err());
        assert!(corps_issue_recours("reformee", "2026-12-20", "Motif", None).is_err());
        assert!(corps_issue_recours("confirmee", "2026-12-20", "", None).is_err());
        assert!(corps_issue_recours("confirmee", "2026-12-20", "Motif", None).is_ok());
    }

    #[test]
    fn les_libelles_inconnus_restent_lisibles() {
        assert_eq!(libelle_etat_seance("tenue"), "Tenue");
        assert_eq!(libelle_etat_seance("x"), "x");
        assert_eq!(libelle_qualite_membre("parent"), "Représentant des parents");
        assert!(seance_modifiable("ouverte") && !seance_modifiable("tenue"));
    }
}
