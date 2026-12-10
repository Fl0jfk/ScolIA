//! Règles pures du lot **D4** « exécution » (`13_DISCIPLINE.md` §8.9, §10, §5 RG-02 à RG-04, §6.3, §32.5, §32.7) :
//! effets d'une sanction sur la journée de l'élève (états attendus publiés aux socles 12, 14, 20, 40, 41), jours
//! d'exclusion **réellement exécutés** (sursis partiel, mesure alternative, révocation), plafond cumulé de huit jours,
//! contrôles de la révocation d'un sursis (R511-13-1, R-DS13), mesure de responsabilisation (accord, convention,
//! heures <= 20, R511-13 II), mesure alternative (engagement signé, issue, effacement propre, R511-13 III),
//! suspension conservatoire de l'accès (cinq jours au plus, R421-12-1).
//!
//! Aucune base : le calendrier des jours de classe est passé en fonction.

use crate::procedures::{plus_jours, rentree_apres};
use crate::regles::Refus;
use crate::vocab::{
    CategorieSanction, EtatAttendu, EtatResponsabilisation, IssueAlternative,
    OrigineResponsabilisation, Sursis,
};
use chrono::{Duration, NaiveDate};

/// Bornes du lot (caractères ou jours), reprises par les `CHECK` des migrations 2266 et 2276.
pub mod bornes {
    pub const STRUCTURE_NOM: usize = 120;
    pub const STRUCTURE_CONTACT: usize = 200;
    pub const ACTIVITE: usize = 300;
    pub const LIEU: usize = 120;
    pub const MOTIF: usize = 1000;
    pub const MOTIVATION_MIN: usize = 20;
    pub const MOTIVATION: usize = 4000;
    /// Plafond de la mesure de responsabilisation (R511-13 II).
    pub const HEURES_MAX: i16 = 20;
    /// Exécution cumulée d'exclusion, sursis révoqué compris (R511-13-1).
    pub const JOURS_EXCLUSION_MAX: i16 = 8;
    /// Suspension conservatoire de l'accès (R421-12-1).
    pub const SUSPENSION_JOURS_MAX: i64 = 5;
    /// Une exécution se reprogramme au plus 120 jours après la décision qui la déclenche (même borne que D3).
    pub const REPROGRAMMATION_JOURS_MAX: i64 = 120;
}

// ---------------------------------------------------------------------------------------------------------------
// Effets d'une sanction (§8.9)
// ---------------------------------------------------------------------------------------------------------------

/// État attendu publié pour une sanction, ou `None` (avertissement, blâme, responsabilisation : aucun effet sur la
/// journée ; exclusion définitive : départ ouvert par le socle 3, lot D5).
pub fn etat_attendu(c: CategorieSanction) -> Option<EtatAttendu> {
    match c {
        CategorieSanction::ExclusionClasse => Some(EtatAttendu::ExcluClasse),
        CategorieSanction::ExclusionEtablissement => Some(EtatAttendu::ExcluEtablissement),
        CategorieSanction::ExclusionService => Some(EtatAttendu::ExcluService),
        _ => None,
    }
}

/// Jours d'exclusion **fermes** d'une décision (exécutés sans révocation).
pub fn jours_fermes(duree: i16, sursis: Sursis, sursis_jours: Option<i16>) -> i16 {
    match sursis {
        Sursis::Aucun => duree,
        Sursis::Total => 0,
        Sursis::Partiel => (duree - sursis_jours.unwrap_or(0)).max(0),
    }
}

/// Jours d'exclusion **avec sursis** (exécutés seulement si le sursis est révoqué).
pub fn jours_avec_sursis(duree: i16, sursis: Sursis, sursis_jours: Option<i16>) -> i16 {
    match sursis {
        Sursis::Aucun => 0,
        Sursis::Total => duree,
        Sursis::Partiel => sursis_jours.unwrap_or(0).min(duree),
    }
}

/// Les `n` jours de classe d'exécution à partir de `debut` (premier jour de classe à partir de `debut` compris).
pub fn jours_d_execution(
    debut: NaiveDate,
    n: i16,
    jour_de_classe: impl Fn(NaiveDate) -> bool,
) -> Vec<NaiveDate> {
    if n <= 0 {
        return Vec::new();
    }
    let mut d = debut;
    while !jour_de_classe(d) {
        d += Duration::days(1);
    }
    let mut out = vec![d];
    while out.len() < n as usize {
        d = plus_jours(d, 1, &jour_de_classe);
        out.push(d);
    }
    out
}

/// Plages continues de jours d'exécution : deux jours se suivent si seuls des jours sans classe les séparent (un
/// week-end ne coupe pas une exclusion). Sert aux états attendus et aux situations de l'appel.
pub fn plages(
    jours: &[NaiveDate],
    jour_de_classe: impl Fn(NaiveDate) -> bool,
) -> Vec<(NaiveDate, NaiveDate)> {
    let mut j: Vec<NaiveDate> = jours.to_vec();
    j.sort();
    j.dedup();
    let mut out: Vec<(NaiveDate, NaiveDate)> = Vec::new();
    for d in j {
        match out.last_mut() {
            Some((_, fin)) if plus_jours(*fin, 1, &jour_de_classe) == d => *fin = d,
            _ => out.push((d, d)),
        }
    }
    out
}

/// Plafond cumulé (R511-13-1) : jours déjà exécutés ou à exécuter pour l'élève sur les mêmes décisions, plus l'ajout.
pub fn plafond_cumule(deja: i16, ajout: i16) -> Result<(), Refus> {
    if deja + ajout > bornes::JOURS_EXCLUSION_MAX {
        return Err(Refus::PlafondHuitJours);
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// Sursis (RG-02, R-DS13, DIS-185, DIS-186)
// ---------------------------------------------------------------------------------------------------------------

/// Ce qu'il faut savoir pour révoquer un sursis.
#[derive(Debug, Clone, Copy)]
pub struct Revocation {
    pub categorie_revoquee: CategorieSanction,
    pub sursis: Sursis,
    pub notifiee: bool,
    pub deja_revoque: bool,
    pub revocable_jusqu_au: Option<NaiveDate>,
    /// Date des nouveaux faits (le plus récent des incidents de la nouvelle procédure).
    pub faits_le: NaiveDate,
    /// Niveau dont les nouveaux faits sont passibles, déclaré et motivé par le décideur ; la nouvelle sanction
    /// prononcée, s'il y en a une, en fixe le plancher.
    pub niveau_nouveaux_faits: CategorieSanction,
    /// La révocation est décidée par le chef d'établissement seul.
    pub par_le_chef: bool,
    /// La nouvelle procédure est celle de la sanction révoquée.
    pub meme_procedure: bool,
    /// Jours d'exclusion déjà exécutés ou prévus pour l'élève au titre de la décision révoquée et de la nouvelle.
    pub jours_deja: i16,
    /// Jours que la révocation fait exécuter.
    pub jours_revoques: i16,
}

/// Contrôles de la révocation : décision nouvelle après une **autre** procédure (R-DS13), sanction notifiée assortie
/// d'un sursis non encore révoqué, nouveaux faits commis pendant la durée de révocabilité et passibles d'un niveau
/// **égal ou supérieur**, compétence (seul le conseil révoque le sursis d'une exclusion définitive), plafond de huit
/// jours d'exclusion cumulés.
pub fn controler_revocation(r: &Revocation) -> Result<(), Refus> {
    if r.sursis == Sursis::Aucun {
        return Err(Refus::PasDeSursis);
    }
    if !r.notifiee {
        return Err(Refus::SanctionNonNotifiee);
    }
    if r.deja_revoque {
        return Err(Refus::SursisDejaRevoque);
    }
    if r.meme_procedure {
        return Err(Refus::MemeProcedure);
    }
    match r.revocable_jusqu_au {
        Some(j) if r.faits_le <= j => {}
        _ => return Err(Refus::SursisEchu),
    }
    if r.niveau_nouveaux_faits.rang() < r.categorie_revoquee.rang() {
        return Err(Refus::NiveauInsuffisant);
    }
    if r.par_le_chef && !r.categorie_revoquee.competence_du_chef() {
        return Err(Refus::RevocationReserveeConseil);
    }
    if r.categorie_revoquee.exclusion_temporaire() {
        plafond_cumule(r.jours_deja, r.jours_revoques)?;
    }
    Ok(())
}

/// Le sursis est échu (DIS-186) : la durée de révocabilité est passée ; la sanction reste au dossier selon R511-13 IV.
pub fn sursis_echu(revocable_jusqu_au: NaiveDate, aujourdhui: NaiveDate) -> bool {
    aujourdhui > revocable_jusqu_au
}

/// Début d'une exécution (reprogrammée après une alternative refusée ou un sursis révoqué) : à partir d'aujourd'hui,
/// au plus 120 jours après.
pub fn controler_debut_execution(debut: NaiveDate, aujourdhui: NaiveDate) -> Result<(), Refus> {
    if debut < aujourdhui || debut > aujourdhui + Duration::days(bornes::REPROGRAMMATION_JOURS_MAX)
    {
        return Err(Refus::DatesExecution);
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// Responsabilisation (R511-13 II, §10, DIS-183)
// ---------------------------------------------------------------------------------------------------------------

/// L'accord de l'élève (ou de ses représentants s'il est mineur) est requis quand la mesure s'exécute **en dehors du
/// temps scolaire** (R511-13 II) ; pour une mesure alternative, l'engagement signé est exigé en plus (R511-13 III).
pub fn accord_requis(hors_temps_scolaire: bool) -> bool {
    hors_temps_scolaire
}

/// Faits connus au moment de commencer une mesure.
#[derive(Debug, Clone, Copy)]
pub struct DebutMesure {
    pub origine: OrigineResponsabilisation,
    pub hors_temps_scolaire: bool,
    pub accord_recueilli: bool,
    pub dans_une_structure: bool,
    pub convention_signee: bool,
    pub engagement_signe: bool,
}

/// Une mesure ne commence qu'une fois ses conditions réunies : accord quand il est requis, convention signée dans une
/// structure partenaire, engagement signé pour une mesure alternative.
pub fn controler_debut(m: &DebutMesure) -> Result<(), Refus> {
    if accord_requis(m.hors_temps_scolaire) && !m.accord_recueilli {
        return Err(Refus::AccordManquant);
    }
    if m.dans_une_structure && !m.convention_signee {
        return Err(Refus::ConventionManquante);
    }
    if m.origine == OrigineResponsabilisation::Alternative && !m.engagement_signe {
        return Err(Refus::EngagementNonSigne);
    }
    Ok(())
}

/// Heures prévues : 1 à 20.
pub fn controler_heures_prevues(h: i16) -> Result<(), Refus> {
    if !(1..=bornes::HEURES_MAX).contains(&h) {
        return Err(Refus::HeuresDepassees);
    }
    Ok(())
}

/// Pointage d'heures réalisées : jamais au-delà des heures prévues (ni de vingt heures).
pub fn pointer(prevues: i16, realisees: i16, ajout: i16) -> Result<i16, Refus> {
    if ajout < 1 || realisees + ajout > prevues || prevues > bornes::HEURES_MAX {
        return Err(Refus::HeuresDepassees);
    }
    Ok(realisees + ajout)
}

/// Machine d'états d'une mesure : prévue → en cours → réalisée | non réalisée ; annulée depuis prévue ou en cours
/// (sanction annulée) ; les états finaux sont figés.
pub fn transition_responsabilisation(
    avant: EtatResponsabilisation,
    apres: EtatResponsabilisation,
) -> Result<(), Refus> {
    use EtatResponsabilisation::*;
    match (avant, apres) {
        (Prevue, EnCours)
        | (EnCours, Realisee)
        | (EnCours, NonRealisee)
        | (Prevue, NonRealisee)
        | (Prevue, Annulee)
        | (EnCours, Annulee) => Ok(()),
        _ => Err(Refus::TransitionInterdite),
    }
}

/// Une mesure se dit réalisée quand toutes ses heures prévues sont faites et l'attestation reçue (structure) ou
/// l'exécution constatée (établissement).
pub fn realisable(prevues: i16, realisees: i16) -> bool {
    realisees >= prevues
}

// ---------------------------------------------------------------------------------------------------------------
// Mesure alternative (R511-13 III, RG-04, DIS-184)
// ---------------------------------------------------------------------------------------------------------------

/// Machine d'états de l'alternative : proposée → acceptée (engagement signé) | refusée ; acceptée → respectée | non
/// respectée.
pub fn transition_alternative(
    avant: IssueAlternative,
    apres: IssueAlternative,
) -> Result<(), Refus> {
    use IssueAlternative::*;
    match (avant, apres) {
        (Proposee, Acceptee)
        | (Proposee, Refusee)
        | (Acceptee, Respectee)
        | (Acceptee, NonRespectee) => Ok(()),
        _ => Err(Refus::TransitionInterdite),
    }
}

/// L'exclusion initiale est exécutée (et reste inscrite) quand l'alternative est refusée ou non respectée.
pub fn exclusion_executee(issue: IssueAlternative) -> bool {
    matches!(
        issue,
        IssueAlternative::Refusee | IssueAlternative::NonRespectee
    )
}

/// Alternative respectée : seule la mesure est inscrite au dossier, effacée **à la fin de l'année scolaire suivante**
/// (R511-13 III) ; rend le premier jour où elle est effacée (convention de D0 : fin d'année au 31 août, Q-DS3).
pub fn echeance_alternative(decision_le: NaiveDate) -> NaiveDate {
    rentree_apres(decision_le, 2)
}

// ---------------------------------------------------------------------------------------------------------------
// Suspension conservatoire de l'accès (R421-12-1, DIS-284)
// ---------------------------------------------------------------------------------------------------------------

/// Cinq jours au plus, début aujourd'hui ou plus tard.
pub fn controler_suspension(
    debut: NaiveDate,
    fin: NaiveDate,
    aujourdhui: NaiveDate,
) -> Result<(), Refus> {
    if debut < aujourdhui || fin < debut {
        return Err(Refus::DatesExecution);
    }
    if (fin - debut).num_days() + 1 > bornes::SUSPENSION_JOURS_MAX {
        return Err(Refus::SuspensionTropLongue);
    }
    Ok(())
}

/// Motivation d'une révocation ou d'une issue (R-DS8) : 20 caractères au moins.
pub fn motivation(texte: &str) -> Result<String, Refus> {
    let t = crate::regles::texte(texte, bornes::MOTIVATION)?;
    if t.chars().count() < bornes::MOTIVATION_MIN {
        return Err(Refus::MotivationTropCourte);
    }
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Datelike, Weekday};

    fn d(a: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, j).unwrap()
    }

    fn classe(x: NaiveDate) -> bool {
        !matches!(x.weekday(), Weekday::Sat | Weekday::Sun)
    }

    #[test]
    fn effets_selon_la_categorie() {
        assert_eq!(
            etat_attendu(CategorieSanction::ExclusionClasse),
            Some(EtatAttendu::ExcluClasse)
        );
        assert_eq!(
            etat_attendu(CategorieSanction::ExclusionEtablissement),
            Some(EtatAttendu::ExcluEtablissement)
        );
        assert_eq!(
            etat_attendu(CategorieSanction::ExclusionService),
            Some(EtatAttendu::ExcluService)
        );
        for c in [
            CategorieSanction::Avertissement,
            CategorieSanction::Blame,
            CategorieSanction::Responsabilisation,
        ] {
            assert_eq!(etat_attendu(c), None);
        }
        assert!(EtatAttendu::ExcluEtablissement.acces_interdit());
        assert!(!EtatAttendu::ExcluClasse.acces_interdit());
        assert!(
            EtatAttendu::ExcluClasse.hors_des_cours()
                && !EtatAttendu::ExcluService.hors_des_cours()
        );
    }

    #[test]
    fn jours_fermes_et_sursis() {
        assert_eq!(jours_fermes(5, Sursis::Aucun, None), 5);
        assert_eq!(jours_fermes(5, Sursis::Total, None), 0);
        assert_eq!(jours_fermes(5, Sursis::Partiel, Some(3)), 2);
        assert_eq!(jours_avec_sursis(5, Sursis::Partiel, Some(3)), 3);
        assert_eq!(jours_avec_sursis(5, Sursis::Total, None), 5);
        assert_eq!(jours_avec_sursis(5, Sursis::Aucun, None), 0);
    }

    #[test]
    fn jours_d_execution_sautent_le_week_end_et_les_plages_le_traversent() {
        // Vendredi 4 décembre 2026, trois jours : vendredi, lundi, mardi.
        let j = jours_d_execution(d(2026, 12, 4), 3, classe);
        assert_eq!(j, vec![d(2026, 12, 4), d(2026, 12, 7), d(2026, 12, 8)]);
        assert_eq!(plages(&j, classe), vec![(d(2026, 12, 4), d(2026, 12, 8))]);
        // Un samedi demandé commence le lundi.
        assert_eq!(
            jours_d_execution(d(2026, 12, 5), 1, classe),
            vec![d(2026, 12, 7)]
        );
        // Deux exécutions séparées par des jours de classe : deux plages.
        let p = plages(&[d(2026, 12, 1), d(2026, 12, 2), d(2026, 12, 9)], classe);
        assert_eq!(
            p,
            vec![
                (d(2026, 12, 1), d(2026, 12, 2)),
                (d(2026, 12, 9), d(2026, 12, 9))
            ]
        );
        assert!(jours_d_execution(d(2026, 12, 1), 0, classe).is_empty());
    }

    fn rev() -> Revocation {
        Revocation {
            categorie_revoquee: CategorieSanction::ExclusionEtablissement,
            sursis: Sursis::Total,
            notifiee: true,
            deja_revoque: false,
            revocable_jusqu_au: Some(d(2027, 8, 31)),
            faits_le: d(2027, 3, 1),
            niveau_nouveaux_faits: CategorieSanction::ExclusionEtablissement,
            par_le_chef: true,
            meme_procedure: false,
            jours_deja: 0,
            jours_revoques: 4,
        }
    }

    #[test]
    fn revocation_controlee() {
        assert!(controler_revocation(&rev()).is_ok());
        assert_eq!(
            controler_revocation(&Revocation {
                sursis: Sursis::Aucun,
                ..rev()
            }),
            Err(Refus::PasDeSursis)
        );
        assert_eq!(
            controler_revocation(&Revocation {
                notifiee: false,
                ..rev()
            }),
            Err(Refus::SanctionNonNotifiee)
        );
        assert_eq!(
            controler_revocation(&Revocation {
                deja_revoque: true,
                ..rev()
            }),
            Err(Refus::SursisDejaRevoque)
        );
        assert_eq!(
            controler_revocation(&Revocation {
                meme_procedure: true,
                ..rev()
            }),
            Err(Refus::MemeProcedure)
        );
        assert_eq!(
            controler_revocation(&Revocation {
                faits_le: d(2027, 9, 1),
                ..rev()
            }),
            Err(Refus::SursisEchu)
        );
        assert_eq!(
            controler_revocation(&Revocation {
                niveau_nouveaux_faits: CategorieSanction::Blame,
                ..rev()
            }),
            Err(Refus::NiveauInsuffisant)
        );
        // Niveau égal : l'exclusion d'un service vaut l'exclusion de l'établissement (rang 5°).
        assert!(controler_revocation(&Revocation {
            niveau_nouveaux_faits: CategorieSanction::ExclusionService,
            ..rev()
        })
        .is_ok());
        assert_eq!(
            controler_revocation(&Revocation {
                jours_deja: 5,
                jours_revoques: 4,
                ..rev()
            }),
            Err(Refus::PlafondHuitJours)
        );
        assert_eq!(
            controler_revocation(&Revocation {
                categorie_revoquee: CategorieSanction::ExclusionDefinitive,
                niveau_nouveaux_faits: CategorieSanction::ExclusionDefinitive,
                ..rev()
            }),
            Err(Refus::RevocationReserveeConseil)
        );
        assert!(sursis_echu(d(2027, 8, 31), d(2027, 9, 1)));
        assert!(!sursis_echu(d(2027, 8, 31), d(2027, 8, 31)));
    }

    #[test]
    fn responsabilisation_accord_convention_heures() {
        let m = DebutMesure {
            origine: OrigineResponsabilisation::Sanction,
            hors_temps_scolaire: true,
            accord_recueilli: false,
            dans_une_structure: true,
            convention_signee: false,
            engagement_signe: false,
        };
        assert_eq!(controler_debut(&m), Err(Refus::AccordManquant));
        assert_eq!(
            controler_debut(&DebutMesure {
                accord_recueilli: true,
                ..m
            }),
            Err(Refus::ConventionManquante)
        );
        assert!(controler_debut(&DebutMesure {
            accord_recueilli: true,
            convention_signee: true,
            ..m
        })
        .is_ok());
        // Dans l'établissement, pendant le temps scolaire : ni accord ni convention.
        assert!(controler_debut(&DebutMesure {
            hors_temps_scolaire: false,
            dans_une_structure: false,
            ..m
        })
        .is_ok());
        let alt = DebutMesure {
            origine: OrigineResponsabilisation::Alternative,
            hors_temps_scolaire: false,
            dans_une_structure: false,
            ..m
        };
        assert_eq!(controler_debut(&alt), Err(Refus::EngagementNonSigne));
        assert!(controler_debut(&DebutMesure {
            engagement_signe: true,
            ..alt
        })
        .is_ok());
        assert!(controler_heures_prevues(20).is_ok());
        assert_eq!(controler_heures_prevues(21), Err(Refus::HeuresDepassees));
        assert_eq!(pointer(10, 8, 2), Ok(10));
        assert_eq!(pointer(10, 8, 3), Err(Refus::HeuresDepassees));
        assert_eq!(pointer(10, 8, 0), Err(Refus::HeuresDepassees));
        use EtatResponsabilisation::*;
        assert!(transition_responsabilisation(Prevue, EnCours).is_ok());
        assert!(transition_responsabilisation(Realisee, EnCours).is_err());
        assert!(transition_responsabilisation(NonRealisee, Realisee).is_err());
    }

    #[test]
    fn alternative_et_son_effacement() {
        use IssueAlternative::*;
        assert!(transition_alternative(Proposee, Acceptee).is_ok());
        assert!(transition_alternative(Acceptee, Respectee).is_ok());
        assert!(transition_alternative(Refusee, Acceptee).is_err());
        assert!(transition_alternative(Respectee, NonRespectee).is_err());
        assert!(exclusion_executee(Refusee) && exclusion_executee(NonRespectee));
        assert!(!exclusion_executee(Respectee) && !exclusion_executee(Acceptee));
        // Décision en mars 2027 : effacée le 1er septembre 2028 (fin de l'année scolaire suivante).
        assert_eq!(echeance_alternative(d(2027, 3, 10)), d(2028, 9, 1));
    }

    #[test]
    fn suspension_cinq_jours_au_plus() {
        let a = d(2026, 12, 1);
        assert!(controler_suspension(a, a + Duration::days(4), a).is_ok());
        assert_eq!(
            controler_suspension(a, a + Duration::days(5), a),
            Err(Refus::SuspensionTropLongue)
        );
        assert_eq!(
            controler_suspension(a - Duration::days(1), a, a),
            Err(Refus::DatesExecution)
        );
    }
}
