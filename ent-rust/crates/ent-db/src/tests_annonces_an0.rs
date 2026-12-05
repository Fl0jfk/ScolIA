//! Socle 17 (annonces), lot AN0 : tests d'attaque et de parcours contre la base locale (feature `labo`).
//! PD-01 route sans publication directe (côté API), PD-02 compte élève, PD-03 interdiction de communication,
//! PD-04 brouillons, PD-06 aperçu périmé / public changé, ANN-256 zéro destinataire, PD-11 RESTRICT, PD-13 longueurs.

use super::*;
use crate::tests_evaluations::labo;
use domain_eleve::{CreerAnnonce, StatutAnnonce};
use ent_auth::Role;
use uuid::Uuid;

fn cmd(etab: Uuid, auteur: Uuid, audience: &str, classe: Option<&str>) -> CreerAnnonce {
    CreerAnnonce {
        etablissement_id: etab,
        titre: "Réunion de rentrée".into(),
        corps: "Le jeudi à 18 h dans le réfectoire.".into(),
        audience: audience.into(),
        cible_classe: classe.map(Into::into),
        actor_user_id: auteur,
    }
}

#[tokio::test]
async fn brouillons_prives_et_zero_destinataire_refuse() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let (dir, adm) = (cast.direction.user_id, cast.administratif.user_id);
    let dir_role = Role::Direction.as_str();
    let ap = ent
        .apercu_annonce_for_actor(dir_role, cmd(etab, dir, "parents", None))
        .await
        .unwrap();
    assert!(ap.annonce.apercu_expire_le.is_some());
    // PD-04 : l'auteur voit son brouillon, un autre membre du personnel non.
    let vue = |u: Uuid, r: &'static str| {
        let ent = &ent;
        async move { ent.list_annonces_for_actor(etab, u, r, 100).await.unwrap() }
    };
    assert!(vue(dir, dir_role).await.iter().any(|a| a.id == ap.annonce.id));
    assert!(!vue(adm, Role::Administratif.as_str()).await.iter().any(|a| a.id == ap.annonce.id));
    // ANN-256 : une classe sans élève n'atteint personne.
    let r = ent
        .apercu_annonce_for_actor(dir_role, cmd(etab, dir, "classe", Some("Classe-Fantome-ZZ")))
        .await;
    assert!(matches!(r, Err(EntDbError::Refus(RefusMetier::Invalide, _))), "{r:?}");
    // PD-13 : 200 caractères accentués acceptés, 201 refusés.
    let mut c = cmd(etab, dir, "personnels", None);
    c.titre = "é".repeat(200);
    ent.apercu_annonce_for_actor(dir_role, c).await.unwrap();
    let mut c = cmd(etab, dir, "personnels", None);
    c.titre = "é".repeat(201);
    assert!(ent.apercu_annonce_for_actor(dir_role, c).await.is_err());
}

#[tokio::test]
async fn apercu_perime_ou_public_change_non_confirmable() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let dir = cast.direction.user_id;
    let dir_role = Role::Direction.as_str();
    // Aperçu périmé (échéance reculée en base).
    let ap = ent.apercu_annonce_for_actor(dir_role, cmd(etab, dir, "parents", None)).await.unwrap();
    sqlx::query("UPDATE ent_annonce SET apercu_expire_le = now() - interval '1 minute' WHERE id = $1")
        .bind(ap.annonce.id)
        .execute(ent.pool())
        .await
        .unwrap();
    let r = ent.confirmer_annonce_for_actor(dir_role, etab, dir, ap.annonce.id).await;
    assert!(matches!(r, Err(EntDbError::Refus(RefusMetier::Conflit, _))), "{r:?}");
    // Public changé : une interdiction de communication tombe entre l'aperçu et la confirmation.
    let ap = ent.apercu_annonce_for_actor(dir_role, cmd(etab, dir, "parents", None)).await.unwrap();
    sqlx::query(
        "INSERT INTO ent_eleve_interdiction
            (id, etablissement_id, eleve_id, personne_libelle, objet, fondement, consigne, du, decide_par)
         VALUES ($1,$2,$3,'M. Interdit', ARRAY['communication'], 'decision_justice', 'ne pas communiquer',
                 ent_aujourdhui_etab($2) - 1, $4)",
    )
    .bind(Uuid::new_v4())
    .bind(etab)
    .bind(cast.eleve_tom_id)
    .bind(dir)
    .execute(ent.pool())
    .await
    .unwrap();
    // Le nombre de responsables joignables a pu changer : soit refus, soit (si l'interdiction ne vise
    // aucun de leurs liens) publication ; dans les deux cas jamais de publication « à l'aveugle » sur
    // un compte périmé. On force l'écart en trafiquant le chiffre d'aperçu.
    sqlx::query("UPDATE ent_annonce SET apercu_nb_eleves = apercu_nb_eleves + 1 WHERE id = $1")
        .bind(ap.annonce.id)
        .execute(ent.pool())
        .await
        .unwrap();
    let r = ent.confirmer_annonce_for_actor(dir_role, etab, dir, ap.annonce.id).await;
    assert!(matches!(r, Err(EntDbError::Refus(RefusMetier::Conflit, _))), "{r:?}");
    // Un aperçu frais, intact, se confirme.
    sqlx::query("DELETE FROM ent_eleve_interdiction WHERE etablissement_id = $1 AND eleve_id = $2")
        .bind(etab)
        .bind(cast.eleve_tom_id)
        .execute(ent.pool())
        .await
        .ok();
    let ap = ent.apercu_annonce_for_actor(dir_role, cmd(etab, dir, "parents", None)).await.unwrap();
    let a = ent.confirmer_annonce_for_actor(dir_role, etab, dir, ap.annonce.id).await.unwrap();
    assert_eq!(a.statut, StatutAnnonce::Publiee);
}

#[tokio::test]
async fn compte_eleve_et_parent_sous_interdiction_ne_lisent_pas_les_annonces_aux_familles() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let dir = cast.direction.user_id;
    let dir_role = Role::Direction.as_str();
    let (harry, lily) = (cast.eleve_lea_id, cast.parent_lea.user_id);
    let compte = cast.eleves.iter().find(|e| e.id == harry).and_then(|e| e.compte.clone());
    let a_parents = ent.publier_annonce_for_actor(dir_role, cmd(etab, dir, "parents", None)).await.unwrap();
    let a_tous = ent.publier_annonce_for_actor(dir_role, cmd(etab, dir, "tous", None)).await.unwrap();
    // Le parent lit les deux.
    let vue = ent.list_annonces_famille_for_actor(etab, lily, Role::Parent.as_str(), harry).await.unwrap();
    assert!(vue.iter().any(|a| a.id == a_parents.id) && vue.iter().any(|a| a.id == a_tous.id));
    // PD-02 : le compte élève ne voit que « tous ».
    if let Some(c) = compte {
        let vue = ent.list_annonces_famille_for_actor(etab, c.user_id, Role::Eleve.as_str(), harry).await.unwrap();
        assert!(vue.iter().any(|a| a.id == a_tous.id), "« tous » visible de l'élève");
        assert!(vue.iter().all(|a| a.id != a_parents.id), "PD-02 : annonce « parents » lue par l'élève");
    }
    // PD-03 : interdiction de communication visant Lily (par sa personne) → plus d'annonces.
    let personne: Option<(Uuid,)> = sqlx::query_as(
        "SELECT personne_id FROM ent_eleve_lien_actif WHERE etablissement_id = $1 AND user_id = $2 AND eleve_id = $3 LIMIT 1",
    )
    .bind(etab)
    .bind(lily)
    .bind(harry)
    .fetch_optional(ent.pool())
    .await
    .unwrap();
    {
        let (pid,) = personne.expect("lien actif de Lily");
        sqlx::query(
            "INSERT INTO ent_eleve_interdiction
                (id, etablissement_id, eleve_id, personne_id, objet, fondement, consigne, du, decide_par)
             VALUES ($1,$2,$3,$4, ARRAY['communication'], 'decision_justice', 'ne pas communiquer',
                     ent_aujourdhui_etab($2) - 1, $5)",
        )
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(harry)
        .bind(pid)
        .bind(dir)
        .execute(ent.pool())
        .await
        .unwrap();
        let vue = ent.list_annonces_famille_for_actor(etab, lily, Role::Parent.as_str(), harry).await.unwrap();
        assert!(vue.is_empty(), "PD-03 : parent interdit de communication lit encore les annonces");
    }
}

#[tokio::test]
async fn pd11_supprimer_un_compte_destinataire_est_refuse() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let (etab, dir) = (cast.etablissement_id, cast.direction.user_id);
    let a = ent
        .publier_annonce_for_actor(Role::Direction.as_str(), cmd(etab, dir, "parents", None))
        .await
        .unwrap();
    let _ = a;
    let r = sqlx::query("DELETE FROM ent_user WHERE id = $1").bind(cast.parent_lea.user_id).execute(ent.pool()).await;
    assert!(r.is_err(), "PD-11 : la suppression d'un destinataire efface la preuve d'envoi");
}
