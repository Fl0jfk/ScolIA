//! Logique d'écran pure des besoins signalés et des dossiers d'inclusion (sans Leptos ni réseau). Le serveur reste
//! l'autorité (gestion seule, une piste ouverte par élève, PAP après avis…) ; l'écran n'offre que les gestes plausibles.

use chrono::NaiveDate;
use ent_types::inclusion::{DossierDto, MOTIFS_CLOTURE, PISTES_DOSSIER};

pub fn libelle_piste(c: &str) -> &'static str {
    match c {
        "ppre" => "PPRE (programme personnalisé de réussite éducative)",
        "pap" => "PAP (plan d'accompagnement personnalisé)",
        "mdph" => "Demande MDPH",
        _ => "Piste inconnue",
    }
}

pub fn pistes() -> Vec<(String, String)> {
    PISTES_DOSSIER
        .iter()
        .map(|c| (c.to_string(), libelle_piste(c).to_string()))
        .collect()
}

pub fn libelle_etape(c: &str) -> &'static str {
    match c {
        "preparation" => "En préparation",
        "avis" => "Avis du médecin demandé",
        "redaction" => "En rédaction",
        "signature" => "En signature",
        "en_vigueur" => "En vigueur",
        "clos" => "Clos",
        _ => "Étape inconnue",
    }
}

pub fn libelle_motif(c: &str) -> &'static str {
    match c {
        "besoin_couvert" => "Besoin couvert",
        "depart" => "Départ de l'élève",
        "passage_pps" => "Passage en PPS",
        "refus" => "Refus de la famille",
        "sans_suite" => "Sans suite",
        _ => "Motif inconnu",
    }
}

pub fn motifs() -> Vec<(String, String)> {
    MOTIFS_CLOTURE
        .iter()
        .map(|c| (c.to_string(), libelle_motif(c).to_string()))
        .collect()
}

pub fn nom_eleve(prenom: &str, nom: &str) -> String {
    format!("{} {}", prenom.trim(), nom.trim())
        .trim()
        .to_string()
}

/// Échéance facultative saisie « AAAA-MM-JJ » ; vide = aucune. Le serveur refuse une date passée (il garde la main).
pub fn lire_echeance(saisie: &str) -> Result<Option<NaiveDate>, String> {
    let s = saisie.trim();
    if s.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map(Some)
        .map_err(|_| "Écrivez la date ainsi : 2027-03-31.".to_string())
}

/// Gestes proposés selon la piste et l'étape (le serveur revérifie). Un dossier clos n'en a aucun.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gestes {
    pub redaction: bool,
    pub demander_avis: bool,
    pub clore: bool,
}

pub fn gestes(d: &DossierDto) -> Gestes {
    if d.etape == "clos" {
        return Gestes::default();
    }
    Gestes {
        redaction: d.piste != "pap" && d.etape == "preparation",
        demander_avis: d.piste == "pap" && matches!(d.etape.as_str(), "preparation" | "avis"),
        clore: true,
    }
}

/// Filtre local par piste (`""` = toutes) puis par texte (nom sans accent ni casse) ; ordre du serveur conservé.
pub fn filtrer<'a>(l: &'a [DossierDto], piste: &str, recherche: &str) -> Vec<&'a DossierDto> {
    let q = recherche.trim().to_lowercase();
    l.iter()
        .filter(|d| piste.is_empty() || d.piste == piste)
        .filter(|d| {
            q.is_empty()
                || nom_eleve(&d.prenom, &d.nom).to_lowercase().contains(&q)
                || nom_eleve(&d.nom, &d.prenom).to_lowercase().contains(&q)
        })
        .collect()
}

/// Phrase lue par un lecteur d'écran pour une ligne de dossier.
pub fn phrase(d: &DossierDto) -> String {
    let ech = d
        .echeance
        .map(|e| format!(", échéance le {}", e.format("%d/%m/%Y")))
        .unwrap_or_default();
    format!(
        "{} : {}, {}{ech}",
        nom_eleve(&d.prenom, &d.nom),
        libelle_piste(&d.piste),
        libelle_etape(&d.etape).to_lowercase()
    )
}

/// Contrôle local du texte d'un besoin, comme le serveur : 1 à 300 points de code après trim. Le serveur refuse en
/// plus tout texte qui nomme un trouble ou un diagnostic : on le rappelle à la saisie sans prétendre le détecter.
pub fn verifier_besoin(texte: &str) -> Result<String, String> {
    let n = texte.trim().chars().count();
    if n == 0 {
        Err("Le texte est vide.".into())
    } else if n > ent_types::inclusion::BESOIN_TEXTE_MAX {
        Err(format!(
            "Le texte dépasse {} caractères ({n}).",
            ent_types::inclusion::BESOIN_TEXTE_MAX
        ))
    } else {
        Ok(texte.trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use uuid::Uuid;

    fn dossier(piste: &str, etape: &str) -> DossierDto {
        DossierDto {
            id: Uuid::from_u128(1),
            eleve_id: Uuid::from_u128(2),
            nom: "Martin".into(),
            prenom: "Léa".into(),
            piste: piste.into(),
            etape: etape.into(),
            echeance: NaiveDate::from_ymd_opt(2027, 3, 31),
            ouvert_le: Utc::now(),
            clos_le: None,
            motif_fin: None,
            etapes: vec![],
            avis: vec![],
            versions: vec![],
        }
    }

    #[test]
    fn echeance_comme_le_serveur_l_attend() {
        assert_eq!(lire_echeance("  "), Ok(None));
        assert_eq!(
            lire_echeance("2027-03-31"),
            Ok(NaiveDate::from_ymd_opt(2027, 3, 31))
        );
        assert!(lire_echeance("31/03/2027").is_err());
        assert!(lire_echeance("2027-13-01").is_err());
    }

    #[test]
    fn gestes_par_piste_et_etape() {
        assert_eq!(
            gestes(&dossier("ppre", "preparation")),
            Gestes {
                redaction: true,
                demander_avis: false,
                clore: true
            }
        );
        assert_eq!(
            gestes(&dossier("pap", "preparation")),
            Gestes {
                redaction: false,
                demander_avis: true,
                clore: true
            }
        );
        assert_eq!(
            gestes(&dossier("pap", "avis")),
            Gestes {
                redaction: false,
                demander_avis: true,
                clore: true
            }
        );
        assert_eq!(
            gestes(&dossier("mdph", "redaction")),
            Gestes {
                redaction: false,
                demander_avis: false,
                clore: true
            }
        );
        assert_eq!(gestes(&dossier("ppre", "clos")), Gestes::default());
    }

    #[test]
    fn listes_fermees_et_libelles() {
        assert_eq!(pistes().len(), 3);
        assert_eq!(motifs().len(), 5);
        assert!(motifs().iter().all(|(_, l)| l != "Motif inconnu"));
        assert!(pistes().iter().all(|(_, l)| l != "Piste inconnue"));
    }

    #[test]
    fn filtres_et_phrase() {
        let l = vec![dossier("ppre", "preparation"), dossier("pap", "avis")];
        assert_eq!(filtrer(&l, "pap", "").len(), 1);
        assert_eq!(filtrer(&l, "", "martin léa").len(), 2);
        assert_eq!(filtrer(&l, "", "durand").len(), 0);
        assert_eq!(
            phrase(&l[0]),
            "Léa Martin : PPRE (programme personnalisé de réussite éducative), en préparation, échéance le 31/03/2027"
        );
    }

    #[test]
    fn besoin_controle_comme_le_serveur() {
        assert_eq!(verifier_besoin("  ").unwrap_err(), "Le texte est vide.");
        assert_eq!(
            verifier_besoin(" Perd le fil en dictée. ").unwrap(),
            "Perd le fil en dictée."
        );
        assert!(verifier_besoin(&"é".repeat(300)).is_ok());
        assert!(verifier_besoin(&"é".repeat(301)).is_err());
    }
}
