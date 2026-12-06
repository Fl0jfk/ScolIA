//! Rendu serveur des écrans du **secrétariat des bulletins** (socle 21, lot V15) : contrôle, programmation, lots,
//! registre, guichet et archives. Aucune base ni backend : seul `routeur_web` est servi ; les données sont chargées
//! par le navigateur avec la session, le serveur rend la structure et les états de chargement.
//!
//! Les droits du secrétariat, la relecture des destinataires et le silence sur les motifs de protection sont
//! éprouvés contre le vrai backend par `ent-api` et `ent-db` (tests du lot V15).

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
async fn pages_du_secretariat_dans_la_coquille() {
    let base = demarrer().await;
    for (chemin, attendu) in [
        ("/web/evaluations/secretariat", "Secrétariat des bulletins"),
        (
            "/web/evaluations/secretariat",
            "Chargement des classes et des périodes",
        ),
        (
            "/web/evaluations/guichet-bulletins",
            "Guichet des bulletins",
        ),
        (
            "/web/evaluations/guichet-bulletins",
            "Rechercher dans les archives",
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

/// EVA-244, R-N51 : les deux écrans disent qu'aucun motif de protection n'est affiché.
#[tokio::test]
async fn aucun_motif_de_protection_et_conduite_a_tenir() {
    let base = demarrer().await;
    for chemin in [
        "/web/evaluations/secretariat",
        "/web/evaluations/guichet-bulletins",
    ] {
        let page = html(&base, chemin).await;
        assert!(
            page.contains("Aucun motif de protection n&#x27;est affiché ici")
                || page.contains("Aucun motif de protection n'est affiché ici"),
            "{chemin}"
        );
    }
}

/// Le HTML rendu par le serveur ne porte aucune donnée d'établissement ni code interne.
#[tokio::test]
async fn aucune_donnee_d_etablissement_dans_le_html_du_serveur() {
    let base = demarrer().await;
    for chemin in [
        "/web/evaluations/secretariat",
        "/web/evaluations/guichet-bulletins",
    ] {
        let page = html(&base, chemin).await;
        assert!(
            !page.contains("bulletins.publier"),
            "{chemin} : code interne"
        );
        assert!(!page.contains("/eva/v15"), "{chemin} : route interne");
    }
}
