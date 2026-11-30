//! Projections (§21.2, §15) : ce que voit chacun d'un incident. Fonctions pures, appliquées par le dépôt après la
//! lecture ; aucune projection ne peut **ajouter** une donnée, elles ne font que retirer.

use crate::vocab::{EtatIncident, NatureSuite, RoleImplique};
use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

/// Retour au déclarant (DIS-134, R-DS21) : l'état du traitement, la suite **en un mot** et sans dire pour quel élève,
/// jamais le détail d'une procédure ni ce qui concerne d'autres élèves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RetourDeclarant {
    pub incident_id: Uuid,
    pub numero: String,
    pub survenu_le: DateTime<Utc>,
    pub etat: EtatIncident,
    pub etat_libelle: &'static str,
    pub pris_en_charge: bool,
    pub pris_en_charge_le: Option<DateTime<Utc>>,
    /// Mots distincts, triés : « punition », « entretien ou observation »… (aucun nom, aucun nombre d'élèves).
    pub suites: Vec<&'static str>,
    pub termine_le: Option<DateTime<Utc>>,
}

#[allow(clippy::too_many_arguments)]
pub fn retour_declarant(
    incident_id: Uuid,
    numero: String,
    survenu_le: DateTime<Utc>,
    etat: EtatIncident,
    pris_en_charge_le: Option<DateTime<Utc>>,
    natures: &[NatureSuite],
    termine_le: Option<DateTime<Utc>>,
) -> RetourDeclarant {
    let mut suites: Vec<&'static str> = natures.iter().map(|n| n.mot_declarant()).collect();
    suites.sort_unstable();
    suites.dedup();
    RetourDeclarant {
        incident_id,
        numero,
        survenu_le,
        etat,
        etat_libelle: etat.libelle(),
        pris_en_charge: pris_en_charge_le.is_some() || etat != EtatIncident::Declare,
        pris_en_charge_le,
        suites,
        termine_le,
    }
}

/// Un fait vu par la famille d'un élève (ou par l'élève) : **son** enfant seulement (§15, §21.5 piège 1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FaitFamille {
    pub incident_id: Uuid,
    pub survenu_le: DateTime<Utc>,
    pub lieu: &'static str,
    /// Libellés des catégories de l'établissement.
    pub categories: Vec<String>,
    /// Place de l'enfant, en mots simples : « mis en cause », « victime », « concerné ».
    pub place: &'static str,
    /// Texte rédigé et validé pour la famille (R-DS5) ; jamais le texte interne. `None` tant qu'il n'est pas rédigé.
    pub texte: Option<String>,
    /// La suite décidée **pour cet enfant**, en mots simples.
    pub suite: Option<&'static str>,
    /// « En cours de traitement » ou « Traité ».
    pub etat: &'static str,
}

pub fn place_famille(role: RoleImplique) -> Option<&'static str> {
    match role {
        RoleImplique::AuteurPresume => Some("mis en cause"),
        RoleImplique::Victime => Some("victime"),
        RoleImplique::Implique => Some("concerné"),
        // Le témoin et le signalant ne sont pas montrés à leur famille (protection du témoin).
        RoleImplique::Temoin | RoleImplique::Signalant => None,
    }
}

pub fn etat_famille(etat: EtatIncident) -> &'static str {
    if etat.ouvert() {
        "En cours de traitement"
    } else {
        "Traité"
    }
}

#[allow(clippy::too_many_arguments)]
pub fn fait_famille(
    incident_id: Uuid,
    survenu_le: DateTime<Utc>,
    lieu: crate::vocab::LieuType,
    categories: Vec<String>,
    role: RoleImplique,
    texte: Option<String>,
    suite: Option<NatureSuite>,
    etat: EtatIncident,
) -> Option<FaitFamille> {
    let place = place_famille(role)?;
    if etat == EtatIncident::Fusionne {
        return None; // le fait est montré une seule fois, sous l'incident qui l'a absorbé
    }
    Some(FaitFamille {
        incident_id,
        survenu_le,
        lieu: lieu.libelle(),
        categories,
        place,
        texte,
        suite: suite.map(NatureSuite::mot_famille),
        etat: etat_famille(etat),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vocab::LieuType;

    #[test]
    fn retour_sans_detail() {
        let r = retour_declarant(
            Uuid::new_v4(),
            "INC-2026-0001".into(),
            Utc::now(),
            EtatIncident::PrisEnCharge,
            Some(Utc::now()),
            &[
                NatureSuite::Procedure,
                NatureSuite::Punition,
                NatureSuite::Punition,
            ],
            None,
        );
        assert_eq!(r.suites, vec!["punition", "suite donnée par la direction"]);
        assert!(r.pris_en_charge);
    }

    #[test]
    fn famille_du_temoin_ne_voit_rien() {
        let f = |role| {
            fait_famille(
                Uuid::nil(),
                Utc::now(),
                LieuType::Cour,
                vec![],
                role,
                None,
                None,
                EtatIncident::Clos,
            )
        };
        assert!(f(RoleImplique::Temoin).is_none());
        assert!(f(RoleImplique::Signalant).is_none());
        assert_eq!(f(RoleImplique::Victime).unwrap().place, "victime");
        assert_eq!(f(RoleImplique::AuteurPresume).unwrap().etat, "Traité");
    }
}
