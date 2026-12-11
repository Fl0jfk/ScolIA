//! Socle 30, lot CH4 (suite) : marque « hors IA » d'un élève, contre la base locale (feature `labo`).
//! Sans `ENT_DATABASE_URL`, scénarios ignorés.

use crate::ia_exclusion::DemandeePar;
use crate::service::EntDbError;
use crate::tests_evaluations::labo;
use ent_auth::Role;
use uuid::Uuid;

#[tokio::test]
async fn la_marque_hors_ia_se_pose_se_leve_et_garde_son_historique() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let (dir, role_dir) = (cast.direction.user_id, Role::Direction.as_str());
    let (prof, role_prof) = (cast.prof.user_id, Role::Prof.as_str());
    sqlx::query("DELETE FROM ent_ia_exclusion WHERE etablissement_id = $1")
        .bind(etab)
        .execute(ent.pool())
        .await
        .expect("remise à zéro du labo");
    let eleve: Uuid = sqlx::query_scalar("SELECT id FROM ent_eleve WHERE etablissement_id = $1 ORDER BY id LIMIT 1")
        .bind(etab)
        .fetch_one(ent.pool())
        .await
        .expect("un élève du labo");
    let autre = Uuid::new_v4();

    // Aucun droit : un professeur ne pose, ne lève ni ne liste.
    assert!(matches!(ent.ia_exclusion_poser(etab, prof, role_prof, eleve, DemandeePar::Responsable).await, Err(EntDbError::Forbidden)));
    assert!(matches!(ent.ia_exclusion_lever(etab, prof, role_prof, eleve).await, Err(EntDbError::Forbidden)));
    assert!(matches!(ent.ia_exclusions_actives(etab, prof, role_prof).await, Err(EntDbError::Forbidden)));

    // Élève inconnu : refusé, rien n'est posé.
    assert!(ent.ia_exclusion_poser(etab, dir, role_dir, autre, DemandeePar::Responsable).await.is_err());

    // Pose idempotente : une seule marque active.
    let v = ent.ia_exclusion_poser(etab, dir, role_dir, eleve, DemandeePar::Responsable).await.expect("pose");
    assert!(v.active && v.demandee_par == "responsable");
    let v2 = ent.ia_exclusion_poser(etab, dir, role_dir, eleve, DemandeePar::Etablissement).await.expect("pose idempotente");
    assert_eq!(v2.posee_le, v.posee_le);
    assert_eq!(v2.demandee_par, "responsable", "la première demande reste");
    assert_eq!(ent.ia_exclusions_actives(etab, dir, role_dir).await.unwrap().len(), 1);

    // La garde de contexte voit l'élève marqué, pas un autre.
    let exclus = ent.ia_eleves_exclus(etab, &[eleve, autre]).await.expect("garde");
    assert!(exclus.contains(&eleve) && !exclus.contains(&autre));
    assert!(ent.ia_eleves_exclus(etab, &[]).await.unwrap().is_empty());

    // Levée : la marque n'est plus active, l'historique reste ; lever deux fois ne fait rien.
    let l = ent.ia_exclusion_lever(etab, dir, role_dir, eleve).await.expect("levée").expect("une marque levée");
    assert!(!l.active && l.levee_le.is_some());
    assert!(ent.ia_exclusion_lever(etab, dir, role_dir, eleve).await.expect("idempotent").is_none());
    assert!(ent.ia_eleves_exclus(etab, &[eleve]).await.unwrap().is_empty());
    let (lignes,): (i64,) = sqlx::query_as("SELECT count(*) FROM ent_ia_exclusion WHERE etablissement_id = $1 AND eleve_id = $2")
        .bind(etab)
        .bind(eleve)
        .fetch_one(ent.pool())
        .await
        .unwrap();
    assert_eq!(lignes, 1, "l'historique de la marque levée est conservé");

    // Une nouvelle marque est possible après la levée.
    ent.ia_exclusion_poser(etab, dir, role_dir, eleve, DemandeePar::EleveMajeur).await.expect("nouvelle pose");
    let (lignes,): (i64,) = sqlx::query_as("SELECT count(*) FROM ent_ia_exclusion WHERE etablissement_id = $1 AND eleve_id = $2")
        .bind(etab)
        .bind(eleve)
        .fetch_one(ent.pool())
        .await
        .unwrap();
    assert_eq!(lignes, 2);
}
