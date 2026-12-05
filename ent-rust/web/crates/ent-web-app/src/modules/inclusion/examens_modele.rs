//! Logique d'écran pure des aménagements d'examens (sans Leptos ni réseau). Le serveur reste l'autorité (campagne
//! ouverte, date limite, signature sur l'empreinte lue, décision mesure par mesure) ; l'écran n'offre que les gestes
//! plausibles et contrôle les saisies comme le serveur.

use chrono::NaiveDate;
use ent_types::inclusion::{
    AFaireExamenDto, DecisionDemandeExamenDto, DecisionMesureExamenDto, DemandeExamenDto,
    NouvelleSessionExamenDto, SessionExamenDto, EXAMENS, LIBELLE_SESSION_MAX,
};

pub fn libelle_examen(c: &str) -> &'static str {
    match c {
        "dnb" => "Diplôme national du brevet (DNB)",
        "bac" => "Baccalauréat",
        "cap" => "CAP",
        "bts" => "BTS",
        "autre" => "Autre examen",
        _ => "Examen",
    }
}

pub fn examens() -> Vec<(String, String)> {
    EXAMENS
        .iter()
        .map(|c| (c.to_string(), libelle_examen(c).to_string()))
        .collect()
}

pub fn libelle_statut(c: &str) -> &'static str {
    match c {
        "preparee" => "En attente de signature",
        "signee" => "Signée, à déposer",
        "deposee" => "Déposée, en attente de décision",
        "decidee" => "Décidée",
        _ => "Statut inconnu",
    }
}

pub fn libelle_procedure(c: &str) -> &'static str {
    match c {
        "simplifiee" => "Procédure simplifiée (mesures déjà signées)",
        "complete" => "Procédure complète",
        _ => "Procédure",
    }
}

pub fn libelle_motif_a_faire(c: &str) -> &'static str {
    match c {
        "sans_demande" => "Aucune demande préparée",
        "a_signer" => "Demande à faire signer",
        "a_deposer" => "Demande signée à déposer",
        _ => "À traiter",
    }
}

pub fn libelle_partie(c: &str) -> &'static str {
    match c {
        "titulaire" => "titulaire de l'autorité parentale",
        "eleve" => "élève majeur",
        "chef" => "chef d'établissement",
        _ => "signataire",
    }
}

fn nom(prenom: &str, nom: &str) -> String {
    format!("{} {}", prenom.trim(), nom.trim())
        .trim()
        .to_string()
}

pub fn nom_eleve_demande(d: &DemandeExamenDto) -> String {
    nom(&d.prenom, &d.nom)
}

pub fn nom_eleve_a_faire(a: &AFaireExamenDto) -> String {
    nom(&a.prenom, &a.nom)
}

/// Libellé d'une mesure d'après le catalogue ; le code lui-même tant que le catalogue n'est pas chargé.
pub fn libelle_mesure(code: &str, catalogue: &[(String, String)]) -> String {
    catalogue
        .iter()
        .find(|(c, _)| c == code)
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| code.to_string())
}

/// Campagne ouverte ? (une campagne fermée ne reçoit plus de demande).
pub fn est_ouverte(s: &SessionExamenDto) -> bool {
    s.ferme_le.is_none()
}

/// Phrase d'échéance : « 12 jours avant la date limite », « date limite dépassée de 3 jours », « date limite aujourd'hui ».
pub fn phrase_limite(s: &SessionExamenDto) -> String {
    match s.jours_avant_limite {
        0 => "Date limite aujourd'hui".to_string(),
        1 => "Date limite demain".to_string(),
        n if n > 1 => format!("Date limite dans {n} jours"),
        -1 => "Date limite dépassée d'un jour".to_string(),
        n => format!("Date limite dépassée de {} jours", -n),
    }
}

/// Campagne à surveiller : ouverte, à 15 jours ou moins de la date limite (ou dépassée).
pub fn a_surveiller(s: &SessionExamenDto) -> bool {
    est_ouverte(s) && s.jours_avant_limite <= 15
}

/// Contrôle de création d'une campagne, aligné sur le serveur : examen de la liste fermée, libellé 1 à 120 points de
/// code après trim, date limite obligatoire, examen non antérieur à la date limite. Les bornes « pas dans le passé »
/// sont jugées par le serveur (qui connaît le jour de l'établissement).
pub fn verifier_session(
    examen: &str,
    libelle: &str,
    date_limite: &str,
    date_examen: &str,
) -> Result<NouvelleSessionExamenDto, Vec<(&'static str, String)>> {
    let mut erreurs = Vec::new();
    if !EXAMENS.contains(&examen) {
        erreurs.push(("examen", "Choisissez l'examen.".to_string()));
    }
    let l = libelle.trim();
    if l.is_empty() || l.chars().count() > LIBELLE_SESSION_MAX {
        erreurs.push((
            "libelle",
            format!("Le libellé compte de 1 à {LIBELLE_SESSION_MAX} caractères."),
        ));
    }
    let limite = lire_date(date_limite)
        .and_then(|d| d.ok_or("Indiquez la date limite d'inscription.".to_string()));
    if let Err(m) = &limite {
        erreurs.push(("date_limite", m.clone()));
    }
    let examen_le = lire_date(date_examen);
    if let Err(m) = &examen_le {
        erreurs.push(("date_examen", m.clone()));
    }
    if let (Ok(l), Ok(Some(e))) = (&limite, &examen_le) {
        if e < l {
            erreurs.push((
                "date_examen",
                "L'examen ne peut pas précéder la date limite d'inscription.".into(),
            ));
        }
    }
    if !erreurs.is_empty() {
        return Err(erreurs);
    }
    Ok(NouvelleSessionExamenDto {
        examen: examen.to_string(),
        libelle: l.to_string(),
        date_limite: limite.unwrap_or_default(),
        date_examen: examen_le.unwrap_or_default(),
    })
}

fn lire_date(s: &str) -> Result<Option<NaiveDate>, String> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map(Some)
        .map_err(|_| "Écrivez la date ainsi : 2027-03-31.".to_string())
}

/// Gestes proposés sur une demande selon son statut (le serveur revérifie).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GestesDemande {
    pub abandonner: bool,
    pub deposer: bool,
    pub decider: bool,
}

pub fn gestes(d: &DemandeExamenDto) -> GestesDemande {
    match d.statut.as_str() {
        "preparee" => GestesDemande {
            abandonner: true,
            ..Default::default()
        },
        "signee" => GestesDemande {
            abandonner: true,
            deposer: true,
            decider: false,
        },
        "deposee" => GestesDemande {
            decider: true,
            ..Default::default()
        },
        _ => GestesDemande::default(),
    }
}

/// Décision saisie : une réponse par mesure demandée, dans l'ordre de la demande. `choix` : `Some(true/false)` ou
/// `None` tant que la personne n'a pas répondu ; toute mesure sans réponse bloque l'envoi (le serveur l'exige).
pub fn construire_decision(
    d: &DemandeExamenDto,
    choix: &[Option<bool>],
) -> Result<DecisionDemandeExamenDto, String> {
    if choix.len() != d.mesures.len() || choix.iter().any(Option::is_none) {
        return Err("Répondez pour chacune des mesures demandées.".to_string());
    }
    Ok(DecisionDemandeExamenDto {
        mesures: d
            .mesures
            .iter()
            .zip(choix)
            .map(|(m, c)| DecisionMesureExamenDto {
                code: m.code.clone(),
                accordee: c.unwrap_or(false),
            })
            .collect(),
    })
}

/// Résumé d'une demande décidée : « 2 mesures accordées sur 3 ».
pub fn resume_decision(d: &DemandeExamenDto) -> Option<String> {
    let reponses: Vec<bool> = d.mesures.iter().filter_map(|m| m.accordee).collect();
    if reponses.is_empty() || reponses.len() != d.mesures.len() {
        return None;
    }
    let n = reponses.iter().filter(|a| **a).count();
    Some(format!(
        "{n} mesure{} accordée{} sur {}",
        if n > 1 { "s" } else { "" },
        if n > 1 { "s" } else { "" },
        reponses.len()
    ))
}

/// Demandes décidées reconductibles pour un élève (pour proposer « reconduire »), la plus récente d'abord par
/// l'ordre du serveur.
pub fn reconductibles(l: &[DemandeExamenDto], eleve: uuid::Uuid) -> Vec<&DemandeExamenDto> {
    l.iter()
        .filter(|d| d.eleve_id == eleve && d.statut == "decidee")
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ent_types::inclusion::MesureExamenDto;
    use uuid::Uuid;

    fn session(jours: i64, ferme: bool) -> SessionExamenDto {
        SessionExamenDto {
            id: Uuid::from_u128(1),
            examen: "dnb".into(),
            libelle: "DNB 2027".into(),
            date_limite: NaiveDate::from_ymd_opt(2027, 2, 1).unwrap(),
            date_examen: None,
            ferme_le: ferme.then(|| NaiveDate::from_ymd_opt(2027, 3, 1).unwrap()),
            demandes_vivantes: 0,
            jours_avant_limite: jours,
        }
    }

    fn demande(statut: &str, mesures: &[(&str, Option<bool>)]) -> DemandeExamenDto {
        DemandeExamenDto {
            id: Uuid::from_u128(5),
            session_id: Uuid::from_u128(1),
            examen: "dnb".into(),
            libelle: "DNB 2027".into(),
            date_limite: NaiveDate::from_ymd_opt(2027, 2, 1).unwrap(),
            eleve_id: Uuid::from_u128(9),
            nom: "Martin".into(),
            prenom: "Léa".into(),
            procedure: "complete".into(),
            statut: statut.into(),
            reconduite: false,
            empreinte: "abc".into(),
            mesures: mesures
                .iter()
                .map(|(c, a)| MesureExamenDto {
                    code: c.to_string(),
                    accordee: *a,
                })
                .collect(),
            signee_partie: None,
            depose_le: None,
            decision_le: None,
            a_signer: false,
        }
    }

    #[test]
    fn listes_fermees_et_libelles() {
        assert_eq!(examens().len(), 5);
        assert!(examens().iter().all(|(_, l)| l != "Examen"));
        assert_eq!(libelle_statut("deposee"), "Déposée, en attente de décision");
        assert_eq!(
            libelle_motif_a_faire("a_deposer"),
            "Demande signée à déposer"
        );
    }

    #[test]
    fn phrases_de_limite() {
        assert_eq!(phrase_limite(&session(0, false)), "Date limite aujourd'hui");
        assert_eq!(phrase_limite(&session(1, false)), "Date limite demain");
        assert_eq!(
            phrase_limite(&session(12, false)),
            "Date limite dans 12 jours"
        );
        assert_eq!(
            phrase_limite(&session(-1, false)),
            "Date limite dépassée d'un jour"
        );
        assert_eq!(
            phrase_limite(&session(-4, false)),
            "Date limite dépassée de 4 jours"
        );
        assert!(a_surveiller(&session(15, false)));
        assert!(!a_surveiller(&session(16, false)));
        assert!(!a_surveiller(&session(3, true)));
    }

    #[test]
    fn creation_de_campagne_comme_le_serveur() {
        let ok = verifier_session("dnb", "  DNB 2027 ", "2027-02-01", "2027-06-20").unwrap();
        assert_eq!(ok.libelle, "DNB 2027");
        assert!(ok.date_examen.is_some());
        assert!(verifier_session("dnb", "x", "2027-02-01", "")
            .unwrap()
            .date_examen
            .is_none());
        let e = verifier_session("zzz", " ", "", "2027-13-01").unwrap_err();
        let champs: Vec<&str> = e.iter().map(|(c, _)| *c).collect();
        assert_eq!(
            champs,
            vec!["examen", "libelle", "date_limite", "date_examen"]
        );
        assert!(verifier_session("bac", &"é".repeat(121), "2027-02-01", "").is_err());
        assert!(verifier_session("bac", &"é".repeat(120), "2027-02-01", "").is_ok());
        let e = verifier_session("bac", "x", "2027-02-01", "2027-01-15").unwrap_err();
        assert_eq!(e[0].0, "date_examen");
    }

    #[test]
    fn gestes_par_statut() {
        assert_eq!(
            gestes(&demande("preparee", &[])),
            GestesDemande {
                abandonner: true,
                deposer: false,
                decider: false
            }
        );
        assert_eq!(
            gestes(&demande("signee", &[])),
            GestesDemande {
                abandonner: true,
                deposer: true,
                decider: false
            }
        );
        assert_eq!(
            gestes(&demande("deposee", &[])),
            GestesDemande {
                abandonner: false,
                deposer: false,
                decider: true
            }
        );
        assert_eq!(gestes(&demande("decidee", &[])), GestesDemande::default());
    }

    #[test]
    fn decision_une_reponse_par_mesure() {
        let d = demande("deposee", &[("tiers_temps", None), ("lecteur", None)]);
        assert!(construire_decision(&d, &[Some(true), None]).is_err());
        assert!(construire_decision(&d, &[Some(true)]).is_err());
        let ok = construire_decision(&d, &[Some(true), Some(false)]).unwrap();
        assert_eq!(
            ok.mesures[0],
            DecisionMesureExamenDto {
                code: "tiers_temps".into(),
                accordee: true
            }
        );
        assert!(!ok.mesures[1].accordee);
    }

    #[test]
    fn resume_et_reconduction() {
        let d = demande(
            "decidee",
            &[("a", Some(true)), ("b", Some(true)), ("c", Some(false))],
        );
        assert_eq!(resume_decision(&d).unwrap(), "2 mesures accordées sur 3");
        assert_eq!(
            resume_decision(&demande("decidee", &[("a", Some(true))])).unwrap(),
            "1 mesure accordée sur 1"
        );
        assert!(resume_decision(&demande("deposee", &[("a", None)])).is_none());
        let l = vec![d, demande("deposee", &[])];
        assert_eq!(reconductibles(&l, Uuid::from_u128(9)).len(), 1);
        assert_eq!(reconductibles(&l, Uuid::from_u128(8)).len(), 0);
    }
}
