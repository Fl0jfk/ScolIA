//! Rendu serveur des écrans du **pilotage des évaluations** (socle 21, lot V10) : pilotage, évaluations communes,
//! charge d'évaluations. Aucune base ni backend : seul `routeur_web` est servi ; les données sont chargées par le
//! navigateur avec la session, le serveur rend la structure et les états de chargement.
//!
//! Les droits (direction, professeur limité à ses groupes, anonymat des autres groupes) sont éprouvés contre le vrai
//! backend par `ent-api` et `ent-db` (tests du lot V10).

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
async fn pages_du_pilotage_dans_la_coquille() {
    let base = demarrer().await;
    let id = "6f1c3c80-0000-4000-8000-000000000621";
    for (chemin, attendu) in [
        ("/web/evaluations/pilotage", "Pilotage des évaluations"),
        ("/web/evaluations/pilotage", "Chargement des périodes"),
        ("/web/evaluations/communes", "Évaluations communes"),
        (
            "/web/evaluations/communes",
            "Chargement des évaluations communes",
        ),
        (
            &format!("/web/evaluations/communes/{id}"),
            "Chargement de l",
        ),
        ("/web/evaluations/charge", "Charge d"),
        ("/web/evaluations/charge", "Aucune note n"),
    ] {
        let page = html(&base, chemin).await;
        assert!(page.contains(attendu), "{chemin} : {attendu}");
        assert!(
            page.contains("Aller au contenu"),
            "{chemin} : lien d'évitement"
        );
        assert!(
            page.contains("Navigation principale"),
            "{chemin} : coquille"
        );
    }
}

/// R-V44 : le pilotage dit qu'il n'y a pas de classement et que les consultations sont journalisées.
#[tokio::test]
async fn pas_de_classement_et_consultations_journalisees() {
    let base = demarrer().await;
    let page = html(&base, "/web/evaluations/pilotage").await;
    assert!(page.contains("jamais un classement"));
    assert!(page.contains("est enregistrée"));
}

/// Le HTML rendu par le serveur ne porte aucune donnée d'établissement ni code interne.
#[tokio::test]
async fn aucune_donnee_d_etablissement_dans_le_html_du_serveur() {
    let base = demarrer().await;
    for chemin in [
        "/web/evaluations/pilotage",
        "/web/evaluations/communes",
        "/web/evaluations/charge",
    ] {
        let page = html(&base, chemin).await;
        assert!(
            !page.contains("periodes.verrouiller"),
            "{chemin} : code interne"
        );
        assert!(!page.contains("/eva/v10"), "{chemin} : route interne");
    }
}
