//! Matériel (socle 44, lot M2) : libellés et saisies. **Aucune règle métier** : droits, états admis, unicité du prêt
//! ouvert, doublons de demandes et retards sont ceux du serveur. Aucun nom de personne n'est lu ni affiché.

use ent_types::materiel::EmprunteurDto;
use ent_types::materiel::{
    BienDto, BienSaisieDto, ErreurImportDto, ImportRapportDto, InterventionDto,
    InterventionSaisieDto, PretDto, ReservationDto, ReservationSaisieDto,
};

pub const CATEGORIES: [(&str, &str); 8] = [
    ("informatique", "Informatique"),
    ("audiovisuel", "Audiovisuel"),
    ("manuel", "Manuel scolaire"),
    ("cle", "Clé"),
    ("sport", "Sport"),
    ("laboratoire", "Laboratoire"),
    ("mobilier", "Mobilier"),
    ("autre", "Autre"),
];

pub const NATURES: [(&str, &str); 3] = [
    ("panne", "Panne"),
    ("besoin", "Besoin"),
    ("securite", "Risque pour la sécurité"),
];
pub const URGENCES: [(&str, &str); 3] = [
    ("basse", "Peu urgent"),
    ("normale", "Normal"),
    ("haute", "Urgent"),
];

fn cherche(t: &[(&str, &'static str)], c: &str) -> &'static str {
    t.iter()
        .find(|(k, _)| *k == c)
        .map(|(_, l)| *l)
        .unwrap_or("—")
}

pub fn libelle_categorie(c: &str) -> &'static str {
    cherche(&CATEGORIES, c)
}

pub fn libelle_nature(c: &str) -> &'static str {
    cherche(&NATURES, c)
}

pub fn libelle_urgence(c: &str) -> &'static str {
    cherche(&URGENCES, c)
}

pub fn libelle_etat_bien(e: &str) -> &'static str {
    match e {
        "en_service" => "En service",
        "en_reparation" => "En réparation",
        "perdu" => "Perdu",
        "reforme" => "Réformé",
        _ => "—",
    }
}

pub fn libelle_etat_demande(e: &str) -> &'static str {
    match e {
        "ouverte" => "Ouverte",
        "en_cours" => "En cours",
        "resolue" => "Résolue",
        "refusee" => "Refusée",
        _ => "—",
    }
}

pub fn ligne_bien(b: &BienDto) -> String {
    let mut s = format!(
        "{} · {} · {} · {}",
        b.etiquette,
        b.libelle,
        libelle_categorie(&b.categorie),
        libelle_etat_bien(&b.etat)
    );
    if b.prete {
        s.push_str(" · prêté");
    }
    if b.reservable {
        s.push_str(" · réservable");
    }
    if let Some(l) = b.lieu_libelle.as_deref() {
        s.push_str(&format!(" · {l}"));
    }
    s
}

fn jour(d: chrono::NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

pub fn ligne_pret(p: &PretDto) -> String {
    let qui = if p.classe_id.is_some() {
        match p.classe_libelle.as_deref() {
            Some(c) if !c.is_empty() => format!("la classe {c}"),
            _ => "une classe".to_string(),
        }
    } else if p.eleve_id.is_some() {
        "un(e) élève".to_string()
    } else {
        "un(e) agent".to_string()
    };
    let mut s = format!(
        "{} · {} · prêté à {qui} depuis le {} · retour prévu le {}",
        p.etiquette,
        p.libelle,
        jour(p.debut),
        jour(p.retour_prevu)
    );
    if p.en_retard {
        s.push_str(" · EN RETARD");
    }
    s
}

pub fn ligne_demande(i: &InterventionDto) -> String {
    let cible = i
        .lieu_libelle
        .clone()
        .unwrap_or_else(|| "Bien de l'inventaire".into());
    format!(
        "{} · {} · {} · {} · {}",
        libelle_nature(&i.nature),
        libelle_urgence(&i.urgence),
        cible,
        i.description,
        libelle_etat_demande(&i.etat)
    )
}

/// Une demande encore à traiter par le gestionnaire.
pub fn a_suivre(i: &InterventionDto) -> bool {
    matches!(i.etat.as_str(), "ouverte" | "en_cours")
}

pub fn composer_bien(
    etiquette: &str,
    categorie: &str,
    libelle: &str,
    serie: &str,
    lieu: &str,
) -> Result<BienSaisieDto, String> {
    if etiquette.trim().is_empty() || libelle.trim().is_empty() {
        return Err("L'étiquette et le libellé sont obligatoires.".into());
    }
    let opt = |t: &str| Some(t.trim().to_string()).filter(|t| !t.is_empty());
    Ok(BienSaisieDto {
        etiquette: etiquette.trim().to_string(),
        categorie: categorie.to_string(),
        libelle: libelle.trim().to_string(),
        numero_serie: opt(serie),
        acquis_le: None,
        lieu_libelle: opt(lieu),
    })
}

pub fn composer_signalement(
    nature: &str,
    urgence: &str,
    lieu: &str,
    description: &str,
) -> Result<InterventionSaisieDto, String> {
    if lieu.trim().is_empty() {
        return Err("Indiquez où se trouve le problème.".into());
    }
    if description.trim().is_empty() {
        return Err("Décrivez le problème en quelques mots.".into());
    }
    Ok(InterventionSaisieDto {
        bien_id: None,
        lieu_libelle: Some(lieu.trim().to_string()),
        nature: nature.to_string(),
        urgence: Some(urgence.to_string()),
        description: description.trim().to_string(),
    })
}

pub fn ligne_emprunteur(e: &EmprunteurDto) -> String {
    let genre = if e.genre == "eleve" {
        "Élève"
    } else {
        "Agent"
    };
    match e.prenom.as_deref() {
        Some(p) if !p.is_empty() => format!("{genre} · {} {p}", e.nom),
        _ => format!("{genre} · {}", e.nom),
    }
}

/// Saisie d'un prêt : bien, emprunteur et date de retour ; le serveur juge le reste (états, unicité, date passée).
pub fn composer_pret(
    bien: &str,
    emprunteur: Option<(String, uuid::Uuid)>,
    retour: &str,
) -> Result<(uuid::Uuid, String, uuid::Uuid, String), String> {
    let bien =
        uuid::Uuid::parse_str(bien).map_err(|_| "Choisissez le bien à prêter.".to_string())?;
    let (genre, id) = emprunteur.ok_or_else(|| "Choisissez l'emprunteur.".to_string())?;
    if chrono::NaiveDate::parse_from_str(retour.trim(), "%Y-%m-%d").is_err() {
        return Err("Indiquez la date de retour prévue.".into());
    }
    Ok((bien, genre, id, retour.trim().to_string()))
}

/// Une ligne refusée de l'import, avec son numéro dans le fichier.
pub fn ligne_erreur_import(e: &ErreurImportDto) -> String {
    format!("Ligne {} : {}", e.ligne, e.message)
}

/// Résumé d'une simulation ou d'un import, dans les mots de l'utilisateur.
pub fn resume_import(r: &ImportRapportDto) -> String {
    let mut s = if !r.erreurs.is_empty() {
        format!(
            "{} ligne(s) lue(s), {} en erreur : rien n'est importé tant que le fichier n'est pas corrigé.",
            r.lignes_lues,
            r.erreurs.len()
        )
    } else if r.crees > 0 {
        format!("{} bien(s) ajouté(s) à l'inventaire.", r.crees)
    } else {
        format!("{} bien(s) seraient ajoutés.", r.a_creer)
    };
    if !r.deja_presents.is_empty() {
        s.push_str(&format!(
            " {} étiquette(s) déjà présente(s), ignorée(s).",
            r.deja_presents.len()
        ));
    }
    s
}

/// Une réservation affichée : bien, plage (en heure de l'appareil) et intitulé ; jamais le nom d'un collègue.
pub fn ligne_reservation(r: &ReservationDto) -> String {
    let fmt = |d: chrono::DateTime<chrono::Utc>| {
        d.with_timezone(&chrono::Local)
            .format("%d/%m/%Y %H:%M")
            .to_string()
    };
    let mut s = format!(
        "{} · {} · du {} au {} · {}",
        r.etiquette,
        r.libelle,
        fmt(r.debut),
        fmt(r.fin),
        r.intitule
    );
    if r.mienne {
        s.push_str(" · ma réservation");
    }
    s
}

/// Saisie d'une réservation : bien, jour, heures de début et de fin (heures de l'établissement) et intitulé.
pub fn composer_reservation(
    bien: &str,
    jour: &str,
    de: &str,
    a: &str,
    intitule: &str,
) -> Result<ReservationSaisieDto, String> {
    let bien = uuid::Uuid::parse_str(bien)
        .map_err(|_| "Choisissez le matériel à réserver.".to_string())?;
    let j = chrono::NaiveDate::parse_from_str(jour.trim(), "%Y-%m-%d")
        .map_err(|_| "Indiquez le jour.".to_string())?;
    let heure = |t: &str| chrono::NaiveTime::parse_from_str(t.trim(), "%H:%M");
    let (debut, fin) = match (heure(de), heure(a)) {
        (Ok(d), Ok(f)) => (d, f),
        _ => return Err("Indiquez l'heure de début et l'heure de fin.".into()),
    };
    if fin <= debut {
        return Err("L'heure de fin doit suivre l'heure de début.".into());
    }
    if intitule.trim().is_empty() {
        return Err("Indiquez à quoi sert la réservation.".into());
    }
    Ok(ReservationSaisieDto {
        bien_id: bien,
        debut_locale: j.and_time(debut),
        fin_locale: j.and_time(fin),
        intitule: intitule.trim().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bien_obligatoire() {
        assert!(composer_bien(" ", "autre", "x", "", "").is_err());
        let b = composer_bien(" T1 ", "informatique", " Tablette ", "", " Salle 3 ").unwrap();
        assert_eq!(
            (
                b.etiquette.as_str(),
                b.numero_serie,
                b.lieu_libelle.as_deref()
            ),
            ("T1", None, Some("Salle 3"))
        );
    }

    #[test]
    fn signalement() {
        assert!(composer_signalement("panne", "haute", "", "x").is_err());
        assert!(composer_signalement("panne", "haute", "Salle 3", " ").is_err());
        let s = composer_signalement("panne", "haute", " Salle 3 ", " Ne s'allume plus ").unwrap();
        assert_eq!(
            (s.lieu_libelle.as_deref(), s.description.as_str(), s.bien_id),
            (Some("Salle 3"), "Ne s'allume plus", None)
        );
    }

    #[test]
    fn pret_saisie() {
        let b = uuid::Uuid::from_u128(7);
        let e = Some(("eleve".to_string(), uuid::Uuid::from_u128(7)));
        assert!(composer_pret("x", e.clone(), "2026-12-20").is_err());
        assert!(composer_pret(&b.to_string(), None, "2026-12-20").is_err());
        assert!(composer_pret(&b.to_string(), e.clone(), "demain").is_err());
        assert!(composer_pret(&b.to_string(), e, " 2026-12-20 ").is_ok());
    }

    #[test]
    fn libelles() {
        assert_eq!(libelle_etat_bien("en_reparation"), "En réparation");
        assert_eq!(libelle_nature("zzz"), "—");
    }

    #[test]
    fn retard_visible() {
        let p = PretDto {
            id: uuid::Uuid::nil(),
            bien_id: uuid::Uuid::nil(),
            etiquette: "T1".into(),
            libelle: "Tablette".into(),
            eleve_id: Some(uuid::Uuid::nil()),
            user_id: None,
            debut: chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            retour_prevu: chrono::NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
            retour_le: None,
            etat_depart: None,
            classe_id: None,
            classe_libelle: None,
            responsable_user_id: None,
            etat_retour: None,
            en_retard: true,
        };
        assert!(ligne_pret(&p).contains("EN RETARD") && ligne_pret(&p).contains("08/12/2026"));
    }

    #[test]
    fn reservation_saisie() {
        let b = uuid::Uuid::from_u128(9).to_string();
        assert!(composer_reservation("x", "2026-12-10", "09:00", "10:00", "SVT").is_err());
        assert!(composer_reservation(&b, "demain", "09:00", "10:00", "SVT").is_err());
        assert!(composer_reservation(&b, "2026-12-10", "10:00", "09:00", "SVT").is_err());
        assert!(composer_reservation(&b, "2026-12-10", "09:00", "10:00", " ").is_err());
        let r = composer_reservation(&b, "2026-12-10", "09:00", "10:30", " SVT ").unwrap();
        assert_eq!(r.intitule, "SVT");
        assert_eq!(r.fin_locale.format("%H:%M").to_string(), "10:30");
    }

    #[test]
    fn resume_de_l_import() {
        let mut r = ImportRapportDto {
            lignes_lues: 3,
            a_creer: 2,
            deja_presents: vec!["A1".into()],
            erreurs: vec![],
            crees: 0,
        };
        assert!(
            resume_import(&r).contains("2 bien(s) seraient ajoutés")
                && resume_import(&r).contains("1 étiquette")
        );
        r.crees = 2;
        assert!(resume_import(&r).starts_with("2 bien(s) ajouté(s)"));
        r.erreurs.push(ErreurImportDto {
            ligne: 4,
            message: "x".into(),
        });
        assert!(resume_import(&r).contains("rien n'est importé"));
        assert_eq!(ligne_erreur_import(&r.erreurs[0]), "Ligne 4 : x");
    }
}
