//! Rendu serveur des écrans de la **discipline, lot D1** (socle 13) : déclarer, file de traitement, fiche d'un
//! incident. Aucune base ni backend : seul `routeur_web` est servi ; les données sont chargées par le navigateur avec
//! la session, le serveur rend la structure et les états de chargement.
//!
//! Les droits (déclarant, vie scolaire, direction, professeur sans lien avec l'élève, famille) et la vue réduite du
//! déclarant sont éprouvés contre le vrai backend par `ent-api` et `ent-db` (tests du lot D1).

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
async fn pages_de_la_discipline_dans_la_coquille() {
    let base = demarrer().await;
    let id = "6f1c3c80-0000-4000-8000-000000000613";
    for (chemin, attendu) in [
        ("/web/discipline", "Incidents à traiter"),
        ("/web/discipline", "Chargement de la file"),
        ("/web/discipline/declarer", "Déclarer un incident"),
        ("/web/discipline/declarer", "Chargement de vos déclarations"),
        (
            &format!("/web/discipline/incidents/{id}"),
            "Chargement de l",
        ),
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

/// La déclaration tient en un écran, ses champs sont étiquetés et le récit est dit interne (R-DS5).
#[tokio::test]
async fn declaration_etiquetee_et_recit_interne() {
    let base = demarrer().await;
    let page = html(&base, "/web/discipline/declarer").await;
    for etiquette in [
        "Jour",
        "Heure (facultatif)",
        "Précision de l",
        "Lieu",
        "Les faits",
        "Mesures déjà prises",
        "Gravité",
        "Qui est concerné",
        "Chercher un élève",
    ] {
        assert!(page.contains(etiquette), "étiquette « {etiquette} »");
    }
    assert!(page.contains("jamais montré aux familles"));
}

/// Le HTML rendu par le serveur ne porte aucune donnée d'établissement ni code interne.
#[tokio::test]
async fn aucune_donnee_d_etablissement_dans_le_html_du_serveur() {
    let base = demarrer().await;
    for chemin in ["/web/discipline", "/web/discipline/declarer"] {
        let page = html(&base, chemin).await;
        assert!(
            !page.contains("discipline.incidents"),
            "{chemin} : code interne"
        );
        assert!(!page.contains("INC-"), "{chemin} : numéro d'incident");
    }
}
