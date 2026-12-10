//! Lot D5 du socle 13 : conseil de discipline des EPLE (`13_DISCIPLINE.md` §5.2 RG-18 à RG-31, §12, §19.6
//! DIS-187 à DIS-210). Règles pures : composition (R511-20), incompatibilités (D511-34), convocations et leur délai
//! (D511-31), quorum et report (D511-35), vote à bulletin secret et voix prépondérante (D511-41, R511-27),
//! notification et procès-verbal (D511-42), appel au recteur (R511-49, D511-51), accès des membres au dossier.
//!
//! Le conseil **consultatif** du privé (avis puis décision du chef) vient avec le lot D6.

use chrono::{Datelike, Duration, Months, NaiveDate};

use crate::procedures::MENTION_DROIT_DE_SE_TAIRE;
use crate::regles::Refus;
use crate::vocab::{
    AuteurRecours, CadreProcedure, CategorieSanction, FormationConseil, ModeRemise, NatureRecours,
    QualiteAudition, QualiteDestinataire, QualiteMembre,
};

/// Bornes du lot.
pub mod bornes {
    pub const LIEU: usize = 160;
    pub const MOTIF: usize = 1000;
    pub const RESUME_AUDITION: usize = 4000;
    pub const PROPOSITION: usize = 300;
    pub const LIBELLE: usize = 120;
    pub const PROCEDURES_PAR_SEANCE: usize = 10;
    pub const TEMOINS_PAR_PROCEDURE: usize = 10;
    pub const TOURS_MAX: i16 = 5;
}

/// Délai minimal entre la remise d'une convocation et la séance (D511-31 : au moins cinq jours avant).
pub const CONVOCATION_JOURS: i64 = 5;
/// Fenêtre d'une nouvelle réunion faute de quorum (D511-35 : dans un délai de cinq à dix jours).
pub const REPORT_MIN_JOURS: i64 = 5;
pub const REPORT_MAX_JOURS: i64 = 10;
/// Une séance se planifie au plus quatre mois à l'avance (garde-fou de saisie).
pub const HORIZON_SEANCE_JOURS: i64 = 120;
/// Copie du procès-verbal au recteur (D511-42 : dans les cinq jours qui suivent la séance).
pub const COPIE_RECTEUR_JOURS: i64 = 5;
/// Accès des membres au dossier clos deux jours après la séance (07 D82).
pub const ACCES_MEMBRES_JOURS: i64 = 2;
/// Le recteur décide sur appel dans un délai d'un mois (D511-51).
pub const DECISION_APPEL_MOIS: u32 = 1;
/// Recours gracieux ou hiérarchique contre une décision du chef : deux mois (RG-32).
pub const RECOURS_CHEF_MOIS: u32 = 2;
/// Âge de fin de l'obligation scolaire (L131-1 : seize ans) : au-dessous, l'autorité réaffecte l'élève exclu
/// définitivement (RG-28).
pub const AGE_FIN_OBLIGATION: u32 = 16;
/// Privé (lot D6) : composition du règlement intérieur, au moins un président et deux autres membres qui siègent.
pub const MEMBRES_PRIVE_MIN: usize = 3;

// ---------------------------------------------------------------------------------------------------------------
// Composition (R511-20, RG-18)
// ---------------------------------------------------------------------------------------------------------------

/// Sièges du conseil de discipline d'un EPLE : quatorze membres.
pub fn sieges(f: FormationConseil) -> [(QualiteMembre, u8); 8] {
    use QualiteMembre::*;
    let (parents, eleves) = match f {
        FormationConseil::College => (3, 2),
        FormationConseil::Lycee => (2, 3),
    };
    [
        (President, 1),
        (Adjoint, 1),
        (Cpe, 1),
        (Gestionnaire, 1),
        (PersonnelEnseignement, 4),
        (PersonnelAtss, 1),
        (Parent, parents),
        (Eleve, eleves),
    ]
}

/// Nombre de sièges du conseil.
pub fn total_sieges(f: FormationConseil) -> u8 {
    sieges(f).iter().map(|(_, n)| n).sum()
}

/// Un siège non pourvu par un titulaire ou un suppléant disponible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct SiegeVacant {
    pub qualite: QualiteMembre,
    pub attendus: u8,
    pub pourvus: u8,
}

/// Sièges vacants d'une composition : `pourvus` compte, par qualité, les membres qui siègent (non déportés).
pub fn sieges_vacants(f: FormationConseil, pourvus: &[(QualiteMembre, u8)]) -> Vec<SiegeVacant> {
    sieges(f)
        .iter()
        .filter_map(|&(q, n)| {
            let p = pourvus
                .iter()
                .filter(|(x, _)| *x == q)
                .map(|(_, k)| *k)
                .sum::<u8>();
            (p < n).then_some(SiegeVacant {
                qualite: q,
                attendus: n,
                pourvus: p,
            })
        })
        .collect()
}

/// Un siège ne reçoit pas plus de membres que la composition n'en prévoit.
pub fn sieges_depasses(f: FormationConseil, pourvus: &[(QualiteMembre, u8)]) -> bool {
    sieges(f).iter().any(|&(q, n)| {
        pourvus
            .iter()
            .filter(|(x, _)| *x == q)
            .map(|(_, k)| *k)
            .sum::<u8>()
            > n
    })
}

/// Privé (lot D6, §5.4) : la composition est celle du règlement intérieur ; ScolIA exige au moins
/// [`MEMBRES_PRIVE_MIN`] membres qui siègent, dont le président.
pub fn composition_privee_complete(siegeants: usize, president: bool) -> bool {
    president && siegeants >= MEMBRES_PRIVE_MIN
}

/// Privé : quorum préréglé sur la garantie du public, la majorité des membres appelés qui siègent.
pub fn quorum_prive(siegeants: usize) -> u8 {
    (siegeants / 2 + 1).min(u8::MAX as usize) as u8
}

/// Quorum (D511-35) : la majorité des membres composant le conseil.
pub fn quorum(f: FormationConseil) -> u8 {
    total_sieges(f) / 2 + 1
}

/// Le conseil délibère valablement : quorum atteint, ou nouvelle réunion après un premier défaut de quorum (elle
/// délibère quel que soit le nombre de présents, D511-35).
pub fn delibere_valablement(f: FormationConseil, presents: u8, seconde_reunion: bool) -> bool {
    seconde_reunion || presents >= quorum(f)
}

// ---------------------------------------------------------------------------------------------------------------
// Dates : séance, report, convocations
// ---------------------------------------------------------------------------------------------------------------

/// Tout jour compte (délais du public en jours calendaires).
pub fn tous_les_jours(_: NaiveDate) -> bool {
    true
}

/// Jours comptés du lendemain de `debut` à `fin` inclus, selon le calendrier retenu (privé : jours ouvrés si le
/// règlement intérieur le dit, S-1302).
pub fn jours_comptes(debut: NaiveDate, fin: NaiveDate, compte: fn(NaiveDate) -> bool) -> i64 {
    if fin <= debut {
        return (fin - debut).num_days();
    }
    let mut n = 0;
    let mut d = debut + Duration::days(1);
    while d <= fin {
        if compte(d) {
            n += 1;
        }
        d += Duration::days(1);
    }
    n
}

/// Date d'une séance planifiée : au moins le délai de convocation après aujourd'hui (une convocation ne peut pas
/// être remise à temps sinon), compté selon le calendrier ; au plus [`HORIZON_SEANCE_JOURS`] calendaires.
pub fn date_seance(
    aujourdhui: NaiveDate,
    seance: NaiveDate,
    delai_convocation: i64,
    compte: fn(NaiveDate) -> bool,
) -> Result<(), Refus> {
    let j = (seance - aujourdhui).num_days();
    if jours_comptes(aujourdhui, seance, compte) < delai_convocation || j > HORIZON_SEANCE_JOURS {
        return Err(Refus::SeanceDateInvalide);
    }
    Ok(())
}

/// Nouvelle réunion faute de quorum (D511-35) : entre cinq et dix jours après la première ; en cas d'urgence motivée,
/// plus tôt (mais pas le jour même).
pub fn date_report_quorum(
    premiere: NaiveDate,
    nouvelle: NaiveDate,
    urgence: bool,
) -> Result<(), Refus> {
    let j = (nouvelle - premiere).num_days();
    let min = if urgence { 1 } else { REPORT_MIN_JOURS };
    if j < min || j > REPORT_MAX_JOURS {
        return Err(Refus::ReportHorsFenetre);
    }
    Ok(())
}

/// Une convocation remise (ou présentée) le jour `remise` laisse au moins `delai` jours (comptés selon le
/// calendrier) avant la séance.
pub fn convocation_a_temps(
    remise: NaiveDate,
    seance: NaiveDate,
    delai: i64,
    compte: fn(NaiveDate) -> bool,
) -> bool {
    jours_comptes(remise, seance, compte) >= delai
}

/// Mode d'une convocation selon le destinataire (D511-31) : l'élève, son représentant légal et la personne qui
/// l'assiste par pli recommandé ou remise en main propre contre signature (l'ouverture dans l'ENT ne vaut pas
/// convocation, VERIF R35) ; les membres et les témoins par tout moyen, courrier électronique compris.
pub fn mode_convocation(qualite: QualiteDestinataire, mode: ModeRemise) -> Result<(), Refus> {
    use QualiteDestinataire as Q;
    let ok = match qualite {
        Q::Eleve | Q::RepresentantLegal | Q::PersonneAssistante => {
            matches!(mode, ModeRemise::Recommande | ModeRemise::RemiseMainPropre)
        }
        Q::Membre | Q::Temoin => true,
        Q::ParentInformation | Q::Demandeur => false,
    };
    if ok {
        Ok(())
    } else {
        Err(Refus::ModeNonAdmis)
    }
}

/// Une partie (élève, représentant légal, personne qui assiste) : sa convocation tardive bloque la séance.
pub fn partie(qualite: QualiteDestinataire) -> bool {
    matches!(
        qualite,
        QualiteDestinataire::Eleve
            | QualiteDestinataire::RepresentantLegal
            | QualiteDestinataire::PersonneAssistante
    )
}

/// Fin de l'accès des membres au dossier (lecture seule, temporaire).
pub fn acces_membres_jusqu_au(seance: NaiveDate) -> NaiveDate {
    seance + Duration::days(ACCES_MEMBRES_JOURS)
}

/// Échéance de la copie du procès-verbal au recteur.
pub fn copie_recteur_due(seance: NaiveDate) -> NaiveDate {
    seance + Duration::days(COPIE_RECTEUR_JOURS)
}

// ---------------------------------------------------------------------------------------------------------------
// Vote (D511-41, R511-27, R-DS24)
// ---------------------------------------------------------------------------------------------------------------

/// Résultat d'un tour de vote à bulletin secret : comptes seulement, jamais de vote nominatif.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comptes {
    pub pour: i16,
    pub contre: i16,
    pub blancs_nuls: i16,
}

/// Contrôle les comptes et dit si la proposition est adoptée : seuls les membres présents à voix délibérative votent ;
/// majorité des suffrages exprimés (blancs et nuls non comptés) ; partage des voix : voix prépondérante du président,
/// dont le sens doit être donné (et seulement dans ce cas).
pub fn resultat_vote(
    c: Comptes,
    votants: i16,
    preponderante_pour: Option<bool>,
) -> Result<bool, Refus> {
    if c.pour < 0 || c.contre < 0 || c.blancs_nuls < 0 {
        return Err(Refus::VoteIncoherent);
    }
    let total = c.pour + c.contre + c.blancs_nuls;
    if total == 0 || total > votants {
        return Err(Refus::VoteIncoherent);
    }
    match (c.pour.cmp(&c.contre), preponderante_pour) {
        (std::cmp::Ordering::Equal, Some(p)) if c.pour > 0 => Ok(p),
        (std::cmp::Ordering::Equal, None) if c.pour > 0 => Err(Refus::VoixPreponderante),
        (std::cmp::Ordering::Equal, _) => {
            // Aucun suffrage exprimé : la proposition n'est pas adoptée, sans voix prépondérante.
            if preponderante_pour.is_some() {
                Err(Refus::VoteIncoherent)
            } else {
                Ok(false)
            }
        }
        (_, Some(_)) => Err(Refus::VoteIncoherent),
        (o, None) => Ok(o == std::cmp::Ordering::Greater),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Recours (§8.10, RG-31, RG-32)
// ---------------------------------------------------------------------------------------------------------------

/// Recours admis selon le cadre, l'instance qui a décidé et son auteur (R511-49 : représentant légal, élève majeur,
/// chef). Privé (§5.4, §8.10) : recours gracieux, recours interne s'il est prévu par le règlement intérieur,
/// médiation de la tutelle, juge judiciaire ; jamais le recteur ni le juge administratif.
pub fn recours_admis(
    nature: NatureRecours,
    conseil: bool,
    auteur: AuteurRecours,
    cadre: CadreProcedure,
    recours_interne: bool,
) -> Result<(), Refus> {
    use NatureRecours as N;
    let famille = auteur != AuteurRecours::Chef;
    let ok = match cadre {
        CadreProcedure::Eple => match nature {
            N::AppelRecteur => conseil,
            N::Gracieux | N::Hierarchique => !conseil && famille,
            N::ContentieuxAdministratif => famille,
            N::InternePrive | N::MediationTutelle | N::ContentieuxJudiciaire => false,
        },
        CadreProcedure::PriveSousContrat | CadreProcedure::PriveHorsContrat => match nature {
            N::Gracieux | N::MediationTutelle | N::ContentieuxJudiciaire => famille,
            N::InternePrive => famille && recours_interne,
            N::AppelRecteur | N::Hierarchique | N::ContentieuxAdministratif => false,
        },
        CadreProcedure::PremierDegre => false,
    };
    if ok {
        Ok(())
    } else {
        Err(Refus::RecoursNonAdmis)
    }
}

/// Dernier jour pour former le recours, à compter de la notification écrite (`None` : pas d'échéance calculée).
pub fn recours_forme_au_plus_tard(nature: NatureRecours, notifiee: NaiveDate) -> Option<NaiveDate> {
    match nature {
        NatureRecours::AppelRecteur => Some(notifiee + Duration::days(8)),
        NatureRecours::Gracieux
        | NatureRecours::Hierarchique
        | NatureRecours::ContentieuxAdministratif => {
            notifiee.checked_add_months(Months::new(RECOURS_CHEF_MOIS))
        }
        _ => None,
    }
}

/// Échéance de la décision sur recours : un mois pour l'appel au recteur (D511-51) ; deux mois pour un recours
/// gracieux ou hiérarchique (le silence vaut rejet, CRPA L231-4) ; aucune pour le juge.
pub fn decision_recours_due(nature: NatureRecours, forme: NaiveDate) -> Option<NaiveDate> {
    match nature {
        NatureRecours::AppelRecteur => forme.checked_add_months(Months::new(DECISION_APPEL_MOIS)),
        NatureRecours::Gracieux | NatureRecours::Hierarchique => {
            forme.checked_add_months(Months::new(2))
        }
        _ => None,
    }
}

/// Élève soumis à l'obligation scolaire au jour donné (moins de seize ans).
pub fn obligation_scolaire(naissance: Option<NaiveDate>, jour: NaiveDate) -> bool {
    match naissance {
        None => true,
        Some(n) => {
            let mut age = jour.year() - n.year();
            if (jour.month(), jour.day()) < (n.month(), n.day()) {
                age -= 1;
            }
            age < AGE_FIN_OBLIGATION as i32
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Pièces : convocation et procès-verbal
// ---------------------------------------------------------------------------------------------------------------

fn jj(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

/// Éléments d'une convocation.
#[derive(Debug, Clone)]
pub struct Convocation<'a> {
    pub numero: &'a str,
    pub faits: &'a str,
    pub date: NaiveDate,
    pub heure: &'a str,
    pub lieu: &'a str,
    pub departemental: bool,
    pub mineur: bool,
    /// Privé (lot D6) : instance consultative du règlement intérieur, la décision appartient au chef.
    pub consultatif: bool,
}

fn nom_instance(departemental: bool, consultatif: bool) -> &'static str {
    match (departemental, consultatif) {
        (true, _) => "conseil de discipline départemental",
        (false, true) => "conseil de discipline (instance consultative du règlement intérieur)",
        (false, false) => "conseil de discipline",
    }
}

/// Convocation des parties (élève, représentant légal, personne qui assiste) : faits reprochés, date, heure et lieu,
/// droit de se taire, assistance, consultation du dossier, droit d'être entendu (D511-31, D511-32, R511-12-1).
pub fn texte_convocation_partie(c: &Convocation<'_>) -> String {
    let instance = nom_instance(c.departemental, c.consultatif);
    let decision = if c.consultatif {
        "Le conseil de discipline rend un avis ; la décision appartient au chef d'établissement, qui vous la notifiera."
    } else {
        "La décision du conseil de discipline est notifiée le jour même."
    };
    let representant = if c.mineur {
        " Ses représentants légaux sont convoqués et peuvent être entendus."
    } else {
        ""
    };
    format!(
        "Convocation devant le {instance} (procédure {}).\n\nL'élève est convoqué devant le {instance} le {} à {}, \
         lieu : {}.{representant}\n\nFaits reprochés :\n{}\n\n{}\n\nL'élève peut présenter sa défense oralement ou par \
         écrit, se faire assister par une personne de son choix et être entendu, ainsi que la personne qui l'assiste. \
         Le dossier peut être consulté à l'établissement avant la séance, par l'élève, ses représentants légaux et la \
         personne qui l'assiste. {decision}",
        c.numero,
        jj(c.date),
        c.heure,
        c.lieu,
        c.faits,
        MENTION_DROIT_DE_SE_TAIRE,
    )
}

/// Convocation d'un membre ou d'un témoin (tout moyen) : date, heure, lieu ; aucun fait détaillé (le dossier est
/// consulté par l'accès temporaire des membres, jamais transmis).
pub fn texte_convocation_membre(c: &Convocation<'_>, temoin: bool) -> String {
    let instance = nom_instance(c.departemental, c.consultatif);
    let qui = if temoin {
        "Vous êtes convoqué en qualité de témoin"
    } else {
        "Vous êtes convoqué en qualité de membre"
    };
    let suite = if temoin {
        "Votre audition porte sur les faits dont vous avez été témoin."
    } else {
        "Le dossier est consultable dans l'ENT, en lecture seule, jusqu'à deux jours après la séance. Les délibérations \
         et le vote sont secrets."
    };
    format!(
        "Convocation du {instance} (procédure {}).\n\n{qui} à la séance du {} à {}, lieu : {}.\n\n{suite}",
        c.numero,
        jj(c.date),
        c.heure,
        c.lieu
    )
}

/// Une audition au procès-verbal.
#[derive(Debug, Clone)]
pub struct AuditionPv<'a> {
    pub qualite: QualiteAudition,
    pub nom: &'a str,
    pub resume: Option<&'a str>,
    pub silence: bool,
}

/// Un tour de vote au procès-verbal (comptes seulement).
#[derive(Debug, Clone)]
pub struct VotePv<'a> {
    pub tour: i16,
    pub proposition: &'a str,
    pub comptes: Comptes,
    pub preponderante: bool,
    pub adoptee: bool,
}

/// Une procédure examinée au procès-verbal.
#[derive(Debug, Clone)]
pub struct ProcedurePv<'a> {
    pub numero: &'a str,
    pub faits: &'a str,
    pub auditions: Vec<AuditionPv<'a>>,
    pub votes: Vec<VotePv<'a>>,
    pub decision: &'a str,
}

/// Éléments du procès-verbal (D511-42 : présents, griefs, réponses de l'élève, observations de la personne qui
/// l'assiste, décision ; signé du président et du secrétaire de séance).
#[derive(Debug, Clone)]
pub struct Pv<'a> {
    pub date: NaiveDate,
    pub lieu: &'a str,
    pub departemental: bool,
    /// Privé : le vote produit un avis, la décision est un acte distinct du chef (DIS-211).
    pub consultatif: bool,
    pub seconde_reunion: bool,
    pub presents: Vec<(QualiteMembre, &'a str)>,
    pub excuses: usize,
    pub president: &'a str,
    pub secretaire: &'a str,
    pub procedures: Vec<ProcedurePv<'a>>,
}

pub fn texte_pv(pv: &Pv<'_>) -> String {
    let instance = nom_instance(pv.departemental, pv.consultatif);
    let mut s = format!(
        "Procès-verbal de la séance du {instance} du {}, lieu : {}.\n\nPrésident : {}. Secrétaire de séance : {}.\n",
        jj(pv.date),
        pv.lieu,
        pv.president,
        pv.secretaire
    );
    if pv.seconde_reunion {
        s.push_str("Nouvelle réunion après un défaut de quorum : le conseil délibère quel que soit le nombre de présents.\n");
    }
    s.push_str(&format!("\nMembres présents ({}) :\n", pv.presents.len()));
    for (q, n) in &pv.presents {
        s.push_str(&format!("- {n}, {}\n", q.libelle()));
    }
    if pv.excuses > 0 {
        s.push_str(&format!("Membres absents ou déportés : {}.\n", pv.excuses));
    }
    for p in &pv.procedures {
        s.push_str(&format!(
            "\nProcédure {}\n\nFaits reprochés :\n{}\n",
            p.numero, p.faits
        ));
        if !p.auditions.is_empty() {
            s.push_str("\nAuditions :\n");
            for a in &p.auditions {
                let r = if a.silence {
                    "a fait usage de son droit de se taire".to_string()
                } else {
                    a.resume.unwrap_or("entendu").to_string()
                };
                s.push_str(&format!("- {} ({}) : {r}\n", a.nom, a.qualite.libelle()));
            }
        }
        if !p.votes.is_empty() {
            s.push_str("\nVotes à bulletin secret :\n");
            for v in &p.votes {
                s.push_str(&format!(
                    "- tour {} : {} ; pour {}, contre {}, blancs et nuls {} ; {}{}\n",
                    v.tour,
                    v.proposition,
                    v.comptes.pour,
                    v.comptes.contre,
                    v.comptes.blancs_nuls,
                    if v.adoptee {
                        "adoptée"
                    } else {
                        "non adoptée"
                    },
                    if v.preponderante {
                        " (voix prépondérante du président)"
                    } else {
                        ""
                    }
                ));
            }
        }
        s.push_str(&format!(
            "\n{} : {}\n",
            if pv.consultatif {
                "Avis du conseil"
            } else {
                "Décision"
            },
            p.decision
        ));
    }
    s
}

/// Libellé d'une proposition de sanction au vote.
pub fn libelle_proposition(c: CategorieSanction, duree: Option<i16>, sursis: bool) -> String {
    let mut s = c.libelle().to_string();
    if let Some(d) = duree {
        s.push_str(&format!(", {d} jour{}", if d > 1 { "s" } else { "" }));
    }
    if sursis {
        s.push_str(", avec sursis");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, j).unwrap()
    }

    #[test]
    fn composition_quatorze_membres() {
        assert_eq!(total_sieges(FormationConseil::College), 14);
        assert_eq!(total_sieges(FormationConseil::Lycee), 14);
        assert_eq!(quorum(FormationConseil::Lycee), 8);
        let pourvus = [
            (QualiteMembre::President, 1),
            (QualiteMembre::Parent, 2),
            (QualiteMembre::Eleve, 3),
        ];
        let v = sieges_vacants(FormationConseil::College, &pourvus);
        assert!(v
            .iter()
            .any(|s| s.qualite == QualiteMembre::Parent && s.attendus == 3 && s.pourvus == 2));
        assert!(!v.iter().any(|s| s.qualite == QualiteMembre::President));
        assert!(
            sieges_depasses(FormationConseil::College, &pourvus),
            "trois élèves en collège : un de trop"
        );
        assert!(!sieges_depasses(FormationConseil::Lycee, &pourvus));
    }

    #[test]
    fn quorum_et_seconde_reunion() {
        assert!(!delibere_valablement(FormationConseil::College, 7, false));
        assert!(delibere_valablement(FormationConseil::College, 8, false));
        assert!(
            delibere_valablement(FormationConseil::College, 3, true),
            "D511-35 : quel que soit le nombre"
        );
        assert!(date_report_quorum(d(2026, 12, 1), d(2026, 12, 6), false).is_ok());
        assert_eq!(
            date_report_quorum(d(2026, 12, 1), d(2026, 12, 4), false),
            Err(Refus::ReportHorsFenetre)
        );
        assert!(
            date_report_quorum(d(2026, 12, 1), d(2026, 12, 4), true).is_ok(),
            "urgence"
        );
        assert_eq!(
            date_report_quorum(d(2026, 12, 1), d(2026, 12, 12), true),
            Err(Refus::ReportHorsFenetre)
        );
    }

    #[test]
    fn dates_et_convocations() {
        let t = tous_les_jours;
        assert!(date_seance(d(2026, 12, 1), d(2026, 12, 6), 5, t).is_ok());
        assert_eq!(
            date_seance(d(2026, 12, 1), d(2026, 12, 5), 5, t),
            Err(Refus::SeanceDateInvalide)
        );
        assert_eq!(
            date_seance(d(2026, 12, 1), d(2027, 6, 1), 5, t),
            Err(Refus::SeanceDateInvalide)
        );
        assert!(convocation_a_temps(d(2026, 12, 1), d(2026, 12, 6), 5, t));
        assert!(!convocation_a_temps(d(2026, 12, 2), d(2026, 12, 6), 5, t));
        // Jours ouvrés (privé, S-1302) : du mardi 1er au dimanche 6 décembre 2026, trois jours ouvrés seulement
        // (mercredi, jeudi, vendredi : le jour de remise ne compte pas).
        let ouvre = |j: NaiveDate| j.weekday().number_from_monday() <= 5;
        assert_eq!(jours_comptes(d(2026, 12, 1), d(2026, 12, 6), ouvre), 3);
        assert!(!convocation_a_temps(
            d(2026, 12, 1),
            d(2026, 12, 6),
            5,
            ouvre
        ));
        assert!(convocation_a_temps(
            d(2026, 12, 1),
            d(2026, 12, 8),
            5,
            ouvre
        ));
        assert_eq!(
            date_seance(d(2026, 12, 1), d(2026, 12, 8), 5, ouvre),
            Ok(())
        );
        assert_eq!(
            date_seance(d(2026, 12, 1), d(2026, 12, 7), 5, ouvre),
            Err(Refus::SeanceDateInvalide)
        );
        assert!(mode_convocation(
            QualiteDestinataire::RepresentantLegal,
            ModeRemise::Recommande
        )
        .is_ok());
        assert_eq!(
            mode_convocation(QualiteDestinataire::Eleve, ModeRemise::Coffre),
            Err(Refus::ModeNonAdmis),
            "l'ouverture dans l'ENT ne vaut pas convocation"
        );
        assert!(mode_convocation(QualiteDestinataire::Membre, ModeRemise::Courriel).is_ok());
        assert!(
            partie(QualiteDestinataire::PersonneAssistante) && !partie(QualiteDestinataire::Temoin)
        );
        assert_eq!(acces_membres_jusqu_au(d(2026, 12, 6)), d(2026, 12, 8));
        assert_eq!(copie_recteur_due(d(2026, 12, 6)), d(2026, 12, 11));
    }

    #[test]
    fn vote_secret() {
        let c = |p, c, b| Comptes {
            pour: p,
            contre: c,
            blancs_nuls: b,
        };
        assert_eq!(resultat_vote(c(7, 3, 2), 12, None), Ok(true));
        assert_eq!(resultat_vote(c(3, 7, 2), 12, None), Ok(false));
        assert_eq!(
            resultat_vote(c(4, 4, 4), 12, None),
            Err(Refus::VoixPreponderante)
        );
        assert_eq!(
            resultat_vote(c(4, 4, 4), 12, Some(true)),
            Ok(true),
            "R511-27 : voix prépondérante"
        );
        assert_eq!(
            resultat_vote(c(5, 4, 0), 12, Some(true)),
            Err(Refus::VoteIncoherent)
        );
        assert_eq!(
            resultat_vote(c(7, 4, 2), 12, None),
            Err(Refus::VoteIncoherent),
            "plus de bulletins que de votants"
        );
        assert_eq!(
            resultat_vote(c(0, 0, 5), 12, None),
            Ok(false),
            "blancs et nuls non comptés"
        );
        assert_eq!(
            resultat_vote(c(0, 0, 0), 12, None),
            Err(Refus::VoteIncoherent)
        );
    }

    #[test]
    fn recours() {
        use AuteurRecours as A;
        use NatureRecours as N;
        let e = CadreProcedure::Eple;
        let p = CadreProcedure::PriveSousContrat;
        assert!(
            recours_admis(N::AppelRecteur, true, A::Chef, e, false).is_ok(),
            "R511-49 : le chef peut faire appel"
        );
        assert_eq!(
            recours_admis(N::AppelRecteur, false, A::Representant, e, false),
            Err(Refus::RecoursNonAdmis)
        );
        assert!(recours_admis(N::Gracieux, false, A::Representant, e, false).is_ok());
        assert_eq!(
            recours_admis(N::Gracieux, true, A::Representant, e, false),
            Err(Refus::RecoursNonAdmis),
            "l'appel au recteur est le recours préalable obligatoire"
        );
        assert_eq!(
            recours_admis(N::InternePrive, true, A::Representant, e, true),
            Err(Refus::RecoursNonAdmis)
        );
        // Privé : ni recteur ni juge administratif ; recours interne seulement s'il est prévu.
        assert_eq!(
            recours_admis(N::AppelRecteur, true, A::Representant, p, true),
            Err(Refus::RecoursNonAdmis)
        );
        assert_eq!(
            recours_admis(N::ContentieuxAdministratif, true, A::Representant, p, true),
            Err(Refus::RecoursNonAdmis)
        );
        assert!(recours_admis(N::InternePrive, true, A::Representant, p, true).is_ok());
        assert_eq!(
            recours_admis(N::InternePrive, true, A::Representant, p, false),
            Err(Refus::RecoursNonAdmis)
        );
        assert!(recours_admis(
            N::MediationTutelle,
            true,
            A::EleveMajeur,
            CadreProcedure::PriveHorsContrat,
            false
        )
        .is_ok());
        assert!(recours_admis(N::ContentieuxJudiciaire, false, A::Representant, p, false).is_ok());
        assert_eq!(
            recours_admis(N::MediationTutelle, true, A::Chef, p, true),
            Err(Refus::RecoursNonAdmis)
        );
        assert_eq!(
            recours_forme_au_plus_tard(N::AppelRecteur, d(2026, 12, 7)),
            Some(d(2026, 12, 15))
        );
        assert_eq!(
            decision_recours_due(N::AppelRecteur, d(2026, 12, 10)),
            Some(d(2027, 1, 10))
        );
        assert_eq!(
            decision_recours_due(N::ContentieuxAdministratif, d(2026, 12, 10)),
            None
        );
    }

    #[test]
    fn composition_privee() {
        assert!(composition_privee_complete(3, true));
        assert!(!composition_privee_complete(2, true));
        assert!(!composition_privee_complete(5, false), "le président siège");
        assert_eq!(quorum_prive(3), 2);
        assert_eq!(quorum_prive(6), 4);
    }

    #[test]
    fn obligation_scolaire_seize_ans() {
        assert!(obligation_scolaire(Some(d(2011, 12, 2)), d(2027, 12, 1)));
        assert!(!obligation_scolaire(Some(d(2011, 12, 1)), d(2027, 12, 1)));
        assert!(
            obligation_scolaire(None, d(2027, 12, 1)),
            "date inconnue : prudence"
        );
    }

    #[test]
    fn pieces() {
        let c = Convocation {
            numero: "PROC-2026-0001",
            faits: "Coups portés à un surveillant.",
            date: d(2026, 12, 10),
            heure: "17 h 00",
            lieu: "salle du conseil",
            departemental: false,
            mineur: true,
            consultatif: false,
        };
        let t = texte_convocation_partie(&c);
        assert!(
            t.contains(MENTION_DROIT_DE_SE_TAIRE)
                && t.contains("10/12/2026")
                && t.contains("représentants")
        );
        assert!(crate::procedures::mentions_obligatoires(
            crate::vocab::NaturePieceProcedure::ConvocationConseil,
            &t
        )
        .is_ok());
        let m = texte_convocation_membre(&c, false);
        assert!(
            !m.contains("Coups"),
            "un membre ne reçoit pas les faits par la convocation"
        );
        let pv = Pv {
            date: d(2026, 12, 10),
            lieu: "salle du conseil",
            departemental: false,
            consultatif: false,
            seconde_reunion: false,
            presents: vec![(QualiteMembre::President, "A. Martin")],
            excuses: 2,
            president: "A. Martin",
            secretaire: "B. Durand",
            procedures: vec![ProcedurePv {
                numero: "PROC-2026-0001",
                faits: "Coups portés à un surveillant.",
                auditions: vec![AuditionPv {
                    qualite: QualiteAudition::Eleve,
                    nom: "L'élève",
                    resume: None,
                    silence: true,
                }],
                votes: vec![VotePv {
                    tour: 1,
                    proposition: "Exclusion définitive de l'établissement",
                    comptes: Comptes {
                        pour: 6,
                        contre: 6,
                        blancs_nuls: 0,
                    },
                    preponderante: true,
                    adoptee: true,
                }],
                decision: "Exclusion définitive de l'établissement",
            }],
        };
        let t = texte_pv(&pv);
        assert!(
            t.contains("droit de se taire")
                && t.contains("pour 6, contre 6")
                && t.contains("prépondérante")
        );
        assert!(!t.contains("a voté"), "jamais de vote nominatif");
        assert!(t.contains("Décision : Exclusion"));
        // Privé : avis du conseil, décision du chef.
        let prive = Convocation {
            consultatif: true,
            ..c
        };
        let t = texte_convocation_partie(&prive);
        assert!(
            t.contains("rend un avis")
                && t.contains("instance consultative")
                && !t.contains("le jour même")
        );
        assert!(crate::procedures::mentions_obligatoires(
            crate::vocab::NaturePieceProcedure::ConvocationConseil,
            &t
        )
        .is_ok());
        let t = texte_pv(&Pv {
            consultatif: true,
            ..pv
        });
        assert!(t.contains("Avis du conseil : Exclusion") && !t.contains("Décision :"));
    }
}
