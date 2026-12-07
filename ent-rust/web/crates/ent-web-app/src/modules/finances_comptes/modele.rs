//! Logique pure des écrans de comptes payeurs (socle 24) : libellés, parts en pourcentage, validation d'une
//! proposition de répartition. Aucune règle métier : la somme des parts, la pièce exigée, les comptes liés à
//! l'élève et les droits sont décidés par le serveur. Ici on ne vérifie que la forme de la saisie.

use chrono::NaiveDate;
use ent_web_api::finances_comptes_types::ConsequenceDto;
use ent_web_api::{SaisieDesignation, SaisiePart, SaisiePiece};
use uuid::Uuid;

/// Preuves d'identité du payeur au guichet (CF-95), dans l'ordre d'affichage.
pub const PREUVES: [(&str, &str); 3] = [
    (
        "presentiel",
        "Le payeur est devant moi (pièce d'identité vue)",
    ),
    (
        "espace_connecte",
        "Le payeur est connecté à son espace famille",
    ),
    (
        "rappel_numero_enregistre",
        "Rappel au numéro enregistré au dossier",
    ),
];

/// Catégories de désignation (liste fermée du serveur), `toutes` d'abord.
pub const CATEGORIES: [(&str, &str); 8] = [
    ("toutes", "Toutes les catégories"),
    ("scolarite", "Scolarité"),
    ("restauration", "Restauration"),
    ("internat", "Internat"),
    ("activite", "Activités"),
    ("frais", "Frais"),
    ("voyages", "Voyages"),
    ("fournitures", "Fournitures"),
];

/// Natures de pièce de répartition.
pub const NATURES_PIECE: [(&str, &str); 3] = [
    ("accord_des_deux", "Accord des deux parents"),
    ("convention_homologuee", "Convention homologuée"),
    ("jugement", "Jugement"),
];

pub fn libelle_categorie(code: &str) -> String {
    CATEGORIES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or_else(|| code.replace('_', " "), |(_, l)| (*l).to_string())
}

pub fn libelle_preuve(code: &str) -> String {
    PREUVES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or_else(|| code.to_string(), |(_, l)| (*l).to_string())
}

pub fn libelle_nature_piece(code: &str) -> String {
    NATURES_PIECE
        .iter()
        .find(|(c, _)| *c == code)
        .map_or_else(|| code.replace('_', " "), |(_, l)| (*l).to_string())
}

pub fn libelle_type_debiteur(code: &str) -> &'static str {
    match code {
        "personne" => "Personne",
        "organisme" => "Organisme",
        "foyer" => "Foyer (à vérifier)",
        _ => "Autre",
    }
}

pub fn libelle_type_piece(code: &str) -> String {
    match code {
        "facture" => "Facture".to_string(),
        "avoir" => "Avoir".to_string(),
        autre => autre.replace('_', " "),
    }
}

pub fn libelle_statut_piece(code: &str) -> String {
    match code {
        "brouillon" => "Brouillon".to_string(),
        "emise" => "Émise".to_string(),
        "payee" => "Payée".to_string(),
        "annulee" => "Annulée".to_string(),
        autre => autre.replace('_', " "),
    }
}

pub fn libelle_origine(code: &str) -> &'static str {
    match code {
        "designation" => "Désignation enregistrée",
        "liens" => "Liens du dossier élève",
        "aucune" => "Aucun payeur désigné",
        _ => "Origine inconnue",
    }
}

/// Résultat d'une proposition de répartition, en phrase.
pub fn phrase_designation(statut: &str, consequences: i32) -> String {
    let base = match statut {
        "effective" => "Répartition enregistrée : elle s'applique dès la date d'effet.",
        "en_attente" => {
            "Répartition proposée : elle s'appliquera quand chaque payeur désigné l'aura acceptée."
        }
        "refusee" => "Répartition refusée.",
        _ => "Répartition traitée.",
    };
    match consequences {
        0 => base.to_string(),
        1 => format!("{base} 1 conséquence est proposée sur les pièces déjà émises."),
        n => format!("{base} {n} conséquences sont proposées sur les pièces déjà émises."),
    }
}

pub fn libelle_sens(sens: &str) -> &'static str {
    match sens {
        "credit" => "Avoir proposé au payeur sortant",
        "debit" => "À facturer au payeur entrant",
        _ => "Ajustement",
    }
}

pub fn libelle_statut_consequence(code: &str) -> &'static str {
    match code {
        "proposee" => "À décider",
        "appliquee" => "Appliquée",
        "refusee" => "Refusée",
        _ => "—",
    }
}

/// Un montant en centimes, à la française : `1 234,50 €`.
pub fn euros(centimes: i64) -> String {
    crate::modules::finances::modele::euros(centimes)
}

/// Solde du guichet en phrase : positif = dû, négatif = crédit du payeur.
pub fn phrase_solde(centimes: i64) -> String {
    match centimes {
        0 => "Aucun solde : le compte est à jour.".to_string(),
        c if c > 0 => format!("Reste à payer : {}.", euros(c)),
        c => format!("Crédit en faveur du payeur : {}.", euros(-c)),
    }
}

/// Part affichée : points de base en pourcentage (`33,33 %`, `50 %`).
pub fn pourcentage(bps: i32) -> String {
    let entier = bps / 100;
    let reste = bps % 100;
    if reste == 0 {
        format!("{entier}\u{a0}%")
    } else if reste % 10 == 0 {
        format!("{entier},{}\u{a0}%", reste / 10)
    } else {
        format!("{entier},{reste:02}\u{a0}%")
    }
}

/// Saisie d'une part (`50`, `33,33`, `33.3 %`) en points de base. Forme seulement : le serveur juge la somme.
pub fn bps_depuis_saisie(saisie: &str) -> Result<i32, String> {
    let net: String = saisie
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '%' && *c != '\u{a0}')
        .map(|c| if c == '.' { ',' } else { c })
        .collect();
    let erreur =
        || "Part invalide : un pourcentage de 0,01 à 100 (par exemple 50 ou 33,33).".to_string();
    if net.is_empty() {
        return Err(erreur());
    }
    let (e, d) = net.split_once(',').unwrap_or((net.as_str(), ""));
    if e.is_empty() && d.is_empty() {
        return Err(erreur());
    }
    if !e.chars().all(|c| c.is_ascii_digit())
        || !d.chars().all(|c| c.is_ascii_digit())
        || d.len() > 2
    {
        return Err(erreur());
    }
    let entiers: i32 = if e.is_empty() {
        0
    } else {
        e.parse().map_err(|_| erreur())?
    };
    let dec: i32 = match d.len() {
        0 => 0,
        1 => d.parse::<i32>().map_err(|_| erreur())? * 10,
        _ => d.parse().map_err(|_| erreur())?,
    };
    let bps = entiers
        .checked_mul(100)
        .and_then(|v| v.checked_add(dec))
        .ok_or_else(erreur)?;
    if (1..=10_000).contains(&bps) {
        Ok(bps)
    } else {
        Err(erreur())
    }
}

/// Une ligne du formulaire de répartition (un emplacement de payeur).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LigneBrouillon {
    /// Compte payeur choisi ; vide = emplacement inutilisé.
    pub compte: String,
    pub part: String,
    /// `1` (principal) ou `2` (suivant).
    pub rang: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Brouillon {
    pub categorie: String,
    pub lignes: Vec<LigneBrouillon>,
    pub date_effet: String,
    pub nature_piece: String,
    pub reference_piece: String,
    pub motif: String,
}

/// Valide la forme de la saisie et la convertit en corps du serveur. Les emplacements vides sont ignorés.
pub fn valider_designation(b: &Brouillon) -> Result<SaisieDesignation, String> {
    if b.categorie.trim().is_empty() {
        return Err("Choisissez la catégorie concernée.".into());
    }
    let mut parts = Vec::new();
    for (i, l) in b.lignes.iter().enumerate() {
        if l.compte.trim().is_empty() && l.part.trim().is_empty() {
            continue;
        }
        let compte = Uuid::parse_str(l.compte.trim())
            .map_err(|_| format!("Payeur {} : choisissez un compte.", i + 1))?;
        let part_bps = bps_depuis_saisie(&l.part).map_err(|m| format!("Payeur {} : {m}", i + 1))?;
        let rang = match l.rang.trim() {
            "2" => 2,
            _ => 1,
        };
        parts.push(SaisiePart {
            compte_id: compte,
            part_bps,
            rang,
        });
    }
    if parts.is_empty() {
        return Err("Indiquez au moins un payeur.".into());
    }
    let date_effet = NaiveDate::parse_from_str(b.date_effet.trim(), "%Y-%m-%d")
        .map_err(|_| "Indiquez la date d'effet.".to_string())?;
    let nature = b.nature_piece.trim();
    let reference = b.reference_piece.trim();
    let piece = match (nature.is_empty(), reference.is_empty()) {
        (true, true) => None,
        (false, false) => Some(SaisiePiece {
            nature: nature.to_string(),
            reference: reference.to_string(),
            document_id: None,
        }),
        _ => {
            return Err("Une pièce se décrit par sa nature et sa référence, ou pas du tout.".into())
        }
    };
    let motif = b.motif.trim();
    Ok(SaisieDesignation {
        categorie: b.categorie.trim().to_string(),
        parts,
        date_effet,
        piece,
        motif: (!motif.is_empty()).then(|| motif.to_string()),
    })
}

/// Recherche au guichet : nom et prénom complets (la recherche partielle est refusée par le serveur).
pub fn valider_recherche(nom: &str, prenom: &str) -> Result<(String, String), String> {
    let (n, p) = (nom.trim(), prenom.trim());
    if n.chars().count() < 2 || p.chars().count() < 2 {
        return Err("Saisissez le nom et le prénom complets du payeur.".into());
    }
    Ok((n.to_string(), p.to_string()))
}

/// Les conséquences d'un même changement de payeur, réunies pour une décision unique (appliquer ou refuser).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupeConsequences {
    pub groupe: Uuid,
    pub categorie: String,
    pub date_effet: NaiveDate,
    pub lignes: Vec<ConsequenceDto>,
    /// Au moins une ligne attend encore une décision.
    pub a_decider: bool,
    pub credit_centimes: i64,
    pub debit_centimes: i64,
}

/// Réunit les lignes par changement de payeur, dans l'ordre du serveur ; les groupes à décider d'abord.
pub fn grouper(lignes: Vec<ConsequenceDto>) -> Vec<GroupeConsequences> {
    let mut groupes: Vec<GroupeConsequences> = Vec::new();
    for l in lignes {
        let existant = groupes
            .iter()
            .position(|g| g.groupe == l.designation_groupe_id);
        let g = match existant {
            Some(i) => &mut groupes[i],
            None => {
                groupes.push(GroupeConsequences {
                    groupe: l.designation_groupe_id,
                    categorie: l.categorie.clone(),
                    date_effet: l.date_effet,
                    lignes: Vec::new(),
                    a_decider: false,
                    credit_centimes: 0,
                    debit_centimes: 0,
                });
                groupes.last_mut().expect("groupe ajouté")
            }
        };
        g.a_decider |= l.statut == "proposee";
        match l.sens.as_str() {
            "credit" => g.credit_centimes += l.montant_centimes,
            "debit" => g.debit_centimes += l.montant_centimes,
            _ => {}
        }
        g.lignes.push(l);
    }
    groupes.sort_by_key(|g| !g.a_decider);
    groupes
}

/// Un mois facturé sur le total, pour la ligne d'une conséquence (« 4 mois sur 9 après le changement »).
pub fn phrase_mois(l: &ConsequenceDto) -> String {
    format!(
        "{} mois sur {} après la date d'effet",
        l.mois_apres, l.mois_total
    )
}

/// Un refus se motive (le serveur l'exige) : on le dit avant l'appel.
pub fn valider_refus(motif: &str) -> Result<String, String> {
    let m = motif.trim();
    if m.is_empty() {
        Err("Un refus se motive.".into())
    } else if m.chars().count() > 300 {
        Err("Motif trop long (300 caractères au plus).".into())
    } else {
        Ok(m.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_en_points_de_base() {
        assert_eq!(bps_depuis_saisie("50"), Ok(5000));
        assert_eq!(bps_depuis_saisie("33,33"), Ok(3333));
        assert_eq!(bps_depuis_saisie("33.3 %"), Ok(3330));
        assert_eq!(bps_depuis_saisie("100"), Ok(10_000));
        assert_eq!(bps_depuis_saisie("0,01"), Ok(1));
        assert_eq!(bps_depuis_saisie(",5"), Ok(50));
        for mauvais in ["", "0", "100,01", "101", "abc", "1,234", "-5", ",", "5,,5"] {
            assert!(bps_depuis_saisie(mauvais).is_err(), "{mauvais}");
        }
    }

    #[test]
    fn pourcentage_lisible() {
        assert_eq!(pourcentage(10_000), "100\u{a0}%");
        assert_eq!(pourcentage(3333), "33,33\u{a0}%");
        assert_eq!(pourcentage(5050), "50,5\u{a0}%");
        assert_eq!(pourcentage(1), "0,01\u{a0}%");
    }

    #[test]
    fn solde_en_phrase() {
        assert!(phrase_solde(0).contains("à jour"));
        assert!(phrase_solde(12_345).starts_with("Reste à payer : 123,45"));
        assert!(phrase_solde(-500).contains("Crédit"));
    }

    fn ligne(compte: &str, part: &str, rang: &str) -> LigneBrouillon {
        LigneBrouillon {
            compte: compte.into(),
            part: part.into(),
            rang: rang.into(),
        }
    }

    #[test]
    fn designation_valide_et_emplacements_vides_ignores() {
        let a = Uuid::from_u128(1);
        let b = Uuid::from_u128(2);
        let d = Brouillon {
            categorie: "scolarite".into(),
            lignes: vec![
                ligne(&a.to_string(), "50", "1"),
                ligne(&b.to_string(), "50", "1"),
                ligne("", "", ""),
            ],
            date_effet: "2026-09-01".into(),
            ..Brouillon::default()
        };
        let s = valider_designation(&d).expect("valide");
        assert_eq!(s.parts.len(), 2);
        assert_eq!(s.parts[0].part_bps, 5000);
        assert!(s.piece.is_none() && s.motif.is_none());
    }

    #[test]
    fn designation_refusee_sur_la_forme() {
        let a = Uuid::from_u128(1).to_string();
        let base = Brouillon {
            categorie: "toutes".into(),
            lignes: vec![ligne(&a, "100", "1")],
            date_effet: "2026-09-01".into(),
            ..Brouillon::default()
        };
        assert!(valider_designation(&base).is_ok());
        let mut b = base.clone();
        b.categorie.clear();
        assert!(valider_designation(&b).is_err());
        let mut b = base.clone();
        b.lignes = vec![ligne("", "", "")];
        assert!(valider_designation(&b).is_err());
        let mut b = base.clone();
        b.lignes = vec![ligne(&a, "", "1")];
        assert!(valider_designation(&b).unwrap_err().contains("Payeur 1"));
        let mut b = base.clone();
        b.date_effet = "demain".into();
        assert!(valider_designation(&b).is_err());
        let mut b = base.clone();
        b.nature_piece = "jugement".into();
        assert!(valider_designation(&b).is_err());
        b.reference_piece = "RG 24/123".into();
        assert!(valider_designation(&b).unwrap().piece.is_some());
    }

    #[test]
    fn recherche_au_guichet_exige_nom_et_prenom() {
        assert!(valider_recherche("Dupont", "Marie").is_ok());
        assert!(valider_recherche("D", "Marie").is_err());
        assert!(valider_recherche("Dupont", " ").is_err());
    }

    #[test]
    fn designation_en_phrase() {
        assert!(phrase_designation("en_attente", 0).contains("acceptée"));
        assert!(phrase_designation("effective", 2).contains("2 conséquences"));
    }

    fn conseq(groupe: u128, sens: &str, montant: i64, statut: &str) -> ConsequenceDto {
        ConsequenceDto {
            id: Uuid::from_u128(1000 + montant as u128),
            designation_groupe_id: Uuid::from_u128(groupe),
            eleve_id: Uuid::from_u128(9),
            categorie: "scolarite".into(),
            date_effet: NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
            sens: sens.into(),
            compte_id: Uuid::from_u128(5),
            ligne_id: Uuid::from_u128(6),
            facture_id: Uuid::from_u128(7),
            mois_total: 9,
            mois_apres: 4,
            montant_centimes: montant,
            statut: statut.into(),
        }
    }

    #[test]
    fn consequences_groupees_et_a_decider_en_premier() {
        let g = grouper(vec![
            conseq(1, "credit", 10_000, "appliquee"),
            conseq(2, "credit", 5000, "proposee"),
            conseq(2, "debit", 4000, "proposee"),
        ]);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].groupe, Uuid::from_u128(2));
        assert!(g[0].a_decider && !g[1].a_decider);
        assert_eq!((g[0].credit_centimes, g[0].debit_centimes), (5000, 4000));
        assert!(phrase_mois(&g[0].lignes[0]).starts_with("4 mois sur 9"));
    }

    #[test]
    fn refus_motive() {
        assert!(valider_refus("  ").is_err());
        assert!(valider_refus(&"x".repeat(301)).is_err());
        assert_eq!(valider_refus(" ok ").unwrap(), "ok");
    }
}
