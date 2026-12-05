//! Socle 17 (annonces), lot AN2a : validation à quatre yeux, contre la base locale (feature `labo`).

use super::*;
use crate::publications::{ConfirmationPublication, ModifierPublication};
use crate::tests_evaluations::labo;
use domain_eleve::publication::{CreerPublication, CritereAudience, SensCritere, TypeCritere};
use ent_auth::Role;
use uuid::Uuid;

fn tout_l_etablissement() -> CreerPublication {
    CreerPublication {
        etablissement_id: Uuid::nil(),
        auteur_user_id: Uuid::nil(),
        nature: "avis_organisation".into(),
        rubrique_code: None,
        titre: "Fermeture exceptionnelle".into(),
        chapeau: None,
        corps: "L'établissement ferme à 16 h vendredi.".into(),
        public_vise: "responsables".into(),
        importance: "importante".into(),
        justification_importance: Some("Changement d'horaire".into()),
        affiche_jusqu_au: None,
        criteres: vec![CritereAudience {
            sens: SensCritere::Inclure,
            type_: TypeCritere::Etablissement,
            cible_id: None,
        }],
    }
}

#[tokio::test]
async fn quatre_yeux_soumettre_valider_renvoyer_publier() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let (auteur, valideur) = (cast.direction.user_id, cast.directions[1].user_id);
    let rd = Role::Direction.as_str();
    let v = ent
        .pub_creer_for_actor(etab, auteur, rd, tout_l_etablissement())
        .await
        .unwrap();
    let ap = ent
        .pub_apercu_for_actor(etab, auteur, rd, v.id)
        .await
        .unwrap();
    assert!(ap.validation_requise, "tout l'établissement se valide");
    // Pas de publication directe.
    let direct = ent
        .pub_publier_for_actor(
            etab,
            auteur,
            rd,
            v.id,
            ConfirmationPublication {
                empreinte: ap.empreinte.clone(),
                nb_destinataires: ap.nb_destinataires,
            },
        )
        .await;
    assert!(
        matches!(direct, Err(EntDbError::Refus(RefusMetier::Conflit, _))),
        "{direct:?}"
    );
    // Soumission ; l'auteur ne valide pas sa propre publication ; il ne la voit pas dans sa file.
    let s = ent
        .pub_soumettre_for_actor(etab, auteur, rd, v.id)
        .await
        .unwrap();
    assert_eq!(s.statut, "soumise");
    assert!(matches!(
        ent.pub_apercu_validation_for_actor(etab, auteur, rd, v.id)
            .await,
        Err(EntDbError::Refus(RefusMetier::Interdit, _))
    ));
    assert!(ent
        .pub_a_valider_for_actor(etab, auteur, rd)
        .await
        .unwrap()
        .iter()
        .all(|p| p.id != v.id));
    // Un auteur limité (professeur sans droit étendu) ne valide pas.
    assert!(ent
        .pub_a_valider_for_actor(etab, cast.prof.user_id, Role::Prof.as_str())
        .await
        .is_err());
    // Le valideur voit la file et l'aperçu exact (même empreinte que l'auteur).
    assert!(ent
        .pub_a_valider_for_actor(etab, valideur, rd)
        .await
        .unwrap()
        .iter()
        .any(|p| p.id == v.id));
    let av = ent
        .pub_apercu_validation_for_actor(etab, valideur, rd, v.id)
        .await
        .unwrap();
    assert_eq!(av.empreinte, ap.empreinte);
    // Une empreinte fausse est refusée ; un renvoi sans commentaire aussi.
    assert!(ent
        .pub_valider_for_actor(
            etab,
            valideur,
            rd,
            v.id,
            ConfirmationPublication {
                empreinte: "0".repeat(64),
                nb_destinataires: av.nb_destinataires
            }
        )
        .await
        .is_err());
    assert!(ent
        .pub_renvoyer_for_actor(etab, valideur, rd, v.id, "  ")
        .await
        .is_err());
    // Renvoi : l'auteur lit le commentaire, corrige (retour en brouillon, nouvelle version), soumet de nouveau.
    let r = ent
        .pub_renvoyer_for_actor(etab, valideur, rd, v.id, "Préciser l'heure de reprise")
        .await
        .unwrap();
    assert_eq!(r.statut, "renvoyee");
    assert_eq!(
        r.renvoi_commentaire.as_deref(),
        Some("Préciser l'heure de reprise")
    );
    let m = ent
        .pub_modifier_for_actor(
            etab,
            auteur,
            rd,
            v.id,
            ModifierPublication {
                titre: "Fermeture exceptionnelle vendredi".into(),
                chapeau: None,
                corps: "L'établissement ferme à 16 h vendredi ; reprise lundi 8 h.".into(),
                criteres: None,
                affiche_jusqu_au: None,
            },
        )
        .await
        .unwrap();
    assert_eq!((m.statut.as_str(), m.version), ("brouillon", 2));
    ent.pub_soumettre_for_actor(etab, auteur, rd, v.id)
        .await
        .unwrap();
    let av = ent
        .pub_apercu_validation_for_actor(etab, valideur, rd, v.id)
        .await
        .unwrap();
    assert_ne!(
        av.empreinte, ap.empreinte,
        "le texte a changé, l'empreinte aussi"
    );
    let ok = ent
        .pub_valider_for_actor(
            etab,
            valideur,
            rd,
            v.id,
            ConfirmationPublication {
                empreinte: av.empreinte.clone(),
                nb_destinataires: av.nb_destinataires,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        (ok.statut.as_str(), ok.validee_par_user_id),
        ("validee", Some(valideur))
    );
    // Validée : plus modifiable ; l'auteur publie avec l'aperçu validé.
    assert!(ent
        .pub_modifier_for_actor(
            etab,
            auteur,
            rd,
            v.id,
            ModifierPublication {
                titre: "x".into(),
                chapeau: None,
                corps: "y".into(),
                criteres: None,
                affiche_jusqu_au: None
            }
        )
        .await
        .is_err());
    let ap2 = ent
        .pub_apercu_for_actor(etab, auteur, rd, v.id)
        .await
        .unwrap();
    assert!(!ap2.validation_requise, "déjà validée");
    assert_eq!(ap2.empreinte, av.empreinte);
    let pubd = ent
        .pub_publier_for_actor(
            etab,
            auteur,
            rd,
            v.id,
            ConfirmationPublication {
                empreinte: ap2.empreinte,
                nb_destinataires: ap2.nb_destinataires,
            },
        )
        .await
        .unwrap();
    assert_eq!(pubd.statut, "publiee");
    // Garde en base : le valideur n'est jamais l'auteur, même par SQL.
    let r = sqlx::query(
        "UPDATE ent_pub_publication SET validee_par_user_id = auteur_user_id WHERE id = $1",
    )
    .bind(v.id)
    .execute(ent.pool())
    .await;
    assert!(r.is_err(), "quatre yeux non gardés en base");
    // Journal complet.
    let (n,): (i64,) = sqlx::query_as(
        "SELECT count(DISTINCT acte) FROM ent_pub_journal
          WHERE publication_id = $1 AND acte IN ('soumise', 'renvoyee', 'validee', 'publiee')",
    )
    .bind(v.id)
    .fetch_one(ent.pool())
    .await
    .unwrap();
    assert_eq!(n, 4);
    ent.pub_retirer_for_actor(etab, auteur, rd, v.id, "essai")
        .await
        .unwrap();
    sqlx::query("UPDATE ent_notification_envoi SET statut = 'annule' WHERE etablissement_id = $1 AND statut = 'en_attente'")
        .bind(etab)
        .execute(ent.pool())
        .await
        .unwrap();
}
