//! Socle 14, lot AC4a « alerte de mise en sûreté et appel d'urgence » : règles testées contre la base locale (feature
//! `labo`) ; sans `ENT_DATABASE_URL`, scénarios ignorés en local (échec explicite en CI). Aucun test ne dépend de
//! l'heure réelle. Les scénarios tournent sur un second établissement du semis (une alerte ouverte ne doit jamais
//! croiser les tests du portail, qui lisent l'alerte de l'établissement principal).
//!
//! | Règle | Test |
//! |---|---|
//! | R-AC9 une alerte à la fois, consigne fixée par le serveur, port du portail | `cycle_alerte_et_port_portail` |
//! | R-AC10 levée unique, aucune suppression | `cycle_alerte_et_port_portail`, `gardes_sql` |
//! | R-AC11 appel d'urgence, dernier appel fait foi, élèves de l'établissement | `appels_urgence` |
//! | R-AC12 droits, journal, situation | `droits_et_situation` |
//! | R-AC13 événements sans nom ni identifiant d'élève | `cycle_alerte_et_port_portail`, `appels_urgence` |

use super::*;
use crate::portail_modes::PortAlerte;
use crate::tests_agenda_ag0::labo;
use chrono::{DateTime, TimeZone, Utc};
use ent_types::accueil::VisiteSaisieDto;
use ent_types::accueil_alerte::*;
use uuid::Uuid;

fn t(h: u32, m: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 10, h, m, 0).unwrap()
}

const DIR: &str = "direction";
const PROF: &str = "prof";

fn decl(type_alerte: &str, exercice: bool) -> AlerteDeclenchementDto {
    AlerteDeclenchementDto { type_alerte: type_alerte.into(), exercice, precision: None }
}

fn appel(lieu: &str, presents: i16, manquants: Vec<Uuid>, besoin: &str) -> AppelUrgenceSaisieDto {
    AppelUrgenceSaisieDto {
        lieu: lieu.into(),
        nb_presents: presents,
        nb_manquants: i16::try_from(manquants.len()).unwrap(),
        manquants,
        nb_blesses: 0,
        besoin: besoin.into(),
    }
}

async fn evenements(ent: &PgEnt, etab: Uuid, type_event: &str) -> Vec<serde_json::Value> {
    sqlx::query_scalar::<_, serde_json::Value>(
        "SELECT payload FROM ent_metier_event WHERE etablissement_id = $1 AND type = $2 ORDER BY created_at, id",
    )
    .bind(etab)
    .bind(type_event)
    .fetch_all(ent.pool_verif())
    .await
    .unwrap()
}

/// Ferme toute alerte laissée ouverte par un essai précédent (la base de test est réutilisée).
async fn lever_restes(ent: &PgEnt, etab: Uuid, dir: Uuid) {
    let _ = ent.lever_alerte_a(etab, dir, DIR, &AlerteLeveeDto::default(), t(23, 59)).await;
}

#[tokio::test]
async fn cycle_alerte_et_port_portail() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let cast = ent.seed_labo_cast().await.unwrap_or(cast);
    let (etab, dir) = (cast.etablissement_id, cast.direction.user_id);
    lever_restes(&ent, etab, dir).await;
    assert!(ent.alerte_en_cours(etab).await.unwrap().is_none());
    // Type inconnu, précision trop longue : refusés.
    assert!(matches!(
        ent.declencher_alerte_a(etab, dir, DIR, &decl("incendie", false), t(9, 0)).await,
        Err(EntDbError::Refus(RefusMetier::Invalide, _))
    ));
    let mut long = decl("confinement", false);
    long.precision = Some("x".repeat(201));
    assert!(matches!(
        ent.declencher_alerte_a(etab, dir, DIR, &long, t(9, 0)).await,
        Err(EntDbError::Refus(RefusMetier::Invalide, _))
    ));
    // Déclenchement réel : la consigne vient du serveur, la précision s'y ajoute.
    let mut b = decl("confinement", false);
    b.precision = Some("Zone nord seulement".into());
    let a = ent.declencher_alerte_a(etab, dir, DIR, &b, t(9, 0)).await.unwrap();
    assert!(a.consigne.starts_with("Mise en sûreté") && !a.exercice && a.levee_le.is_none());
    let port = ent.alerte_en_cours(etab).await.unwrap().expect("alerte en cours");
    assert!(port.consigne.starts_with("Mise en sûreté") && port.consigne.ends_with("Zone nord seulement"));
    // Une seule alerte ouverte à la fois.
    assert!(matches!(
        ent.declencher_alerte_a(etab, dir, DIR, &decl("evacuation", true), t(9, 1)).await,
        Err(EntDbError::Refus(RefusMetier::Conflit, _))
    ));
    // Événement : codes seulement.
    let ev = evenements(&ent, etab, "accueil.alerte_declenchee").await;
    let dernier = ev.last().unwrap();
    assert_eq!(dernier["type"], "confinement");
    assert_eq!(dernier["exercice"], false);
    assert!(!dernier.to_string().contains("Zone nord"), "{dernier}");
    // Levée : avant le déclenchement refusée ; une fois ; bilan conservé.
    assert!(matches!(
        ent.lever_alerte_a(etab, dir, DIR, &AlerteLeveeDto::default(), t(8, 0)).await,
        Err(EntDbError::Refus(RefusMetier::Invalide, _))
    ));
    let levee = ent
        .lever_alerte_a(etab, dir, DIR, &AlerteLeveeDto { bilan: Some("Rassemblement en 4 minutes".into()) }, t(9, 20))
        .await
        .unwrap();
    assert_eq!((levee.levee_par, levee.bilan.as_deref()), (Some(dir), Some("Rassemblement en 4 minutes")));
    let lev = evenements(&ent, etab, "accueil.alerte_levee").await;
    assert_eq!(lev.last().unwrap()["duree_minutes"], 20);
    assert!(ent.alerte_en_cours(etab).await.unwrap().is_none());
    assert!(matches!(
        ent.lever_alerte_a(etab, dir, DIR, &AlerteLeveeDto::default(), t(9, 30)).await,
        Err(EntDbError::Refus(RefusMetier::Conflit, _))
    ));
    // Exercice : consigne marquée EXERCICE, visible du portail ; l'historique garde les deux.
    ent.declencher_alerte_a(etab, dir, DIR, &decl("evacuation", true), t(10, 0)).await.unwrap();
    assert!(ent.alerte_en_cours(etab).await.unwrap().unwrap().consigne.starts_with("EXERCICE. Évacuation"));
    ent.lever_alerte_a(etab, dir, DIR, &AlerteLeveeDto::default(), t(10, 5)).await.unwrap();
    let h = ent.lister_alertes_a(etab, dir, DIR).await.unwrap();
    assert!(h.len() >= 2 && h[0].exercice && h[0].levee_le.is_some());
}

#[tokio::test]
async fn appels_urgence() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let cast = ent.seed_labo_cast().await.unwrap_or(cast);
    let (etab, dir, prof) = (cast.etablissement_id, cast.direction.user_id, cast.prof.user_id);
    lever_restes(&ent, etab, dir).await;
    // Sans alerte, aucun appel.
    assert!(matches!(
        ent.signaler_appel_urgence_a(etab, prof, PROF, &appel("Salle 12", 25, vec![], "rien"), t(9, 0)).await,
        Err(EntDbError::Refus(RefusMetier::Conflit, _))
    ));
    assert!(ent.mon_appel_urgence_a(etab, prof, PROF).await.unwrap().is_none());
    ent.declencher_alerte_a(etab, dir, DIR, &decl("intrusion", false), t(9, 0)).await.unwrap();
    let vu = ent.mon_appel_urgence_a(etab, prof, PROF).await.unwrap().unwrap();
    assert!(vu.mon_appel.is_none() && vu.alerte.consigne.starts_with("Alerte intrusion"));
    // Refus : lieu vide, effectif négatif, besoin inconnu, doublon, plus d'identifiés que d'annoncés, élève inconnu.
    let eleve = cast.eleve_lea_id;
    let mauvais = [
        appel(" ", 5, vec![], "rien"),
        appel("Salle 12", -1, vec![], "rien"),
        appel("Salle 12", 5, vec![], "panique"),
        appel("Salle 12", 5, vec![eleve, eleve], "rien"),
        appel("Salle 12", 5, vec![Uuid::new_v4()], "rien"),
    ];
    for m in &mauvais {
        assert!(
            matches!(
                ent.signaler_appel_urgence_a(etab, prof, PROF, m, t(9, 2)).await,
                Err(EntDbError::Refus(RefusMetier::Invalide, _))
            ),
            "{m:?}"
        );
    }
    let mut trop = appel("Salle 12", 5, vec![eleve], "rien");
    trop.nb_manquants = 0;
    assert!(matches!(
        ent.signaler_appel_urgence_a(etab, prof, PROF, &trop, t(9, 2)).await,
        Err(EntDbError::Refus(RefusMetier::Invalide, _))
    ));
    // Premier appel, puis correction du même adulte : la situation ne compte que le dernier.
    ent.signaler_appel_urgence_a(etab, prof, PROF, &appel("Salle 12", 24, vec![eleve], "aide"), t(9, 3))
        .await
        .unwrap();
    let mon = ent.mon_appel_urgence_a(etab, prof, PROF).await.unwrap().unwrap().mon_appel.unwrap();
    assert_eq!((mon.nb_presents, mon.manquants.clone()), (24, vec![eleve]));
    ent.signaler_appel_urgence_a(etab, prof, PROF, &appel("Salle 12", 25, vec![], "rien"), t(9, 6))
        .await
        .unwrap();
    ent.signaler_appel_urgence_a(etab, cast.cpe.user_id, "cpe", &appel("Cour", 10, vec![], "secours"), t(9, 7))
        .await
        .unwrap();
    let s = ent.situation_alerte_a(etab, dir, DIR, t(9, 8)).await.unwrap().unwrap();
    assert_eq!(s.appels.len(), 2, "un appel par adulte");
    assert_eq!(s.appels[0].besoin, "secours", "les demandes de secours d'abord");
    assert_eq!(
        (s.totaux.adultes_ayant_signale, s.totaux.presents, s.totaux.manquants, s.totaux.besoin_secours),
        (2, 35, 0, 1)
    );
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ent_accueil_alerte_appel WHERE etablissement_id = $1 AND alerte_id = $2 AND user_id = $3",
    )
    .bind(etab)
    .bind(s.alerte.id)
    .bind(prof)
    .fetch_one(ent.pool_verif())
    .await
    .unwrap();
    assert_eq!(n, 2, "l'ancien appel est conservé (ajout seul)");
    // Événements : effectifs et besoin, jamais un lieu ni un identifiant d'élève.
    let ev = evenements(&ent, etab, "accueil.alerte_appel").await;
    let texte = format!("{ev:?}");
    assert!(!texte.contains("Salle 12") && !texte.contains(&eleve.to_string()), "{texte}");
    ent.lever_alerte_a(etab, dir, DIR, &AlerteLeveeDto::default(), t(9, 30)).await.unwrap();
    let lev = evenements(&ent, etab, "accueil.alerte_levee").await;
    assert_eq!(lev.last().unwrap()["adultes_ayant_signale"], 2);
}

#[tokio::test]
async fn droits_et_situation() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let cast = ent.seed_labo_cast().await.unwrap_or(cast);
    let (etab, dir, prof) = (cast.etablissement_id, cast.direction.user_id, cast.prof.user_id);
    let parent = cast.parent_lea.user_id;
    lever_restes(&ent, etab, dir).await;
    // Un professeur ne déclenche ni ne lève ni ne suit la situation ; un parent ne signale rien.
    assert!(matches!(
        ent.declencher_alerte_a(etab, prof, PROF, &decl("confinement", false), t(9, 0)).await,
        Err(EntDbError::Forbidden)
    ));
    assert!(matches!(ent.situation_alerte_a(etab, prof, PROF, t(9, 0)).await, Err(EntDbError::Forbidden)));
    assert!(matches!(ent.lister_alertes_a(etab, parent, "parent").await, Err(EntDbError::Forbidden)));
    assert!(matches!(
        ent.signaler_appel_urgence_a(etab, parent, "parent", &appel("Maison", 1, vec![], "rien"), t(9, 0)).await,
        Err(EntDbError::Forbidden)
    ));
    assert!(matches!(ent.mon_appel_urgence_a(etab, parent, "parent").await, Err(EntDbError::Forbidden)));
    // Sans alerte : situation vide.
    assert!(ent.situation_alerte_a(etab, dir, DIR, t(9, 0)).await.unwrap().is_none());
    // Visiteurs sur site : comptés avec leurs accompagnants (R-AC6) et listés pour qui tient le registre.
    let acc = cast.administratif.user_id;
    ent.enregistrer_visite_a(
        etab,
        acc,
        "administratif",
        &VisiteSaisieDto {
            nom: "Alerte".into(),
            prenom: "Visiteur".into(),
            organisme: None,
            motif: "livraison".into(),
            visite_user_id: None,
            service_visite: Some("Intendance".into()),
            badge_numero: None,
            piece_verifiee: false,
            nb_accompagnants: 2,
        },
        t(8, 30),
    )
    .await
    .unwrap();
    ent.declencher_alerte_a(etab, acc, "administratif", &decl("evacuation", true), t(9, 0)).await.unwrap();
    let avant: i64 = sqlx::query_scalar("SELECT count(*) FROM ent_accueil_lecture WHERE etablissement_id = $1 AND objet = 'alerte'")
        .bind(etab)
        .fetch_one(ent.pool_verif())
        .await
        .unwrap();
    let s = ent.situation_alerte_a(etab, acc, "administratif", t(9, 5)).await.unwrap().unwrap();
    assert!(s.visiteurs_personnes >= 3, "visiteur et deux accompagnants : {}", s.visiteurs_personnes);
    assert!(s.visiteurs.iter().any(|v| v.nom.as_deref() == Some("Alerte")));
    let apres: i64 = sqlx::query_scalar("SELECT count(*) FROM ent_accueil_lecture WHERE etablissement_id = $1 AND objet = 'alerte'")
        .bind(etab)
        .fetch_one(ent.pool_verif())
        .await
        .unwrap();
    assert_eq!(apres, avant + 1, "la lecture de la situation est journalisée");
    ent.lever_alerte_a(etab, dir, DIR, &AlerteLeveeDto::default(), t(9, 10)).await.unwrap();
}

#[tokio::test]
async fn gardes_sql() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let cast = ent.seed_labo_cast().await.unwrap_or(cast);
    let (etab, dir) = (cast.etablissement_id, cast.direction.user_id);
    lever_restes(&ent, etab, dir).await;
    let a = ent.declencher_alerte_a(etab, dir, DIR, &decl("confinement", true), t(11, 0)).await.unwrap();
    ent.signaler_appel_urgence_a(etab, dir, DIR, &appel("Bureau", 2, vec![], "rien"), t(11, 1)).await.unwrap();
    ent.lever_alerte_a(etab, dir, DIR, &AlerteLeveeDto::default(), t(11, 5)).await.unwrap();
    let pool = ent.pool_verif();
    for sql in [
        "DELETE FROM ent_accueil_alerte WHERE id = $1",
        "UPDATE ent_accueil_alerte SET bilan = 'réécrit' WHERE id = $1",
        "UPDATE ent_accueil_alerte SET type = 'evacuation' WHERE id = $1",
        "DELETE FROM ent_accueil_alerte_appel WHERE alerte_id = $1",
        "UPDATE ent_accueil_alerte_appel SET nb_presents = 99 WHERE alerte_id = $1",
    ] {
        assert!(sqlx::query(sql).bind(a.id).execute(pool).await.is_err(), "{sql}");
    }
    for table in ["ent_accueil_alerte", "ent_accueil_alerte_appel", "ent_accueil_alerte_manquant"] {
        assert!(sqlx::query(&format!("TRUNCATE {table} CASCADE")).execute(pool).await.is_err(), "{table}");
    }
}
