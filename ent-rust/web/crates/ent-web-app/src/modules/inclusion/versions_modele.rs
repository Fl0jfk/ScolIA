//! Logique d'écran pure des versions et signatures d'un dossier d'inclusion (sans Leptos ni réseau). Le serveur reste
//! l'autorité (partie du signataire, empreinte, étape du dossier) ; l'écran n'offre que les gestes plausibles.

use ent_types::inclusion::{VersionDto, CATALOGUE_MESURES, MESURES_VERSION_MAX};

/// Mesures proposables : (code, libellé), dans l'ordre du catalogue.
pub fn catalogue() -> Vec<(String, String)> {
    CATALOGUE_MESURES
        .iter()
        .map(|(c, l)| (c.to_string(), l.to_string()))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EtatVersion {
    Brouillon,
    EnSignature,
    EnVigueur,
    Terminee,
    Abandonnee,
}

pub fn etat(v: &VersionDto) -> EtatVersion {
    if v.abandonnee_le.is_some() {
        EtatVersion::Abandonnee
    } else if v.en_vigueur_du.is_some() && v.en_vigueur_au.is_some() {
        EtatVersion::Terminee
    } else if v.en_vigueur_du.is_some() {
        EtatVersion::EnVigueur
    } else if v.soumise_le.is_some() {
        EtatVersion::EnSignature
    } else {
        EtatVersion::Brouillon
    }
}

pub fn libelle_etat(e: EtatVersion) -> &'static str {
    match e {
        EtatVersion::Brouillon => "Brouillon",
        EtatVersion::EnSignature => "En signature",
        EtatVersion::EnVigueur => "En vigueur",
        EtatVersion::Terminee => "Terminée",
        EtatVersion::Abandonnee => "Abandonnée",
    }
}

pub fn libelle_partie(p: &str) -> &'static str {
    match p {
        "chef" => "Le chef d'établissement",
        "titulaire" => "Le responsable légal",
        "eleve" => "L'élève",
        _ => "Partie inconnue",
    }
}

/// Gestes de gestion sur une version : un brouillon se soumet ou s'abandonne ; une version en signature s'abandonne.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GestesVersion {
    pub soumettre: bool,
    pub abandonner: bool,
}

pub fn gestes(v: &VersionDto) -> GestesVersion {
    match etat(v) {
        EtatVersion::Brouillon => GestesVersion {
            soumettre: true,
            abandonner: true,
        },
        EtatVersion::EnSignature => GestesVersion {
            soumettre: false,
            abandonner: true,
        },
        _ => GestesVersion::default(),
    }
}

/// Une version en cours bloque la création d'une autre (le serveur refuse) : brouillon ou en signature.
pub fn en_cours(l: &[ent_types::inclusion::VersionResumeDto]) -> bool {
    l.iter()
        .any(|v| v.abandonnee_le.is_none() && (v.en_vigueur_du.is_none()))
}

/// Une version en vigueur et non terminée peut être reconduite.
pub fn reconductible(l: &[ent_types::inclusion::VersionResumeDto]) -> bool {
    !en_cours(l)
        && l.iter()
            .any(|v| v.abandonnee_le.is_none() && v.en_vigueur_du.is_some())
}

/// Codes choisis, dans l'ordre du catalogue : 1 à 30, sans doublon, tous du catalogue (comme le serveur).
pub fn verifier_codes(choisis: &[String]) -> Result<Vec<String>, String> {
    let ordre: Vec<String> = catalogue()
        .into_iter()
        .map(|(c, _)| c)
        .filter(|c| choisis.contains(c))
        .collect();
    if ordre.is_empty() {
        Err("Choisissez au moins une mesure.".into())
    } else if ordre.len() > MESURES_VERSION_MAX {
        Err(format!(
            "Une version compte {MESURES_VERSION_MAX} mesures au plus."
        ))
    } else {
        Ok(ordre)
    }
}

/// Partie que la personne signe, d'après ses accès : direction = chef ; sinon responsable légal ; sinon élève.
/// `None` si rien ne s'applique (le serveur refuserait).
pub fn partie_du_signataire(direction: bool, famille: bool, eleve: bool) -> Option<&'static str> {
    if direction {
        Some("chef")
    } else if famille {
        Some("titulaire")
    } else if eleve {
        Some("eleve")
    } else {
        None
    }
}

/// Phrase sur l'avancement des signatures, jamais la couleur seule.
pub fn phrase_signatures(v: &VersionDto) -> String {
    let signees: Vec<&str> = v
        .signatures
        .iter()
        .map(|s| libelle_partie(&s.partie))
        .collect();
    let manque: Vec<&str> = v
        .parties_manquantes
        .iter()
        .map(|p| libelle_partie(p))
        .collect();
    match (signees.is_empty(), manque.is_empty()) {
        (_, true) if !signees.is_empty() => format!("Signée par : {}.", signees.join(", ")),
        (true, _) => format!("Aucune signature. Attendue : {}.", manque.join(", ")),
        _ => format!(
            "Signée par : {}. Attendue : {}.",
            signees.join(", "),
            manque.join(", ")
        ),
    }
}

/// Empreinte en groupes de 8 caractères pour la lire et la comparer.
pub fn empreinte_lisible(e: &str) -> String {
    e.as_bytes()
        .chunks(8)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, Utc};
    use ent_types::inclusion::{SignatureVersionDto, VersionResumeDto};
    use uuid::Uuid;

    fn version() -> VersionDto {
        VersionDto {
            id: Uuid::from_u128(1),
            dossier_id: Uuid::from_u128(2),
            eleve_id: Uuid::from_u128(3),
            nom: "M".into(),
            prenom: "L".into(),
            piste: "ppre".into(),
            numero: 1,
            empreinte: "abcdef0123456789abcd".into(),
            soumise_le: None,
            abandonnee_le: None,
            en_vigueur_du: None,
            en_vigueur_au: None,
            mesures: vec![],
            signatures: vec![],
            parties_manquantes: vec!["chef".into(), "titulaire".into()],
            vous_avez_signe: false,
        }
    }

    fn resume(soumise: bool, abandonnee: bool, du: bool) -> VersionResumeDto {
        VersionResumeDto {
            id: Uuid::from_u128(9),
            numero: 1,
            cree_le: Utc::now(),
            soumise_le: soumise.then(Utc::now),
            abandonnee_le: abandonnee.then(Utc::now),
            en_vigueur_du: du.then(|| NaiveDate::from_ymd_opt(2026, 9, 1).unwrap()),
            en_vigueur_au: None,
        }
    }

    #[test]
    fn etats_et_gestes() {
        let mut v = version();
        assert_eq!(etat(&v), EtatVersion::Brouillon);
        assert_eq!(
            gestes(&v),
            GestesVersion {
                soumettre: true,
                abandonner: true
            }
        );
        v.soumise_le = Some(Utc::now());
        assert_eq!(etat(&v), EtatVersion::EnSignature);
        assert_eq!(
            gestes(&v),
            GestesVersion {
                soumettre: false,
                abandonner: true
            }
        );
        v.en_vigueur_du = NaiveDate::from_ymd_opt(2026, 9, 1);
        assert_eq!(etat(&v), EtatVersion::EnVigueur);
        assert_eq!(gestes(&v), GestesVersion::default());
        v.en_vigueur_au = NaiveDate::from_ymd_opt(2027, 6, 30);
        assert_eq!(etat(&v), EtatVersion::Terminee);
        v.abandonnee_le = Some(Utc::now());
        assert_eq!(etat(&v), EtatVersion::Abandonnee);
    }

    #[test]
    fn creation_et_reconduction() {
        assert!(!en_cours(&[]) && !reconductible(&[]));
        assert!(en_cours(&[resume(false, false, false)]));
        assert!(en_cours(&[resume(true, false, false)]));
        assert!(!en_cours(&[resume(true, true, false)]));
        assert!(reconductible(&[resume(true, false, true)]));
        assert!(!reconductible(&[
            resume(true, false, true),
            resume(false, false, false)
        ]));
    }

    #[test]
    fn codes_dans_l_ordre_du_catalogue() {
        let r =
            verifier_codes(&["ordinateur".into(), "tiers_temps".into(), "inconnu".into()]).unwrap();
        assert_eq!(r, vec!["tiers_temps".to_string(), "ordinateur".to_string()]);
        assert!(verifier_codes(&[]).is_err());
        assert!(verifier_codes(&["inconnu".into()]).is_err());
        assert_eq!(catalogue().len(), 14);
    }

    #[test]
    fn partie_signee_selon_les_acces() {
        assert_eq!(partie_du_signataire(true, true, false), Some("chef"));
        assert_eq!(partie_du_signataire(false, true, true), Some("titulaire"));
        assert_eq!(partie_du_signataire(false, false, true), Some("eleve"));
        assert_eq!(partie_du_signataire(false, false, false), None);
    }

    #[test]
    fn phrases_de_signature_et_empreinte() {
        let mut v = version();
        assert_eq!(
            phrase_signatures(&v),
            "Aucune signature. Attendue : Le chef d'établissement, Le responsable légal."
        );
        v.signatures = vec![SignatureVersionDto {
            partie: "chef".into(),
            signe_le: Utc::now(),
        }];
        v.parties_manquantes = vec!["titulaire".into()];
        assert_eq!(
            phrase_signatures(&v),
            "Signée par : Le chef d'établissement. Attendue : Le responsable légal."
        );
        v.parties_manquantes = vec![];
        assert_eq!(
            phrase_signatures(&v),
            "Signée par : Le chef d'établissement."
        );
        assert_eq!(
            empreinte_lisible("abcdef0123456789abcd"),
            "abcdef01 23456789 abcd"
        );
    }
}
