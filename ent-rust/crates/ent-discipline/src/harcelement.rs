//! Lot D9 : harcèlement entre élèves et recueil des atteintes (`13_DISCIPLINE.md` §14, §17.4, §19.9, §32 ;
//! DIS-250 à DIS-258, DIS-294, DIS-305, DIS-306, DIS-308, DIS-314, DIS-315 ; R-DS23, R-DS36 à R-DS39 ; RG-38).
//! Règles pures : bornes, débit des signalements, étapes préréglées du protocole, transitions d'une situation,
//! paires d'éloignement, suites dues par auteur, clôture, textes neutres (accusé de réception, consigne aux
//! professeurs, information de la famille de l'élève cible).
//!
//! Principes : la situation se lit par ses **référents** et la direction seulement ; les autres adultes reçoivent une
//! **consigne** sans motif ; le nom du signalant ne sort jamais ; dès que les faits sont établis, une suite est
//! **due contre chaque auteur** (R421-10 d) ; on ne déplace pas la victime sans son accord (R-DS38) ; ScolIA trace
//! une transmission, il ne l'envoie jamais lui-même.

use crate::regles::Refus;
use crate::vocab::{EtapeSituation, EtatSituation, IssueSituation};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use uuid::Uuid;

pub mod bornes {
    pub const RECIT: usize = 4000;
    pub const NOTE: usize = 2000;
    pub const BILAN: usize = 4000;
    pub const MOTIF: usize = 1000;
    pub const REFERENCE: usize = 120;
    pub const LIBELLE: usize = 120;
    /// Débit d'un compte (DIS-314) : au plus cinq signalements par période glissante de vingt-quatre heures.
    pub const SIGNALEMENTS_PAR_JOUR: i64 = 5;
    /// Une étape se prévoit au plus six mois après aujourd'hui.
    pub const ETAPE_MAX_JOURS: i64 = 180;
    /// Le point de suivi après clôture se place entre une semaine et six mois (DIS-258).
    pub const POINT_SUIVI_MIN_JOURS: i64 = 7;
    pub const POINT_SUIVI_MAX_JOURS: i64 = 180;
    /// Une date de faits se saisit au plus un an en arrière.
    pub const FAITS_RETRO_JOURS: i64 = 365;
    pub const REFERENTS: usize = 6;
    pub const PERSONNES: usize = 30;
}

/// Débit des signalements d'un compte : `recents` = nombre déjà envoyés dans les vingt-quatre dernières heures.
pub fn debit_signalement(recents: i64) -> Result<(), Refus> {
    if recents >= bornes::SIGNALEMENTS_PAR_JOUR {
        Err(Refus::SignalementsTropNombreux)
    } else {
        Ok(())
    }
}

/// Fenêtre du débit.
pub fn depuis_debit(maintenant: DateTime<Utc>) -> DateTime<Utc> {
    maintenant - Duration::hours(24)
}

/// Étapes préréglées du protocole pHARe (S-1315), avec leur échéance en jours après l'ouverture. Un protocole propre à
/// l'établissement part des mêmes étapes, que les référents ajustent.
pub fn etapes_prereglees(ouverture: NaiveDate) -> Vec<(EtapeSituation, NaiveDate)> {
    use EtapeSituation::*;
    [
        (AccueilCible, 1),
        (Evaluation, 3),
        (EntretienAuteur, 7),
        (InformationFamilleCible, 3),
        (InformationFamilleAuteur, 10),
        (MesureProtection, 3),
        (PointSuivi, 21),
    ]
    .into_iter()
    .map(|(e, j)| (e, ouverture + Duration::days(j)))
    .collect()
}

/// Échéance d'une étape ajoutée ou replanifiée : pas dans le passé, au plus six mois.
pub fn echeance_etape(aujourdhui: NaiveDate, prevue: NaiveDate) -> Result<(), Refus> {
    if prevue < aujourdhui || prevue > aujourdhui + Duration::days(bornes::ETAPE_MAX_JOURS) {
        Err(Refus::BilanHorsDelai)
    } else {
        Ok(())
    }
}

/// Date des faits établis : jamais future, au plus un an en arrière.
pub fn date_faits(aujourdhui: NaiveDate, le: NaiveDate) -> Result<(), Refus> {
    if le > aujourdhui {
        Err(Refus::DateFuture)
    } else if le < aujourdhui - Duration::days(bornes::FAITS_RETRO_JOURS) {
        Err(Refus::EntreeTropAncienne)
    } else {
        Ok(())
    }
}

/// Point de suivi après la clôture.
pub fn point_suivi(aujourdhui: NaiveDate, le: NaiveDate) -> Result<(), Refus> {
    if le < aujourdhui + Duration::days(bornes::POINT_SUIVI_MIN_JOURS)
        || le > aujourdhui + Duration::days(bornes::POINT_SUIVI_MAX_JOURS)
    {
        Err(Refus::BilanHorsDelai)
    } else {
        Ok(())
    }
}

/// État d'une situation après une étape faite : l'évaluation commence avec l'accueil de la cible, la prise en charge
/// avec une mesure de protection ou l'entretien d'un auteur, le suivi avec un point de suivi. L'état n'avance que.
pub fn etat_apres_etape(e: EtatSituation, etape: EtapeSituation) -> EtatSituation {
    use EtatSituation::*;
    let cible = match etape {
        EtapeSituation::AccueilCible | EtapeSituation::Evaluation => Evaluation,
        EtapeSituation::EntretienAuteur
        | EtapeSituation::MesureProtection
        | EtapeSituation::InformationFamilleCible
        | EtapeSituation::InformationFamilleAuteur
        | EtapeSituation::Transmission => PriseEnCharge,
        EtapeSituation::PointSuivi => Suivi,
        EtapeSituation::Cloture => e,
    };
    if e == Close {
        return e;
    }
    if rang(cible) > rang(e) {
        cible
    } else {
        e
    }
}

fn rang(e: EtatSituation) -> u8 {
    match e {
        EtatSituation::Signalee => 0,
        EtatSituation::Evaluation => 1,
        EtatSituation::PriseEnCharge => 2,
        EtatSituation::Suivi => 3,
        EtatSituation::Close => 4,
    }
}

/// Une situation close ne se modifie plus (seul le point de suivi reste à tenir).
pub fn ouverte(e: EtatSituation) -> Result<(), Refus> {
    if e == EtatSituation::Close {
        Err(Refus::SituationClose)
    } else {
        Ok(())
    }
}

/// Paire ordonnée d'un éloignement (`eleve_a_id < eleve_b_id`), deux élèves différents.
pub fn paire(a: Uuid, b: Uuid) -> Result<(Uuid, Uuid), Refus> {
    if a == b {
        Err(Refus::EloignementSoiMeme)
    } else if a < b {
        Ok((a, b))
    } else {
        Ok((b, a))
    }
}

/// Auteurs contre qui une suite reste due (R-DS36) : faits établis, auteur présumé actif, aucune suite liée.
pub fn suites_dues(faits_etablis: bool, auteurs: &[Uuid], avec_suite: &[Uuid]) -> Vec<Uuid> {
    if !faits_etablis {
        return Vec::new();
    }
    auteurs
        .iter()
        .copied()
        .filter(|a| !avec_suite.contains(a))
        .collect()
}

/// Clôture (DIS-258) : « transmise » exige une transmission tracée ; « résolue » exige qu'aucune suite ne reste due ;
/// « non confirmée » n'est possible que tant que les faits ne sont pas établis.
pub fn cloture(
    issue: IssueSituation,
    faits_etablis: bool,
    transmissions: usize,
    dues: usize,
) -> Result<(), Refus> {
    match issue {
        IssueSituation::Transmise if transmissions == 0 => Err(Refus::TransitionInterdite),
        IssueSituation::NonConfirmee if faits_etablis => Err(Refus::FaitsDejaEtablis),
        IssueSituation::Resolue | IssueSituation::Transmise if dues > 0 => {
            Err(Refus::EngagementsDus)
        }
        _ => Ok(()),
    }
}

/// Accusé de réception d'un signalement : il ne dit rien de la suite (§14).
pub fn texte_accuse(numero: &str) -> String {
    format!(
        "Signalement {numero} reçu\n\n\
         Merci. Votre signalement est arrivé aux adultes chargés de ces situations dans l'établissement ; ils le \
         liront avec attention. Si vous êtes en danger, parlez-en tout de suite à un adulte de l'établissement.\n\
         Numéro national contre le harcèlement : 3018 (gratuit, anonyme et confidentiel)."
    )
}

/// Consigne aux professeurs et aux services : jamais le motif, jamais le rôle de chacun (R-DS23).
pub fn texte_consigne(eleve_a: &str, eleve_b: &str, portee: &str) -> String {
    format!(
        "Consigne de la vie scolaire : ne pas placer {eleve_a} et {eleve_b} ensemble ({portee})."
    )
}

/// Information de la famille de l'élève cible (DIS-255) : les mesures prises pour son enfant, jamais le nom d'un
/// autre élève ni une sanction prononcée contre lui.
pub fn texte_information_famille(numero: &str, mesures: &[String]) -> String {
    let liste = if mesures.is_empty() {
        "Les adultes référents restent à votre écoute.".to_string()
    } else {
        mesures
            .iter()
            .map(|m| format!("- {m}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!(
        "Situation {numero}\n\nL'établissement a pris en charge la situation signalée concernant votre enfant. \
         Mesures prises pour lui :\n{liste}\n\nLes décisions qui concernent d'autres élèves ne vous sont pas \
         communiquées. Vous pouvez demander un rendez-vous à la vie scolaire."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, j).unwrap()
    }

    #[test]
    fn debit_et_dates() {
        assert!(debit_signalement(4).is_ok());
        assert_eq!(debit_signalement(5), Err(Refus::SignalementsTropNombreux));
        let a = d(2026, 12, 1);
        assert_eq!(etapes_prereglees(a).len(), 7);
        assert!(etapes_prereglees(a).iter().all(|(_, l)| *l > a));
        assert!(echeance_etape(a, a).is_ok());
        assert_eq!(
            echeance_etape(a, a - Duration::days(1)),
            Err(Refus::BilanHorsDelai)
        );
        assert_eq!(date_faits(a, a + Duration::days(1)), Err(Refus::DateFuture));
        assert!(point_suivi(a, a + Duration::days(7)).is_ok());
        assert_eq!(
            point_suivi(a, a + Duration::days(6)),
            Err(Refus::BilanHorsDelai)
        );
    }

    #[test]
    fn etats_et_cloture() {
        use EtatSituation::*;
        assert_eq!(
            etat_apres_etape(Signalee, EtapeSituation::AccueilCible),
            Evaluation
        );
        assert_eq!(
            etat_apres_etape(Suivi, EtapeSituation::AccueilCible),
            Suivi,
            "l'état n'avance que"
        );
        assert_eq!(
            etat_apres_etape(Evaluation, EtapeSituation::MesureProtection),
            PriseEnCharge
        );
        assert_eq!(ouverte(Close), Err(Refus::SituationClose));
        assert_eq!(
            cloture(IssueSituation::Transmise, false, 0, 0),
            Err(Refus::TransitionInterdite)
        );
        assert_eq!(
            cloture(IssueSituation::NonConfirmee, true, 0, 0),
            Err(Refus::FaitsDejaEtablis)
        );
        assert_eq!(
            cloture(IssueSituation::Resolue, true, 0, 1),
            Err(Refus::EngagementsDus)
        );
        assert!(cloture(IssueSituation::Resolue, true, 0, 0).is_ok());
    }

    #[test]
    fn paires_suites_et_textes() {
        let (x, y) = (Uuid::from_u128(1), Uuid::from_u128(2));
        assert_eq!(paire(y, x), Ok((x, y)));
        assert_eq!(paire(x, x), Err(Refus::EloignementSoiMeme));
        assert_eq!(suites_dues(false, &[x, y], &[]), Vec::<Uuid>::new());
        assert_eq!(suites_dues(true, &[x, y], &[x]), vec![y]);
        let t = texte_accuse("SIT-2026-0001");
        assert!(t.contains("3018") && !t.contains("auteur"));
        let c = texte_consigne("Tom", "Léa", "classe");
        assert!(!c.contains("harc") && !c.contains("victime"));
        assert!(texte_information_famille("SIT-2026-0001", &[]).contains("ne vous sont pas"));
    }
}
