//! Rendu serveur des écrans **conseil de discipline, séance et recours** (socle 13, lots D5 et D6). Aucune base ni
//! backend : les données sont chargées par le navigateur avec la session ; le serveur rend la structure et les états
//! de chargement. Quorum, composition, votes et recours sont éprouvés par `ent-api`/`ent-db`.

use ent_web_server::{options_leptos, routeur_web};

async fn demarrer() -> String {
    let ecoute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = ecoute.local_addr().unwrap();
    let app = routeur_web(options_leptos());
    tokio::spawn(async move {
        axum::serve(ecoute, app).await.unwrap();
    });
    format!("http://{addr}")
}

async fn html(base: &str, chemin: &str) -> String {
    let rep = reqwest::get(format!("{base}{chemin}")).await.unwrap();
    assert_eq!(rep.status(), 200, "{chemin}");
    let csp = rep.headers()["content-security-policy"].to_str().unwrap();
    assert!(
        csp.contains("script-src 'self' 'nonce-"),
        "{chemin} : CSP à nonce"
    );
    assert!(
        !csp.contains("'unsafe-inline'"),
        "{chemin} : pas de script en ligne"
    );
    assert_eq!(rep.headers()["cache-control"], "no-store", "{chemin}");
    let page = rep.text().await.unwrap();
    assert!(page.contains(r#"<html lang="fr""#), "{chemin}");
    assert!(
        !page.contains(" style=\""),
        "{chemin} : style en ligne interdit"
    );
    page
}

#[tokio::test]
async fn conseil_de_discipline_dans_la_coquille() {
    let base = demarrer().await;
    let page = html(&base, "/web/discipline/conseil").await;
    for attendu in [
        "Conseil de discipline",
        "Chargement des tâches du conseil",
        "Membres du conseil",
        "Planifier une séance",
    ] {
        assert!(page.contains(attendu), "{attendu}");
    }
    assert!(page.contains("Navigation principale"));
}

#[tokio::test]
async fn seance_et_recours_dans_la_coquille() {
    let base = demarrer().await;
    let id = "6f1c3c80-0000-4000-8000-000000000d51";
    let page = html(&base, &format!("/web/discipline/conseil/seances/{id}")).await;
    assert!(page.contains("Chargement de la séance"));
    let page = html(&base, "/web/discipline/conseil/seances/pas-un-id").await;
    assert!(page.contains("Séance introuvable"));
    let page = html(&base, &format!("/web/discipline/recours/{id}")).await;
    for attendu in ["Recours formés", "Enregistrer un recours", "Dossier d"] {
        assert!(page.contains(attendu), "{attendu}");
    }
}

#[tokio::test]
async fn effacement_et_droits_dans_la_coquille() {
    let base = demarrer().await;
    let page = html(&base, "/web/discipline/effacement").await;
    assert!(page.contains("Effacement, gel et archives"));
    assert!(page.contains("Chargement du tableau des effacements"));
    let page = html(&base, "/web/discipline/effacement/mes-demandes").await;
    assert!(page.contains("Mes demandes d"));
    let id = "6f1c3c80-0000-4000-8000-000000000d71";
    let page = html(&base, &format!("/web/discipline/dossier/{id}")).await;
    for attendu in [
        "Extraction du dossier",
        "Journal des accès",
        "Archive des textes effacés",
    ] {
        assert!(page.contains(attendu), "{attendu}");
    }
    let page = html(&base, &format!("/web/discipline/contestations/{id}")).await;
    assert!(page.contains("Contestation"));
}
