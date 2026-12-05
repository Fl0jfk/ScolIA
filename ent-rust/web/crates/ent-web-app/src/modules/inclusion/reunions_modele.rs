//! Logique d'écran pure des réunions d'équipe et des bilans (sans Leptos ni réseau). Le serveur reste l'autorité
//! (gestion seule, un jour entre aujourd'hui et dans un an, cinq reports au plus, présences une seule fois…) ;
//! l'écran n'offre que les gestes plausibles et contrôle les saisies comme le serveur.

use chrono::{NaiveDate, NaiveTime};
use ent_types::inclusion::{
    DecisionSaisieDto, ReunionDto, DECISIONS_REUNION, MOTIFS_ANNULATION_REUNION, NATURES_REUNION,
    QUALITES_CONVOQUE, TEXTE_REUNION_MAX,
};

pub const LIEU_MAX: usize = 120;
pub const NOM_EXTERNE_MAX: usize = 80;
pub const MATIERE_MAX: usize = 80;
pub const REPORTS_MAX: i16 = 5;
pub const DECISIONS_PAR_REUNION_MAX: usize = 20;

pub fn libelle_nature(c: &str) -> &'static str {
    match c {
        "equipe_educative" => "Équipe éducative",
        "ess" => "Équipe de suivi de la scolarisation (ESS)",
        "suivi" => "Réunion de suivi",
        "bilan" => "Réunion de bilan",
        _ => "Réunion",
    }
}

pub fn natures() -> Vec<(String, String)> {
    NATURES_REUNION
        .iter()
        .map(|c| (c.to_string(), libelle_nature(c).to_string()))
        .collect()
}

pub fn libelle_statut(c: &str) -> &'static str {
    match c {
        "planifiee" => "Planifiée",
        "tenue" => "Tenue",
        "annulee" => "Annulée",
        _ => "Statut inconnu",
    }
}

pub fn libelle_qualite(c: &str) -> &'static str {
    match c {
        "famille" => "Famille",
        "eleve" => "Élève",
        "enseignant_referent" => "Enseignant référent",
        "professeur" => "Professeur",
        "aesh" => "AESH",
        "cpe" => "Conseiller principal d'éducation",
        "infirmiere" => "Infirmière",
        "psychologue" => "Psychologue",
        "direction" => "Direction",
        "autre" => "Autre intervenant",
        _ => "Qualité inconnue",
    }
}

/// Qualités proposées à la convocation d'un membre du personnel ou d'un extérieur (famille et élève ont besoin d'un
/// compte : voir la conception, W4).
pub fn qualites_personnel() -> Vec<(String, String)> {
    QUALITES_CONVOQUE
        .iter()
        .filter(|c| !matches!(**c, "famille" | "eleve"))
        .map(|c| (c.to_string(), libelle_qualite(c).to_string()))
        .collect()
}

pub fn libelle_motif_annulation(c: &str) -> &'static str {
    match c {
        "indisponibilite" => "Indisponibilité",
        "famille_absente" => "Famille absente",
        "sans_objet" => "Réunion sans objet",
        "autre" => "Autre motif",
        _ => "Motif inconnu",
    }
}

pub fn motifs_annulation() -> Vec<(String, String)> {
    MOTIFS_ANNULATION_REUNION
        .iter()
        .map(|c| (c.to_string(), libelle_motif_annulation(c).to_string()))
        .collect()
}

pub fn libelle_decision(c: &str) -> &'static str {
    match c {
        "mesure_ajoutee" => "Mesure ajoutée",
        "mesure_retiree" => "Mesure retirée",
        "demande_mdph" => "Demande MDPH",
        "orientation" => "Orientation",
        "autre" => "Autre décision",
        _ => "Décision inconnue",
    }
}

pub fn decisions() -> Vec<(String, String)> {
    DECISIONS_REUNION
        .iter()
        .map(|c| (c.to_string(), libelle_decision(c).to_string()))
        .collect()
}

/// Une décision d'ajout ou de retrait de mesure exige un code du catalogue ; les autres n'en ont pas.
pub fn decision_avec_mesure(c: &str) -> bool {
    matches!(c, "mesure_ajoutee" | "mesure_retiree")
}

/// Jour saisi « AAAA-MM-JJ » (obligatoire). Les bornes (aujourd'hui, un an) sont jugées par le serveur.
pub fn lire_jour(saisie: &str) -> Result<NaiveDate, String> {
    let s = saisie.trim();
    if s.is_empty() {
        return Err("Indiquez le jour de la réunion.".into());
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|_| "Écrivez la date ainsi : 2027-03-31.".to_string())
}

/// Date limite facultative ; vide = aucune.
pub fn lire_jour_facultatif(saisie: &str) -> Result<Option<NaiveDate>, String> {
    if saisie.trim().is_empty() {
        Ok(None)
    } else {
        lire_jour(saisie).map(Some)
    }
}

/// Heure facultative saisie « HH:MM » ; vide = aucune.
pub fn lire_heure(saisie: &str) -> Result<Option<NaiveTime>, String> {
    let s = saisie.trim();
    if s.is_empty() {
        return Ok(None);
    }
    NaiveTime::parse_from_str(s, "%H:%M")
        .map(Some)
        .map_err(|_| "Écrivez l'heure ainsi : 14:30.".to_string())
}

/// Lieu facultatif : trim, 120 points de code au plus ; vide = aucun.
pub fn lire_lieu(saisie: &str) -> Result<Option<String>, String> {
    let s = saisie.trim();
    if s.is_empty() {
        return Ok(None);
    }
    if s.chars().count() > LIEU_MAX {
        return Err(format!("Le lieu tient en {LIEU_MAX} caractères au plus."));
    }
    Ok(Some(s.to_string()))
}

/// Nom d'un intervenant extérieur : trim, 1 à 80 points de code.
pub fn lire_nom_externe(saisie: &str) -> Result<String, String> {
    let s = saisie.trim();
    if s.is_empty() {
        return Err("Indiquez le nom de l'intervenant.".into());
    }
    if s.chars().count() > NOM_EXTERNE_MAX {
        return Err(format!(
            "Le nom tient en {NOM_EXTERNE_MAX} caractères au plus."
        ));
    }
    Ok(s.to_string())
}

/// Texte (compte rendu ou bilan) : trim, 1 à 4000 points de code. Le texte envoyé est le texte trimmé.
pub fn lire_texte(saisie: &str) -> Result<String, String> {
    let s = saisie.trim();
    let n = s.chars().count();
    if n == 0 {
        return Err("Le texte est vide.".into());
    }
    if n > TEXTE_REUNION_MAX {
        return Err(format!(
            "Le texte tient en {TEXTE_REUNION_MAX} caractères au plus ({n} saisis)."
        ));
    }
    Ok(s.to_string())
}

pub fn lire_matiere(saisie: &str) -> Result<String, String> {
    let s = saisie.trim();
    if s.is_empty() || s.chars().count() > MATIERE_MAX {
        return Err(format!(
            "Indiquez la matière ({MATIERE_MAX} caractères au plus)."
        ));
    }
    Ok(s.to_string())
}

pub fn compteur(texte: &str) -> String {
    format!(
        "{} / {TEXTE_REUNION_MAX} caractères",
        texte.trim().chars().count()
    )
}

/// « 14 h 30 » depuis « HH:MM:SS » (ou « HH:MM ») ; texte inchangé si illisible.
pub fn libelle_heure(h: &str) -> String {
    let mut p = h.split(':');
    match (p.next(), p.next()) {
        (Some(hh), Some(mm)) if hh.len() == 2 && mm.len() == 2 => format!("{hh} h {mm}"),
        _ => h.to_string(),
    }
}

/// Gestes proposés selon l'état de la réunion (le serveur revérifie).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gestes {
    pub reporter: bool,
    pub annuler: bool,
    pub convoquer: bool,
    pub demander_bilans: bool,
    pub tenir: bool,
    pub comptes_rendus: bool,
    pub diffuser: bool,
}

pub fn gestes(r: &ReunionDto, aujourd_hui: NaiveDate) -> Gestes {
    match r.statut.as_str() {
        "planifiee" => Gestes {
            reporter: r.reports < REPORTS_MAX,
            annuler: true,
            convoquer: true,
            demander_bilans: r.jour >= aujourd_hui,
            // « Une réunion à venir ne peut pas être déclarée tenue » : le geste n'est proposé qu'à partir du jour.
            tenir: r.jour <= aujourd_hui,
            comptes_rendus: false,
            diffuser: false,
        },
        "tenue" => Gestes {
            comptes_rendus: true,
            diffuser: r.diffuse_le.is_none(),
            ..Gestes::default()
        },
        _ => Gestes::default(),
    }
}

/// Phrase lue par un lecteur d'écran pour une réunion.
pub fn phrase(r: &ReunionDto) -> String {
    let heure = r
        .heure
        .as_deref()
        .map(|h| format!(" à {}", libelle_heure(h)))
        .unwrap_or_default();
    let lieu = r
        .lieu
        .as_deref()
        .map(|l| format!(", {l}"))
        .unwrap_or_default();
    format!(
        "{} le {}{heure}{lieu} : {}",
        libelle_nature(&r.nature),
        r.jour.format("%d/%m/%Y"),
        libelle_statut(&r.statut).to_lowercase()
    )
}

/// Contrôle local d'un relevé de décisions, aligné sur le serveur : 20 au plus, un code de mesure pour ajoutée ou
/// retirée et seulement pour elles, pas de doublon, pas d'ajout et de retrait de la même mesure.
pub fn verifier_decisions(d: &[DecisionSaisieDto]) -> Result<(), String> {
    if d.len() > DECISIONS_PAR_REUNION_MAX {
        return Err("Vingt décisions au plus par réunion.".into());
    }
    for x in d {
        let mesure = decision_avec_mesure(&x.decision);
        let connue = DECISIONS_REUNION.contains(&x.decision.as_str());
        let ok = connue
            && match (&x.mesure_code, mesure) {
                (Some(c), true) => !c.is_empty(),
                (None, false) => true,
                _ => false,
            };
        if !ok {
            return Err(
                "Une mesure du catalogue pour « ajoutée » ou « retirée », aucune mesure sinon."
                    .into(),
            );
        }
    }
    for (i, x) in d.iter().enumerate() {
        if d[..i].iter().any(|y| y == x) {
            return Err("Une même décision ne s'inscrit qu'une fois.".into());
        }
        let contraire = match x.decision.as_str() {
            "mesure_ajoutee" => Some("mesure_retiree"),
            "mesure_retiree" => Some("mesure_ajoutee"),
            _ => None,
        };
        if contraire.is_some_and(|c| {
            d.iter()
                .any(|y| y.decision == c && y.mesure_code == x.mesure_code)
        }) {
            return Err("Une mesure ne peut être à la fois ajoutée et retirée.".into());
        }
    }
    Ok(())
}

/// Un agent déjà convoqué (même nom affiché) n'est pas reproposé : le serveur ne l'interdit pas, l'écran évite le
/// doublon visible.
pub fn deja_convoque(r: &ReunionDto, nom: &str) -> bool {
    r.convoques
        .iter()
        .any(|c| c.libelle.as_deref() == Some(nom))
}

fn sans_accent(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            autre => autre,
        })
        .collect()
}

/// Agents proposables à la convocation : en poste, avec un compte, identité non restreinte, nom contenant la
/// recherche (sans accent ni casse), pas déjà convoqués ; `limite` au plus, par ordre alphabétique.
pub fn candidats_convocation<'a>(
    agents: &'a [ent_types::personnels::AgentResumeDto],
    r: &ReunionDto,
    recherche: &str,
    limite: usize,
) -> Vec<&'a ent_types::personnels::AgentResumeDto> {
    let q = sans_accent(recherche.trim());
    let mut v: Vec<_> = agents
        .iter()
        .filter(|a| a.user_id.is_some() && a.etat == "actif" && !a.identite_restreinte)
        .filter(|a| !deja_convoque(r, &a.nom_affiche))
        .filter(|a| q.is_empty() || sans_accent(&a.nom_affiche).contains(&q))
        .collect();
    v.sort_by(|a, b| a.nom_affiche.cmp(&b.nom_affiche));
    v.truncate(limite);
    v
}

/// Réunions à venir d'abord (par jour croissant), puis passées (récentes d'abord) ; ordre stable.
pub fn trier(mut l: Vec<ReunionDto>, aujourd_hui: NaiveDate) -> Vec<ReunionDto> {
    l.sort_by(|a, b| {
        let (fa, fb) = (a.jour >= aujourd_hui, b.jour >= aujourd_hui);
        match (fa, fb) {
            (true, true) => a.jour.cmp(&b.jour),
            (false, false) => b.jour.cmp(&a.jour),
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
        }
    });
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use ent_types::inclusion::ConvoqueReunionDto;
    use uuid::Uuid;

    fn jour(j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 3, j).unwrap()
    }

    fn reunion(statut: &str, j: u32) -> ReunionDto {
        ReunionDto {
            id: Uuid::from_u128(1),
            eleve_id: Uuid::from_u128(2),
            nom: "Martin".into(),
            prenom: "Léa".into(),
            nature: "ess".into(),
            jour: jour(j),
            heure: Some("14:30:00".into()),
            lieu: Some("Salle 12".into()),
            statut: statut.into(),
            annulee_motif: None,
            reports: 0,
            diffuse_le: None,
            convoques: vec![],
            decisions: vec![],
        }
    }

    fn dec(d: &str, m: Option<&str>) -> DecisionSaisieDto {
        DecisionSaisieDto {
            decision: d.into(),
            mesure_code: m.map(str::to_string),
        }
    }

    #[test]
    fn listes_fermees_et_libelles() {
        assert_eq!(natures().len(), 4);
        assert_eq!(qualites_personnel().len(), 8);
        assert_eq!(motifs_annulation().len(), 4);
        assert_eq!(decisions().len(), 5);
        for (_, l) in natures()
            .iter()
            .chain(&qualites_personnel())
            .chain(&motifs_annulation())
            .chain(&decisions())
        {
            assert!(!l.contains("inconnu") && l != "Réunion");
        }
        assert_eq!(libelle_qualite("famille"), "Famille");
    }

    #[test]
    fn saisies_comme_le_serveur() {
        assert!(lire_jour("").is_err());
        assert_eq!(lire_jour(" 2027-03-05 "), Ok(jour(5)));
        assert!(lire_jour("05/03/2027").is_err());
        assert_eq!(lire_jour_facultatif("  "), Ok(None));
        assert_eq!(lire_heure(""), Ok(None));
        assert_eq!(lire_heure("14:30"), Ok(NaiveTime::from_hms_opt(14, 30, 0)));
        assert!(lire_heure("25:00").is_err());
        assert_eq!(lire_lieu("  "), Ok(None));
        assert_eq!(lire_lieu(" Salle 3 "), Ok(Some("Salle 3".into())));
        assert!(lire_lieu(&"é".repeat(121)).is_err());
        assert!(lire_lieu(&"é".repeat(120)).is_ok());
        assert!(lire_nom_externe(" ").is_err());
        assert!(lire_nom_externe(&"a".repeat(81)).is_err());
        assert_eq!(lire_nom_externe(" Mme Roux "), Ok("Mme Roux".into()));
    }

    #[test]
    fn texte_en_points_de_code_apres_trim() {
        assert_eq!(lire_texte("  ").unwrap_err(), "Le texte est vide.");
        assert_eq!(lire_texte(" bonjour "), Ok("bonjour".into()));
        assert!(lire_texte(&"😀".repeat(4000)).is_ok());
        assert!(lire_texte(&"😀".repeat(4001)).is_err());
        assert_eq!(compteur("  ab "), "2 / 4000 caractères");
        assert!(lire_matiere("").is_err());
        assert!(lire_matiere(&"m".repeat(81)).is_err());
    }

    #[test]
    fn heure_lisible() {
        assert_eq!(libelle_heure("14:30:00"), "14 h 30");
        assert_eq!(libelle_heure("n'importe quoi"), "n'importe quoi");
    }

    #[test]
    fn gestes_par_statut() {
        let auj = jour(10);
        let a_venir = gestes(&reunion("planifiee", 20), auj);
        assert!(
            a_venir.reporter && a_venir.annuler && a_venir.convoquer && a_venir.demander_bilans
        );
        assert!(!a_venir.tenir && !a_venir.diffuser);
        let passee = gestes(&reunion("planifiee", 5), auj);
        assert!(passee.tenir && !passee.demander_bilans);
        let mut r = reunion("planifiee", 20);
        r.reports = 5;
        assert!(!gestes(&r, auj).reporter);
        let tenue = gestes(&reunion("tenue", 5), auj);
        assert!(tenue.comptes_rendus && tenue.diffuser && !tenue.annuler);
        let mut d = reunion("tenue", 5);
        d.diffuse_le = Some(chrono::Utc::now());
        assert!(!gestes(&d, auj).diffuser);
        assert_eq!(gestes(&reunion("annulee", 5), auj), Gestes::default());
    }

    #[test]
    fn releve_de_decisions() {
        assert!(verifier_decisions(&[]).is_ok());
        assert!(verifier_decisions(&[
            dec("mesure_ajoutee", Some("tiers_temps")),
            dec("orientation", None)
        ])
        .is_ok());
        assert!(verifier_decisions(&[dec("mesure_ajoutee", None)]).is_err());
        assert!(verifier_decisions(&[dec("orientation", Some("tiers_temps"))]).is_err());
        assert!(verifier_decisions(&[dec("inconnue", None)]).is_err());
        assert!(verifier_decisions(&[dec("autre", None), dec("autre", None)]).is_err());
        assert!(verifier_decisions(&[
            dec("mesure_ajoutee", Some("lecteur")),
            dec("mesure_retiree", Some("lecteur"))
        ])
        .is_err());
        assert!(verifier_decisions(&[
            dec("mesure_ajoutee", Some("lecteur")),
            dec("mesure_retiree", Some("calculatrice"))
        ])
        .is_ok());
        let trop: Vec<_> = (0..21)
            .map(|i| {
                dec(
                    "mesure_ajoutee",
                    Some(Box::leak(format!("m{i}").into_boxed_str())),
                )
            })
            .collect();
        assert!(verifier_decisions(&trop).is_err());
    }

    #[test]
    fn tri_a_venir_d_abord_et_phrase() {
        let auj = jour(10);
        let l = trier(
            vec![
                reunion("tenue", 2),
                reunion("planifiee", 25),
                reunion("planifiee", 12),
                reunion("tenue", 8),
            ],
            auj,
        );
        let jours: Vec<u32> = l
            .iter()
            .map(|r| r.jour.format("%d").to_string().parse().unwrap())
            .collect();
        assert_eq!(jours, vec![12, 25, 8, 2]);
        assert_eq!(phrase(&reunion("planifiee", 12)), "Équipe de suivi de la scolarisation (ESS) le 12/03/2027 à 14 h 30, Salle 12 : planifiée");
    }

    #[test]
    fn candidats_a_la_convocation() {
        use ent_types::personnels::AgentResumeDto;
        let agent = |n: &str, etat: &str, compte: bool| AgentResumeDto {
            agent_id: Uuid::from_u128(n.len() as u128 + 100),
            nom_affiche: n.into(),
            fonction_code: None,
            fonction_libelle: None,
            famille: None,
            etat: etat.into(),
            email: None,
            user_id: compte.then(|| Uuid::from_u128(7)),
            identite_restreinte: false,
        };
        let agents = vec![
            agent("Éric Roux", "actif", true),
            agent("Anne Roux", "actif", true),
            agent("Paul Roux", "actif", false),
            agent("Zoé Roux", "parti", true),
        ];
        let mut r = reunion("planifiee", 12);
        r.convoques.push(ConvoqueReunionDto {
            id: Uuid::from_u128(9),
            qualite: "professeur".into(),
            libelle: Some("Anne Roux".into()),
            present: None,
        });
        let noms: Vec<_> = candidats_convocation(&agents, &r, "", 10)
            .iter()
            .map(|a| a.nom_affiche.clone())
            .collect();
        assert_eq!(noms, vec!["Éric Roux"]);
        assert_eq!(candidats_convocation(&agents, &r, "eric", 10).len(), 1);
        assert_eq!(candidats_convocation(&agents, &r, "", 0).len(), 0);
    }

    #[test]
    fn convoque_deja_present() {
        let mut r = reunion("planifiee", 12);
        r.convoques.push(ConvoqueReunionDto {
            id: Uuid::from_u128(9),
            qualite: "professeur".into(),
            libelle: Some("Paul Roux".into()),
            present: None,
        });
        assert!(deja_convoque(&r, "Paul Roux"));
        assert!(!deja_convoque(&r, "Anne Roux"));
    }
}
