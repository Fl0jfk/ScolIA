//! Socle 30, lot CH1 : réglages de l'assistant, coupe-circuit et décision d'autorisation, contre la base locale
//! (feature `labo`). Sans `ENT_DATABASE_URL`, scénarios ignorés.

use crate::ia_reglages::ModifierLimitesIa;
use crate::service::{EntDbError, RefusMetier};
use crate::tests_evaluations::labo;
use chrono::Duration;
use ent_auth::Role;
use ent_ia::{Decision, Motif, Profil};

fn est_refus_droit<T: std::fmt::Debug>(r: &Result<T, EntDbError>) -> bool {
    matches!(r, Err(EntDbError::Forbidden))
}

#[tokio::test]
async fn l_assistant_est_inactif_par_defaut_et_ne_s_active_qu_apres_l_aipd() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let (adm, role_adm) = (cast.admin.user_id, Role::Admin.as_str());
    // Le labo survit aux exécutions : on repart d'un établissement sans réglage (relançable).
    for t in ["ent_ia_tache_ouverte", "ent_ia_reglage"] {
        sqlx::query(&format!("DELETE FROM {t} WHERE etablissement_id = $1"))
            .bind(etab)
            .execute(ent.pool())
            .await
            .expect("remise à zéro du labo");
    }

    // Défaut : inactif, tâches fermées, décision refusée.
    let v = ent.ia_reglage_lire(etab, adm, role_adm).await.expect("lecture");
    assert!(!v.actif);
    let d = ent
        .ia_autoriser(etab, cast.direction.user_id, Role::Direction.as_str(), "question.frequente", Profil::Personnel)
        .await
        .expect("décision");
    assert_eq!(d, Decision::Refusee(Motif::AssistantInactif));

    // Activer sans AIPD : refusé (409), et la base le refuserait aussi (CHECK).
    let r = ent.ia_activer(etab, adm, role_adm).await;
    assert!(matches!(r, Err(EntDbError::Refus(RefusMetier::Conflit, _))), "{r:?}");

    // AIPD : ni future ni revue hors de l'année.
    let jour = ent.aujourdhui_etablissement(etab).await.unwrap();
    assert!(ent.ia_aipd_attester(etab, adm, role_adm, jour + Duration::days(1), jour + Duration::days(300)).await.is_err());
    assert!(ent.ia_aipd_attester(etab, adm, role_adm, jour, jour).await.is_err());
    ent.ia_aipd_attester(etab, adm, role_adm, jour, jour + Duration::days(300)).await.expect("AIPD attestée");

    // Activation, puis tâche ouverte : la direction (tous les droits de la tâche ?) ou refus de droit pour le détail.
    let v = ent.ia_activer(etab, adm, role_adm).await.expect("activation");
    assert!(v.actif && v.coupe_le.is_none());
    ent.ia_tache_regler(etab, adm, role_adm, "question.frequente", "personnel", true).await.expect("ouverte");
    let d = ent
        .ia_autoriser(etab, cast.direction.user_id, Role::Direction.as_str(), "question.frequente", Profil::Personnel)
        .await
        .expect("décision direction");
    assert!(d.est_autorisee() || matches!(d, Decision::Refusee(Motif::DroitManquant(_))), "{d:?}");
    // Un professeur n'a pas tous les droits de la tâche : refus nommé, jamais une réponse partielle.
    let d = ent
        .ia_autoriser(etab, cast.prof.user_id, Role::Prof.as_str(), "question.frequente", Profil::Personnel)
        .await
        .expect("décision prof");
    assert!(matches!(d, Decision::Refusee(Motif::DroitManquant(_))), "{d:?}");

    // Coupe-circuit par la direction (ia.journal.lire) : instantané, idempotent, refusé à un professeur.
    assert!(est_refus_droit(&ent.ia_coupe_circuit(etab, cast.prof.user_id, Role::Prof.as_str()).await));
    let v = ent.ia_coupe_circuit(etab, cast.direction.user_id, Role::Direction.as_str()).await.expect("coupe");
    assert!(!v.actif && v.coupe_le.is_some());
    ent.ia_coupe_circuit(etab, cast.direction.user_id, Role::Direction.as_str()).await.expect("idempotent");
    let d = ent
        .ia_autoriser(etab, cast.direction.user_id, Role::Direction.as_str(), "question.frequente", Profil::Personnel)
        .await
        .expect("décision après coupe");
    assert_eq!(d, Decision::Refusee(Motif::AssistantInactif));
    // Rien n'est effacé : la tâche ouverte reste ouverte.
    let v = ent.ia_reglage_lire(etab, adm, role_adm).await.unwrap();
    assert!(v.taches.iter().any(|t| t.tache_code == "question.frequente" && t.ouverte));

    // Seul l'administrateur règle ; un professeur ne lit rien ; la direction lit mais ne règle pas.
    assert!(est_refus_droit(&ent.ia_reglage_lire(etab, cast.prof.user_id, Role::Prof.as_str()).await));
    assert!(ent.ia_reglage_lire(etab, cast.direction.user_id, Role::Direction.as_str()).await.is_ok());
    assert!(est_refus_droit(&ent.ia_activer(etab, cast.direction.user_id, Role::Direction.as_str()).await));
}

#[tokio::test]
async fn les_taches_fermees_par_scolia_et_les_limites_sont_gardees() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let (adm, role_adm) = (cast.admin.user_id, Role::Admin.as_str());
    // Appréciations : fermée par ScolIA, aucun réglage ne l'ouvre ; une tâche inconnue non plus ; ni un profil non admis.
    let r = ent.ia_tache_regler(etab, adm, role_adm, "appreciation.rediger", "personnel", true).await;
    assert!(matches!(r, Err(EntDbError::Refus(RefusMetier::Interdit, _))), "{r:?}");
    assert!(ent.ia_tache_regler(etab, adm, role_adm, "n.importe.quoi", "personnel", true).await.is_err());
    let r = ent.ia_tache_regler(etab, adm, role_adm, "question.frequente", "eleve_mineur", true).await;
    assert!(matches!(r, Err(EntDbError::Refus(RefusMetier::Interdit, _))), "{r:?}");
    // Limites : bornes respectées.
    let m = |j: Option<i16>, p: Option<i32>| ModifierLimitesIa {
        conservation_jours: j,
        mention_retirable: None,
        formation_obligatoire: None,
        plafond_mensuel_centimes: p,
        quota_personnel_jour: None,
        quota_famille_jour: None,
        quota_eleve_jour: None,
    };
    assert!(ent.ia_limites_modifier(etab, adm, role_adm, m(Some(31), None)).await.is_err());
    assert!(ent.ia_limites_modifier(etab, adm, role_adm, m(None, Some(-1))).await.is_err());
    let v = ent.ia_limites_modifier(etab, adm, role_adm, m(Some(7), Some(2500))).await.expect("limites");
    assert_eq!((v.conservation_jours, v.plafond_mensuel_centimes), (7, 2500));
    // Un autre établissement n'a aucun réglage hérité.
    let autre = uuid::Uuid::new_v4();
    let v = ent.ia_reglage_lire(autre, adm, role_adm).await.map(|v| v.actif);
    assert!(matches!(v, Ok(false) | Err(_)));
}
