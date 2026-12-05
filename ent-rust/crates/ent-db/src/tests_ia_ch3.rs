//! Socle 30, lot CH3 : brouillons d'action (aperçu, empreinte, confirmation, expiration), contre la base locale (feature `labo`).

use crate::brouillons::NouveauBrouillon;
use crate::service::EntDbError;
use crate::tests_evaluations::labo;
use ent_auth::Role;
use ent_ia::brouillon::{Parametre, Valeur};

fn nouveau(cle: &str) -> NouveauBrouillon {
    NouveauBrouillon {
        origine: "assistant",
        commande_code: "essai.noop".into(),
        niveau: "N1",
        parametres: vec![Parametre { nom: "n".into(), valeur: Valeur::Entier(3) }],
        elements: vec![("eleve".into(), uuid::Uuid::new_v4(), "Élève A".into()), ("eleve".into(), uuid::Uuid::new_v4(), "Élève B".into())],
        apercu: "Envoyer un rappel à 2 familles".into(),
        commentaire_ia: Some("Proposition de l'assistant".into()),
        cle_idempotence: cle.into(),
        conversation_id: None,
        session_id: None,
        expiration_minutes: None,
    }
}

#[tokio::test]
async fn un_brouillon_se_confirme_une_fois_par_son_auteur_sur_l_apercu_vu() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let prof = cast.prof.user_id;
    let role = Role::Prof.as_str();
    let cle = format!("t-{}", uuid::Uuid::new_v4());
    let b = ent.brouillon_preparer(etab, prof, role, nouveau(&cle)).await.expect("préparer");
    assert_eq!(b.etat, "propose");
    // Idempotence : même clé, même brouillon.
    let b2 = ent.brouillon_preparer(etab, prof, role, nouveau(&cle)).await.expect("rejeu");
    assert_eq!(b.id, b2.id);
    // Un autre utilisateur ne le voit pas.
    let r = ent.brouillon_lire(etab, cast.direction.user_id, b.id).await;
    assert!(r.is_err());
    // Mauvaise empreinte : rien n'est exécuté.
    let r = ent.brouillon_confirmer(etab, prof, role, b.id, "faux", false).await;
    assert!(r.is_err());
    // Confirmation sur l'empreinte vue, une seule fois.
    let ok = ent.brouillon_confirmer(etab, prof, role, b.id, &b.empreinte, false).await.expect("confirmer");
    assert_eq!(ok.etat, "execute");
    let r = ent.brouillon_confirmer(etab, prof, role, b.id, &b.empreinte, false).await;
    assert!(r.is_err(), "pas de double exécution");
}

#[tokio::test]
async fn abandon_et_niveau_n3() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let prof = cast.prof.user_id;
    let role = Role::Prof.as_str();
    let b = ent.brouillon_preparer(etab, prof, role, nouveau(&format!("a-{}", uuid::Uuid::new_v4()))).await.unwrap();
    let a = ent.brouillon_abandonner(etab, prof, b.id).await.unwrap();
    assert_eq!(a.etat, "abandonne");
    assert!(ent.brouillon_confirmer(etab, prof, role, b.id, &b.empreinte, false).await.is_err());

    let mut n3 = nouveau(&format!("n3-{}", uuid::Uuid::new_v4()));
    n3.niveau = "N3";
    let b = ent.brouillon_preparer(etab, prof, role, n3).await.unwrap();
    let r = ent.brouillon_confirmer(etab, prof, role, b.id, &b.empreinte, false).await;
    assert!(matches!(r, Err(EntDbError::Domain(_)) | Err(EntDbError::Forbidden)) || r.is_err());
    let ok = ent.brouillon_confirmer(etab, prof, role, b.id, &b.empreinte, true).await.unwrap();
    assert_eq!(ok.etat, "execute");
}
