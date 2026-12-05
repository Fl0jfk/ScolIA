//! Socle 17 (annonces), lot AN4a : campagnes à réponse attendue (attente « formulaire »), contre la base locale.

use super::*;
use crate::publications::{ConfirmationPublication, NouvelleAttente};
use crate::tests_evaluations::labo;
use chrono::{Duration, Utc};
use domain_eleve::publication::{CreerPublication, CritereAudience, SensCritere, TypeCritere};
use ent_auth::Role;
use uuid::Uuid;

#[tokio::test]
async fn attente_de_formulaire_suivi_prolongation_relances_et_export() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let (etab, dir) = (cast.etablissement_id, cast.direction.user_id);
    let (rd, rp) = (Role::Direction.as_str(), Role::Parent.as_str());
    let lily = cast.parent_lea.user_id;
    let (classe,): (Uuid,) = sqlx::query_as(
        "SELECT c.id FROM ent_classe c
          WHERE c.etablissement_id = $1 AND lower(btrim(c.libelle)) = '4b'
            AND EXISTS (SELECT 1 FROM ent_affectation a WHERE a.etablissement_id = c.etablissement_id AND a.classe_id = c.id)
          ORDER BY c.id LIMIT 1",
    )
    .bind(etab)
    .fetch_one(ent.pool())
    .await
    .unwrap();
    // Base partagée : les attentes laissées ouvertes par d'autres essais ne doivent pas fausser la tâche de relance.
    sqlx::query("UPDATE ent_pub_attente SET cloturee_le = now() WHERE cloturee_le IS NULL").execute(ent.pool()).await.unwrap();
    // Un formulaire publié (socle 18) visant les élèves de la classe.
    let fid = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO ent_frm_formulaire (id, etablissement_id, titre, nature, unite, statut, auteur_user_id, publie_par, publie_le)
         VALUES ($1,$2,'Autorisation de sortie','collecte','eleve_un_titulaire','publie',$3,$3,now())",
    )
    .bind(fid)
    .bind(etab)
    .bind(dir)
    .execute(ent.pool())
    .await
    .unwrap();
    let vid = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO ent_frm_version (id, etablissement_id, formulaire_id, numero, empreinte, publiee_le, publiee_par, cree_par)
         VALUES ($1,$2,$3,1,repeat('a',64),now(),$4,$4)",
    )
    .bind(vid)
    .bind(etab)
    .bind(fid)
    .bind(dir)
    .execute(ent.pool())
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO ent_frm_cible (id, etablissement_id, formulaire_id, eleve_id)
         SELECT gen_random_uuid(), a.etablissement_id, $2, a.eleve_id FROM ent_affectation a
          WHERE a.etablissement_id = $1 AND a.classe_id = $3 AND a.date_fin IS NULL",
    )
    .bind(etab)
    .bind(fid)
    .bind(classe)
    .execute(ent.pool())
    .await
    .unwrap();
    let eleves: Vec<(Uuid,)> = sqlx::query_as("SELECT eleve_id FROM ent_frm_cible WHERE etablissement_id = $1 AND formulaire_id = $2 ORDER BY eleve_id")
        .bind(etab)
        .bind(fid)
        .fetch_all(ent.pool())
        .await
        .unwrap();
    assert!(eleves.len() >= 2, "le labo doit avoir au moins deux élèves en 4B");

    let v = ent
        .pub_creer_for_actor(
            etab,
            dir,
            rd,
            CreerPublication {
                etablissement_id: Uuid::nil(),
                auteur_user_id: Uuid::nil(),
                nature: "annonce".into(),
                rubrique_code: None,
                titre: "Sortie de fin de trimestre".into(),
                chapeau: None,
                corps: "Autorisation à rendre avant la sortie.".into(),
                public_vise: "responsables".into(),
                importance: "normale".into(),
                justification_importance: None,
                affiche_jusqu_au: None,
                criteres: vec![CritereAudience { sens: SensCritere::Inclure, type_: TypeCritere::Classe, cible_id: Some(classe) }],
            },
        )
        .await
        .unwrap();
    let demain = Utc::now() + Duration::days(10);
    // Refus : formulaire inconnu, échéance passée, libellé vide.
    let n = |f: Uuid, l: &str, e| NouvelleAttente { formulaire_id: f, libelle: l.into(), echeance: e };
    assert!(ent.pub_attente_ajouter_for_actor(etab, dir, rd, v.id, n(Uuid::new_v4(), "x", demain)).await.is_err());
    assert!(ent.pub_attente_ajouter_for_actor(etab, dir, rd, v.id, n(fid, "x", Utc::now() - Duration::days(1))).await.is_err());
    assert!(ent.pub_attente_ajouter_for_actor(etab, dir, rd, v.id, n(fid, "  ", demain)).await.is_err());
    let a = ent.pub_attente_ajouter_for_actor(etab, dir, rd, v.id, n(fid, "Autorisation de sortie", demain)).await.unwrap();
    assert_eq!(a.nb_cibles, eleves.len() as i64);
    assert_eq!(a.nb_repondu, 0);
    assert!(a.ouverte && a.prolongations == 0);
    // Doublon : refusé.
    assert!(ent.pub_attente_ajouter_for_actor(etab, dir, rd, v.id, n(fid, "bis", demain)).await.is_err());
    // Une réponse arrive (socle 18) : le suivi la voit, sans son contenu.
    sqlx::query(
        "INSERT INTO ent_frm_soumission (id, etablissement_id, formulaire_id, version_id, eleve_id, repondant_user_id, qualite)
         VALUES ($1,$2,$3,$4,$5,$6,'titulaire')",
    )
    .bind(Uuid::new_v4())
    .bind(etab)
    .bind(fid)
    .bind(vid)
    .bind(eleves[0].0)
    .bind(lily)
    .execute(ent.pool())
    .await
    .unwrap();
    let ap = ent.pub_apercu_for_actor(etab, dir, rd, v.id).await.unwrap();
    ent.pub_publier_for_actor(etab, dir, rd, v.id, ConfirmationPublication { empreinte: ap.empreinte, nb_destinataires: ap.nb_destinataires })
        .await
        .unwrap();
    let l = ent.pub_attentes_for_actor(etab, dir, rd, v.id).await.unwrap();
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].nb_repondu, 1);
    assert_eq!(l[0].nb_non_repondu, eleves.len() as i64 - 1);
    assert!(l[0].non_repondants.iter().all(|x| x.eleve_id != eleves[0].0));
    // Un parent n'accède ni au suivi ni à l'export.
    assert!(ent.pub_attentes_for_actor(etab, lily, rp, v.id).await.is_err());
    assert!(ent.pub_attente_export_for_actor(etab, lily, rp, a.id).await.is_err());
    // Export à jour / pas à jour, journalisé.
    let ex = ent.pub_attente_export_for_actor(etab, dir, rd, a.id).await.unwrap();
    assert_eq!(ex.len(), eleves.len());
    assert_eq!(ex.iter().filter(|x| x.a_jour).count(), 1);
    // Prolongation : motif obligatoire, échéance postérieure ; puis relances au jalon.
    assert!(ent.pub_attente_prolonger_for_actor(etab, dir, rd, a.id, demain + Duration::days(1), " ").await.is_err());
    assert!(ent.pub_attente_prolonger_for_actor(etab, dir, rd, a.id, demain - Duration::days(1), "avant").await.is_err());
    let p = ent.pub_attente_prolonger_for_actor(etab, dir, rd, a.id, demain + Duration::days(1), "délai de la famille").await.unwrap();
    assert_eq!(p.prolongations, 1);
    // Hors fenêtre (J-11) : aucune relance.
    assert_eq!(ent.pub_relances_attentes_tache().await.unwrap(), 0);
    // À moins d'un jour de l'échéance : jalon J-1, une seule fois.
    sqlx::query("UPDATE ent_pub_attente SET echeance = now() + interval '10 hours' WHERE id = $1")
        .bind(a.id)
        .execute(ent.pool())
        .await
        .unwrap();
    let envoyes = ent.pub_relances_attentes_tache().await.unwrap();
    assert!(envoyes > 0, "les parents des élèves sans réponse sont relancés");
    assert_eq!(ent.pub_relances_attentes_tache().await.unwrap(), 0, "un jalon ne part qu'une fois");
    let (j,): (i16,) = sqlx::query_as("SELECT jalon FROM ent_pub_attente_relance WHERE attente_id = $1")
        .bind(a.id)
        .fetch_one(ent.pool())
        .await
        .unwrap();
    assert_eq!(j, 1);
    // Clôture : plus de prolongation ni de relance.
    let c = ent.pub_attente_cloturer_for_actor(etab, dir, rd, a.id).await.unwrap();
    assert!(!c.ouverte);
    assert!(ent.pub_attente_cloturer_for_actor(etab, dir, rd, a.id).await.is_err());
    assert!(ent.pub_attente_prolonger_for_actor(etab, dir, rd, a.id, demain + Duration::days(5), "trop tard").await.is_err());
    let (n_j,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM ent_pub_journal WHERE publication_id = $1 AND acte IN ('attente_ajoutee','attente_prolongee','attente_cloturee','suivi_exporte')",
    )
    .bind(v.id)
    .fetch_one(ent.pool())
    .await
    .unwrap();
    assert_eq!(n_j, 4);
    ent.pub_retirer_for_actor(etab, dir, rd, v.id, "essai").await.unwrap();
    sqlx::query("UPDATE ent_notification_envoi SET statut = 'annule' WHERE etablissement_id = $1 AND statut = 'en_attente'")
        .bind(etab)
        .execute(ent.pool())
        .await
        .unwrap();
}
