//! Règles pures du lot **D7** « effacement, gel, archives, droits » (`13_DISCIPLINE.md` §9.3, §17.3 CD-44 à CD-53,
//! §19.7 DIS-222 à DIS-228, §19.10 DIS-265, DIS-275, §21.3, §25, §32.5 DIS-316, DIS-317, DIS-320) :
//! - **demande d'effacement** au changement d'établissement (R511-13 IV) : réponse due sous **deux mois**, le silence
//!   vaut acceptation ; l'exclusion définitive n'est jamais visée ; un refus se motive ;
//! - **terme de la scolarité** dans le second degré : toutes les sanctions s'effacent, exclusion définitive comprise ;
//! - **gel** d'un dossier (recours, contentieux, réquisition) : l'effacement est **reporté** tant que le gel tient
//!   (CD-48, CD-53) ; un gel se revoit au plus tard un an après son début ;
//! - **archive chiffrée** des textes effacés : sort final dix ans après l'effacement (tri, RG-46) ;
//! - **purge à durée** (§21.3) : observations à la fin de l'année scolaire suivante, punitions après un an.
//!
//! Aucune base : les dates sont passées en paramètre (jour de l'établissement).

use crate::procedures::rentree_apres;
use crate::regles::Refus;
use crate::vocab::CategorieSanction;
use chrono::{Months, NaiveDate};

/// Bornes du lot (caractères, mois, années), reprises par les `CHECK` de la migration 2269.
pub mod bornes {
    /// Délai de réponse à une demande d'effacement (R511-13 IV) : le silence vaut acceptation.
    pub const REPONSE_DEMANDE_MOIS: u32 = 2;
    /// Un gel se revoit au plus tard douze mois après son début (motif et revue, DIS-225).
    pub const REVUE_GEL_MOIS_MAX: u32 = 12;
    /// Sort final de l'archive des textes effacés (pièces de procédure : dix ans, tri, RG-46).
    pub const ARCHIVE_ANNEES: u32 = 10;
    /// Durée de conservation des punitions (« cahiers de punitions », instruction de tri 2005).
    pub const PUNITION_MOIS: u32 = 12;
    pub const REFERENCE_GEL: usize = 120;
    pub const MOTIF: usize = 1000;
    pub const MOTIF_MIN: usize = 20;
    pub const NOUVEL_ETABLISSEMENT: usize = 200;
    pub const CONTESTATION: usize = 4000;
    pub const CONTESTATION_MIN: usize = 20;
}

// ---------------------------------------------------------------------------------------------------------------
// Demande d'effacement au changement d'établissement (DIS-223)
// ---------------------------------------------------------------------------------------------------------------

/// Date à laquelle le silence de la direction vaut acceptation (deux mois après la demande).
pub fn reponse_due(demandee_le: NaiveDate) -> NaiveDate {
    demandee_le
        .checked_add_months(Months::new(bornes::REPONSE_DEMANDE_MOIS))
        .unwrap_or(NaiveDate::MAX)
}

/// Le silence vaut acceptation : la date de réponse est passée sans décision.
pub fn silence_vaut_acceptation(reponse_due_le: NaiveDate, aujourdhui: NaiveDate) -> bool {
    aujourdhui > reponse_due_le
}

/// Une demande ne se décide plus explicitement une fois le délai écoulé (elle est acceptée par le silence).
pub fn controler_decision(reponse_due_le: NaiveDate, aujourdhui: NaiveDate) -> Result<(), Refus> {
    if silence_vaut_acceptation(reponse_due_le, aujourdhui) {
        return Err(Refus::ReponseEchue);
    }
    Ok(())
}

/// Sanctions visées par une demande au changement d'établissement : toutes, **sauf** l'exclusion définitive
/// (R511-13 IV).
pub fn visee_par_demande(c: CategorieSanction) -> bool {
    !matches!(
        c,
        CategorieSanction::ExclusionDefinitive | CategorieSanction::ExclusionDefinitiveService
    )
}

/// Motivation d'un refus, d'un gel ou de sa levée (R-DS8) : vingt caractères au moins.
pub fn motivation(texte: &str) -> Result<String, Refus> {
    let t = crate::regles::texte(texte, bornes::MOTIF)?;
    if t.chars().count() < bornes::MOTIF_MIN {
        return Err(Refus::MotivationTropCourte);
    }
    Ok(t)
}

// ---------------------------------------------------------------------------------------------------------------
// Gel (DIS-225, CD-48, CD-53)
// ---------------------------------------------------------------------------------------------------------------

/// Date de revue d'un gel : après aujourd'hui, au plus douze mois après le début. Sans choix : six mois.
pub fn revue_gel(
    choisie: Option<NaiveDate>,
    debut: NaiveDate,
    aujourdhui: NaiveDate,
) -> Result<NaiveDate, Refus> {
    let max = debut
        .checked_add_months(Months::new(bornes::REVUE_GEL_MOIS_MAX))
        .unwrap_or(NaiveDate::MAX);
    let d = choisie.unwrap_or_else(|| debut.checked_add_months(Months::new(6)).unwrap_or(max));
    if d <= aujourdhui || d > max || debut > aujourdhui {
        return Err(Refus::RevueGelInvalide);
    }
    Ok(d)
}

/// Une revue reportée part du jour de la revue et ne dépasse pas douze mois.
pub fn revue_reportee(nouvelle: NaiveDate, aujourdhui: NaiveDate) -> Result<NaiveDate, Refus> {
    revue_gel(Some(nouvelle), aujourdhui, aujourdhui)
}

// ---------------------------------------------------------------------------------------------------------------
// Archive et purges (§21.3)
// ---------------------------------------------------------------------------------------------------------------

/// Sort final d'un texte archivé : dix ans après l'effacement.
pub fn sort_final(efface_le: NaiveDate) -> NaiveDate {
    efface_le
        .checked_add_months(Months::new(12 * bornes::ARCHIVE_ANNEES))
        .unwrap_or(NaiveDate::MAX)
}

/// Purge d'une observation (et d'un incident sans suite) : à la fin de l'année scolaire **suivante** (rend le
/// premier jour où elle est due, convention de D0 : fin d'année au 31 août).
pub fn purge_observation(faite_le: NaiveDate) -> NaiveDate {
    rentree_apres(faite_le, 2)
}

/// Dernier jour de création d'une observation purgeable au `aujourdhui` : tout ce qui est antérieur à la rentrée
/// d'il y a un an.
pub fn observations_purgeables_avant(aujourdhui: NaiveDate) -> NaiveDate {
    // purge_observation(j) <= aujourdhui ⇔ j < rentrée de l'année scolaire précédente.
    rentree_apres(aujourdhui, -1)
}

/// Purge d'une punition : un an après qu'elle a été donnée.
pub fn purge_punition(donnee_le: NaiveDate) -> NaiveDate {
    donnee_le
        .checked_add_months(Months::new(bornes::PUNITION_MOIS))
        .unwrap_or(NaiveDate::MAX)
}

/// Dernier instant (exclu) d'une punition purgeable au `aujourdhui` : un an avant.
pub fn punitions_purgeables_avant(aujourdhui: NaiveDate) -> NaiveDate {
    aujourdhui
        .checked_sub_months(Months::new(bornes::PUNITION_MOIS))
        .unwrap_or(NaiveDate::MIN)
}

/// Contestation des faits par la famille ou l'élève majeur (DIS-316) : texte annexé, sans modifier les faits.
pub fn contestation(texte: &str) -> Result<String, Refus> {
    let t = crate::regles::texte(texte, bornes::CONTESTATION)?;
    if t.chars().count() < bornes::CONTESTATION_MIN {
        return Err(Refus::MotivationTropCourte);
    }
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(a: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, j).unwrap()
    }

    #[test]
    fn deux_mois_puis_silence() {
        assert_eq!(reponse_due(d(2026, 12, 31)), d(2027, 2, 28));
        assert_eq!(reponse_due(d(2027, 1, 15)), d(2027, 3, 15));
        assert!(!silence_vaut_acceptation(d(2027, 3, 15), d(2027, 3, 15)));
        assert!(silence_vaut_acceptation(d(2027, 3, 15), d(2027, 3, 16)));
        assert_eq!(
            controler_decision(d(2027, 3, 15), d(2027, 3, 16)),
            Err(Refus::ReponseEchue)
        );
        assert_eq!(controler_decision(d(2027, 3, 15), d(2027, 3, 15)), Ok(()));
    }

    #[test]
    fn exclusion_definitive_jamais_visee() {
        assert!(!visee_par_demande(CategorieSanction::ExclusionDefinitive));
        assert!(!visee_par_demande(
            CategorieSanction::ExclusionDefinitiveService
        ));
        assert!(visee_par_demande(CategorieSanction::Avertissement));
        assert!(visee_par_demande(CategorieSanction::ExclusionEtablissement));
    }

    #[test]
    fn revue_du_gel_bornee() {
        let debut = d(2027, 1, 10);
        assert_eq!(revue_gel(None, debut, debut), Ok(d(2027, 7, 10)));
        assert_eq!(
            revue_gel(Some(d(2028, 1, 10)), debut, debut),
            Ok(d(2028, 1, 10))
        );
        assert_eq!(
            revue_gel(Some(d(2028, 1, 11)), debut, debut),
            Err(Refus::RevueGelInvalide)
        );
        assert_eq!(
            revue_gel(Some(debut), debut, debut),
            Err(Refus::RevueGelInvalide)
        );
        // Un gel ne commence pas dans le futur.
        assert_eq!(
            revue_gel(None, d(2027, 2, 1), debut),
            Err(Refus::RevueGelInvalide)
        );
        assert_eq!(revue_reportee(d(2027, 12, 1), debut), Ok(d(2027, 12, 1)));
    }

    #[test]
    fn durees_de_conservation() {
        assert_eq!(sort_final(d(2027, 9, 1)), d(2037, 9, 1));
        // Observation de mars 2027 (année 2026-2027) : purgée à la fin de 2027-2028, le 1er septembre 2028.
        assert_eq!(purge_observation(d(2027, 3, 1)), d(2028, 9, 1));
        assert_eq!(purge_observation(d(2026, 9, 1)), d(2028, 9, 1));
        // Le 1er septembre 2028, tout ce qui précède la rentrée 2027 est purgeable.
        assert_eq!(observations_purgeables_avant(d(2028, 9, 1)), d(2027, 9, 1));
        assert_eq!(observations_purgeables_avant(d(2028, 8, 31)), d(2026, 9, 1));
        for j in [
            d(2026, 9, 1),
            d(2027, 3, 1),
            d(2027, 8, 31),
            d(2027, 9, 1),
            d(2028, 6, 30),
        ] {
            for jour in [d(2028, 8, 31), d(2028, 9, 1), d(2029, 9, 1)] {
                assert_eq!(
                    purge_observation(j) <= jour,
                    j < observations_purgeables_avant(jour),
                    "{j} {jour}"
                );
            }
        }
        assert_eq!(purge_punition(d(2027, 2, 28)), d(2028, 2, 28));
        assert_eq!(punitions_purgeables_avant(d(2028, 2, 28)), d(2027, 2, 28));
    }

    #[test]
    fn motivations() {
        assert_eq!(motivation("trop court"), Err(Refus::MotivationTropCourte));
        assert!(motivation("Recours contentieux déposé devant le tribunal administratif.").is_ok());
        assert_eq!(contestation("non"), Err(Refus::MotivationTropCourte));
    }
}
