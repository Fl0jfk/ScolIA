//! Socle 11, lot MB4 : appareil mobile, session liée et présence du titulaire, en HTTP sur la base locale (routes de
//! labo `/mobile/labo/*` pour une écriture et une lecture ordinaires). Tous les instants viennent de l'horloge
//! injectée (règle 33) ; les appareils sont simulés par une paire P-256 en mémoire.

use super::*;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::{DateTime, Duration, TimeZone, Utc};
use ent_auth::appareil_signature::testeur::CleAppareil;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicI64, Ordering};
use tower::ServiceExt;
use uuid::Uuid;

const MDP: &str = "DevLocalPass1!";
const APPLI: (&str, &str) = ("x-scolia-appli", "android/1.4.2 (build 142)");

struct Banc {
    app: axum::Router,
    pool: sqlx::PgPool,
    etab: Uuid,
    decalage: Arc<AtomicI64>,
    base: DateTime<Utc>,
}

async fn banc() -> Option<Banc> {
    let url = std::env::var("ENT_DATABASE_URL")
        .ok()
        .filter(|u| !u.trim().is_empty())?;
    let ent = PgEnt::connect(&url).await.expect("connect");
    ent.migrate().await.expect("migrate");
    let mut state = AppState::nouveau(ent);
    let base = Utc.with_ymd_and_hms(2027, 3, 8, 10, 0, 0).unwrap();
    let decalage = Arc::new(AtomicI64::new(0));
    let d = decalage.clone();
    state.horloge = Arc::new(move || base + Duration::seconds(d.load(Ordering::SeqCst)));
    let pool = sqlx::PgPool::connect(&url).await.expect("pool");
    Some(Banc {
        app: app(state),
        pool,
        etab: Uuid::new_v4(),
        decalage,
        base,
    })
}

impl Banc {
    fn maintenant(&self) -> DateTime<Utc> {
        self.base + Duration::seconds(self.decalage.load(Ordering::SeqCst))
    }
    fn avancer(&self, secondes: i64) {
        self.decalage.fetch_add(secondes, Ordering::SeqCst);
    }
}

struct Reponse {
    statut: StatusCode,
    texte: String,
}

impl Reponse {
    fn json(&self) -> Value {
        serde_json::from_str(&self.texte)
            .unwrap_or_else(|_| panic!("corps non JSON : {}", self.texte))
    }
    fn code(&self) -> String {
        self.json()["erreur"]["code"]
            .as_str()
            .unwrap_or("")
            .to_string()
    }
}

async fn envoyer(
    b: &Banc,
    methode: &str,
    uri: &str,
    jeton: Option<&str>,
    en_tetes: &[(&str, String)],
    corps: Option<&Value>,
) -> Reponse {
    let mut r = Request::builder().method(methode).uri(uri);
    if let Some(j) = jeton {
        r = r.header("authorization", format!("Bearer {j}"));
    }
    for (k, v) in en_tetes {
        r = r.header(*k, v.as_str());
    }
    let corps = match corps {
        Some(c) => {
            r = r.header("content-type", "application/json");
            Body::from(serde_json::to_vec(c).unwrap())
        }
        None => Body::empty(),
    };
    let res = b.app.clone().oneshot(r.body(corps).unwrap()).await.unwrap();
    let (parts, body) = res.into_parts();
    let octets = axum::body::to_bytes(body, 1 << 20).await.unwrap();
    Reponse {
        statut: parts.status,
        texte: String::from_utf8_lossy(&octets).to_string(),
    }
}

/// Personne connectée « comme sur mobile » : session ouverte par mot de passe, puis portée au niveau passkey en base
/// (le parcours WebAuthn n'est pas l'objet du lot).
async fn personne(b: &Banc) -> (String, Uuid, String) {
    let email = format!("mb4-{}@ent.local", Uuid::new_v4().simple());
    let r = envoyer(
        b,
        "POST",
        "/auth/register",
        None,
        &[],
        Some(&json!({"email": email, "password": MDP, "etablissement_id": b.etab, "role": "administratif"})),
    )
    .await;
    assert_eq!(r.statut, StatusCode::CREATED, "register : {}", r.texte);
    let jeton = connecter(b, &email).await;
    let (id,): (Uuid,) = sqlx::query_as("SELECT id FROM ent_user WHERE email = $1")
        .bind(&email)
        .fetch_one(&b.pool)
        .await
        .unwrap();
    (email, id, jeton)
}

async fn connecter(b: &Banc, email: &str) -> String {
    let r = envoyer(
        b,
        "POST",
        "/auth/login",
        None,
        &[],
        Some(&json!({"email": email, "password": MDP, "etablissement_id": b.etab, "client": "mobile"})),
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK, "login : {}", r.texte);
    let jeton = r.json()["token"].as_str().unwrap().to_string();
    // La session « passkey » d'un mobile : l'assurance et le client sont posés en base.
    sqlx::query(
        "UPDATE ent_session s SET client = 'mobile', assurance = 'passkey' FROM ent_user u
          WHERE u.id = s.user_id AND u.email = $1 AND s.revoked_at IS NULL",
    )
    .bind(email)
    .execute(&b.pool)
    .await
    .unwrap();
    jeton
}

async fn session_id(b: &Banc, email: &str) -> Uuid {
    sqlx::query_scalar(
        "SELECT s.id FROM ent_session s JOIN ent_user u ON u.id = s.user_id
          WHERE u.email = $1 AND s.revoked_at IS NULL ORDER BY s.created_at DESC LIMIT 1",
    )
    .bind(email)
    .fetch_one(&b.pool)
    .await
    .unwrap()
}

fn corps_inscription(
    k: &CleAppareil,
    session: Uuid,
    t_ms: i64,
    verrou: bool,
    presence: bool,
) -> Value {
    json!({
        "plateforme": "android", "libelle": "Pixel de test", "modele_generique": "Pixel",
        "version_systeme": "16", "version_appli": "1.0.0",
        "cle_publique": k.publique_spki_b64(), "cle_materielle": true, "cle_presence": presence,
        "verrou_configure": verrou, "heure_ms": t_ms, "preuve": k.preuve_inscription(&session.to_string(), t_ms),
    })
}

/// Inscrit un appareil pour la session du jeton ; renvoie (clé, id de l'appareil).
async fn lier(b: &Banc, email: &str, jeton: &str, presence: bool) -> (CleAppareil, Uuid) {
    let k = CleAppareil::nouvelle();
    let s = session_id(b, email).await;
    let t = b.maintenant().timestamp_millis();
    let r = envoyer(
        b,
        "POST",
        "/mobile/appareils",
        Some(jeton),
        &[APPLI.into_pair(), ("idempotency-key", cle())],
        Some(&corps_inscription(&k, s, t, true, presence)),
    )
    .await;
    assert_eq!(r.statut, StatusCode::CREATED, "inscription : {}", r.texte);
    assert_eq!(r.json()["duree"], "mobile");
    let id: Uuid = r.json()["appareil"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    // L'instant de dernière signature suit l'horloge injectée (la base, elle, a l'heure réelle).
    fixer_derniere_signature(b, s, b.maintenant()).await;
    (k, id)
}

async fn fixer_derniere_signature(b: &Banc, session: Uuid, t: DateTime<Utc>) {
    sqlx::query("UPDATE ent_session SET derniere_signature_le = $2 WHERE id = $1")
        .bind(session)
        .bind(t)
        .execute(&b.pool)
        .await
        .unwrap();
}

trait Paire {
    fn into_pair(self) -> (&'static str, String);
}
impl Paire for (&'static str, &'static str) {
    fn into_pair(self) -> (&'static str, String) {
        (self.0, self.1.to_string())
    }
}

fn cle() -> String {
    Uuid::new_v4().to_string()
}

/// Requête signée par `k` (méthode, chemin, corps, clé d'idempotence, heure, présence).
#[allow(clippy::too_many_arguments)]
async fn signee(
    b: &Banc,
    k: &CleAppareil,
    methode: &str,
    chemin: &str,
    jeton: &str,
    corps: Option<&Value>,
    idem: Option<&str>,
    presence: bool,
    decalage_ms: i64,
) -> Reponse {
    let octets = corps
        .map(|c| serde_json::to_vec(c).unwrap())
        .unwrap_or_default();
    let t = b.maintenant().timestamp_millis() + decalage_ms;
    let entete = k.en_tete(methode, chemin, &octets, idem.unwrap_or(""), t, presence);
    let mut h = vec![APPLI.into_pair(), ("x-scolia-signature", entete)];
    if let Some(i) = idem {
        h.push(("idempotency-key", i.to_string()));
    }
    envoyer(b, methode, chemin, Some(jeton), &h, corps).await
}

async fn echo(b: &Banc, k: &CleAppareil, jeton: &str, nom: &str, idem: &str) -> Reponse {
    signee(
        b,
        k,
        "POST",
        "/mobile/labo/echo",
        jeton,
        Some(&json!({"nom": nom})),
        Some(idem),
        false,
        0,
    )
    .await
}

#[tokio::test]
async fn mb4_inscription_exige_la_preuve_de_possession_et_une_cle_valide() {
    let Some(b) = banc().await else {
        return eprintln!("skip MB4 : ENT_DATABASE_URL");
    };
    let (email, _, jeton) = personne(&b).await;
    let s = session_id(&b, &email).await;
    let t = b.maintenant().timestamp_millis();
    let k = CleAppareil::nouvelle();
    let post = |corps: Value| {
        let (b, jeton) = (&b, jeton.clone());
        async move {
            envoyer(
                b,
                "POST",
                "/mobile/appareils",
                Some(&jeton),
                &[APPLI.into_pair(), ("idempotency-key", cle())],
                Some(&corps),
            )
            .await
        }
    };
    // Preuve faite par une autre clé.
    let mut c = corps_inscription(&k, s, t, true, true);
    c["preuve"] = json!(CleAppareil::nouvelle().preuve_inscription(&s.to_string(), t));
    let r = post(c).await;
    assert_eq!(
        (r.statut, r.code().as_str()),
        (StatusCode::FORBIDDEN, "appareil.non_lie")
    );
    // Preuve liée à une autre session.
    let mut c = corps_inscription(&k, s, t, true, true);
    c["preuve"] = json!(k.preuve_inscription(&Uuid::new_v4().to_string(), t));
    assert_eq!(post(c).await.statut, StatusCode::FORBIDDEN);
    // Heure hors fenêtre.
    let r = post(corps_inscription(&k, s, t - 10 * 60 * 1000, true, true)).await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    // Clé qui n'est pas sur la courbe, plateforme inconnue, libellé vide, champ inconnu.
    let mut c = corps_inscription(&k, s, t, true, true);
    c["cle_publique"] = json!("AAAA");
    let r = post(c).await;
    assert_eq!(
        (r.statut, r.code().as_str()),
        (StatusCode::BAD_REQUEST, "champ.invalide")
    );
    let mut c = corps_inscription(&k, s, t, true, true);
    c["plateforme"] = json!("windows");
    assert_eq!(post(c).await.statut, StatusCode::BAD_REQUEST);
    let mut c = corps_inscription(&k, s, t, true, true);
    c["libelle"] = json!("  ");
    assert_eq!(post(c).await.statut, StatusCode::BAD_REQUEST);
    let mut c = corps_inscription(&k, s, t, true, true);
    c["inconnu"] = json!(1);
    assert!(post(c).await.statut.is_client_error());
    // Sans jeton.
    let r = envoyer(
        &b,
        "POST",
        "/mobile/appareils",
        None,
        &[],
        Some(&corps_inscription(&k, s, t, true, true)),
    )
    .await;
    assert_eq!(r.statut, StatusCode::UNAUTHORIZED);
    // Et la bonne inscription passe, sous les deux formats de clé.
    let r = post(corps_inscription(&k, s, t, true, true)).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte);
    let j = r.json();
    assert_eq!(j["duree"], "mobile");
    assert!(j["raison"].is_null() && j["appareil"]["courant"] == true);
    assert!(
        j["appareil"].get("cle_publique").is_none(),
        "la clé n'est jamais renvoyée"
    );
    assert!(j["appareil"].get("cle_empreinte").is_none());
}

#[tokio::test]
async fn mb4_jeton_copie_sans_la_cle_n_ecrit_pas_et_la_signature_est_liee_a_la_requete() {
    let Some(b) = banc().await else {
        return eprintln!("skip MB4 : ENT_DATABASE_URL");
    };
    let (email, _, jeton) = personne(&b).await;
    let (k, _) = lier(&b, &email, &jeton, true).await;

    // Le jeton seul n'écrit pas.
    let r = envoyer(
        &b,
        "POST",
        "/mobile/labo/echo",
        Some(&jeton),
        &[APPLI.into_pair(), ("idempotency-key", cle())],
        Some(&json!({"nom": "vol"})),
    )
    .await;
    assert_eq!(
        (r.statut, r.code().as_str()),
        (StatusCode::FORBIDDEN, "appareil.non_lie")
    );

    // Signature valide : l'écriture passe.
    let i = cle();
    let r = echo(&b, &k, &jeton, "ok", &i).await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte);

    // Sans Idempotency-Key, même signée.
    let r = signee(
        &b,
        &k,
        "POST",
        "/mobile/labo/echo",
        &jeton,
        Some(&json!({"nom": "x"})),
        None,
        false,
        0,
    )
    .await;
    assert_eq!(
        (r.statut, r.code().as_str()),
        (StatusCode::BAD_REQUEST, "idempotence.requise")
    );

    // Signature d'une autre clé, d'un autre corps, d'une autre clé d'idempotence, d'un autre chemin.
    let autre = CleAppareil::nouvelle();
    assert_eq!(
        echo(&b, &autre, &jeton, "ok", &cle()).await.statut,
        StatusCode::FORBIDDEN
    );
    let corps = json!({"nom": "ok"});
    let t = b.maintenant().timestamp_millis();
    let sur_autre_corps = k.en_tete(
        "POST",
        "/mobile/labo/echo",
        b"{\"nom\":\"autre\"}",
        &i,
        t,
        false,
    );
    let r = envoyer(
        &b,
        "POST",
        "/mobile/labo/echo",
        Some(&jeton),
        &[
            APPLI.into_pair(),
            ("x-scolia-signature", sur_autre_corps),
            ("idempotency-key", i.clone()),
        ],
        Some(&corps),
    )
    .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    let j2 = cle();
    let sur_autre_idem = k.en_tete(
        "POST",
        "/mobile/labo/echo",
        &serde_json::to_vec(&corps).unwrap(),
        &i,
        t,
        false,
    );
    let r = envoyer(
        &b,
        "POST",
        "/mobile/labo/echo",
        Some(&jeton),
        &[
            APPLI.into_pair(),
            ("x-scolia-signature", sur_autre_idem),
            ("idempotency-key", j2),
        ],
        Some(&corps),
    )
    .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    let sur_autre_chemin = k.en_tete(
        "POST",
        "/mobile/labo/emplacement",
        &serde_json::to_vec(&corps).unwrap(),
        &i,
        t,
        false,
    );
    let r = envoyer(
        &b,
        "POST",
        "/mobile/labo/echo",
        Some(&jeton),
        &[
            APPLI.into_pair(),
            ("x-scolia-signature", sur_autre_chemin),
            ("idempotency-key", i.clone()),
        ],
        Some(&corps),
    )
    .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);

    // Heure hors fenêtre (avant et après) et en-tête mal formé.
    let r = signee(
        &b,
        &k,
        "POST",
        "/mobile/labo/echo",
        &jeton,
        Some(&corps),
        Some(&cle()),
        false,
        121_000,
    )
    .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    let r = signee(
        &b,
        &k,
        "POST",
        "/mobile/labo/echo",
        &jeton,
        Some(&corps),
        Some(&cle()),
        false,
        -121_000,
    )
    .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    let r = envoyer(
        &b,
        "POST",
        "/mobile/labo/echo",
        Some(&jeton),
        &[
            APPLI.into_pair(),
            ("x-scolia-signature", "v1; n'importe quoi".into()),
            ("idempotency-key", cle()),
        ],
        Some(&corps),
    )
    .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);

    // Rejeu de la même requête signée : même clé d'idempotence = réponse rejouée, jamais une seconde exécution.
    let nom = format!("rejeu-{}", Uuid::new_v4());
    let i = cle();
    assert_eq!(
        echo(&b, &k, &jeton, &nom, &i).await.statut,
        StatusCode::CREATED
    );
    let r = echo(&b, &k, &jeton, &nom, &i).await;
    assert_eq!(r.statut, StatusCode::CREATED);
    assert_eq!(r.json()["execution"], 1);
}

#[tokio::test]
async fn mb4_lecture_sans_signature_seulement_dans_la_fenetre_de_quinze_minutes() {
    let Some(b) = banc().await else {
        return eprintln!("skip MB4 : ENT_DATABASE_URL");
    };
    let (email, _, jeton) = personne(&b).await;
    let (k, _) = lier(&b, &email, &jeton, true).await;
    let s = session_id(&b, &email).await;
    let lecture = |jeton: String| {
        let b = &b;
        async move {
            envoyer(
                b,
                "GET",
                "/mobile/appareils",
                Some(&jeton),
                &[APPLI.into_pair()],
                None,
            )
            .await
        }
    };
    // Juste après la liaison : fenêtre ouverte.
    assert_eq!(lecture(jeton.clone()).await.statut, StatusCode::OK);
    // 14 minutes plus tard : encore ouverte ; 16 minutes : fermée.
    b.avancer(14 * 60);
    assert_eq!(lecture(jeton.clone()).await.statut, StatusCode::OK);
    b.avancer(2 * 60);
    let r = lecture(jeton.clone()).await;
    assert_eq!(
        (r.statut, r.code().as_str()),
        (StatusCode::FORBIDDEN, "appareil.non_lie")
    );
    // Une lecture signée passe, et rouvre la fenêtre (la base note la signature à l'heure réelle ; le banc la recale).
    let r = signee(
        &b,
        &k,
        "GET",
        "/mobile/appareils",
        &jeton,
        None,
        None,
        false,
        0,
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte);
    fixer_derniere_signature(&b, s, b.maintenant()).await;
    assert_eq!(lecture(jeton.clone()).await.statut, StatusCode::OK);
    // Une lecture signée avec une signature fausse est refusée même dans la fenêtre.
    let r = signee(
        &b,
        &CleAppareil::nouvelle(),
        "GET",
        "/mobile/appareils",
        &jeton,
        None,
        None,
        false,
        0,
    )
    .await;
    assert_eq!(r.statut, StatusCode::FORBIDDEN);
    // La déconnexion reste possible sans signature.
    let r = envoyer(&b, "POST", "/auth/logout", Some(&jeton), &[], None).await;
    assert!(r.statut.is_success(), "{} {}", r.statut, r.texte);
}

#[tokio::test]
async fn mb4_les_sessions_web_et_non_liees_ne_changent_pas() {
    let Some(b) = banc().await else {
        return eprintln!("skip MB4 : ENT_DATABASE_URL");
    };
    let (_, _, jeton) = personne(&b).await;
    // Session mobile pas encore liée : écriture sans signature, comme avant.
    let r = envoyer(
        &b,
        "POST",
        "/mobile/labo/echo",
        Some(&jeton),
        &[APPLI.into_pair(), ("idempotency-key", cle())],
        Some(&json!({"nom": "libre"})),
    )
    .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte);
    // Politique par défaut lisible.
    let r = envoyer(
        &b,
        "GET",
        "/mobile/politique",
        Some(&jeton),
        &[APPLI.into_pair()],
        None,
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.json()["verrouillage_min"], 5);
    assert_eq!(r.json()["presence_grace_familles_s"], 0);
}

#[tokio::test]
async fn mb4_presence_du_titulaire_pour_les_gestes_sensibles() {
    let Some(b) = banc().await else {
        return eprintln!("skip MB4 : ENT_DATABASE_URL");
    };
    let (email, _, jeton) = personne(&b).await;
    let (k, id) = lier(&b, &email, &jeton, true).await;
    // Un second appareil de la même personne (autre session).
    let jeton2 = connecter(&b, &email).await;
    let s2 = session_id(&b, &email).await;
    let k2 = CleAppareil::nouvelle();
    let t = b.maintenant().timestamp_millis();
    let r = envoyer(
        &b,
        "POST",
        "/mobile/appareils",
        Some(&jeton2),
        &[APPLI.into_pair(), ("idempotency-key", cle())],
        Some(&corps_inscription(&k2, s2, t, true, true)),
    )
    .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte);
    let id2: Uuid = r.json()["appareil"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    // La connexion du second a-t-elle fermé la première ? Non : appareils différents, sessions différentes.
    let r = signee(
        &b,
        &k,
        "GET",
        "/mobile/appareils",
        &jeton,
        None,
        None,
        false,
        0,
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte);
    let liste = r.json();
    assert_eq!(liste.as_array().unwrap().len(), 2);
    assert_eq!(
        liste
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["courant"] == true)
            .count(),
        1
    );
    assert!(liste
        .as_array()
        .unwrap()
        .iter()
        .all(|a| a.get("cle_publique").is_none()));

    // Révoquer **l'autre** appareil sans présence : refusé ; avec présence : accepté.
    let chemin = format!("/mobile/appareils/{id2}/revoquer");
    let r = signee(
        &b,
        &k,
        "POST",
        &chemin,
        &jeton,
        None,
        Some(&cle()),
        false,
        0,
    )
    .await;
    assert_eq!(
        (r.statut, r.code().as_str()),
        (StatusCode::FORBIDDEN, "presence.requise")
    );
    // Un `p=1` dont la clé n'exige pas la présence est refusé (voir plus bas) ; ici la clé l'exige.
    let r = signee(&b, &k, "POST", &chemin, &jeton, None, Some(&cle()), true, 0).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte);
    assert_eq!(r.json()["etat"], "revoque");
    // La session du second appareil est morte.
    let r = signee(
        &b,
        &k2,
        "GET",
        "/mobile/appareils",
        &jeton2,
        None,
        None,
        false,
        0,
    )
    .await;
    assert_eq!(r.statut, StatusCode::UNAUTHORIZED);

    // Déclarer perdu est toujours un geste sensible, même pour l'appareil courant.
    let chemin = format!("/mobile/appareils/{id}/perdu");
    let r = signee(
        &b,
        &k,
        "POST",
        &chemin,
        &jeton,
        None,
        Some(&cle()),
        false,
        0,
    )
    .await;
    assert_eq!(
        (r.statut, r.code().as_str()),
        (StatusCode::FORBIDDEN, "presence.requise")
    );
    let r = signee(&b, &k, "POST", &chemin, &jeton, None, Some(&cle()), true, 0).await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte);
    assert_eq!(r.json()["etat"], "perdu");
    // Plus rien ne passe avec ce jeton.
    let r = signee(
        &b,
        &k,
        "GET",
        "/mobile/appareils",
        &jeton,
        None,
        None,
        false,
        0,
    )
    .await;
    assert_eq!(r.statut, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn mb4_revoquer_son_propre_appareil_ne_demande_pas_de_presence_et_un_inconnu_est_introuvable()
{
    let Some(b) = banc().await else {
        return eprintln!("skip MB4 : ENT_DATABASE_URL");
    };
    let (email, _, jeton) = personne(&b).await;
    let (k, id) = lier(&b, &email, &jeton, true).await;
    // Appareil d'une autre personne : introuvable (aucun oracle).
    let (email2, _, jeton2) = personne(&b).await;
    let (k2, id2) = lier(&b, &email2, &jeton2, true).await;
    let r = signee(
        &b,
        &k,
        "POST",
        &format!("/mobile/appareils/{id2}/revoquer"),
        &jeton,
        None,
        Some(&cle()),
        true,
        0,
    )
    .await;
    assert_eq!(
        (r.statut, r.code().as_str()),
        (StatusCode::NOT_FOUND, "objet.introuvable")
    );
    let r = signee(
        &b,
        &k,
        "POST",
        &format!("/mobile/appareils/{}/revoquer", Uuid::new_v4()),
        &jeton,
        None,
        Some(&cle()),
        true,
        0,
    )
    .await;
    assert_eq!(r.statut, StatusCode::NOT_FOUND);
    // L'appareil de l'autre personne est intact.
    let r = signee(
        &b,
        &k2,
        "GET",
        "/mobile/appareils",
        &jeton2,
        None,
        None,
        false,
        0,
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK);
    assert_eq!(r.json()[0]["etat"], "actif");
    // Se déconnecter de son propre appareil : sans présence.
    let r = signee(
        &b,
        &k,
        "POST",
        &format!("/mobile/appareils/{id}/revoquer"),
        &jeton,
        None,
        Some(&cle()),
        false,
        0,
    )
    .await;
    assert_eq!(r.statut, StatusCode::OK, "{}", r.texte);
    assert_eq!(r.json()["etat"], "revoque");
}

#[tokio::test]
async fn mb4_une_cle_sans_presence_ne_peut_pas_attester_la_presence() {
    let Some(b) = banc().await else {
        return eprintln!("skip MB4 : ENT_DATABASE_URL");
    };
    let (email, _, jeton) = personne(&b).await;
    let (k, _) = lier(&b, &email, &jeton, false).await;
    // `p=1` alors que l'appareil a déclaré une clé sans présence : refusé comme une signature fausse.
    let r = signee(
        &b,
        &k,
        "POST",
        "/mobile/labo/echo",
        &jeton,
        Some(&json!({"nom": "p"})),
        Some(&cle()),
        true,
        0,
    )
    .await;
    assert_eq!(
        (r.statut, r.code().as_str()),
        (StatusCode::FORBIDDEN, "appareil.non_lie")
    );
    let r = signee(
        &b,
        &k,
        "POST",
        "/mobile/labo/echo",
        &jeton,
        Some(&json!({"nom": "p"})),
        Some(&cle()),
        false,
        0,
    )
    .await;
    assert_eq!(r.statut, StatusCode::CREATED);
}

#[tokio::test]
async fn mb4_inscription_sans_verrou_garde_la_duree_du_web() {
    let Some(b) = banc().await else {
        return eprintln!("skip MB4 : ENT_DATABASE_URL");
    };
    let (email, _, jeton) = personne(&b).await;
    let s = session_id(&b, &email).await;
    let k = CleAppareil::nouvelle();
    let t = b.maintenant().timestamp_millis();
    let r = envoyer(
        &b,
        "POST",
        "/mobile/appareils",
        Some(&jeton),
        &[APPLI.into_pair(), ("idempotency-key", cle())],
        Some(&corps_inscription(&k, s, t, false, true)),
    )
    .await;
    assert_eq!(r.statut, StatusCode::CREATED, "{}", r.texte);
    assert_eq!(r.json()["duree"], "web");
    assert_eq!(r.json()["raison"], "sans_verrou");
    let secs: f64 = sqlx::query_scalar("SELECT extract(epoch FROM (expires_at - created_at))::float8 FROM ent_session WHERE id = $1")
        .bind(s)
        .fetch_one(&b.pool)
        .await
        .unwrap();
    assert!(secs <= 13.0 * 3600.0, "durée {secs}");
}

#[tokio::test]
async fn mb4_un_jeton_ancien_ne_peut_pas_associer_d_appareil() {
    let Some(b) = banc().await else {
        return eprintln!("skip MB4 : ENT_DATABASE_URL");
    };
    let (email, _, jeton) = personne(&b).await;
    let s = session_id(&b, &email).await;
    sqlx::query("UPDATE ent_session SET created_at = now() - interval '20 minutes' WHERE id = $1")
        .bind(s)
        .execute(&b.pool)
        .await
        .unwrap();
    let k = CleAppareil::nouvelle();
    let t = b.maintenant().timestamp_millis();
    let r = envoyer(
        &b,
        "POST",
        "/mobile/appareils",
        Some(&jeton),
        &[APPLI.into_pair(), ("idempotency-key", cle())],
        Some(&corps_inscription(&k, s, t, true, true)),
    )
    .await;
    assert_eq!(
        (r.statut, r.code().as_str()),
        (StatusCode::UNAUTHORIZED, "session.expiree")
    );
}
