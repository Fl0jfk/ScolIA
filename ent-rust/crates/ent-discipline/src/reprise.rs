//! Lot D13 : reprise de l'ancienne génération et sanctions prononcées hors ScolIA (`13_DISCIPLINE.md` §26 ;
//! DIS-274 ; Q-DS1). Règles pures : contrôle d'une sanction enregistrée, correspondance des anciennes catégories et
//! des anciens états, textes neutres de la reprise.
//!
//! Principes : on ne reprend **aucune sanction sans catégorie** (file de requalification pour la direction) ; on ne
//! **ressuscite** jamais une sanction effacée ; une sanction dont l'échéance d'effacement est passée n'est pas
//! enregistrée (elle est déjà effacée en droit) ; une sanction enregistrée n'envoie **aucun courrier** ; une procédure
//! ancienne encore ouverte n'est pas reprise (elle se réengage dans la procédure du lot D3).

use crate::procedures::{self as rp, DecisionSanction};
use crate::regles::Refus;
use crate::vocab::{AutoriteExterne, CategorieSanction, EtatPunition, RaisonReprise};
use chrono::{Duration, NaiveDate};

pub mod bornes {
    /// Une sanction hors ScolIA se saisit au plus dix ans en arrière (bien au-delà de toute échéance d'effacement).
    pub const RETRO_JOURS: i64 = 3653;
    /// Tables de l'ancienne génération reprises, dans l'ordre (les incidents d'abord : les autres s'y rattachent).
    pub const TABLES: [&str; 4] = ["ent_incident", "ent_punition", "ent_sanction", "ent_procedure_disciplinaire"];
}

/// Faits d'une procédure « hors ScolIA » : lus par la famille, donc neutres.
pub const FAITS_HORS_SCOLIA: &str = "Sanction prononcée hors de ScolIA et enregistrée par la direction.";
/// Faits d'un incident repris sans description.
pub const INCIDENT_SANS_DESCRIPTION: &str = "Incident repris de l'ancienne génération (sans description).";
/// Motif famille d'une punition reprise : l'ancien motif n'a jamais été relu comme un texte famille (R-DS6).
pub const MOTIF_FAMILLE_REPRIS: &str = "Punition reprise de l'ancienne génération.";
/// Motif d'annulation repris.
pub const ANNULEE_AVANT_REPRISE: &str = "Annulée dans l'ancienne génération, avant la reprise.";
/// Libellé du type de punition de reprise (inactif : jamais proposé à la saisie).
pub const TYPE_PUNITION_REPRISE: &str = "Punition reprise (ancienne génération)";

/// Une sanction prononcée hors ScolIA, telle que la direction la saisit (DIS-274).
#[derive(Debug, Clone)]
pub struct SanctionExterne {
    pub categorie: CategorieSanction,
    pub autorite: AutoriteExterne,
    pub decision_le: NaiveDate,
    pub service: bool,
    pub duree_jours: Option<i16>,
    pub debut: Option<NaiveDate>,
    pub heures: Option<i16>,
    pub sursis: crate::vocab::Sursis,
    pub sursis_jours: Option<i16>,
}

/// Contrôle une sanction enregistrée : date jamais future, dix ans au plus ; échelle, durée et sursis comme pour une
/// décision prise dans ScolIA ; le chef seul ne prononce pas l'exclusion définitive ; une sanction déjà effaçable
/// n'est pas enregistrée. Rend la date d'effacement (`None` : exclusion définitive, effacée au terme de la scolarité).
pub fn controler_externe(s: &SanctionExterne, jour: NaiveDate) -> Result<Option<NaiveDate>, Refus> {
    if s.decision_le > jour {
        return Err(Refus::DateFuture);
    }
    if s.decision_le < jour - Duration::days(bornes::RETRO_JOURS) {
        return Err(Refus::EntreeTropAncienne);
    }
    let d = DecisionSanction {
        categorie: s.categorie,
        service: s.service,
        duree_jours: s.duree_jours,
        debut: s.debut,
        heures: s.heures,
        sursis: s.sursis,
        sursis_jours: s.sursis_jours,
        alternative_proposee: false,
    };
    if s.autorite == AutoriteExterne::Chef {
        rp::controler_sanction(&d, s.decision_le)?;
    } else {
        rp::controler_sanction_conseil(&d, s.decision_le)?;
    }
    let efface = rp::echeance_effacement(s.categorie, s.decision_le);
    if efface.is_some_and(|e| e <= jour) {
        return Err(Refus::SanctionDejaEffacee);
    }
    Ok(efface)
}

/// Correspondance d'une ancienne catégorie de type de sanction (migration 714 et S2-4). `Err` : à requalifier.
pub fn categorie_ancienne(code: Option<&str>, duree_jours: Option<i32>) -> Result<CategorieSanction, RaisonReprise> {
    let c = match code {
        None => return Err(RaisonReprise::SansCategorie),
        Some("autre") => return Err(RaisonReprise::CategorieAutre),
        // L'ancienne mesure de responsabilisation n'a pas de nombre d'heures (RG-03 : 20 au plus, exigé).
        Some("mesure_responsabilisation") => return Err(RaisonReprise::HeuresManquantes),
        Some("avertissement") => CategorieSanction::Avertissement,
        Some("blame") => CategorieSanction::Blame,
        Some("exclusion_temporaire_classe") => CategorieSanction::ExclusionClasse,
        Some("exclusion_temporaire_etablissement") => CategorieSanction::ExclusionEtablissement,
        Some("exclusion_definitive") => CategorieSanction::ExclusionDefinitive,
        Some(_) => return Err(RaisonReprise::SansCategorie),
    };
    if c.exclusion_temporaire() && !duree_jours.is_some_and(|n| (1..=8).contains(&n)) {
        return Err(RaisonReprise::DureeManquante);
    }
    Ok(c)
}

/// Correspondance des anciens états d'une punition (`donnee`, `effectuee`, `annulee`).
pub fn etat_punition_ancien(statut: &str) -> EtatPunition {
    match statut {
        "effectuee" => EtatPunition::Effectuee,
        "annulee" => EtatPunition::Annulee,
        _ => EtatPunition::Donnee,
    }
}

/// Une ancienne procédure sans sanction : en cours, elle se réengage ; close, elle n'est pas reprise.
pub fn raison_procedure(statut: &str) -> RaisonReprise {
    if statut == "close" {
        RaisonReprise::ProcedureSansSanction
    } else {
        RaisonReprise::ProcedureOuverte
    }
}

/// Une sanction effacée par l'ancienne génération avant son échéance (DV-02) **reste effacée** ; c'est signalé.
pub fn effacee_trop_tot(categorie: CategorieSanction, decision_le: NaiveDate, effacee_le: NaiveDate) -> bool {
    rp::echeance_effacement(categorie, decision_le).is_some_and(|e| effacee_le < e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vocab::Sursis;

    fn d(a: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, j).unwrap()
    }

    fn ext(categorie: CategorieSanction, autorite: AutoriteExterne, decision_le: NaiveDate) -> SanctionExterne {
        SanctionExterne {
            categorie, autorite, decision_le, service: false, duree_jours: None, debut: None, heures: None,
            sursis: Sursis::Aucun, sursis_jours: None,
        }
    }

    #[test]
    fn sanction_externe() {
        let jour = d(2026, 11, 30);
        // Un blâme de mars 2026 s'efface au 1er septembre 2027.
        assert_eq!(controler_externe(&ext(CategorieSanction::Blame, AutoriteExterne::Chef, d(2026, 3, 2)), jour),
                   Ok(Some(d(2027, 9, 1))));
        // Un avertissement de mars 2026 est déjà effacé (1er septembre 2026).
        assert_eq!(controler_externe(&ext(CategorieSanction::Avertissement, AutoriteExterne::Chef, d(2026, 3, 2)), jour),
                   Err(Refus::SanctionDejaEffacee));
        assert_eq!(controler_externe(&ext(CategorieSanction::Blame, AutoriteExterne::Chef, d(2026, 12, 1)), jour),
                   Err(Refus::DateFuture));
        // Le chef seul ne prononce pas l'exclusion définitive ; le conseil, si.
        assert_eq!(controler_externe(&ext(CategorieSanction::ExclusionDefinitive, AutoriteExterne::Chef,
                                          d(2026, 10, 1)), jour), Err(Refus::HorsCompetence));
        assert_eq!(controler_externe(&ext(CategorieSanction::ExclusionDefinitive, AutoriteExterne::Conseil,
                                          d(2026, 10, 1)), jour), Ok(None));
        // Une exclusion temporaire exige sa durée et son début (au plus tôt le jour de la décision).
        let mut e = ext(CategorieSanction::ExclusionEtablissement, AutoriteExterne::Chef, d(2026, 10, 1));
        assert_eq!(controler_externe(&e, jour), Err(Refus::DureeExclusion));
        e.duree_jours = Some(3);
        e.debut = Some(d(2026, 10, 5));
        assert_eq!(controler_externe(&e, jour), Ok(Some(d(2029, 9, 1))));
    }

    #[test]
    fn anciennes_categories_et_etats() {
        assert_eq!(categorie_ancienne(None, None), Err(RaisonReprise::SansCategorie));
        assert_eq!(categorie_ancienne(Some("autre"), None), Err(RaisonReprise::CategorieAutre));
        assert_eq!(categorie_ancienne(Some("mesure_responsabilisation"), None), Err(RaisonReprise::HeuresManquantes));
        assert_eq!(categorie_ancienne(Some("blame"), None), Ok(CategorieSanction::Blame));
        assert_eq!(categorie_ancienne(Some("exclusion_temporaire_classe"), None), Err(RaisonReprise::DureeManquante));
        assert_eq!(categorie_ancienne(Some("exclusion_temporaire_classe"), Some(2)), Ok(CategorieSanction::ExclusionClasse));
        assert_eq!(etat_punition_ancien("effectuee"), EtatPunition::Effectuee);
        assert_eq!(etat_punition_ancien("donnee"), EtatPunition::Donnee);
        assert_eq!(raison_procedure("engagee"), RaisonReprise::ProcedureOuverte);
        assert_eq!(raison_procedure("close"), RaisonReprise::ProcedureSansSanction);
        assert!(effacee_trop_tot(CategorieSanction::Blame, d(2026, 3, 2), d(2026, 9, 1)));
        assert!(!effacee_trop_tot(CategorieSanction::Avertissement, d(2026, 3, 2), d(2026, 9, 1)));
        assert!(FAITS_HORS_SCOLIA.len() >= 20);
    }
}
