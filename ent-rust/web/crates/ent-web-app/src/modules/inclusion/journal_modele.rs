//! Logique d'écran pure du journal des accès et des invités de l'inclusion (sans Leptos ni réseau).

use ent_types::inclusion::{InviteDto, LigneJournalDto};

pub fn libelle_action(a: &str) -> &'static str {
    match a {
        "lire" => "a lu",
        "lister" => "a listé",
        "creer" => "a créé",
        "modifier" => "a modifié",
        "retirer" => "a retiré",
        "revoquer" => "a révoqué",
        "signer" => "a signé",
        "exporter" => "a exporté",
        _ => "a agi sur",
    }
}

pub fn libelle_objet(o: &str) -> &'static str {
    match o {
        "dossier" => "un dossier",
        "mesure" => "des mesures",
        "accompagnement" => "un accompagnement",
        "reunion" => "une réunion",
        "invite" => "un invité",
        "journal" => "le journal",
        _ => "un élément de l'inclusion",
    }
}

/// « Un professeur a lu des mesures » (jamais le nom : le journal rend un compte, pas une identité).
pub fn phrase(l: &LigneJournalDto) -> String {
    format!(
        "{} {} {}",
        libelle_role(&l.acteur_role),
        libelle_action(&l.action),
        libelle_objet(&l.objet)
    )
}

pub fn libelle_role(r: &str) -> String {
    match r {
        "direction" => "La direction".into(),
        "prof" => "Un professeur".into(),
        "parent" => "Un responsable légal".into(),
        "eleve" => "Un élève".into(),
        "cpe" => "La vie scolaire".into(),
        "psy" => "Un psychologue".into(),
        "infirmerie" => "L'infirmerie".into(),
        "personnel" => "Un membre du personnel".into(),
        autre => format!("Le rôle « {autre} »"),
    }
}

/// Filtre local par rôle (`""` = tous) puis par action (`""` = toutes) ; l'ordre du serveur est conservé.
pub fn filtrer<'a>(l: &'a [LigneJournalDto], role: &str, action: &str) -> Vec<&'a LigneJournalDto> {
    l.iter()
        .filter(|x| role.is_empty() || x.acteur_role == role)
        .filter(|x| action.is_empty() || x.action == action)
        .collect()
}

fn distincts(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v.dedup();
    v
}

pub fn roles(l: &[LigneJournalDto]) -> Vec<String> {
    distincts(l.iter().map(|x| x.acteur_role.clone()).collect())
}

pub fn actions(l: &[LigneJournalDto]) -> Vec<String> {
    distincts(l.iter().map(|x| x.action.clone()).collect())
}

pub fn libelle_etat_invite(e: &str) -> &'static str {
    match e {
        "active" => "Active",
        "a_venir" => "À venir",
        "expiree" => "Expirée",
        "revoquee" => "Révoquée",
        _ => "État inconnu",
    }
}

/// Une invitation active ou à venir peut être révoquée ; le serveur refuse le reste (404).
pub fn revocable(i: &InviteDto) -> bool {
    i.revoque_le.is_none() && matches!(i.etat.as_str(), "active" | "a_venir")
}

pub fn nom_invite(i: &InviteDto) -> String {
    match i.prenom.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) => format!("{p} {}", i.nom),
        None => i.nom.clone(),
    }
}

/// Contrôle local d'une invitation, aligné sur le serveur : qualité fermée, 1 à 50 élèves sans doublon, fin au
/// plus une année après le début (aujourd'hui), pas de début dans le passé. `au` saisi « AAAA-MM-JJ ».
pub fn verifier_invitation(
    personne: Option<uuid::Uuid>,
    qualite: &str,
    au: &str,
    eleves: &[uuid::Uuid],
    aujourdhui: chrono::NaiveDate,
) -> Result<ent_types::inclusion::NouvelleInvitationDto, String> {
    use ent_types::inclusion::{DUREE_MAX_INVITATION_JOURS, ELEVES_MAX_PAR_INVITATION};
    let personne = personne.ok_or("Choisissez la personne à inviter.")?;
    if !matches!(qualite, "enseignant_referent" | "autre") {
        return Err("Choisissez la qualité de l'invité.".into());
    }
    let au = chrono::NaiveDate::parse_from_str(au.trim(), "%Y-%m-%d")
        .map_err(|_| "Écrivez la date de fin ainsi : 2027-03-31.".to_string())?;
    if au < aujourdhui || au > aujourdhui + chrono::Duration::days(DUREE_MAX_INVITATION_JOURS) {
        return Err("La fin de l'invitation est comprise entre aujourd'hui et un an.".into());
    }
    let mut v = eleves.to_vec();
    v.sort();
    v.dedup();
    if v.is_empty() || v.len() > ELEVES_MAX_PAR_INVITATION {
        return Err(format!(
            "Désignez entre 1 et {ELEVES_MAX_PAR_INVITATION} élèves."
        ));
    }
    Ok(ent_types::inclusion::NouvelleInvitationDto {
        personne_id: personne,
        qualite: qualite.into(),
        du: None,
        au,
        eleves: v,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, Utc};
    use uuid::Uuid;

    fn ligne(role: &str, action: &str, objet: &str) -> LigneJournalDto {
        LigneJournalDto {
            id: Uuid::from_u128(1),
            le: Utc::now(),
            acteur_user_id: Uuid::from_u128(2),
            acteur_role: role.into(),
            eleve_id: None,
            objet: objet.into(),
            action: action.into(),
        }
    }

    fn invite(etat: &str, revoque: bool, prenom: Option<&str>) -> InviteDto {
        InviteDto {
            id: Uuid::from_u128(1),
            personne_id: Uuid::from_u128(2),
            nom: "Durand".into(),
            prenom: prenom.map(String::from),
            qualite: "orthophoniste".into(),
            du: NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
            au: NaiveDate::from_ymd_opt(2027, 6, 30).unwrap(),
            revoque_le: revoque.then(Utc::now),
            nb_eleves: 1,
            etat: etat.into(),
        }
    }

    #[test]
    fn phrase_sans_nom() {
        assert_eq!(
            phrase(&ligne("prof", "lire", "mesure")),
            "Un professeur a lu des mesures"
        );
        assert_eq!(
            phrase(&ligne("zzz", "x", "y")),
            "Le rôle « zzz » a agi sur un élément de l'inclusion"
        );
    }

    #[test]
    fn filtres_et_choix() {
        let l = vec![
            ligne("prof", "lire", "mesure"),
            ligne("direction", "creer", "dossier"),
            ligne("prof", "lister", "dossier"),
        ];
        assert_eq!(filtrer(&l, "prof", "").len(), 2);
        assert_eq!(filtrer(&l, "prof", "lire").len(), 1);
        assert_eq!(filtrer(&l, "", "").len(), 3);
        assert_eq!(roles(&l), vec!["direction".to_string(), "prof".to_string()]);
        assert_eq!(actions(&l).len(), 3);
    }

    #[test]
    fn invites_revocables_et_noms() {
        assert!(revocable(&invite("active", false, None)));
        assert!(revocable(&invite("a_venir", false, None)));
        assert!(!revocable(&invite("expiree", false, None)));
        assert!(!revocable(&invite("active", true, None)));
        assert_eq!(
            nom_invite(&invite("active", false, Some("Léa"))),
            "Léa Durand"
        );
        assert_eq!(nom_invite(&invite("active", false, Some("  "))), "Durand");
        assert_eq!(libelle_etat_invite("revoquee"), "Révoquée");
    }

    #[test]
    fn invitation_controlee_comme_le_serveur() {
        let jour = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        let p = Some(Uuid::from_u128(1));
        let e = [Uuid::from_u128(5), Uuid::from_u128(5), Uuid::from_u128(4)];
        let ok = verifier_invitation(p, "autre", "2027-06-30", &e, jour).unwrap();
        assert_eq!(ok.eleves.len(), 2);
        assert_eq!(ok.du, None);
        assert!(verifier_invitation(None, "autre", "2027-06-30", &e, jour).is_err());
        assert!(verifier_invitation(p, "prof", "2027-06-30", &e, jour).is_err());
        assert!(verifier_invitation(p, "autre", "30/06/2027", &e, jour).is_err());
        assert!(verifier_invitation(p, "autre", "2026-12-04", &e, jour).is_err());
        assert!(verifier_invitation(p, "autre", "2027-12-07", &e, jour).is_err());
        assert!(verifier_invitation(p, "autre", "2027-12-06", &e, jour).is_ok());
        assert!(verifier_invitation(p, "autre", "2027-06-30", &[], jour).is_err());
    }
}
