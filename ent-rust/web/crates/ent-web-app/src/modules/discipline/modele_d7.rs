//! Discipline, lot D7 : effacement, gel, archives et droits (logique pure de l'écran).
//!
//! L'écran ne calcule ni les échéances d'effacement, ni le délai de réponse, ni le gel : il lit les saisies et le
//! serveur motive ses refus. L'archive et l'extraction sont des consultations **tracées** (motif obligatoire).

use chrono::NaiveDate;
use ent_types::discipline_d7::{
    ArchiveBody, ContestationBody, DecisionDemandeBody, DemandeEffacementBody, FinScolariteBody,
    GelBody, GesteGelBody,
};
use uuid::Uuid;

pub const MOTIFS_GEL: &[(&str, &str)] = &[
    ("recours", "Recours administratif en cours"),
    ("contentieux", "Contentieux en cours"),
    ("requisition", "Réquisition judiciaire"),
    ("autre", "Autre motif (motivé)"),
];
pub const QUALITES_DEMANDEUR: &[(&str, &str)] = &[
    ("eleve_majeur", "Élève majeur"),
    ("titulaire", "Titulaire de l'autorité parentale"),
];
pub const MOTIFS_CONSULTATION: &[(&str, &str)] = &[
    ("contentieux", "Contentieux ou recours"),
    ("requisition", "Réquisition judiciaire"),
    ("droit_acces", "Demande d'accès de la personne"),
    (
        "controle_dpo",
        "Contrôle du délégué à la protection des données",
    ),
];

fn libelle_dans(liste: &[(&str, &str)], code: &str) -> String {
    liste
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, l)| l.to_string())
        .unwrap_or_else(|| code.to_string())
}

pub fn libelle_motif_gel(c: &str) -> String {
    libelle_dans(MOTIFS_GEL, c)
}
pub fn libelle_qualite_demandeur(c: &str) -> String {
    libelle_dans(QUALITES_DEMANDEUR, c)
}
pub fn libelle_motif_consultation(c: &str) -> String {
    libelle_dans(MOTIFS_CONSULTATION, c)
}

pub fn libelle_motif_effacement(c: &str) -> String {
    match c {
        "delai_reglementaire" => "Délai réglementaire échu",
        "rejeu" => "Rejeu après une restauration",
        "demande" => "Demande au changement d'établissement",
        "fin_scolarite" => "Terme de la scolarité dans le second degré",
        autre => return autre.to_string(),
    }
    .to_string()
}

pub fn libelle_decision_demande(c: &str) -> String {
    match c {
        "acceptee" => "Acceptée",
        "refusee" => "Refusée",
        "acceptee_silence" => "Acceptée par le silence (deux mois)",
        autre => return autre.to_string(),
    }
    .to_string()
}

/// Le texte d'une demande est « en cours » tant qu'aucune décision n'a été prise.
pub fn demande_ouverte(decision: &Option<String>) -> bool {
    decision.is_none()
}

fn texte(brut: &str) -> Option<String> {
    let t = brut.trim();
    (!t.is_empty()).then(|| t.to_string())
}

fn date_facultative(brut: &str, nom: &str) -> Result<Option<NaiveDate>, String> {
    let t = brut.trim();
    if t.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(t, "%Y-%m-%d")
        .map(Some)
        .map_err(|_| format!("{nom} : date invalide."))
}

fn date_requise(brut: &str, nom: &str) -> Result<NaiveDate, String> {
    date_facultative(brut, nom)?.ok_or_else(|| format!("{nom} : champ obligatoire."))
}

pub fn corps_gel(
    eleve: Option<Uuid>,
    motif: &str,
    reference: &str,
    motivation: &str,
    debut: &str,
    revue_le: &str,
) -> Result<GelBody, String> {
    if motif.is_empty() {
        return Err("Choisissez le motif du gel.".into());
    }
    Ok(GelBody {
        eleve_id: eleve.ok_or("Choisissez l'élève.")?,
        motif: motif.to_string(),
        reference: texte(reference),
        motivation: texte(motivation).ok_or("La motivation du gel est obligatoire.")?,
        debut: date_facultative(debut, "Début")?,
        revue_le: date_facultative(revue_le, "Revue")?,
    })
}

/// `revoir` demande une nouvelle date de revue, `lever` un motif.
pub fn corps_geste_gel(geste: &str, revue_le: &str, motif: &str) -> Result<GesteGelBody, String> {
    match geste {
        "revoir" => Ok(GesteGelBody {
            geste: geste.to_string(),
            revue_le: Some(date_requise(revue_le, "Prochaine revue")?),
            motif: None,
        }),
        "lever" => Ok(GesteGelBody {
            geste: geste.to_string(),
            revue_le: None,
            motif: Some(texte(motif).ok_or("Le motif de la levée est obligatoire.")?),
        }),
        _ => Err("Choisissez le geste.".into()),
    }
}

/// Pour une famille ou un élève majeur, l'élève et la qualité sont déduits par le serveur (champs vides).
pub fn corps_demande(
    eleve: Option<Uuid>,
    qualite: &str,
    demandee_le: &str,
    nouvel_etablissement: &str,
) -> Result<DemandeEffacementBody, String> {
    Ok(DemandeEffacementBody {
        eleve_id: eleve,
        qualite: texte(qualite),
        demandee_le: date_facultative(demandee_le, "Date de la demande")?,
        nouvel_etablissement: texte(nouvel_etablissement),
    })
}

pub fn corps_decision_demande(accepter: bool, motif: &str) -> Result<DecisionDemandeBody, String> {
    let motif = texte(motif);
    if !accepter && motif.is_none() {
        return Err("Un refus doit être motivé.".into());
    }
    Ok(DecisionDemandeBody { accepter, motif })
}

pub fn corps_fin_scolarite(terme_le: &str) -> Result<FinScolariteBody, String> {
    Ok(FinScolariteBody {
        terme_le: date_requise(terme_le, "Terme de la scolarité")?,
    })
}

pub fn corps_archive(motif: &str) -> Result<ArchiveBody, String> {
    if motif.is_empty() {
        return Err("Choisissez le motif de la consultation : elle est tracée.".into());
    }
    Ok(ArchiveBody {
        motif: motif.to_string(),
    })
}

pub fn corps_contestation(texte_brut: &str) -> Result<ContestationBody, String> {
    Ok(ContestationBody {
        texte: texte(texte_brut).ok_or("Écrivez ce que vous contestez.")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_gel_demande_eleve_motif_et_motivation() {
        let e = Some(Uuid::nil());
        assert!(corps_gel(None, "recours", "", "x", "", "").is_err());
        assert!(corps_gel(e, "", "", "x", "", "").is_err());
        assert!(corps_gel(e, "recours", "", " ", "", "").is_err());
        let g = corps_gel(e, "recours", " R1 ", "Recours", "", "2027-01-15").unwrap();
        assert_eq!(g.reference.as_deref(), Some("R1"));
        assert!(g.debut.is_none());
        assert!(g.revue_le.is_some());
        assert!(corps_gel(e, "recours", "", "x", "demain", "").is_err());
    }

    #[test]
    fn revoir_ou_lever_un_gel() {
        assert!(corps_geste_gel("revoir", "", "").is_err());
        assert!(corps_geste_gel("revoir", "2027-02-01", "")
            .unwrap()
            .revue_le
            .is_some());
        assert!(corps_geste_gel("lever", "", " ").is_err());
        assert_eq!(
            corps_geste_gel("lever", "", "Recours clos")
                .unwrap()
                .motif
                .as_deref(),
            Some("Recours clos")
        );
        assert!(corps_geste_gel("", "", "").is_err());
    }

    #[test]
    fn la_demande_laisse_le_serveur_deduire_l_eleve() {
        let d = corps_demande(None, "", "", " Lycée Voltaire ").unwrap();
        assert!(d.eleve_id.is_none() && d.qualite.is_none());
        assert_eq!(d.nouvel_etablissement.as_deref(), Some("Lycée Voltaire"));
        assert!(corps_demande(None, "", "hier", "").is_err());
    }

    #[test]
    fn un_refus_est_motive() {
        assert!(corps_decision_demande(false, "").is_err());
        assert!(corps_decision_demande(false, "Délai non échu").is_ok());
        assert!(corps_decision_demande(true, "").unwrap().motif.is_none());
    }

    #[test]
    fn le_terme_et_la_consultation() {
        assert!(corps_fin_scolarite("").is_err());
        assert!(corps_fin_scolarite("2027-07-04").is_ok());
        assert!(corps_archive("").is_err());
        assert_eq!(corps_archive("droit_acces").unwrap().motif, "droit_acces");
        assert!(corps_contestation("  ").is_err());
    }

    #[test]
    fn les_libelles_inconnus_restent_lisibles() {
        assert_eq!(
            libelle_motif_gel("recours"),
            "Recours administratif en cours"
        );
        assert_eq!(libelle_motif_gel("x"), "x");
        assert_eq!(
            libelle_motif_effacement("demande"),
            "Demande au changement d'établissement"
        );
        assert!(demande_ouverte(&None));
    }
}
