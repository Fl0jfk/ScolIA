//! Chargement de la structure contre une base PostgreSQL **locale** de test (`ENT_DATABASE_URL`, nom contenant `test`,
//! `proto` ou `lab`). Sans la variable, le test ne fait rien (comme les tests d'`ent-db` hors CI).

use ent_demo::{ecrire, Jeu, Table};

fn jeu_mini() -> Jeu {
    let t = |s: &str| Table::lire_texte(s).unwrap();
    let mut j = Jeu::default();
    j.tables.insert(
        "01_etablissement".into(),
        t("id;nom\ne1;Collège de test (fictif)\n"),
    );
    j.tables.insert(
        "02_annees_periodes".into(),
        t("id;annee;code\np1;2026-2027;T1\n"),
    );
    j.tables.insert(
        "02b_calendrier".into(),
        t("jour;ouvre;periode\n2026-09-01;1;T1\n2027-07-03;0;T3\n"),
    );
    j.tables.insert(
        "05_matieres".into(),
        t("code;libelle\nFR;Français\nMA;Mathématiques\n"),
    );
    j.tables.insert(
        "03_classes".into(),
        t("id;code;niveau\nc1;6A;6e\nc2;2NDA;2nde\n"),
    );
    j.tables.insert(
        "14_comptes".into(),
        t("id;courriel;profil;mot_de_passe_demo\na1;admin@demo.scolia.invalid;admin;DemoScolia!2026\n"),
    );
    j
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn la_structure_se_charge_une_fois_dans_une_base_vide() {
    let Ok(url) = std::env::var("ENT_DATABASE_URL") else {
        eprintln!("SKIP : ENT_DATABASE_URL absent");
        return;
    };
    ent_demo::exiger_base_locale(&url, None, None).expect("base locale uniquement");
    let ent = ent_db::PgEnt::connect(&url).await.expect("connexion");
    ent.migrate().await.expect("migrations");

    let jeu = jeu_mini();
    // Base de test réutilisée : un chargement déjà fait par un essai précédent n'est pas une erreur.
    match ecrire::charger_structure(&ent, &jeu).await {
        Ok(r) => {
            assert_eq!(r.matieres.len(), 2);
            assert_eq!(r.classes.len(), 2);
        }
        Err(e) => assert_eq!(e, ent_demo::ErreurDemo::DejaCharge),
    }

    // Un second chargement s'arrête net : aucun établissement dupliqué, aucune écriture partielle.
    let second = ecrire::charger_structure(&ent, &jeu).await;
    assert_eq!(second.unwrap_err(), ent_demo::ErreurDemo::DejaCharge);
}
