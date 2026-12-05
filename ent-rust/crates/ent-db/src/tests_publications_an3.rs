//! Socle 17 (annonces), lot AN3 : suivi de lecture, relances et prise de connaissance, contre la base locale.

use super::*;
use crate::publications::ConfirmationPublication;
use crate::tests_evaluations::labo;
use domain_eleve::publication::{CreerPublication, CritereAudience, SensCritere, TypeCritere};
use ent_auth::Role;
use uuid::Uuid;

#[tokio::test]
async fn suivi_relances_bornees_et_prise_de_connaissance() {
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
                titre: "Réunion de rentrée".into(),
                chapeau: None,
                corps: "Réunion le jeudi à 18 h.".into(),
                public_vise: "responsables".into(),
                importance: "normale".into(),
                justification_importance: None,
                affiche_jusqu_au: None,
                criteres: vec![CritereAudience {
                    sens: SensCritere::Inclure,
                    type_: TypeCritere::Classe,
                    cible_id: Some(classe),
                }],
            },
        )
        .await
        .unwrap();
    // Pas de suivi ni de relance avant la diffusion.
    assert!(ent.pub_suivi_for_actor(etab, dir, rd, v.id).await.is_err());
    assert!(ent
        .pub_relance_apercu_for_actor(etab, dir, rd, v.id)
        .await
        .is_err());
    // Prise de connaissance demandée (brouillon) : pas d'échéance sans demande.
    assert!(ent
        .pub_prise_de_connaissance_exiger_for_actor(
            etab,
            dir,
            rd,
            v.id,
            false,
            Some(chrono::Utc::now().date_naive())
        )
        .await
        .is_err());
    let e = ent
        .pub_prise_de_connaissance_exiger_for_actor(etab, dir, rd, v.id, true, None)
        .await
        .unwrap();
    assert!(e.prise_connaissance_requise);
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
    let s0 = ent.pub_suivi_for_actor(etab, dir, rd, v.id).await.unwrap();
    assert!(s0.nb_eleves > 0 && s0.touches == 0 && s0.non_touches == s0.nb_eleves);
    assert!(!s0.non_lecteurs.is_empty());
    assert_eq!(s0.nb_prises_de_connaissance, Some(0));
    // Relance trop tôt : refusée.
    assert!(ent
        .pub_relance_apercu_for_actor(etab, dir, rd, v.id)
        .await
        .is_err());
    // Lecture + prise de connaissance par un responsable.
    ent.pub_marquer_lue_for_actor(etab, lily, rp, v.id)
        .await
        .unwrap();
    ent.pub_prendre_connaissance_for_actor(etab, lily, rp, v.id)
        .await
        .unwrap();
    let s1 = ent.pub_suivi_for_actor(etab, dir, rd, v.id).await.unwrap();
    assert!(s1.touches >= 1 && s1.non_touches < s0.non_touches);
    assert_eq!(s1.nb_prises_de_connaissance, Some(1));
    // Un tiers non destinataire ne prend pas connaissance.
    assert!(ent
        .pub_prendre_connaissance_for_actor(etab, cast.direction.user_id, rd, v.id)
        .await
        .is_err());
    // Un jour plus tard : relance en deux temps, empreinte contrôlée.
    sqlx::query(
        "UPDATE ent_pub_publication SET publiee_le = now() - interval '2 days' WHERE id = $1",
    )
    .bind(v.id)
    .execute(ent.pool())
    .await
    .unwrap();
    let r = ent
        .pub_relance_apercu_for_actor(etab, dir, rd, v.id)
        .await
        .unwrap();
    assert_eq!(r.numero, 1);
    assert!(r.nb_destinataires > 0);
    assert!(ent
        .pub_relancer_for_actor(
            etab,
            dir,
            rd,
            v.id,
            ConfirmationPublication {
                empreinte: "faux".into(),
                nb_destinataires: r.nb_destinataires
            }
        )
        .await
        .is_err());
    ent.pub_relancer_for_actor(
        etab,
        dir,
        rd,
        v.id,
        ConfirmationPublication {
            empreinte: r.empreinte,
            nb_destinataires: r.nb_destinataires,
        },
    )
    .await
    .unwrap();
    // Aussitôt après : trop tôt pour la suivante.
    assert!(ent
        .pub_relance_apercu_for_actor(etab, dir, rd, v.id)
        .await
        .is_err());
    sqlx::query(
        "UPDATE ent_pub_relance SET cree_le = now() - interval '2 days' WHERE publication_id = $1",
    )
    .bind(v.id)
    .execute(ent.pool())
    .await
    .unwrap();
    let r2 = ent
        .pub_relance_apercu_for_actor(etab, dir, rd, v.id)
        .await
        .unwrap();
    assert_eq!(r2.numero, 2);
    ent.pub_relancer_for_actor(
        etab,
        dir,
        rd,
        v.id,
        ConfirmationPublication {
            empreinte: r2.empreinte,
            nb_destinataires: r2.nb_destinataires,
        },
    )
    .await
    .unwrap();
    sqlx::query(
        "UPDATE ent_pub_relance SET cree_le = now() - interval '4 days' WHERE publication_id = $1",
    )
    .bind(v.id)
    .execute(ent.pool())
    .await
    .unwrap();
    // Troisième relance : jamais.
    assert!(ent
        .pub_relance_apercu_for_actor(etab, dir, rd, v.id)
        .await
        .is_err());
    let (n,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM ent_pub_journal WHERE publication_id = $1 AND acte = 'relancee'",
    )
    .bind(v.id)
    .fetch_one(ent.pool())
    .await
    .unwrap();
    assert_eq!(n, 2);
    ent.pub_retirer_for_actor(etab, dir, rd, v.id, "essai")
        .await
        .unwrap();
    sqlx::query("UPDATE ent_notification_envoi SET statut = 'annule' WHERE etablissement_id = $1 AND statut = 'en_attente'")
        .bind(etab)
        .execute(ent.pool())
        .await
        .unwrap();
}
