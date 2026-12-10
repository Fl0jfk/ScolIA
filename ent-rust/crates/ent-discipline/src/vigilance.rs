//! Lot D10 : vigilance et pilotage (`13_DISCIPLINE.md` §13.2, §19.8, §21.4 ; DIS-107, DIS-238 à DIS-241, DIS-259,
//! DIS-264, DIS-286 ; R-DS14 ; RG-17, RG-27). Règles pures : bornes et préréglages des règles de vigilance, décision
//! d'alerter et raisons lisibles, durée du suivi d'un élève par un adulte, secret statistique.
//!
//! Principes : une règle de vigilance est **déterministe et lisible** (« 3 punitions en 15 jours ») ; elle n'a pour
//! effet qu'une **alerte à un adulte**, jamais une sanction, jamais un score ni un classement (R-DS14) ; l'alerte dit
//! **ses raisons** (les faits comptés et leurs dates) ; elle n'est jamais visible de la famille ni de l'élève. Les
//! indicateurs du pilotage sont **sans nom** et masquent toute case de moins de cinq (§21.4).

use crate::regles::Refus;
use crate::vocab::{IndicateurVigilance, SensibiliteVigilance};
use chrono::{Datelike, Duration, NaiveDate};

pub mod bornes {
    /// Seuil d'une règle : de 2 à 20 faits (§25, `ent_dis_vigilance_regle`).
    pub const SEUIL_MIN: i16 = 2;
    pub const SEUIL_MAX: i16 = 20;
    /// Fenêtre d'une règle : de 7 à 120 jours.
    pub const FENETRE_MIN: i16 = 7;
    pub const FENETRE_MAX: i16 = 120;
    /// Un adulte suit un élève 90 jours au plus (DIS-239), 30 par défaut.
    pub const SUIVI_MAX_JOURS: i64 = 90;
    pub const SUIVI_DEFAUT_JOURS: i64 = 30;
    /// Secret statistique (§21.4) : aucune case de 1 à 4 n'est affichée.
    pub const SECRET: i64 = 5;
    /// Référence d'un signalement externe (numéro de la plateforme, du procès-verbal…), sans texte.
    pub const REFERENCE: usize = 80;
    /// Un signalement externe se trace au plus un an après les faits, jamais dans le futur.
    pub const SIGNALEMENT_RETRO_JOURS: i64 = 365;
    /// Rappel « Faits établissement » : incidents des trente derniers jours.
    pub const RAPPEL_JOURS: i64 = 30;
    /// Tableau de bord : procédures à échéance sous sept jours, bilans de suivi sous quatorze.
    pub const ECHEANCE_PROCEDURE_JOURS: i64 = 7;
    pub const ECHEANCE_SUIVI_JOURS: i64 = 14;
}

/// Une règle préréglée : indicateur, seuil, fenêtre en jours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prereglage {
    pub indicateur: IndicateurVigilance,
    pub seuil: i16,
    pub fenetre_jours: i16,
}

/// Préréglage « normal » (§13.2) : 3 punitions en 15 jours, 2 exclusions de cours en 30, 5 observations négatives en
/// 30, 2 retenues manquées en 30, 3 incidents (auteur présumé) en 30. « Haute » abaisse chaque seuil d'un (jamais sous
/// 2) ; « basse » le relève d'un. Les fenêtres ne changent pas.
pub fn prereglage(s: SensibiliteVigilance) -> Vec<Prereglage> {
    use IndicateurVigilance::*;
    let ecart: i16 = match s {
        SensibiliteVigilance::Basse => 1,
        SensibiliteVigilance::Normale => 0,
        SensibiliteVigilance::Haute => -1,
    };
    [
        (Punitions, 3, 15),
        (ExclusionsCours, 2, 30),
        (ObservationsNegatives, 5, 30),
        (RetenuesManquees, 2, 30),
        (Incidents, 3, 30),
    ]
    .into_iter()
    .map(|(indicateur, seuil, fenetre_jours)| Prereglage {
        indicateur,
        seuil: (seuil + ecart).clamp(bornes::SEUIL_MIN, bornes::SEUIL_MAX),
        fenetre_jours,
    })
    .collect()
}

/// Une règle réglée à la main reste dans les bornes.
pub fn regle_valide(seuil: i16, fenetre_jours: i16) -> Result<(), Refus> {
    if (bornes::SEUIL_MIN..=bornes::SEUIL_MAX).contains(&seuil)
        && (bornes::FENETRE_MIN..=bornes::FENETRE_MAX).contains(&fenetre_jours)
    {
        Ok(())
    } else {
        Err(Refus::VigilanceHorsBornes)
    }
}

/// Premier jour de la fenêtre glissante qui finit `jour` (inclus).
pub fn debut_fenetre(jour: NaiveDate, fenetre_jours: i16) -> NaiveDate {
    jour - Duration::days(i64::from(fenetre_jours) - 1)
}

/// Décide l'alerte : parmi les faits **nouveaux** (pas déjà comptés par une alerte de la même règle), ceux de la
/// fenêtre ; on alerte s'ils atteignent le seuil. Rend les faits retenus, triés par date.
pub fn faits_retenus<T: Clone>(
    faits: &[(T, NaiveDate)],
    seuil: i16,
    fenetre_jours: i16,
    jour: NaiveDate,
) -> Option<Vec<(T, NaiveDate)>> {
    let debut = debut_fenetre(jour, fenetre_jours);
    let mut dans: Vec<(T, NaiveDate)> = faits
        .iter()
        .filter(|(_, d)| *d >= debut && *d <= jour)
        .cloned()
        .collect();
    if dans.len() < usize::try_from(seuil).unwrap_or(usize::MAX) {
        return None;
    }
    dans.sort_by_key(|(_, d)| *d);
    Some(dans)
}

/// Les raisons lisibles d'une alerte (§13.2) : « 3 punitions : 3/11, 7/11, 12/11 ».
pub fn raisons(indicateur: IndicateurVigilance, dates: &[NaiveDate]) -> String {
    let nom = match indicateur {
        IndicateurVigilance::Punitions => ("punition", "punitions"),
        IndicateurVigilance::ExclusionsCours => ("exclusion de cours", "exclusions de cours"),
        IndicateurVigilance::ObservationsNegatives => {
            ("observation négative", "observations négatives")
        }
        IndicateurVigilance::RetenuesManquees => ("retenue manquée", "retenues manquées"),
        IndicateurVigilance::Incidents => ("incident", "incidents"),
    };
    let n = dates.len();
    let liste: Vec<String> = dates
        .iter()
        .map(|d| format!("{}/{}", d.day(), d.month()))
        .collect();
    format!(
        "{n} {} : {}",
        if n > 1 { nom.1 } else { nom.0 },
        liste.join(", ")
    )
}

/// Libellé de la règle : « 3 punitions en 15 jours ».
pub fn libelle_regle(indicateur: IndicateurVigilance, seuil: i16, fenetre_jours: i16) -> String {
    format!(
        "{seuil} {} en {fenetre_jours} jours",
        indicateur.libelle().to_lowercase()
    )
}

/// Fin du suivi d'un élève par un adulte (DIS-239) : `jours` de 1 à 90, 30 par défaut.
pub fn fin_suivi(debut: NaiveDate, jours: Option<i64>) -> Result<NaiveDate, Refus> {
    let j = jours.unwrap_or(bornes::SUIVI_DEFAUT_JOURS);
    if !(1..=bornes::SUIVI_MAX_JOURS).contains(&j) {
        return Err(Refus::SuiviEleveTropLong);
    }
    Ok(debut + Duration::days(j))
}

/// Secret statistique (§21.4) : une case de 1 à 4 n'est pas affichée (`None`) ; zéro et cinq ou plus le sont.
pub fn secret(n: i64) -> Option<i64> {
    if n > 0 && n < bornes::SECRET {
        None
    } else {
        Some(n)
    }
}

/// Date d'un signalement externe : jamais dans le futur, au plus un an en arrière.
pub fn date_signalement(le: NaiveDate, jour: NaiveDate) -> Result<(), Refus> {
    if le > jour {
        Err(Refus::DateFuture)
    } else if le < jour - Duration::days(bornes::SIGNALEMENT_RETRO_JOURS) {
        Err(Refus::EntreeTropAncienne)
    } else {
        Ok(())
    }
}

/// Référence d'un signalement externe : courte, sans retour à la ligne (pas un texte sur l'élève).
pub fn reference(r: &str) -> Result<String, Refus> {
    let r = r.trim();
    if r.is_empty() {
        return Err(Refus::TexteVide);
    }
    if r.chars().count() > bornes::REFERENCE || r.contains(['\n', '\r']) {
        return Err(Refus::TexteTropLong);
    }
    Ok(r.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, j).unwrap()
    }

    #[test]
    fn prereglages_bornes_et_sensibilite() {
        let n = prereglage(SensibiliteVigilance::Normale);
        assert_eq!(n.len(), IndicateurVigilance::TOUS.len());
        assert_eq!(
            n[0],
            Prereglage {
                indicateur: IndicateurVigilance::Punitions,
                seuil: 3,
                fenetre_jours: 15
            }
        );
        let h = prereglage(SensibiliteVigilance::Haute);
        assert!(h.iter().all(|r| r.seuil >= bornes::SEUIL_MIN));
        assert_eq!(h[1].seuil, 2, "jamais sous 2");
        assert_eq!(prereglage(SensibiliteVigilance::Basse)[0].seuil, 4);
        for s in SensibiliteVigilance::TOUS {
            assert!(prereglage(*s)
                .iter()
                .all(|r| regle_valide(r.seuil, r.fenetre_jours).is_ok()));
        }
        assert_eq!(regle_valide(1, 15), Err(Refus::VigilanceHorsBornes));
        assert_eq!(regle_valide(3, 121), Err(Refus::VigilanceHorsBornes));
    }

    #[test]
    fn alerte_et_raisons() {
        let faits = vec![(1, d(11, 3)), (2, d(11, 7)), (3, d(11, 12)), (4, d(10, 1))];
        let r = faits_retenus(&faits, 3, 15, d(11, 12)).unwrap();
        assert_eq!(r.iter().map(|x| x.0).collect::<Vec<_>>(), vec![1, 2, 3]);
        let dates: Vec<_> = r.iter().map(|x| x.1).collect();
        assert_eq!(
            raisons(IndicateurVigilance::Punitions, &dates),
            "3 punitions : 3/11, 7/11, 12/11"
        );
        // Fenêtre glissante : le 3/11 sort le 18/11.
        assert!(faits_retenus(&faits, 3, 15, d(11, 18)).is_none());
        assert!(faits_retenus(&faits, 4, 15, d(11, 12)).is_none());
        // Un fait futur n'est pas compté.
        assert!(faits_retenus(&[(1, d(11, 13)), (2, d(11, 12))], 2, 15, d(11, 12)).is_none());
        assert_eq!(
            raisons(IndicateurVigilance::Incidents, &[d(1, 2)]),
            "1 incident : 2/1"
        );
        assert_eq!(
            libelle_regle(IndicateurVigilance::Punitions, 3, 15),
            "3 punitions en 15 jours"
        );
    }

    #[test]
    fn suivi_secret_et_signalement() {
        assert_eq!(fin_suivi(d(11, 1), None), Ok(d(12, 1)));
        assert_eq!(
            fin_suivi(d(11, 1), Some(91)),
            Err(Refus::SuiviEleveTropLong)
        );
        assert_eq!(fin_suivi(d(11, 1), Some(0)), Err(Refus::SuiviEleveTropLong));
        assert_eq!(secret(0), Some(0));
        assert_eq!(secret(4), None);
        assert_eq!(secret(5), Some(5));
        assert!(date_signalement(d(11, 13), d(11, 12)).is_err());
        assert!(date_signalement(d(11, 12), d(11, 12)).is_ok());
        assert_eq!(reference("  PV 2026/118 "), Ok("PV 2026/118".to_string()));
        assert!(reference("a\nb").is_err());
        assert!(reference(" ").is_err());
    }
}
