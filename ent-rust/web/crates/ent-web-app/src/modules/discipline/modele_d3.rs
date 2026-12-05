//! Logique d'écran pure de la procédure disciplinaire (sans Leptos ni réseau), testée en natif.
//!
//! Aucune règle métier ici : les obligations d'engagement et de saisine, les délais, la liste « avant de pouvoir
//! décider », les droits et les transitions d'état sont calculés et décidés par le serveur (`ent-discipline`). L'écran
//! prépare les corps, borne ce que le serveur refuserait de toute façon et dit les états en mots simples.

use ent_types::discipline_d3::{EngagerProcedureBody, TerminerBody};
use uuid::Uuid;

/// Bornes du serveur (`ent-discipline::procedures::bornes`, `regles::bornes`), reprises pour prévenir avant l'envoi.
pub const FAITS_REPROCHES_MAX: usize = 4000;
pub const MOTIF_MAX: usize = 1000;

pub fn libelle_etat_procedure(code: &str) -> String {
    match code {
        "engagee" => "Engagée",
        "information_emise" => "Information préalable émise",
        "conseil_saisi" => "Conseil de discipline saisi",
        "decidee" => "Décidée",
        "notifiee" => "Décision notifiée",
        "classee" => "Classée sans sanction",
        "abandonnee" => "Abandonnée",
        "suspendue" => "Suspendue",
        autre => return autre.to_string(),
    }
    .to_string()
}

/// Ton d'un état : `ok`, `info`, `avertissement`, `mal` ou `neutre`.
pub fn ton_etat_procedure(code: &str) -> &'static str {
    match code {
        "engagee" | "information_emise" => "info",
        "conseil_saisi" | "suspendue" => "avertissement",
        "decidee" | "notifiee" => "ok",
        _ => "neutre",
    }
}

/// Une procédure terminée n'a plus de geste à proposer (le serveur refuse aussi toute transition).
pub fn est_close(etat: &str) -> bool {
    matches!(etat, "notifiee" | "classee" | "abandonnee")
}

pub fn libelle_instance(code: &str) -> String {
    match code {
        "chef" => "Chef d'établissement",
        "conseil" => "Conseil de discipline",
        autre => return autre.to_string(),
    }
    .to_string()
}

pub fn libelle_motif_engagement(code: &str) -> String {
    match code {
        "a" => "Violence verbale envers un membre du personnel",
        "b" => "Acte grave envers un membre du personnel ou un autre élève",
        "c" => "Atteinte grave aux principes de la République",
        "d" => "Harcèlement ou cyberharcèlement envers un autre élève",
        autre => return autre.to_string(),
    }
    .to_string()
}

pub fn libelle_motif_saisine(code: &str) -> String {
    match code {
        "violence_physique_personnel" => "Violence physique envers un membre du personnel",
        "arme" => "Arme introduite ou portée",
        autre => return autre.to_string(),
    }
    .to_string()
}

pub fn libelle_qualite(code: &str) -> String {
    match code {
        "eleve" => "Élève",
        "representant_legal" => "Représentant légal",
        "parent_information" => "Parent (information)",
        "personne_assistante" => "Personne qui assiste l'élève",
        "demandeur" => "Auteur de la demande de saisine",
        "membre" => "Membre du conseil de discipline",
        "temoin" => "Témoin",
        autre => return autre.to_string(),
    }
    .to_string()
}

/// Gestes de fin ou de suspension proposés selon l'état ; le serveur refuse tout geste hors de propos.
pub fn gestes_proposes(etat: &str) -> Vec<(&'static str, &'static str)> {
    match etat {
        "suspendue" => vec![("reprendre", "Reprendre la procédure")],
        e if est_close(e) || e == "decidee" => vec![],
        _ => vec![
            ("suspendre", "Suspendre"),
            ("classer", "Classer sans sanction"),
            ("abandonner", "Abandonner"),
        ],
    }
}

pub fn libelle_geste(code: &str) -> &'static str {
    match code {
        "reprendre" => "Reprendre la procédure",
        "suspendre" => "Suspendre",
        "classer" => "Classer sans sanction",
        "abandonner" => "Abandonner",
        _ => "Geste inconnu",
    }
}

/// Motif d'un geste ou d'une demande : non vide, borné.
pub fn motif_recevable(brut: &str) -> Result<String, &'static str> {
    let m = brut.trim();
    if m.is_empty() {
        return Err("Le motif est obligatoire.");
    }
    if m.chars().count() > MOTIF_MAX {
        return Err("Le motif est trop long.");
    }
    Ok(m.to_string())
}

/// Corps d'engagement : les faits reprochés sont écrits, bornés ; l'incident est celui sur lequel on s'appuie.
pub fn corps_engagement(
    eleve_id: Uuid,
    incident_ids: Vec<Uuid>,
    faits: &str,
    demande_id: Option<Uuid>,
) -> Result<EngagerProcedureBody, &'static str> {
    let f = faits.trim();
    if f.is_empty() {
        return Err("Décrivez les faits reprochés à l'élève.");
    }
    if f.chars().count() > FAITS_REPROCHES_MAX {
        return Err("Les faits reprochés sont trop longs.");
    }
    Ok(EngagerProcedureBody {
        eleve_id,
        incident_ids,
        faits_reproches: f.to_string(),
        demande_id,
    })
}

/// Corps d'un geste ; le motif est exigé pour tous (le serveur décide s'il le garde).
pub fn corps_geste(geste: &str, motif: &str) -> Result<TerminerBody, &'static str> {
    Ok(TerminerBody {
        geste: geste.to_string(),
        motif: Some(motif_recevable(motif)?),
    })
}

/// Aide à la lecture d'une obligation du serveur : `None` quand rien n'est imposé.
pub fn obligations(engagement: Option<&str>, saisine: Option<&str>) -> Vec<String> {
    let mut v = Vec::new();
    if let Some(e) = engagement {
        v.push(format!(
            "Engagement obligatoire : {}",
            libelle_motif_engagement(e)
        ));
    }
    if let Some(s) = saisine {
        v.push(format!(
            "Conseil de discipline imposé : {}",
            libelle_motif_saisine(s)
        ));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faits_obligatoires_et_bornes() {
        let e = Uuid::nil();
        assert!(corps_engagement(e, vec![], "  ", None).is_err());
        assert!(corps_engagement(e, vec![], &"x".repeat(FAITS_REPROCHES_MAX + 1), None).is_err());
        let c = corps_engagement(e, vec![e], " Bousculade. ", None).unwrap();
        assert_eq!(c.faits_reproches, "Bousculade.");
        assert_eq!(c.incident_ids, vec![e]);
    }

    #[test]
    fn gestes_selon_etat() {
        assert_eq!(gestes_proposes("suspendue").len(), 1);
        assert!(gestes_proposes("classee").is_empty());
        assert!(gestes_proposes("notifiee").is_empty());
        assert_eq!(gestes_proposes("engagee").len(), 3);
    }

    #[test]
    fn motif_obligatoire_pour_un_geste() {
        assert!(corps_geste("classer", " ").is_err());
        assert_eq!(
            corps_geste("classer", " faits non établis ")
                .unwrap()
                .motif
                .as_deref(),
            Some("faits non établis")
        );
    }

    #[test]
    fn obligations_dites_sans_les_inventer() {
        assert!(obligations(None, None).is_empty());
        assert_eq!(obligations(Some("d"), Some("arme")).len(), 2);
        assert_eq!(libelle_etat_procedure("inconnu"), "inconnu");
    }
}
