//! Lot D8 : suivi éducatif, mesures éducatives et commission éducative (`13_DISCIPLINE.md` §10, §11, §13.1,
//! DIS-230 à DIS-237). Règles pures : bornes et dates, qui lit une entrée de suivi, transitions d'une mesure et d'un
//! cas de commission, horaires des familles, composition de la commission, textes de l'invitation et de l'engagement.
//!
//! La commission éducative **ne prononce aucune sanction** (R-DS17) : rien ici ne produit de sanction, et ses
//! propositions sont des mesures éducatives.

use crate::regles::Refus;
use crate::vocab::{EtatCasCommission, EtatMesure, QualiteCommission, VisibiliteSuivi};
use chrono::{DateTime, Duration, NaiveDate, Utc};

pub mod bornes {
    pub const OBJECTIFS: usize = 2000;
    pub const TEXTE_ENTREE: usize = 4000;
    pub const PRESENTS: usize = 300;
    pub const BILAN: usize = 4000;
    pub const PROPOSITIONS: usize = 2000;
    pub const COMPTE_RENDU: usize = 4000;
    pub const LIBELLE: usize = 120;
    pub const MOTIF: usize = 1000;
    /// Un bilan se prévoit au plus un an après l'ouverture (ou le dernier point).
    pub const BILAN_MAX_JOURS: i64 = 365;
    /// Une entrée se date au plus soixante jours en arrière (saisie tardive d'un entretien).
    pub const ENTREE_RETRO_JOURS: i64 = 60;
    /// Écart minimal entre deux familles convoquées à la même séance (§11 : elles ne se croisent pas).
    pub const ECART_FAMILLES_MINUTES: i64 = 15;
    /// Les cas d'une séance se placent dans la demi-journée qui suit son ouverture.
    pub const DUREE_SEANCE_HEURES: i64 = 6;
    /// Une séance se planifie au plus 120 jours à l'avance.
    pub const HORIZON_SEANCE_JOURS: i64 = 120;
    pub const CAS_PAR_SEANCE: usize = 12;
}

/// Échéance du bilan d'un suivi : au plus tôt demain, au plus tard dans un an.
pub fn bilan_prevu(aujourdhui: NaiveDate, bilan: NaiveDate) -> Result<(), Refus> {
    if bilan <= aujourdhui || bilan > aujourdhui + Duration::days(bornes::BILAN_MAX_JOURS) {
        Err(Refus::BilanHorsDelai)
    } else {
        Ok(())
    }
}

/// Date d'une entrée : jamais dans le futur, au plus soixante jours en arrière.
pub fn date_entree(aujourdhui: NaiveDate, tenue_le: NaiveDate) -> Result<(), Refus> {
    if tenue_le > aujourdhui {
        Err(Refus::DateFuture)
    } else if tenue_le < aujourdhui - Duration::days(bornes::ENTREE_RETRO_JOURS) {
        Err(Refus::EntreeTropAncienne)
    } else {
        Ok(())
    }
}

/// Qui lit une entrée de suivi (§13.1, R-DS22).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lecteur {
    /// L'auteur de l'entrée.
    Auteur,
    /// Un conseiller principal d'éducation de l'établissement.
    Cpe,
    /// La direction ; le texte confidentiel de la CPE ne se lit que sur un motif tracé.
    Direction {
        motif: bool,
    },
    /// Le référent ou un membre actif de l'équipe du suivi.
    Equipe,
    /// Un représentant légal de l'élève (vue famille).
    Famille,
    Autre,
}

pub fn peut_lire(v: VisibiliteSuivi, l: Lecteur) -> bool {
    match (v, l) {
        (_, Lecteur::Auteur) | (_, Lecteur::Cpe) => true,
        (VisibiliteSuivi::Cpe, Lecteur::Direction { motif }) => motif,
        (_, Lecteur::Direction { .. }) => true,
        (VisibiliteSuivi::Equipe | VisibiliteSuivi::Famille, Lecteur::Equipe) => true,
        (VisibiliteSuivi::Famille, Lecteur::Famille) => true,
        _ => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GesteMesure {
    Demarrer,
    Realiser,
    Abandonner,
}

pub fn transition_mesure(e: EtatMesure, g: GesteMesure) -> Result<EtatMesure, Refus> {
    use EtatMesure::*;
    match (e, g) {
        (Prevue, GesteMesure::Demarrer) => Ok(EnCours),
        (Prevue | EnCours, GesteMesure::Realiser) => Ok(Realisee),
        (Prevue | EnCours, GesteMesure::Abandonner) => Ok(Abandonnee),
        _ => Err(Refus::TransitionInterdite),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GesteCas {
    Saisir,
    Refuser,
    Inscrire,
    Desinscrire,
    Examiner,
    Retirer,
}

pub fn transition_cas(e: EtatCasCommission, g: GesteCas) -> Result<EtatCasCommission, Refus> {
    use EtatCasCommission::*;
    match (e, g) {
        (Propose, GesteCas::Saisir) => Ok(Saisi),
        (Propose, GesteCas::Refuser) => Ok(Refuse),
        (Saisi, GesteCas::Inscrire) => Ok(Inscrit),
        (Inscrit, GesteCas::Desinscrire) => Ok(Saisi),
        (Inscrit, GesteCas::Examiner) => Ok(Examine),
        (Propose | Saisi | Inscrit, GesteCas::Retirer) => Ok(Retire),
        _ => Err(Refus::TransitionInterdite),
    }
}

/// Date d'une séance de commission : pas dans le passé, au plus 120 jours à l'avance.
pub fn date_seance(maintenant: DateTime<Utc>, debut: DateTime<Utc>) -> Result<(), Refus> {
    if debut < maintenant || debut > maintenant + Duration::days(bornes::HORIZON_SEANCE_JOURS) {
        Err(Refus::SeanceDateInvalide)
    } else {
        Ok(())
    }
}

/// Horaire d'un cas : dans la demi-journée de la séance, et à quinze minutes au moins de chacun des autres.
pub fn horaire_cas(
    debut_seance: DateTime<Utc>,
    horaire: DateTime<Utc>,
    autres: &[DateTime<Utc>],
) -> Result<(), Refus> {
    if horaire < debut_seance
        || horaire > debut_seance + Duration::hours(bornes::DUREE_SEANCE_HEURES)
    {
        return Err(Refus::HoraireHorsSeance);
    }
    if autres
        .iter()
        .any(|a| (horaire - *a).num_minutes().abs() < bornes::ECART_FAMILLES_MINUTES)
    {
        return Err(Refus::HorairesRapproches);
    }
    Ok(())
}

/// Composition minimale de la commission (§11, règlement intérieur) : son président, au moins un personnel (CPE ou
/// professeur) et au moins un parent.
pub fn commission_complete(qualites: &[QualiteCommission]) -> bool {
    qualites.contains(&QualiteCommission::President)
        && qualites
            .iter()
            .any(|q| matches!(q, QualiteCommission::Cpe | QualiteCommission::Professeur))
        && qualites.contains(&QualiteCommission::Parent)
}

/// Invitation de la famille à la commission éducative (convocation simple, §11).
pub fn texte_invitation(numero: &str, horaire_local: &str, lieu: &str) -> String {
    format!(
        "Commission éducative {numero}\n\n\
         Vous êtes invités, avec votre enfant, à la commission éducative de l'établissement le {horaire_local}, {lieu}.\n\
         La commission éducative cherche avec vous et votre enfant des réponses éducatives : engagement, mesure de \
         responsabilisation, tutorat, fiche de suivi, orientation vers un professionnel. Elle ne prononce aucune \
         sanction.\n\
         Chaque famille est reçue à son horaire. Si vous ne pouvez pas venir, prévenez la vie scolaire pour convenir \
         d'un autre moment."
    )
}

/// Texte d'un engagement écrit (DIS-232).
pub fn texte_engagement(numero_suivi: &str, engagement: &str) -> String {
    format!(
        "Engagement — suivi éducatif {numero_suivi}\n\n{engagement}\n\n\
         Cet engagement est un outil éducatif : il n'est pas une sanction et n'entre pas au dossier disciplinaire."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn d(y: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, j).unwrap()
    }

    #[test]
    fn dates() {
        let a = d(2026, 12, 1);
        assert_eq!(bilan_prevu(a, a), Err(Refus::BilanHorsDelai));
        assert!(bilan_prevu(a, d(2026, 12, 2)).is_ok());
        assert!(bilan_prevu(a, d(2027, 12, 1)).is_ok());
        assert_eq!(bilan_prevu(a, d(2027, 12, 2)), Err(Refus::BilanHorsDelai));
        assert!(date_entree(a, a).is_ok());
        assert_eq!(date_entree(a, d(2026, 12, 2)), Err(Refus::DateFuture));
        assert!(date_entree(a, d(2026, 10, 2)).is_ok());
        assert_eq!(
            date_entree(a, d(2026, 10, 1)),
            Err(Refus::EntreeTropAncienne)
        );
    }

    #[test]
    fn lecture_des_entrees() {
        use VisibiliteSuivi::*;
        assert!(peut_lire(Cpe, Lecteur::Auteur) && peut_lire(Cpe, Lecteur::Cpe));
        assert!(!peut_lire(Cpe, Lecteur::Equipe) && !peut_lire(Cpe, Lecteur::Famille));
        assert!(
            !peut_lire(Cpe, Lecteur::Direction { motif: false }),
            "texte confidentiel : motif tracé"
        );
        assert!(peut_lire(Cpe, Lecteur::Direction { motif: true }));
        assert!(peut_lire(Equipe, Lecteur::Equipe) && !peut_lire(Equipe, Lecteur::Famille));
        assert!(
            peut_lire(Famille, Lecteur::Famille)
                && peut_lire(Famille, Lecteur::Direction { motif: false })
        );
        assert!(!peut_lire(Famille, Lecteur::Autre));
    }

    #[test]
    fn transitions() {
        assert_eq!(
            transition_mesure(EtatMesure::Prevue, GesteMesure::Demarrer),
            Ok(EtatMesure::EnCours)
        );
        assert_eq!(
            transition_mesure(EtatMesure::Realisee, GesteMesure::Abandonner),
            Err(Refus::TransitionInterdite)
        );
        assert_eq!(
            transition_cas(EtatCasCommission::Propose, GesteCas::Saisir),
            Ok(EtatCasCommission::Saisi)
        );
        assert_eq!(
            transition_cas(EtatCasCommission::Propose, GesteCas::Inscrire),
            Err(Refus::TransitionInterdite)
        );
        assert_eq!(
            transition_cas(EtatCasCommission::Inscrit, GesteCas::Desinscrire),
            Ok(EtatCasCommission::Saisi)
        );
        assert_eq!(
            transition_cas(EtatCasCommission::Examine, GesteCas::Retirer),
            Err(Refus::TransitionInterdite)
        );
    }

    #[test]
    fn horaires_et_composition() {
        let s = Utc.with_ymd_and_hms(2026, 12, 3, 16, 0, 0).unwrap();
        assert!(horaire_cas(s, s, &[]).is_ok());
        assert_eq!(
            horaire_cas(s, s - Duration::minutes(5), &[]),
            Err(Refus::HoraireHorsSeance)
        );
        assert_eq!(
            horaire_cas(s, s + Duration::hours(7), &[]),
            Err(Refus::HoraireHorsSeance)
        );
        assert_eq!(
            horaire_cas(s, s + Duration::minutes(10), &[s]),
            Err(Refus::HorairesRapproches)
        );
        assert!(horaire_cas(s, s + Duration::minutes(15), &[s]).is_ok());
        use QualiteCommission::*;
        assert!(commission_complete(&[President, Cpe, Parent]));
        assert!(!commission_complete(&[President, Cpe, Professeur]));
        assert!(!commission_complete(&[Cpe, Professeur, Parent]));
        let t = texte_invitation("CE-2026-0001", "3 décembre 2026 à 17 h", "salle 12");
        assert!(t.contains("ne prononce aucune sanction"));
        assert!(
            texte_engagement("SUI-2026-0001", "Je m'engage.").contains("n'est pas une sanction")
        );
    }
}
