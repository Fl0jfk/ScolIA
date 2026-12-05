//! Socle 17 (annonces), lot AN2c : corrections de forme et de fond après publication, contre la base locale.

use super::*;
use crate::publications::{ConfirmationPublication, CorrectionPublication};
use crate::tests_evaluations::labo;
use domain_eleve::publication::{CreerPublication, CritereAudience, SensCritere, TypeCritere};
use ent_auth::Role;
use uuid::Uuid;

fn corr(corps: &str, type_correction: &str, motif: &str) -> CorrectionPublication {
    CorrectionPublication {
        titre: "Sortie au musée".into(),
        chapeau: None,
        corps: corps.into(),
        type_correction: type_correction.into(),
        motif: motif.into(),
    }
}

async fn envois_correctifs(ent: &PgEnt, id: Uuid) -> i64 {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM ent_notification_envoi WHERE source_id = $1 AND cle_dedup LIKE 'pub:%:correctif:%'",
    )
    .bind(id)
    .fetch_one(ent.pool())
    .await
    .unwrap();
    n
}

#[tokio::test]
async fn correction_de_forme_silencieuse_correction_de_fond_notifiee_aux_lecteurs() {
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
                titre: "Sortie au musée".into(),
                chapeau: None,
                corps: "Départ à 9 h, retour à 16 h.".into(),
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
    // Une correction ne vaut que pour une publication diffusée.
    assert!(ent
        .pub_corriger_for_actor(etab, dir, rd, v.id, corr("Départ à 8 h.", "forme", "heure"))
        .await
        .is_err());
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
    ent.pub_marquer_lue_for_actor(etab, lily, rp, v.id)
        .await
        .unwrap();
    // Sans changement, sans motif, ou type inconnu : refus.
    assert!(ent
        .pub_corriger_for_actor(
            etab,
            dir,
            rd,
            v.id,
            corr("Départ à 9 h, retour à 16 h.", "forme", "rien")
        )
        .await
        .is_err());
    assert!(ent
        .pub_corriger_for_actor(etab, dir, rd, v.id, corr("Départ à 8 h.", "forme", "  "))
        .await
        .is_err());
    assert!(ent
        .pub_corriger_for_actor(etab, dir, rd, v.id, corr("Départ à 8 h.", "autre", "heure"))
        .await
        .is_err());
    // Forme : nouvelle version, rien n'est renvoyé, la lecture reste valable.
    let f = ent
        .pub_corriger_for_actor(
            etab,
            dir,
            rd,
            v.id,
            corr("Départ à 9 h, retour à 16 h 30.", "forme", "coquille"),
        )
        .await
        .unwrap();
    assert_eq!(f.version, 2);
    assert_eq!(envois_correctifs(&ent, v.id).await, 0);
    let fil = ent.pub_fil_for_actor(etab, lily, rp).await.unwrap();
    let l = fil.iter().find(|x| x.id == v.id).unwrap();
    assert!(l.lue && l.version == 2 && l.corps.contains("16 h 30"));
    // Fond : le correctif est notifié au lecteur, la publication redevient « à lire » pour lui.
    let g = ent
        .pub_corriger_for_actor(
            etab,
            dir,
            rd,
            v.id,
            corr("Départ à 8 h, retour à 16 h 30.", "fond", "heure de départ"),
        )
        .await
        .unwrap();
    assert_eq!(g.version, 3);
    assert_eq!(
        envois_correctifs(&ent, v.id).await,
        1,
        "le seul lecteur est notifié"
    );
    assert!(
        !ent.pub_fil_for_actor(etab, lily, rp)
            .await
            .unwrap()
            .iter()
            .find(|x| x.id == v.id)
            .unwrap()
            .lue
    );
    ent.pub_marquer_lue_for_actor(etab, lily, rp, v.id)
        .await
        .unwrap();
    assert!(
        ent.pub_fil_for_actor(etab, lily, rp)
            .await
            .unwrap()
            .iter()
            .find(|x| x.id == v.id)
            .unwrap()
            .lue
    );
    // L'historique garde chaque version, avec son type et son motif.
    let h = ent
        .pub_versions_for_actor(etab, dir, rd, v.id)
        .await
        .unwrap();
    assert_eq!(h.iter().map(|x| x.numero).collect::<Vec<_>>(), [3, 2, 1]);
    assert_eq!(h[0].type_correction.as_deref(), Some("fond"));
    assert_eq!(h[0].motif.as_deref(), Some("heure de départ"));
    assert!(h[2].corps.contains("9 h, retour à 16 h.") && h[2].type_correction.is_none());
    // Journal.
    let (n,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM ent_pub_journal WHERE publication_id = $1 AND acte = 'corrigee'",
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
