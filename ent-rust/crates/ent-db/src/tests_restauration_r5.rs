//! Socle 40, lot R5 (première tranche) « allergènes des menus » : tests contre la base locale (feature `labo`).
//! Sans `ENT_DATABASE_URL`, scénarios ignorés.

use super::*;
use crate::tests_evaluations::labo;
use chrono::NaiveDate;
use domain_eleve::UpsertMenuCantine;
use ent_auth::Role;
use uuid::Uuid;

fn saisie(ligne: &str, presents: &[&str], traces: &[&str]) -> AllergenesSaisis {
    AllergenesSaisis {
        ligne: ligne.into(),
        presents: presents.iter().map(|s| s.to_string()).collect(),
        traces: traces.iter().map(|s| s.to_string()).collect(),
    }
}

async fn menu(ent: &PgEnt, etab: Uuid, acteur: Uuid, jour: NaiveDate, entree: &str, plat: &str, publie: bool) -> Uuid {
    ent.upsert_menu_cantine_for_actor(
        Role::Administratif.as_str(),
        UpsertMenuCantine {
            etablissement_id: etab,
            jour,
            entree: entree.into(),
            plat: plat.into(),
            dessert: String::new(),
            notes: String::new(),
            publie,
            actor_user_id: acteur,
        },
    )
    .await
    .unwrap()
    .id
}

#[tokio::test]
async fn les_allergenes_se_declarent_et_la_famille_ne_lit_que_le_publie() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let acteur = cast.administratif.user_id;
    let role = Role::Administratif.as_str();
    let j = NaiveDate::from_ymd_opt(2034, 3, 6).unwrap();
    let j2 = NaiveDate::from_ymd_opt(2034, 3, 7).unwrap();
    let publie = menu(&ent, etab, acteur, j, "Salade de céleri", "Poulet rôti", true).await;
    let brouillon = menu(&ent, etab, acteur, j2, "", "Pâtes", false).await;

    // Sans déclaration : « non renseigné » (declare = false), jamais « sans allergène ».
    let avant = ent.menus_allergenes_for_actor(etab, Role::Parent.as_str(), j, j2).await.unwrap();
    assert_eq!(avant.len(), 1, "un brouillon n'est pas lu par une famille");
    assert_eq!(avant[0].menu_id, publie);
    assert_eq!(avant[0].lignes.len(), 2, "la ligne vide (dessert) n'existe pas");
    assert!(avant[0].lignes.iter().all(|l| !l.declare && l.presents.is_empty()));

    // Déclaration par la gestion ; le personnel lit aussi le brouillon.
    let v = ent
        .menu_allergenes_declarer_for_actor(
            etab, role, acteur, publie,
            vec![saisie("entree", &["celeri", "moutarde", "celeri"], &["gluten"]), saisie("plat", &[], &[])],
        )
        .await
        .unwrap();
    let entree = v.lignes.iter().find(|l| l.ligne == "entree").unwrap();
    assert!(entree.declare);
    assert_eq!(entree.presents, vec!["celeri".to_string(), "moutarde".to_string()], "dédoublonné et trié");
    assert_eq!(entree.traces, vec!["gluten".to_string()]);
    let plat = v.lignes.iter().find(|l| l.ligne == "plat").unwrap();
    assert!(plat.declare && plat.presents.is_empty(), "« aucun allergène » est une déclaration, pas un oubli");

    let famille = ent.menus_allergenes_for_actor(etab, Role::Parent.as_str(), j, j2).await.unwrap();
    assert_eq!(famille.len(), 1);
    assert!(famille[0].lignes.iter().all(|l| l.declare));
    let eleve = ent.menus_allergenes_for_actor(etab, Role::Eleve.as_str(), j, j2).await.unwrap();
    assert_eq!(eleve, famille);
    let staff = ent.menus_allergenes_for_actor(etab, role, j, j2).await.unwrap();
    assert_eq!(staff.len(), 2);
    assert_eq!(staff[1].menu_id, brouillon);
}

#[tokio::test]
async fn la_declaration_est_controlee_et_reservee_a_la_gestion() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let acteur = cast.administratif.user_id;
    let role = Role::Administratif.as_str();
    let j = NaiveDate::from_ymd_opt(2034, 3, 8).unwrap();
    let id = menu(&ent, etab, acteur, j, "", "Riz", true).await;

    for (lignes, motif) in [
        (vec![saisie("plat", &["arachide"], &[])], "allergène hors des 14"),
        (vec![saisie("plat", &["lait"], &["lait"])], "présent et en traces"),
        (vec![saisie("boisson", &[], &[])], "ligne inconnue"),
        (vec![saisie("plat", &[], &[]), saisie("plat", &["lait"], &[])], "ligne doublée"),
        (vec![saisie("entree", &[], &[])], "ligne vide du menu"),
        (vec![], "aucune ligne"),
    ] {
        let r = ent.menu_allergenes_declarer_for_actor(etab, role, acteur, id, lignes).await;
        assert!(matches!(r, Err(EntDbError::Refus(RefusMetier::Invalide, _))), "{motif} : {r:?}");
    }
    // Réservé à la gestion de la restauration.
    for r in [Role::Parent, Role::Eleve, Role::Prof] {
        let refus = ent
            .menu_allergenes_declarer_for_actor(etab, r.as_str(), cast.parent_lea.user_id, id, vec![saisie("plat", &[], &[])])
            .await;
        assert!(matches!(refus, Err(EntDbError::Forbidden)), "{} ne déclare pas", r.as_str());
    }
    // Menu inconnu.
    let r = ent.menu_allergenes_declarer_for_actor(etab, role, acteur, Uuid::new_v4(), vec![saisie("plat", &[], &[])]).await;
    assert!(r.is_err());
    // Période et lecteur.
    let trop = ent.menus_allergenes_for_actor(etab, role, j, j + chrono::Duration::days(200)).await;
    assert!(matches!(trop, Err(EntDbError::Refus(RefusMetier::Invalide, _))));
    let inverse = ent.menus_allergenes_for_actor(etab, role, j, j - chrono::Duration::days(1)).await;
    assert!(inverse.is_err());
}

#[tokio::test]
async fn changer_le_texte_d_une_ligne_efface_sa_declaration() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let acteur = cast.administratif.user_id;
    let role = Role::Administratif.as_str();
    let j = NaiveDate::from_ymd_opt(2034, 3, 9).unwrap();
    let id = menu(&ent, etab, acteur, j, "Salade", "Poisson pané", true).await;
    ent.menu_allergenes_declarer_for_actor(
        etab, role, acteur, id,
        vec![saisie("entree", &[], &[]), saisie("plat", &["poissons", "gluten"], &[])],
    )
    .await
    .unwrap();

    // Même texte (republication) : les déclarations restent.
    menu(&ent, etab, acteur, j, "Salade", "Poisson pané", true).await;
    let v = ent.menus_allergenes_for_actor(etab, Role::Parent.as_str(), j, j).await.unwrap();
    assert!(v[0].lignes.iter().all(|l| l.declare));

    // Le plat change : sa déclaration disparaît (jamais d'allergènes périmés sous un autre plat), l'entrée reste.
    menu(&ent, etab, acteur, j, "Salade", "Steak haché", true).await;
    let v = ent.menus_allergenes_for_actor(etab, Role::Parent.as_str(), j, j).await.unwrap();
    let entree = v[0].lignes.iter().find(|l| l.ligne == "entree").unwrap();
    let plat = v[0].lignes.iter().find(|l| l.ligne == "plat").unwrap();
    assert!(entree.declare, "l'entrée n'a pas changé");
    assert!(!plat.declare && plat.presents.is_empty(), "le plat a changé : non renseigné");
}

#[tokio::test]
async fn la_base_refuse_un_allergene_hors_des_14_et_l_isolation_joue() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let acteur = cast.administratif.user_id;
    let j = NaiveDate::from_ymd_opt(2034, 3, 10).unwrap();
    let id = menu(&ent, etab, acteur, j, "", "Quiche", true).await;
    let r = sqlx::query(
        "INSERT INTO ent_menu_cantine_allergenes (etablissement_id, menu_id, ligne, presents, declare_par)
         VALUES ($1, $2, 'plat', ARRAY['arachide'], $3)",
    )
    .bind(etab)
    .bind(id)
    .bind(acteur)
    .execute(ent.pool_verif())
    .await;
    assert!(r.is_err(), "CHECK : seuls les 14 codes");
    // Clé composite : un menu d'un autre établissement ne se référence pas.
    let r = sqlx::query(
        "INSERT INTO ent_menu_cantine_allergenes (etablissement_id, menu_id, ligne, declare_par)
         VALUES ($1, $2, 'plat', $3)",
    )
    .bind(Uuid::new_v4())
    .bind(id)
    .bind(acteur)
    .execute(ent.pool_verif())
    .await;
    assert!(r.is_err(), "FK composite");
    assert_eq!(ALLERGENES.len(), 14);
}
