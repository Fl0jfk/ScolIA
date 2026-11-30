//! Événements de la brique (§22), déclarés **dans la brique** (D-026) et non dans le catalogue partagé. Charge utile :
//! identifiants et codes seulement, jamais un texte libre ni un nom (E14).
//!
//! **Chronologie neutre** (DV-21) : la chronologie de l'élève consomme ces événements avec un titre neutre, le même
//! pour tous les rôles (un élève victime et un élève auteur présumé lisent « Fait de vie scolaire ») ; un témoin ou un
//! signalant n'a aucun événement rattaché à son dossier (le fait n'entre pas dans sa chronologie).

/// Une observation a été faite sur un élève. Charge : `observation_id`, `sens`, `famille` (visible de la famille).
pub const OBSERVATION_FAITE: &str = "discipline.observation_faite";
/// Une observation a été retirée par son auteur ou par la vie scolaire.
pub const OBSERVATION_RETIREE: &str = "discipline.observation_retiree";
/// Un incident a été déclaré (sans élève : agrégat incident). Charge : `gravite`, `lieu_type`, `fait_constate`.
pub const INCIDENT_DECLARE: &str = "discipline.incident_declare";
/// Un élève est rattaché à un incident (un événement par élève dont le rôle entre au dossier). Charge :
/// `incident_id`, `famille` (vrai).
pub const ELEVE_CONCERNE: &str = "discipline.eleve_concerne";
/// Incident de gravité immédiate : avis à la direction (consommé par le socle 8, U2).
pub const INCIDENT_GRAVE: &str = "discipline.incident_grave";
pub const INCIDENT_PRIS_EN_CHARGE: &str = "discipline.incident_pris_en_charge";
pub const IMPLIQUE_MODIFIE: &str = "discipline.implique_modifie";
/// Suite décidée pour un élève. Charge : `incident_id`, `implique_id`, `nature`.
pub const SUITE_DECIDEE: &str = "discipline.suite_decidee";
pub const RAPPORT_DEMANDE: &str = "discipline.rapport_demande";
pub const RAPPORT_RENDU: &str = "discipline.rapport_rendu";
pub const TEXTE_FAMILLE_VALIDE: &str = "discipline.texte_famille_valide";
pub const INCIDENT_CLOS: &str = "discipline.incident_clos";
pub const INCIDENT_FUSIONNE: &str = "discipline.incident_fusionne";
pub const PROFIL_MODIFIE: &str = "discipline.profil_modifie";
pub const CATEGORIE_MODIFIEE: &str = "discipline.categorie_modifiee";

/// Événements de l'ancienne génération S2-4 (`vs.*`), désormais consommés par la chronologie (DV-21).
pub mod vs {
    pub const PUNITION_DONNEE: &str = "vs.punition_donnee";
    pub const PROCEDURE_ENGAGEE: &str = "vs.procedure_engagee";
    pub const PROCEDURE_DECIDEE: &str = "vs.procedure_decidee";
    pub const CONSEIL_DISCIPLINE_DECIDE: &str = "vs.conseil_discipline_decide";
}

/// Titre neutre d'un événement dans la chronologie de l'élève, ou `None` s'il n'y entre pas (liste blanche).
/// Les événements sans élève (déclaration de l'incident, paramétrage) n'y entrent jamais ; une suite décidée n'y entre
/// pas non plus (elle est lue dans la vue de l'incident, selon les droits du lecteur).
pub fn titre_chronologie(type_name: &str) -> Option<&'static str> {
    Some(match type_name {
        OBSERVATION_FAITE => "Observation",
        ELEVE_CONCERNE => "Fait de vie scolaire",
        vs::PUNITION_DONNEE => "Punition",
        vs::PROCEDURE_ENGAGEE => "Procédure disciplinaire engagée",
        vs::PROCEDURE_DECIDEE => "Décision disciplinaire",
        vs::CONSEIL_DISCIPLINE_DECIDE => "Décision du conseil de discipline",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titres_neutres() {
        for t in [
            OBSERVATION_FAITE,
            ELEVE_CONCERNE,
            vs::PUNITION_DONNEE,
            vs::PROCEDURE_ENGAGEE,
        ] {
            let titre = titre_chronologie(t).unwrap();
            for interdit in ["auteur", "victime", "témoin", "harcèlement", "violence"] {
                assert!(!titre.to_lowercase().contains(interdit), "{titre}");
            }
        }
        assert_eq!(
            titre_chronologie(INCIDENT_DECLARE),
            None,
            "l'incident sans élève n'entre pas au dossier"
        );
        assert_eq!(titre_chronologie(SUITE_DECIDEE), None);
        assert_eq!(titre_chronologie(INCIDENT_GRAVE), None);
    }
}
