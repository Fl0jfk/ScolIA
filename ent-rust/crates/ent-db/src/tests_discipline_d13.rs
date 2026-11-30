//! Socle 13, lot D13 : sanctions prononcées hors ScolIA et reprise de l'ancienne génération, éprouvées contre
//! PostgreSQL (labo).
//!
//! La direction seule enregistre une sanction prononcée hors ScolIA ; la compétence, la durée et l'échéance
//! d'effacement sont contrôlées ; aucun courrier ne part. La reprise est idempotente, ne modifie aucune ancienne
//! ligne, ne reprend aucune sanction sans catégorie, ne ressuscite aucune sanction effacée et signale tout ce que la
//! direction doit trancher. Chaque test travaille dans un **établissement supplémentaire**.

use super::*;
use crate::discipline_d13::EnregistrerSanction;
use chrono::{Duration, NaiveDate};
use ent_discipline::{AutoriteExterne, CategorieSanction, Sursis};
use uuid::Uuid;

async fn labo() -> Option<PgEnt> {
    let url = crate::url_guard::url_labo_ou_echec()?;
    let (ent, _) = crate::tests_rls_stricte::labo_selon_mode(&url, |e| {
        e.install_brain_p0();
    })
    .await;
    Some(ent)
}

fn refuse<T: std::fmt::Debug>(r: Result<T, EntDbError>) -> bool {
    matches!(r, Err(EntDbError::Refus(_, _)))
}

fn interdit<T: std::fmt::Debug>(r: Result<T, EntDbError>) -> bool {
    matches!(r, Err(EntDbError::Forbidden) | Err(EntDbError::Refus(RefusMetier::Interdit, _)))
}

async fn compter(ent: &PgEnt, sql: &str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql).bind(id).fetch_one(ent.pool_verif()).await.unwrap()
}

async fn nouveau(ent: &PgEnt, table: &str, id: Uuid) -> Uuid {
    sqlx::query_scalar::<_, Option<Uuid>>("SELECT nouvel_id FROM ent_dis_reprise_correspondance
                                           WHERE ancienne_table = $1 AND ancien_id = $2")
        .bind(table).bind(id).fetch_one(ent.pool_verif()).await.unwrap().unwrap()
}

fn enregistrer(eleve: Uuid, categorie: CategorieSanction, autorite: AutoriteExterne, decision_le: NaiveDate)
    -> EnregistrerSanction {
    EnregistrerSanction {
        eleve_id: eleve, categorie, autorite, decision_le, service: None, duree_jours: None, debut: None, heures: None,
        sursis: Sursis::Aucun, sursis_jours: None,
    }
}

#[tokio::test]
async fn d13_sanction_prononcee_hors_scolia() {
    let Some(ent) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let cast = crate::tests_rls_stricte::seed_supplementaire(&ent).await;
    let etab = cast.etablissement_id;
    let lea = cast.eleve_lea_id;
    let dir = (cast.direction.user_id, "direction");
    let admin = (cast.admin.user_id, "admin");
    let cpe = (cast.cpe.user_id, "cpe");
    let jour = ent.aujourdhui_etablissement(etab).await.unwrap();
    let blame = enregistrer(lea, CategorieSanction::Blame, AutoriteExterne::Chef, jour - Duration::days(60));

    assert!(interdit(ent.discipline_enregistrer_sanction_for_actor(etab, cpe.0, cpe.1, blame.clone()).await));
    assert!(ent.discipline_enregistrer_sanction_for_actor(etab, admin.0, admin.1, blame.clone()).await.is_err(),
            "profil direction");
    assert!(refuse(ent.discipline_enregistrer_sanction_for_actor(etab, dir.0, dir.1, enregistrer(lea,
        CategorieSanction::Avertissement, AutoriteExterne::Chef, jour - Duration::days(400))).await), "déjà effacée");
    assert!(refuse(ent.discipline_enregistrer_sanction_for_actor(etab, dir.0, dir.1, enregistrer(lea,
        CategorieSanction::Blame, AutoriteExterne::Chef, jour + Duration::days(1))).await), "jamais future");
    assert!(refuse(ent.discipline_enregistrer_sanction_for_actor(etab, dir.0, dir.1, enregistrer(lea,
        CategorieSanction::ExclusionDefinitive, AutoriteExterne::Chef, jour - Duration::days(5))).await),
        "le chef seul ne prononce pas l'exclusion définitive");

    let s = ent.discipline_enregistrer_sanction_for_actor(etab, dir.0, dir.1, blame).await.expect("blâme");
    assert!(s.numero.starts_with("SAN-") && s.efface_prevu_le.is_some_and(|e| e > jour));
    let (instance, autorite, motivation, etat): (String, Option<String>, Option<String>, String) = sqlx::query_as(
        "SELECT prononcee_par_instance, autorite_externe, motivation, etat FROM ent_dis_sanction WHERE id = $1")
        .bind(s.sanction_id).fetch_one(ent.pool_verif()).await.unwrap();
    assert_eq!((instance.as_str(), autorite.as_deref(), motivation, etat.as_str()),
               ("hors_scolia", Some("chef"), None, "notifiee"));
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_dis_procedure WHERE id = $1 AND instance = 'hors_scolia'
                              AND etat = 'notifiee'", s.procedure_id).await, 1);
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_dis_piece_emise WHERE procedure_id = $1", s.procedure_id).await,
               0, "aucun courrier");
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_metier_event WHERE aggregate_id = $1
                              AND type = 'discipline.sanction_enregistree'", s.sanction_id).await, 1);
    assert!(sqlx::query("UPDATE ent_dis_sanction SET autorite_externe = 'conseil' WHERE id = $1").bind(s.sanction_id)
        .execute(ent.pool_verif()).await.is_err(), "autorité figée");

    // Le conseil prononce l'exclusion définitive (effacée au terme de la scolarité) ; une exclusion temporaire a sa
    // durée et son début.
    let d = ent.discipline_enregistrer_sanction_for_actor(etab, dir.0, dir.1, enregistrer(lea,
        CategorieSanction::ExclusionDefinitive, AutoriteExterne::Conseil, jour - Duration::days(5))).await.unwrap();
    assert_eq!(d.efface_prevu_le, None);
    let mut excl = enregistrer(lea, CategorieSanction::ExclusionEtablissement, AutoriteExterne::Chef,
                               jour - Duration::days(10));
    assert!(refuse(ent.discipline_enregistrer_sanction_for_actor(etab, dir.0, dir.1, excl.clone()).await), "durée");
    excl.duree_jours = Some(2);
    excl.debut = Some(jour - Duration::days(10));
    let e = ent.discipline_enregistrer_sanction_for_actor(etab, dir.0, dir.1, excl).await.unwrap();
    let fin: Option<NaiveDate> = sqlx::query_scalar("SELECT fin FROM ent_dis_sanction WHERE id = $1")
        .bind(e.sanction_id).fetch_one(ent.pool_verif()).await.unwrap();
    assert!(fin.is_some_and(|f| f >= jour - Duration::days(10)));
}

#[tokio::test]
async fn d13_reprise_idempotente_et_requalification() {
    let Some(ent) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let cast = crate::tests_rls_stricte::seed_supplementaire(&ent).await;
    let etab = cast.etablissement_id;
    let (lea, tom) = (cast.eleve_lea_id, cast.eleve_tom_id);
    let dir = (cast.direction.user_id, "direction");
    let admin = (cast.admin.user_id, "admin");
    let cpe = (cast.cpe.user_id, "cpe");
    let jour = ent.aujourdhui_etablissement(etab).await.unwrap();
    let pv = ent.pool_verif();
    let j30 = jour - Duration::days(30);

    // L'ancienne génération : un incident, deux punitions, quatre sanctions, trois procédures.
    let t_inc = Uuid::new_v4();
    sqlx::query("INSERT INTO ent_incident_type (id, etablissement_id, code, libelle, actif, created_at)
                 VALUES ($1, $2, 'bagarre_d13', 'Bagarre', true, now())")
        .bind(t_inc).bind(etab).execute(pv).await.unwrap();
    let inc = Uuid::new_v4();
    sqlx::query("INSERT INTO ent_incident (id, etablissement_id, eleve_id, type_id, jour, description, created_by_user_id,
                                           created_at, fait_constate)
                 VALUES ($1, $2, $3, $4, $5, 'Bousculade dans le couloir.', $6, now(), false)")
        .bind(inc).bind(etab).bind(tom).bind(t_inc).bind(j30).bind(cast.cpe.user_id).execute(pv).await.unwrap();
    let t_pun = Uuid::new_v4();
    sqlx::query("INSERT INTO ent_punition_type (id, etablissement_id, code, libelle, actif, created_at)
                 VALUES ($1, $2, 'devoir_d13', 'Devoir', true, now())")
        .bind(t_pun).bind(etab).execute(pv).await.unwrap();
    let (p1, p2) = (Uuid::new_v4(), Uuid::new_v4());
    for (id, statut, annulee) in [(p1, "effectuee", false), (p2, "annulee", true)] {
        sqlx::query("INSERT INTO ent_punition (id, etablissement_id, eleve_id, type_id, jour, motif, incident_id, statut,
                                               donnee_par_user_id, effectuee_at, annulee_par_user_id, annulee_at,
                                               created_at)
                     VALUES ($1, $2, $3, $4, $5, 'A bousculé un camarade.', $6, $7, $8,
                             CASE WHEN $7 = 'effectuee' THEN now() END, CASE WHEN $9 THEN $8 END,
                             CASE WHEN $9 THEN now() END, now())")
            .bind(id).bind(etab).bind(tom).bind(t_pun).bind(j30).bind(inc).bind(statut).bind(cast.prof.user_id)
            .bind(annulee).execute(pv).await.unwrap();
    }
    let mut types = std::collections::HashMap::new();
    for cat in ["blame", "autre", "exclusion_temporaire_classe"] {
        let t = Uuid::new_v4();
        sqlx::query("INSERT INTO ent_sanction_type (id, etablissement_id, code, libelle, actif, created_at, categorie)
                     VALUES ($1, $2, $3, $3, true, now(), $4)")
            .bind(t).bind(etab).bind(format!("{cat}_d13")).bind(cat).execute(pv).await.unwrap();
        types.insert(cat, t);
    }
    let (s_blame, s_autre, s_excl, s_effacee) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    for (id, cat, effacee, incident) in [(s_blame, "blame", false, Some(inc)), (s_autre, "autre", false, None),
                                         (s_excl, "exclusion_temporaire_classe", false, None),
                                         (s_effacee, "blame", true, None)] {
        sqlx::query("INSERT INTO ent_sanction (id, etablissement_id, eleve_id, type_id, incident_id, jour, statut,
                                               created_by_user_id, created_at, effacee_at, effacee_motif)
                     VALUES ($1, $2, $3, $4, $5, $6, 'active', $7, now(), CASE WHEN $8 THEN now() END,
                             CASE WHEN $8 THEN 'ancienne règle' END)")
            .bind(id).bind(etab).bind(tom).bind(types[cat]).bind(incident).bind(j30).bind(cast.direction.user_id)
            .bind(effacee).execute(pv).await.unwrap();
    }
    let (pr_liee, pr_ouverte, pr_close) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    for (id, statut, sanction) in [(pr_liee, "close", Some(s_blame)), (pr_ouverte, "engagee", None),
                                   (pr_close, "close", None)] {
        sqlx::query("INSERT INTO ent_procedure_disciplinaire (id, etablissement_id, eleve_id, instance, statut, faits,
                                                              engagee_le, engagee_par_user_id, delai_convocation_jours,
                                                              sanction_id, created_at)
                     VALUES ($1, $2, $3, 'chef_etablissement', $4, 'Faits anciens.', $5, $6, 5, $7, now())")
            .bind(id).bind(etab).bind(tom).bind(statut).bind(j30).bind(cast.direction.user_id).bind(sanction)
            .execute(pv).await.unwrap();
    }
    // Contre-revue D13 (E1) : un avertissement de plus d'un an, jamais effacé par l'ancienne génération, est effacé
    // en droit ; ni lui ni sa procédure ne sont repris vivants.
    let (s_vieux, pr_vieille, t_avert) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let j400 = jour - Duration::days(400);
    sqlx::query("INSERT INTO ent_sanction_type (id, etablissement_id, code, libelle, actif, created_at, categorie)
                 VALUES ($1, $2, 'avertissement_d13', 'avertissement_d13', true, now(), 'avertissement')")
        .bind(t_avert).bind(etab).execute(pv).await.unwrap();
    sqlx::query("INSERT INTO ent_sanction (id, etablissement_id, eleve_id, type_id, jour, statut, created_by_user_id,
                                           created_at)
                 VALUES ($1, $2, $3, $4, $5, 'active', $6, now())")
        .bind(s_vieux).bind(etab).bind(tom).bind(t_avert).bind(j400).bind(cast.direction.user_id)
        .execute(pv).await.unwrap();
    sqlx::query("INSERT INTO ent_procedure_disciplinaire (id, etablissement_id, eleve_id, instance, statut, faits,
                                                          engagee_le, engagee_par_user_id, delai_convocation_jours,
                                                          sanction_id, created_at)
                 VALUES ($1, $2, $3, 'chef_etablissement', 'close', 'Faits anciens.', $4, $5, 5, $6, now())")
        .bind(pr_vieille).bind(etab).bind(tom).bind(j400).bind(cast.direction.user_id).bind(s_vieux)
        .execute(pv).await.unwrap();
    let anciennes = compter(&ent, "SELECT count(*) FROM ent_sanction WHERE etablissement_id = $1 AND statut = 'active'",
                            etab).await;

    // Reprise : administration ou direction ; idempotente.
    assert!(interdit(ent.discipline_reprendre_for_actor(etab, cpe.0, cpe.1).await));
    // L'établissement du labo peut porter d'autres lignes anciennes (autres tests) : on attend toutes celles non reprises.
    let mut attendues = 0;
    for t in ent_discipline::reprise::bornes::TABLES {
        attendues += compter(&ent, &format!("SELECT count(*) FROM {t} x WHERE x.etablissement_id = $1
                                 AND NOT EXISTS (SELECT 1 FROM ent_dis_reprise_correspondance c
                                                 WHERE c.etablissement_id = x.etablissement_id
                                                   AND c.ancienne_table = '{t}' AND c.ancien_id = x.id)"), etab).await;
    }
    assert!(attendues >= 10);
    let r = ent.discipline_reprendre_for_actor(etab, admin.0, admin.1).await.expect("reprise");
    assert_eq!(r.nouvelles, attendues);
    let r2 = ent.discipline_reprendre_for_actor(etab, dir.0, dir.1).await.unwrap();
    assert_eq!(r2.nouvelles, 0, "idempotente");
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_sanction WHERE etablissement_id = $1 AND statut = 'active'",
                       etab).await, anciennes, "anciennes lignes intactes");
    let raison = |id: Uuid| r.signalees.iter().find(|l| l.ancien_id == id).and_then(|l| l.raison.clone());
    assert_eq!(raison(s_autre).as_deref(), Some("categorie_autre"));
    assert_eq!(raison(s_excl).as_deref(), Some("duree_manquante"));
    assert_eq!(raison(pr_ouverte).as_deref(), Some("procedure_ouverte"));
    assert_eq!(raison(s_effacee).as_deref(), Some("effacee_avant_echeance"));
    assert_eq!(raison(pr_close).as_deref(), Some("procedure_sans_sanction"));
    assert!(raison(s_blame).is_none());
    // E1 : l'avertissement effaçable n'est pas repris (aucune nouvelle sanction), sa procédure non plus.
    assert_eq!(raison(s_vieux).as_deref(), Some("deja_effacable"));
    assert_eq!(raison(pr_vieille).as_deref(), Some("deja_effacable"));
    for id in [s_vieux, pr_vieille] {
        let (statut, nouvel): (String, Option<Uuid>) = sqlx::query_as(
            "SELECT statut, nouvel_id FROM ent_dis_reprise_correspondance WHERE etablissement_id = $1 AND ancien_id = $2")
            .bind(etab).bind(id).fetch_one(pv).await.unwrap();
        assert_eq!((statut.as_str(), nouvel), ("ignoree", None), "effacée en droit : non reprise");
    }

    // L'incident est clos, l'élève auteur présumé ; les punitions gardent l'ancien motif en interne.
    let n_inc = nouveau(&ent, "ent_incident", inc).await;
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_dis_incident WHERE id = $1 AND etat = 'clos'", n_inc).await, 1);
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_dis_implique WHERE incident_id = $1 AND role = 'auteur_presume'",
                       n_inc).await, 1);
    let (famille, interne, etat, lien): (String, Option<String>, String, Option<Uuid>) = sqlx::query_as(
        "SELECT motif_famille, motif_interne, etat, incident_id FROM ent_dis_punition WHERE id = $1")
        .bind(nouveau(&ent, "ent_punition", p1).await).fetch_one(pv).await.unwrap();
    assert_eq!((famille.as_str(), interne.as_deref(), etat.as_str(), lien),
               (ent_discipline::reprise::MOTIF_FAMILLE_REPRIS, Some("A bousculé un camarade."), "effectuee", Some(n_inc)));
    let etat2: String = sqlx::query_scalar("SELECT etat FROM ent_dis_punition WHERE id = $1")
        .bind(nouveau(&ent, "ent_punition", p2).await).fetch_one(pv).await.unwrap();
    assert_eq!(etat2, "annulee");

    // Sanctions : le blâme est repris hors ScolIA et lié à l'incident ; la sanction effacée reste effacée ; la
    // procédure ancienne pointe sa sanction.
    let n_blame = nouveau(&ent, "ent_sanction", s_blame).await;
    let (instance, etat): (String, String) = sqlx::query_as(
        "SELECT prononcee_par_instance, etat FROM ent_dis_sanction WHERE id = $1").bind(n_blame).fetch_one(pv).await.unwrap();
    assert_eq!((instance.as_str(), etat.as_str()), ("hors_scolia", "notifiee"));
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_dis_procedure_incident pi JOIN ent_dis_sanction s
                                ON s.procedure_id = pi.procedure_id WHERE s.id = $1", n_blame).await, 1);
    let etat_eff: String = sqlx::query_scalar("SELECT etat FROM ent_dis_sanction WHERE id = $1")
        .bind(nouveau(&ent, "ent_sanction", s_effacee).await).fetch_one(pv).await.unwrap();
    assert_eq!(etat_eff, "effacee", "on ne ressuscite pas une sanction effacée");
    assert_eq!(nouveau(&ent, "ent_procedure_disciplinaire", pr_liee).await, n_blame);

    // Requalification par la direction, une fois ; classement d'une ligne de la file.
    let blame = enregistrer(lea, CategorieSanction::Blame, AutoriteExterne::Chef, jour);
    assert!(ent.discipline_requalifier_sanction_for_actor(etab, admin.0, admin.1, s_autre, blame.clone()).await.is_err(),
            "profil direction");
    let q = ent.discipline_requalifier_sanction_for_actor(etab, dir.0, dir.1, s_autre, blame.clone()).await.unwrap();
    let (eleve, decision): (Uuid, NaiveDate) = sqlx::query_as(
        "SELECT eleve_id, decision_le FROM ent_dis_sanction WHERE id = $1").bind(q.sanction_id).fetch_one(pv).await.unwrap();
    assert_eq!((eleve, decision), (tom, j30), "l'élève et la date de l'ancienne sanction");
    assert!(refuse(ent.discipline_requalifier_sanction_for_actor(etab, dir.0, dir.1, s_autre, blame).await));
    ent.discipline_classer_reprise_for_actor(etab, dir.0, dir.1, "ent_procedure_disciplinaire", pr_ouverte).await.unwrap();
    assert!(refuse(ent.discipline_classer_reprise_for_actor(etab, dir.0, dir.1, "ent_procedure_disciplinaire",
                                                            pr_ouverte).await));
    let rap = ent.discipline_reprise_rapport_for_actor(etab, dir.0, dir.1).await.unwrap();
    assert!(rap.signalees.iter().all(|l| l.ancien_id != s_autre && l.ancien_id != pr_ouverte));
    assert!(rap.signalees.iter().any(|l| l.ancien_id == s_excl), "la durée manque toujours");
    assert!(sqlx::query("DELETE FROM ent_dis_reprise_correspondance WHERE ancien_id = $1").bind(inc)
        .execute(pv).await.is_err(), "la correspondance ne se supprime pas");
}
