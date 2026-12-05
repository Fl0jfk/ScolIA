//! Socle 47, lot P1 : valeurs figées d'indicateurs contre la base locale (feature `labo`).
//! Sans `ENT_DATABASE_URL`, scénarios ignorés.

use crate::tests_evaluations::labo;
use chrono::NaiveDate;
use domain_eleve::pilotage::Perimetre;
use uuid::Uuid;

fn j(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, d).unwrap()
}

#[tokio::test]
async fn masquage_a_l_ecriture_versions_et_ajout_seul() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let etab = cast.etablissement_id;
    let acteur = Uuid::new_v4();
    // Valeur visible.
    let a = ent
        .figer_indicateur(
            etab,
            "effectif_eleves",
            Perimetre::Etablissement,
            None,
            j(9, 1),
            j(9, 1),
            120.0,
            120,
        )
        .await
        .unwrap();
    assert!(!a.masquee && a.valeur == Some(120.0) && a.version == 1);
    // Petit effectif : masquée, sans nombre.
    let classe = Uuid::new_v4();
    let m = ent
        .figer_indicateur(
            etab,
            "effectif_eleves",
            Perimetre::Classe,
            Some(classe),
            j(9, 1),
            j(9, 1),
            3.0,
            3,
        )
        .await
        .unwrap();
    assert!(
        m.masquee && m.valeur.is_none() && m.raison_masque.as_deref() == Some("petit_effectif")
    );
    let (n,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM ent_pilotage_valeur WHERE id = $1 AND valeur IS NULL")
            .bind(m.id)
            .fetch_one(ent.pool_verif())
            .await
            .unwrap();
    assert_eq!(n, 1);
    // Recalcul : nouvelle version, l'ancienne reste.
    let b = ent
        .figer_indicateur(
            etab,
            "effectif_eleves",
            Perimetre::Etablissement,
            None,
            j(9, 1),
            j(9, 1),
            121.0,
            121,
        )
        .await
        .unwrap();
    assert_eq!(b.version, 2);
    let lu = ent
        .lire_indicateur(
            etab,
            acteur,
            "effectif_eleves",
            Perimetre::Etablissement,
            None,
            j(9, 1),
            j(9, 1),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(lu.version, 2);
    // Ajout seul.
    assert!(
        sqlx::query("UPDATE ent_pilotage_valeur SET effectif = 1 WHERE id = $1")
            .bind(a.id)
            .execute(ent.pool_verif())
            .await
            .is_err()
    );
    assert!(
        sqlx::query("DELETE FROM ent_pilotage_journal WHERE etablissement_id = $1")
            .bind(etab)
            .execute(ent.pool_verif())
            .await
            .is_err()
    );
    // Refus : inconnu, périmètre interdit, incohérence.
    assert!(ent
        .figer_indicateur(
            etab,
            "inconnu",
            Perimetre::Etablissement,
            None,
            j(9, 1),
            j(9, 1),
            1.0,
            10
        )
        .await
        .is_err());
    assert!(ent
        .figer_indicateur(
            etab,
            "heures_absence_personnel",
            Perimetre::Classe,
            Some(classe),
            j(9, 1),
            j(9, 30),
            1.0,
            10
        )
        .await
        .is_err());
    assert!(ent
        .figer_indicateur(
            etab,
            "effectif_eleves",
            Perimetre::Classe,
            None,
            j(9, 1),
            j(9, 1),
            1.0,
            10
        )
        .await
        .is_err());
    // Sensible : seuil 10 même à 7.
    let s = ent
        .figer_indicateur(
            etab,
            "eleves_avec_pai",
            Perimetre::Etablissement,
            None,
            j(9, 1),
            j(9, 1),
            7.0,
            7,
        )
        .await
        .unwrap();
    assert!(s.masquee);
}
