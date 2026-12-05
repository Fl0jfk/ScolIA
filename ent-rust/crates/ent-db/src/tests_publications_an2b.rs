//! Socle 17 (annonces), lot AN2b : programmation, reconfirmation, épingle et expiration, contre la base locale.

use super::*;
use crate::publications::ConfirmationPublication;
use crate::tests_evaluations::labo;
use domain_eleve::publication::{CreerPublication, CritereAudience, SensCritere, TypeCritere};
use ent_auth::Role;
use uuid::Uuid;

fn cmd(classe: Uuid, titre: &str) -> CreerPublication {
    CreerPublication {
        etablissement_id: Uuid::nil(),
        auteur_user_id: Uuid::nil(),
        nature: "annonce".into(),
        rubrique_code: None,
        titre: titre.into(),
        chapeau: None,
        corps: "Prévoir une tenue de sport.".into(),
        public_vise: "responsables".into(),
        importance: "normale".into(),
        justification_importance: None,
        affiche_jusqu_au: None,
        criteres: vec![CritereAudience {
            sens: SensCritere::Inclure,
            type_: TypeCritere::Classe,
            cible_id: Some(classe),
        }],
    }
}

async fn classe_4b(ent: &PgEnt, etab: Uuid) -> Uuid {
    let (id,): (Uuid,) = sqlx::query_as(
        "SELECT c.id FROM ent_classe c
          WHERE c.etablissement_id = $1 AND lower(btrim(c.libelle)) = '4b'
            AND EXISTS (SELECT 1 FROM ent_affectation a WHERE a.etablissement_id = c.etablissement_id AND a.classe_id = c.id)
          ORDER BY c.id LIMIT 1",
    )
    .bind(etab)
    .fetch_one(ent.pool())
    .await
    .unwrap();
    id
}

async fn solder(ent: &PgEnt, etab: Uuid) {
    sqlx::query("UPDATE ent_notification_envoi SET statut = 'annule' WHERE etablissement_id = $1 AND statut = 'en_attente'")
        .bind(etab)
        .execute(ent.pool())
        .await
        .unwrap();
}

#[tokio::test]
async fn programmation_diffusion_a_l_heure_reconfirmation_et_annulation() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let (etab, dir) = (cast.etablissement_id, cast.direction.user_id);
    let (rd, rp) = (Role::Direction.as_str(), Role::Parent.as_str());
    let lily = cast.parent_lea.user_id;
    let c4b = classe_4b(&ent, etab).await;
    let programmer = |id: Uuid, dans: chrono::Duration| {
        let ent = &ent;
        async move {
            let ap = ent.pub_apercu_for_actor(etab, dir, rd, id).await.unwrap();
            ent.pub_programmer_for_actor(
                etab,
                dir,
                rd,
                id,
                chrono::Utc::now() + dans,
                ConfirmationPublication {
                    empreinte: ap.empreinte,
                    nb_destinataires: ap.nb_destinataires,
                },
            )
            .await
        }
    };
    // Trop proche : refus ; correcte : programmée, rien n'est diffusé.
    let v = ent
        .pub_creer_for_actor(etab, dir, rd, cmd(c4b, "Sortie programmée"))
        .await
        .unwrap();
    assert!(programmer(v.id, chrono::Duration::minutes(1))
        .await
        .is_err());
    let p = programmer(v.id, chrono::Duration::hours(2)).await.unwrap();
    assert_eq!(p.statut, "programmee");
    assert!(ent
        .pub_fil_for_actor(etab, lily, rp)
        .await
        .unwrap()
        .iter()
        .all(|f| f.id != v.id));
    // L'heure n'est pas venue : la tâche n'y touche pas. Annulation : retour au brouillon.
    ent.pub_programmees_tache().await.unwrap();
    assert_eq!(
        ent.pub_lire_une_for_actor(etab, dir, rd, v.id)
            .await
            .unwrap()
            .statut,
        "programmee"
    );
    let a = ent
        .pub_annuler_programmation_for_actor(etab, dir, rd, v.id)
        .await
        .unwrap();
    assert_eq!(a.statut, "brouillon");
    // Reprogrammée, l'heure vient : diffusée avec l'audience recalculée.
    programmer(v.id, chrono::Duration::hours(1)).await.unwrap();
    sqlx::query(
        "UPDATE ent_pub_publication SET programmee_le = now() - interval '1 minute' WHERE id = $1",
    )
    .bind(v.id)
    .execute(ent.pool())
    .await
    .unwrap();
    ent.pub_programmees_tache().await.unwrap();
    let d = ent
        .pub_lire_une_for_actor(etab, dir, rd, v.id)
        .await
        .unwrap();
    assert_eq!(d.statut, "publiee");
    assert!(d.nb_destinataires > 0);
    assert!(ent
        .pub_fil_for_actor(etab, lily, rp)
        .await
        .unwrap()
        .iter()
        .any(|f| f.id == v.id));
    // Rejouable : un second passage ne rediffuse pas.
    ent.pub_programmees_tache().await.unwrap();
    let (n,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM ent_pub_journal WHERE publication_id = $1 AND acte = 'publiee'",
    )
    .bind(v.id)
    .fetch_one(ent.pool())
    .await
    .unwrap();
    assert_eq!(n, 1);
    // Audience variée de plus de 5 % entre la confirmation et l'heure : reconfirmation, rien n'est diffusé.
    let w = ent
        .pub_creer_for_actor(etab, dir, rd, cmd(c4b, "Sortie à reconfirmer"))
        .await
        .unwrap();
    programmer(w.id, chrono::Duration::hours(1)).await.unwrap();
    sqlx::query(
        "UPDATE ent_pub_publication SET programmee_le = now() - interval '1 minute', programmee_nb = programmee_nb * 3 WHERE id = $1",
    )
    .bind(w.id)
    .execute(ent.pool())
    .await
    .unwrap();
    ent.pub_programmees_tache().await.unwrap();
    let r = ent
        .pub_lire_une_for_actor(etab, dir, rd, w.id)
        .await
        .unwrap();
    assert_eq!(r.statut, "brouillon");
    assert!(r.renvoi_commentaire.unwrap().contains("5 %"));
    assert!(ent
        .pub_fil_for_actor(etab, lily, rp)
        .await
        .unwrap()
        .iter()
        .all(|f| f.id != w.id));
    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM ent_pub_journal WHERE publication_id = $1 AND acte = 'reconfirmation'")
        .bind(w.id)
        .fetch_one(ent.pool())
        .await
        .unwrap();
    assert_eq!(n, 1);
    // Une autre personne ne programme pas la publication d'autrui.
    let x = ent
        .pub_creer_for_actor(etab, dir, rd, cmd(c4b, "Pas la sienne"))
        .await
        .unwrap();
    let ap = ent.pub_apercu_for_actor(etab, dir, rd, x.id).await.unwrap();
    assert!(ent
        .pub_programmer_for_actor(
            etab,
            cast.directions[1].user_id,
            rd,
            x.id,
            chrono::Utc::now() + chrono::Duration::hours(1),
            ConfirmationPublication {
                empreinte: ap.empreinte,
                nb_destinataires: ap.nb_destinataires
            },
        )
        .await
        .is_err());
    ent.pub_retirer_for_actor(etab, dir, rd, v.id, "essai")
        .await
        .unwrap();
    solder(&ent, etab).await;
}

#[tokio::test]
async fn epingle_deux_au_plus_et_expiration_du_fil() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let (etab, dir) = (cast.etablissement_id, cast.direction.user_id);
    let (rd, rp) = (Role::Direction.as_str(), Role::Parent.as_str());
    let lily = cast.parent_lea.user_id;
    let c4b = classe_4b(&ent, etab).await;
    let aujourdhui = domain_eleve::horloge::jour_paris();
    sqlx::query(
        "UPDATE ent_pub_publication SET epinglee_jusqu_au = NULL WHERE etablissement_id = $1",
    )
    .bind(etab)
    .execute(ent.pool())
    .await
    .unwrap();
    let mut ids = Vec::new();
    for t in ["Info A", "Info B", "Info C"] {
        let v = ent
            .pub_creer_for_actor(etab, dir, rd, cmd(c4b, t))
            .await
            .unwrap();
        let ap = ent.pub_apercu_for_actor(etab, dir, rd, v.id).await.unwrap();
        ent.pub_publier_for_actor(
            etab,
            dir,
            rd,
            v.id,
            ConfirmationPublication {
                empreinte: ap.empreinte,
                nb_destinataires: ap.nb_destinataires,
            },
        )
        .await
        .unwrap();
        ids.push(v.id);
    }
    // Épingle bornée : pas au-delà de 30 jours, pas dans le passé ; pas sur ce qui n'est pas diffusé.
    assert!(ent
        .pub_epingler_for_actor(
            etab,
            dir,
            rd,
            ids[0],
            aujourdhui + chrono::Duration::days(31)
        )
        .await
        .is_err());
    assert!(ent
        .pub_epingler_for_actor(
            etab,
            dir,
            rd,
            ids[0],
            aujourdhui - chrono::Duration::days(1)
        )
        .await
        .is_err());
    let brouillon = ent
        .pub_creer_for_actor(etab, dir, rd, cmd(c4b, "Brouillon"))
        .await
        .unwrap();
    assert!(ent
        .pub_epingler_for_actor(
            etab,
            dir,
            rd,
            brouillon.id,
            aujourdhui + chrono::Duration::days(3)
        )
        .await
        .is_err());
    // Deux épingles, la troisième est refusée ; l'épinglée passe devant dans le fil.
    ent.pub_epingler_for_actor(
        etab,
        dir,
        rd,
        ids[0],
        aujourdhui + chrono::Duration::days(3),
    )
    .await
    .unwrap();
    ent.pub_epingler_for_actor(
        etab,
        dir,
        rd,
        ids[1],
        aujourdhui + chrono::Duration::days(3),
    )
    .await
    .unwrap();
    let r = ent
        .pub_epingler_for_actor(
            etab,
            dir,
            rd,
            ids[2],
            aujourdhui + chrono::Duration::days(3),
        )
        .await;
    assert!(
        matches!(r, Err(EntDbError::Refus(RefusMetier::Conflit, _))),
        "{r:?}"
    );
    let fil = ent.pub_fil_for_actor(etab, lily, rp).await.unwrap();
    let pos = |id: Uuid| fil.iter().position(|f| f.id == id).unwrap();
    assert!(fil[pos(ids[0])].epinglee && !fil[pos(ids[2])].epinglee);
    assert!(pos(ids[0]) < pos(ids[2]) && pos(ids[1]) < pos(ids[2]));
    // Désépinglée, la place se libère.
    ent.pub_desepingler_for_actor(etab, dir, rd, ids[0])
        .await
        .unwrap();
    ent.pub_epingler_for_actor(
        etab,
        dir,
        rd,
        ids[2],
        aujourdhui + chrono::Duration::days(3),
    )
    .await
    .unwrap();
    // Expiration : la date d'affichage passée sort la publication du fil, sans toucher à l'historique.
    sqlx::query("UPDATE ent_pub_publication SET affiche_jusqu_au = $2 WHERE id = $1")
        .bind(ids[1])
        .bind(aujourdhui - chrono::Duration::days(1))
        .execute(ent.pool())
        .await
        .unwrap();
    ent.pub_expirer_tache().await.unwrap();
    assert_eq!(
        ent.pub_lire_une_for_actor(etab, dir, rd, ids[1])
            .await
            .unwrap()
            .statut,
        "expiree"
    );
    assert!(ent
        .pub_fil_for_actor(etab, lily, rp)
        .await
        .unwrap()
        .iter()
        .all(|f| f.id != ids[1]));
    let (dest,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM ent_pub_destinataire WHERE publication_id = $1")
            .bind(ids[1])
            .fetch_one(ent.pool())
            .await
            .unwrap();
    assert!(dest > 0, "l'historique du destinataire reste");
    for id in [ids[0], ids[2]] {
        ent.pub_retirer_for_actor(etab, dir, rd, id, "essai")
            .await
            .unwrap();
    }
    solder(&ent, etab).await;
}
