//! Socle 27, lot G7 : lots d'élimination (proposition, échantillon, double validation, visa, annulation).

use super::*;
use crate::conservation_moteur::{FaitGenerateur, GelSaisie, MotifGel};
use crate::droits_repo::{Droit, RoleSaisie};
use chrono::{Days, Months, NaiveDate};
use ent_auth::{Action, Portee};
use uuid::Uuid;

async fn labo() -> Option<(PgEnt, LaboCast)> {
    let url = crate::url_guard::url_labo_ou_echec()?;
    Some(
        crate::tests_rls_stricte::labo_selon_mode(&url, |e| {
            e.install_brain_p0();
        })
        .await,
    )
}

const DIR: &str = "direction";

/// Règles validées pour les catégories du test (par un DPO), idempotent.
async fn regles_validees(ent: &PgEnt, cast: &LaboCast, codes: &[&str]) {
    let (etab, dir) = (cast.etablissement_id, cast.direction.user_id);
    ent.charger_catalogue_conservation(etab, dir, DIR)
        .await
        .unwrap();
    let (dpo, role) = crate::tests_rgpd_g1::donner_role_dpo(ent, cast).await;
    for c in codes {
        let _ = ent.valider_regle_conservation(etab, dpo, role, c).await;
    }
}

/// Donne le droit de valider les lots à un compte du personnel.
async fn relecteur(ent: &PgEnt, cast: &LaboCast, compte: Uuid) -> (Uuid, &'static str) {
    let etab = cast.etablissement_id;
    let droit = |action| Droit {
        action,
        portee: Portee::Etablissement,
        cibles: vec![],
    };
    let role = ent
        .creer_role_for_actor(
            etab,
            cast.admin.user_id,
            "admin",
            RoleSaisie {
                nom: format!("Relecteur {}", &Uuid::new_v4().simple().to_string()[..6]),
                description: None,
                modele: None,
                droits: vec![
                    droit(Action::ConformiteLire),
                    droit(Action::ConservationLotsValider),
                ],
            },
        )
        .await
        .expect("rôle");
    ent.attribuer_role_for_actor(etab, cast.admin.user_id, "admin", role.id, compte, None)
        .await
        .expect("attribution");
    (compte, "personnel")
}

/// Un objet en conservation intermédiaire dont le sort final est échu.
async fn objet_echu(ent: &PgEnt, etab: Uuid, cat: &str, ot: &str, j: NaiveDate) -> Uuid {
    let id = Uuid::new_v4();
    let fait = j.checked_sub_months(Months::new(140)).unwrap();
    ent.conservation_enregistrer_fait(
        etab,
        FaitGenerateur {
            categorie: cat.into(),
            objet_type: ot.into(),
            objet_id: id,
            le: fait,
        },
    )
    .await
    .unwrap()
    .expect("règle validée");
    id
}

async fn en_intermediaire(ent: &PgEnt, etab: Uuid, j: NaiveDate) {
    ent.conservation_passer_en_intermediaire(etab, j)
        .await
        .unwrap();
}

#[tokio::test]
async fn g7_double_validation_pour_des_dossiers_d_eleves() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let (etab, dir) = (cast.etablissement_id, cast.direction.user_id);
    let j = ent.aujourdhui_etablissement(etab).await.unwrap();
    let cat = "vs.appel";

    // Sans règle validée (R-RG1), aucun lot.
    assert!(ent
        .conservation_proposer_lot(etab, dir, DIR, cat, j)
        .await
        .is_err());
    regles_validees(&ent, &cast, &[cat]).await;
    let (a, b, gele) = (
        objet_echu(&ent, etab, cat, "eleve", j).await,
        objet_echu(&ent, etab, cat, "eleve", j).await,
        objet_echu(&ent, etab, cat, "eleve", j).await,
    );
    en_intermediaire(&ent, etab, j).await;
    ent.conservation_geler(
        etab,
        dir,
        DIR,
        GelSaisie {
            objet_type: "eleve".into(),
            objet_id: gele,
            motif: MotifGel::Contentieux,
            reference_id: None,
            note: Some("litige en cours".into()),
            revue_le: j + Days::new(30),
        },
    )
    .await
    .unwrap();

    assert!(ent
        .conservation_proposer_lot(etab, cast.prof.user_id, "prof", cat, j)
        .await
        .is_err());
    let n = ent
        .conservation_simuler_lot(etab, dir, DIR, cat, j)
        .await
        .unwrap();
    assert!(n >= 2);
    let lot = ent
        .conservation_proposer_lot(etab, dir, DIR, cat, j)
        .await
        .unwrap()
        .expect("lot");
    assert_eq!(
        lot.validations_requises, 2,
        "deux personnes pour détruire des dossiers d'élèves (R-RG7)"
    );
    assert_eq!(lot.etat, "propose");
    let dans: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM cons_lot_objet WHERE lot_id = $1 AND objet_id = $2",
    )
    .bind(lot.id)
    .bind(gele)
    .fetch_one(ent.pool())
    .await
    .unwrap();
    assert_eq!(dans, 0, "un objet gelé n'entre dans aucun lot");
    assert!(
        ent.conservation_proposer_lot(etab, dir, DIR, cat, j)
            .await
            .is_err(),
        "un seul lot ouvert par catégorie"
    );

    let (r1, role1) = relecteur(&ent, &cast, cast.comptas[0].user_id).await;
    let (r2, role2) = relecteur(&ent, &cast, cast.comptas[1].user_id).await;
    // Valider avant d'avoir ouvert l'échantillon : refus.
    assert!(ent
        .conservation_valider_lot(etab, r1, role1, lot.id)
        .await
        .is_err());
    // L'échantillon est reproductible et réservé aux relecteurs.
    assert!(ent
        .conservation_ouvrir_echantillon(etab, dir, DIR, lot.id)
        .await
        .is_err());
    let e1 = ent
        .conservation_ouvrir_echantillon(etab, r1, role1, lot.id)
        .await
        .unwrap();
    let e2 = ent
        .conservation_ouvrir_echantillon(etab, r2, role2, lot.id)
        .await
        .unwrap();
    assert!(!e1.is_empty());
    assert_eq!(
        e1.iter().map(|o| o.objet_id).collect::<Vec<_>>(),
        e2.iter().map(|o| o.objet_id).collect::<Vec<_>>()
    );

    // Retrait motivé d'un objet (avant toute validation) : il retourne en conservation intermédiaire.
    assert!(ent
        .conservation_retirer_du_lot(etab, dir, DIR, lot.id, "eleve", b, "x")
        .await
        .is_err());
    let v = ent
        .conservation_retirer_du_lot(
            etab,
            dir,
            DIR,
            lot.id,
            "eleve",
            b,
            "dossier réclamé par la famille",
        )
        .await
        .unwrap();
    assert_eq!(v.objets_retires, 1);
    let etat_b: String = sqlx::query_scalar("SELECT etat FROM cons_echeance WHERE objet_id = $1")
        .bind(b)
        .fetch_one(ent.pool())
        .await
        .unwrap();
    assert_eq!(etat_b, "intermediaire");

    // Première validation : le lot reste en relecture ; la même personne ne compte pas deux fois.
    let v = ent
        .conservation_valider_lot(etab, r1, role1, lot.id)
        .await
        .unwrap();
    assert_eq!((v.etat.as_str(), v.validations_faites), ("en_relecture", 1));
    assert!(ent
        .conservation_valider_lot(etab, r1, role1, lot.id)
        .await
        .is_err());
    assert!(!ent.conservation_lot_executable(etab, lot.id).await.unwrap());
    assert!(ent
        .conservation_retirer_du_lot(
            etab,
            dir,
            DIR,
            lot.id,
            "eleve",
            a,
            "trop tard pour un retrait"
        )
        .await
        .is_err());
    // La base refuse aussi de passer en exécution avec une seule validation sur deux.
    assert!(
        sqlx::query("UPDATE cons_lot SET etat = 'valide' WHERE id = $1")
            .bind(lot.id)
            .execute(ent.pool())
            .await
            .is_err()
    );

    let v = ent
        .conservation_valider_lot(etab, r2, role2, lot.id)
        .await
        .unwrap();
    assert_eq!(v.etat, "valide");
    assert!(ent.conservation_lot_executable(etab, lot.id).await.unwrap());
    let bord = ent
        .conservation_bordereau(etab, dir, DIR, lot.id)
        .await
        .unwrap();
    assert_eq!(
        (bord.categorie.as_str(), bord.sort_final.as_str()),
        (cat, "destruction")
    );
    assert!(bord.objets >= 1 && bord.premier_fait_le.is_some());

    // Preuve : un lot ne se supprime pas ; le journal est en ajout seul.
    assert!(sqlx::query("DELETE FROM cons_lot WHERE id = $1")
        .bind(lot.id)
        .execute(ent.pool())
        .await
        .is_err());
    assert!(
        sqlx::query("DELETE FROM cons_lot_journal WHERE lot_id = $1")
            .bind(lot.id)
            .execute(ent.pool())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn g7_lot_soumis_a_visa_ne_s_execute_pas_sans_visa() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let (etab, dir) = (cast.etablissement_id, cast.direction.user_id);
    let j = ent.aujourdhui_etablissement(etab).await.unwrap();
    let cat = "scol.dossier";
    regles_validees(&ent, &cast, &[cat]).await;
    objet_echu(&ent, etab, cat, "dossier", j).await;
    en_intermediaire(&ent, etab, j).await;
    let lot = ent
        .conservation_proposer_lot(etab, dir, DIR, cat, j)
        .await
        .unwrap()
        .expect("lot");
    assert!(lot.visa_exige);
    assert_eq!(lot.validations_requises, 1);
    let (r, role) = relecteur(&ent, &cast, cast.administratifs[0].user_id).await;
    ent.conservation_ouvrir_echantillon(etab, r, role, lot.id)
        .await
        .unwrap();
    let v = ent
        .conservation_valider_lot(etab, r, role, lot.id)
        .await
        .unwrap();
    assert_eq!(v.etat, "a_viser");
    assert!(
        !ent.conservation_lot_executable(etab, lot.id).await.unwrap(),
        "R-RG6 : pas de visa, pas d'exécution"
    );
    // Même en SQL direct, la base refuse l'exécution sans visa.
    assert!(
        sqlx::query("UPDATE cons_lot SET etat = 'en_execution' WHERE id = $1")
            .bind(lot.id)
            .execute(ent.pool())
            .await
            .is_err()
    );

    // Visa : droit, champs, date.
    assert!(ent
        .conservation_saisir_visa(
            etab,
            cast.prof.user_id,
            "prof",
            lot.id,
            "V-2027-14",
            j,
            "Archives départementales",
            None
        )
        .await
        .is_err());
    assert!(ent
        .conservation_saisir_visa(
            etab,
            dir,
            DIR,
            lot.id,
            "x",
            j,
            "Archives départementales",
            None
        )
        .await
        .is_err());
    assert!(ent
        .conservation_saisir_visa(
            etab,
            dir,
            DIR,
            lot.id,
            "V-2027-14",
            j + Days::new(3),
            "Archives départementales",
            None
        )
        .await
        .is_err());
    let v = ent
        .conservation_saisir_visa(
            etab,
            dir,
            DIR,
            lot.id,
            "V-2027-14",
            j,
            "Archives départementales",
            None,
        )
        .await
        .unwrap();
    assert_eq!(v.etat, "vise");
    assert!(ent.conservation_lot_executable(etab, lot.id).await.unwrap());
    assert!(ent
        .conservation_saisir_visa(
            etab,
            dir,
            DIR,
            lot.id,
            "V-2027-15",
            j,
            "Archives départementales",
            None
        )
        .await
        .is_err());
    // Le lot visé n'est plus amendable mais reste annulable tant qu'il n'est pas exécuté.
    let v = ent
        .conservation_annuler_lot(etab, dir, DIR, lot.id, "visa à reprendre")
        .await
        .unwrap();
    assert_eq!(v.etat, "annule");
}

#[tokio::test]
async fn g7_annulation_rend_les_objets_et_autorise_un_nouveau_lot() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let (etab, dir) = (cast.etablissement_id, cast.direction.user_id);
    let j = ent.aujourdhui_etablissement(etab).await.unwrap();
    let cat = "fin.piece";
    regles_validees(&ent, &cast, &[cat]).await;
    let o = objet_echu(&ent, etab, cat, "facture", j).await;
    en_intermediaire(&ent, etab, j).await;
    let lot = ent
        .conservation_proposer_lot_systeme(etab, cat, j)
        .await
        .unwrap()
        .expect("lot système");
    let etat: String = sqlx::query_scalar("SELECT etat FROM cons_echeance WHERE objet_id = $1")
        .bind(o)
        .fetch_one(ent.pool())
        .await
        .unwrap();
    assert_eq!(etat, "dans_lot");
    assert!(ent
        .conservation_annuler_lot(etab, dir, DIR, lot.id, "x")
        .await
        .is_err());
    ent.conservation_annuler_lot(etab, dir, DIR, lot.id, "fenêtre reportée")
        .await
        .unwrap();
    let etat: String = sqlx::query_scalar("SELECT etat FROM cons_echeance WHERE objet_id = $1")
        .bind(o)
        .fetch_one(ent.pool())
        .await
        .unwrap();
    assert_eq!(etat, "intermediaire");
    assert!(ent
        .conservation_annuler_lot(etab, dir, DIR, lot.id, "encore une fois")
        .await
        .is_err());
    let nouveau = ent
        .conservation_proposer_lot(etab, dir, DIR, cat, j)
        .await
        .unwrap()
        .expect("nouveau lot");
    assert_ne!(nouveau.id, lot.id);
    let tous = ent.conservation_lots(etab, dir, DIR).await.unwrap();
    assert!(tous.iter().any(|l| l.id == lot.id && l.etat == "annule"));
}
