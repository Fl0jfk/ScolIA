//! Socle 11, lot MB4 : appareil mobile, session liée, politique (base locale de test, feature `labo`).
//! Les durées sont des écarts entre deux colonnes de la même ligne (aucune heure réelle codée en dur).

use super::*;
use crate::auth_repo::PgAuthRepo;
use crate::mobile_appareil::{
    DureeAccordee, ErreurAppareil, InscriptionAppareil, PolitiqueMobile, RaisonDureeWeb,
    APPAREILS_ACTIFS_MAX,
};
use chrono::Duration;
use ent_auth::appareil_signature::testeur::CleAppareil;
use ent_auth::Role;
use uuid::Uuid;

const MDP: &str = "Mobile-Mb4-Pass-1!";

async fn ent() -> Option<PgEnt> {
    let url = crate::url_guard::url_labo_ou_echec()?;
    assert_local_postgres_url(&url).expect("ENT_DATABASE_URL doit être locale");
    let ent = PgEnt::connect(&url).await.expect("connect");
    ent.migrate().await.expect("migrate");
    Some(ent)
}

async fn compte(ent: &PgEnt, etab: Uuid) -> (String, Uuid) {
    let email = format!("mb4-{}@ent.local", Uuid::new_v4().simple());
    let u = ent
        .register_user(&email, MDP, None, etab, "prof")
        .await
        .expect("inscription");
    (email, u.id)
}

async fn session(
    ent: &PgEnt,
    user: Uuid,
    email: &str,
    etab: Uuid,
    client: ClientSession,
    assurance: AssuranceSession,
) -> SessionInfo {
    PgAuthRepo::new(ent.pool().clone())
        .issue_session(
            user,
            etab,
            email,
            Role::Prof.as_str(),
            &OptionsSession {
                client,
                assurance,
                ..Default::default()
            },
        )
        .await
        .expect("session")
}

async fn passkey_mobile(ent: &PgEnt, user: Uuid, email: &str, etab: Uuid) -> SessionInfo {
    session(
        ent,
        user,
        email,
        etab,
        ClientSession::Mobile,
        AssuranceSession::Passkey,
    )
    .await
}

fn cmd(
    etab: Uuid,
    user: Uuid,
    s: &SessionInfo,
    k: &CleAppareil,
    verrou: bool,
) -> InscriptionAppareil {
    InscriptionAppareil {
        etablissement_id: etab,
        compte_id: user,
        session_id: s.session_id,
        plateforme: "android".into(),
        libelle: "Téléphone de test".into(),
        modele_generique: Some("Pixel".into()),
        version_systeme: "16".into(),
        version_appli: "1.0.0".into(),
        cle_publique: k.cle_canonique(),
        cle_empreinte: k.empreinte(),
        cle_materielle: true,
        cle_presence: true,
        verrou_configure: verrou,
    }
}

async fn duree_accordee(ent: &PgEnt, session_id: Uuid) -> Duration {
    let secs: f64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM (expires_at - created_at))::float8 FROM ent_session WHERE id = $1",
    )
    .bind(session_id)
    .fetch_one(ent.pool())
    .await
    .expect("durée");
    Duration::milliseconds((secs * 1000.0) as i64)
}

async fn session_vivante(ent: &PgEnt, id: Uuid) -> bool {
    sqlx::query_scalar("SELECT revoked_at IS NULL FROM ent_session WHERE id = $1")
        .bind(id)
        .fetch_one(ent.pool())
        .await
        .expect("session")
}

/// DS2 / R-MO3 : une session mobile ouverte par passkey a la durée du web **tant qu'aucune clé d'appareil n'est
/// inscrite**, et la prolongation glissante ne court pas.
#[tokio::test]
async fn mobile_passkey_sans_appareil_a_la_duree_du_web() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (email, user) = compte(&ent, etab).await;
    let s = passkey_mobile(&ent, user, &email, etab).await;
    assert_eq!(s.client, ClientSession::Mobile);
    assert!(s.appareil_id.is_none());
    assert!(duree_accordee(&ent, s.session_id).await <= Duration::hours(13));
    // Prolongation glissante refusée sans appareil.
    sqlx::query("UPDATE ent_session SET last_seen_at = now() - interval '2 minutes' WHERE id = $1")
        .bind(s.session_id)
        .execute(ent.pool())
        .await
        .expect("forge");
    ent.resolve_session(&format!("Bearer {}", s.token))
        .await
        .expect("résolution");
    assert!(duree_accordee(&ent, s.session_id).await <= Duration::hours(13));
}

/// MB4 : passkey + clé d'appareil sur un téléphone verrouillé = durée mobile, glissante.
#[tokio::test]
async fn inscription_accorde_la_duree_mobile_et_lie_la_session() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (email, user) = compte(&ent, etab).await;
    let s = passkey_mobile(&ent, user, &email, etab).await;
    let k = CleAppareil::nouvelle();
    let r = ent
        .mob_inscrire_appareil(cmd(etab, user, &s, &k, true))
        .await
        .expect("inscription");
    assert_eq!(r.duree, DureeAccordee::Mobile);
    assert_eq!(r.appareil.etat, "actif");
    assert_eq!(r.appareil.cle_empreinte, k.empreinte());
    assert!(duree_accordee(&ent, s.session_id).await > Duration::days(80));
    let lue = ent
        .resolve_session(&format!("Bearer {}", s.token))
        .await
        .expect("résolution");
    assert_eq!(lue.appareil_id, Some(r.appareil.id));
    assert!(lue.derniere_signature_le.is_some());
    // La prolongation glissante court désormais.
    sqlx::query("UPDATE ent_session SET last_seen_at = now() - interval '2 minutes', expires_at = now() + interval '10 days' WHERE id = $1")
        .bind(s.session_id)
        .execute(ent.pool())
        .await
        .expect("forge");
    ent.resolve_session(&format!("Bearer {}", s.token))
        .await
        .expect("résolution");
    let reste: f64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM (expires_at - now()))::float8 FROM ent_session WHERE id = $1",
    )
    .bind(s.session_id)
    .fetch_one(ent.pool())
    .await
    .expect("reste");
    assert!(
        reste > 80.0 * 86400.0,
        "prolongation attendue, reste {reste} s"
    );
}

/// R-MO9 : un appareil sans verrou n'a pas la session longue ; session par mot de passe : idem.
#[tokio::test]
async fn sans_verrou_ou_sans_passkey_la_duree_reste_celle_du_web() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (email, user) = compte(&ent, etab).await;
    let s = passkey_mobile(&ent, user, &email, etab).await;
    let r = ent
        .mob_inscrire_appareil(cmd(etab, user, &s, &CleAppareil::nouvelle(), false))
        .await
        .expect("inscription");
    assert_eq!(r.duree, DureeAccordee::Web(RaisonDureeWeb::SansVerrou));
    assert!(duree_accordee(&ent, s.session_id).await <= Duration::hours(13));
    let mdp = session(
        &ent,
        user,
        &email,
        etab,
        ClientSession::Mobile,
        AssuranceSession::MotDePasse,
    )
    .await;
    let r = ent
        .mob_inscrire_appareil(cmd(etab, user, &mdp, &CleAppareil::nouvelle(), true))
        .await
        .expect("inscription");
    assert_eq!(r.duree, DureeAccordee::Web(RaisonDureeWeb::SansPasskey));
    assert!(duree_accordee(&ent, mdp.session_id).await <= Duration::hours(13));
}

/// Même personne, même clé, nouvelle session : l'appareil est le même, l'ancienne session est fermée ;
/// une autre personne ne peut pas s'approprier la clé ; une session ne se lie qu'à un appareil.
#[tokio::test]
async fn reinscription_unicite_et_session_unique_par_appareil() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (email, user) = compte(&ent, etab).await;
    let (email2, user2) = compte(&ent, etab).await;
    let k = CleAppareil::nouvelle();
    let s1 = passkey_mobile(&ent, user, &email, etab).await;
    let a1 = ent
        .mob_inscrire_appareil(cmd(etab, user, &s1, &k, true))
        .await
        .expect("1");
    let s2 = passkey_mobile(&ent, user, &email, etab).await;
    let a2 = ent
        .mob_inscrire_appareil(cmd(etab, user, &s2, &k, true))
        .await
        .expect("2");
    assert_eq!(a1.appareil.id, a2.appareil.id, "même clé = même appareil");
    assert!(
        !session_vivante(&ent, s1.session_id).await,
        "l'ancienne session est fermée"
    );
    assert!(session_vivante(&ent, s2.session_id).await);
    // Une autre personne avec la même clé.
    let s3 = passkey_mobile(&ent, user2, &email2, etab).await;
    assert_eq!(
        ent.mob_inscrire_appareil(cmd(etab, user2, &s3, &k, true))
            .await
            .unwrap_err(),
        ErreurAppareil::CleDejaInscrite
    );
    // Une session déjà liée ne se lie pas à un second appareil.
    assert_eq!(
        ent.mob_inscrire_appareil(cmd(etab, user, &s2, &CleAppareil::nouvelle(), true))
            .await
            .unwrap_err(),
        ErreurAppareil::SessionDejaLiee
    );
    // La session d'une autre personne n'est pas la mienne.
    assert_eq!(
        ent.mob_inscrire_appareil(cmd(etab, user, &s3, &CleAppareil::nouvelle(), true))
            .await
            .unwrap_err(),
        ErreurAppareil::SessionInvalide
    );
}

/// Une session d'enrôlement (portée limitée) ne lie aucun appareil.
#[tokio::test]
async fn session_d_enrolement_ne_lie_pas_d_appareil() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (email, user) = compte(&ent, etab).await;
    let s = PgAuthRepo::new(ent.pool().clone())
        .issue_session(
            user,
            etab,
            &email,
            Role::Prof.as_str(),
            &OptionsSession {
                client: ClientSession::Mobile,
                assurance: AssuranceSession::MotDePasse,
                portee: PorteeSession::Enrolement,
                ..Default::default()
            },
        )
        .await
        .expect("session");
    assert_eq!(
        ent.mob_inscrire_appareil(cmd(etab, user, &s, &CleAppareil::nouvelle(), true))
            .await
            .unwrap_err(),
        ErreurAppareil::SessionInvalide
    );
}

/// Révocation : appareil `revoque`, sessions fermées, notifications coupées ; jamais de réactivation ;
/// l'appareil d'une autre personne est introuvable ; « perdu » garde son motif.
#[tokio::test]
async fn revocation_ferme_les_sessions_et_les_notifications() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (email, user) = compte(&ent, etab).await;
    let (email2, user2) = compte(&ent, etab).await;
    let k = CleAppareil::nouvelle();
    let s = passkey_mobile(&ent, user, &email, etab).await;
    let a = ent
        .mob_inscrire_appareil(cmd(etab, user, &s, &k, true))
        .await
        .expect("inscription")
        .appareil;
    ent.register_push_device_for_actor(
        etab,
        user,
        "android",
        &format!("tok-{}", Uuid::new_v4()),
        None,
        s.session_id,
    )
    .await
    .expect("push");
    let actifs = |u| {
        let ent = &ent;
        async move {
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM ent_push_device WHERE etablissement_id = $1 AND user_id = $2 AND revoked_at IS NULL",
            )
            .bind(etab)
            .bind(u)
            .fetch_one(ent.pool())
            .await
            .expect("compte")
        }
    };
    assert_eq!(actifs(user).await, 1);

    // Une autre personne ne voit pas cet appareil.
    assert_eq!(
        ent.mob_revoquer_appareil(etab, user2, a.id, false)
            .await
            .unwrap_err(),
        ErreurAppareil::Introuvable
    );
    assert!(session_vivante(&ent, s.session_id).await);
    let _ = email2;

    let r = ent
        .mob_revoquer_appareil(etab, user, a.id, false)
        .await
        .expect("révocation");
    assert_eq!(
        (r.etat.as_str(), r.revoque_motif.as_deref()),
        ("revoque", Some("revocation_personne"))
    );
    assert!(!session_vivante(&ent, s.session_id).await);
    assert_eq!(
        actifs(user).await,
        0,
        "les notifications de la session sont coupées"
    );
    // Idempotent.
    let r2 = ent
        .mob_revoquer_appareil(etab, user, a.id, false)
        .await
        .expect("2e révocation");
    assert_eq!(r2.etat, "revoque");
    // Le même téléphone ne se réinscrit pas avec la même clé.
    let s2 = passkey_mobile(&ent, user, &email, etab).await;
    assert_eq!(
        ent.mob_inscrire_appareil(cmd(etab, user, &s2, &k, true))
            .await
            .unwrap_err(),
        ErreurAppareil::AppareilNonActif
    );
    // Il le peut avec une nouvelle clé (R-MO8).
    ent.mob_inscrire_appareil(cmd(etab, user, &s2, &CleAppareil::nouvelle(), true))
        .await
        .expect("nouvelle clé");
}

#[tokio::test]
async fn perte_declaree_garde_son_motif() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (email, user) = compte(&ent, etab).await;
    let s = passkey_mobile(&ent, user, &email, etab).await;
    let a = ent
        .mob_inscrire_appareil(cmd(etab, user, &s, &CleAppareil::nouvelle(), true))
        .await
        .expect("inscription")
        .appareil;
    let r = ent
        .mob_revoquer_appareil(etab, user, a.id, true)
        .await
        .expect("perte");
    assert_eq!(
        (r.etat.as_str(), r.revoque_motif.as_deref()),
        ("perdu", Some("perte"))
    );
    assert!(!session_vivante(&ent, s.session_id).await);
    // Une révocation ultérieure ne réécrit pas l'état.
    let r = ent
        .mob_revoquer_appareil(etab, user, a.id, false)
        .await
        .expect("rejeu");
    assert_eq!(r.etat, "perdu");
}

/// Garde-fous de la base : clé et titulaire immuables, jamais de suppression, état non réversible.
#[tokio::test]
async fn la_base_garde_la_cle_le_titulaire_et_l_etat() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (email, user) = compte(&ent, etab).await;
    let (_, autre) = compte(&ent, etab).await;
    let s = passkey_mobile(&ent, user, &email, etab).await;
    let a = ent
        .mob_inscrire_appareil(cmd(etab, user, &s, &CleAppareil::nouvelle(), true))
        .await
        .expect("inscription")
        .appareil;
    let autre_cle = CleAppareil::nouvelle();
    for (sql, lie) in [
        (
            "UPDATE ent_mob_appareil SET cle_publique = $2 WHERE id = $1",
            autre_cle.cle_canonique(),
        ),
        (
            "UPDATE ent_mob_appareil SET cle_empreinte = $2 WHERE id = $1",
            autre_cle.empreinte(),
        ),
        (
            "UPDATE ent_mob_appareil SET compte_id = $2::uuid WHERE id = $1",
            autre.to_string(),
        ),
    ] {
        assert!(
            sqlx::query(sql)
                .bind(a.id)
                .bind(lie)
                .execute(ent.pool())
                .await
                .is_err(),
            "{sql}"
        );
    }
    assert!(sqlx::query("DELETE FROM ent_mob_appareil WHERE id = $1")
        .bind(a.id)
        .execute(ent.pool())
        .await
        .is_err());
    ent.mob_revoquer_appareil(etab, user, a.id, false)
        .await
        .expect("révocation");
    assert!(
        sqlx::query(
            "UPDATE ent_mob_appareil SET etat = 'actif', revoque_motif = NULL WHERE id = $1"
        )
        .bind(a.id)
        .execute(ent.pool())
        .await
        .is_err(),
        "un appareil révoqué ne redevient pas actif"
    );
    // Cohérence état / motif.
    assert!(sqlx::query("UPDATE ent_mob_appareil SET revoque_motif = 'perte' WHERE id = (SELECT id FROM ent_mob_appareil WHERE etat='actif' AND etablissement_id = $1 LIMIT 1)")
        .bind(etab)
        .execute(ent.pool())
        .await
        .map(|r| r.rows_affected() == 0)
        .unwrap_or(true));
}

#[tokio::test]
async fn plafond_d_appareils_actifs_et_liste_de_la_personne() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (email, user) = compte(&ent, etab).await;
    let (email2, user2) = compte(&ent, etab).await;
    for _ in 0..APPAREILS_ACTIFS_MAX {
        let s = passkey_mobile(&ent, user, &email, etab).await;
        ent.mob_inscrire_appareil(cmd(etab, user, &s, &CleAppareil::nouvelle(), true))
            .await
            .expect("inscription");
    }
    let s = passkey_mobile(&ent, user, &email, etab).await;
    assert_eq!(
        ent.mob_inscrire_appareil(cmd(etab, user, &s, &CleAppareil::nouvelle(), true))
            .await
            .unwrap_err(),
        ErreurAppareil::TropDAppareils
    );
    assert_eq!(
        ent.mob_lister_appareils(etab, user)
            .await
            .expect("liste")
            .len() as i64,
        APPAREILS_ACTIFS_MAX
    );
    // Un autre établissement ou une autre personne ne voit rien.
    assert!(ent
        .mob_lister_appareils(etab, user2)
        .await
        .expect("liste")
        .is_empty());
    assert!(ent
        .mob_lister_appareils(Uuid::new_v4(), user)
        .await
        .expect("liste")
        .is_empty());
    let _ = email2;
}

#[tokio::test]
async fn un_appareil_se_lit_dans_son_etablissement_seulement() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (email, user) = compte(&ent, etab).await;
    let s = passkey_mobile(&ent, user, &email, etab).await;
    let a = ent
        .mob_inscrire_appareil(cmd(etab, user, &s, &CleAppareil::nouvelle(), true))
        .await
        .expect("inscription")
        .appareil;
    assert!(ent.mob_appareil_par_id(etab, a.id).await.unwrap().is_some());
    assert!(ent
        .mob_appareil_par_id(Uuid::new_v4(), a.id)
        .await
        .unwrap()
        .is_none());
}

/// La dernière signature est amortie (une écriture par intervalle) et croissante sur l'heure signée : une signature
/// rejouée n'ouvre pas une nouvelle fenêtre de lecture.
#[tokio::test]
async fn derniere_signature_amortie_et_non_rejouable() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (email, user) = compte(&ent, etab).await;
    let s = passkey_mobile(&ent, user, &email, etab).await;
    let a = ent
        .mob_inscrire_appareil(cmd(etab, user, &s, &CleAppareil::nouvelle(), true))
        .await
        .expect("inscription")
        .appareil;
    let lire = || async {
        sqlx::query_as::<_, (chrono::DateTime<chrono::Utc>, Option<i64>)>(
            "SELECT derniere_signature_le, derniere_signature_t_ms FROM ent_session WHERE id = $1",
        )
        .bind(s.session_id)
        .fetch_one(ent.pool())
        .await
        .expect("lecture")
    };
    let (t0, _) = lire().await;
    ent.mob_noter_signature(etab, s.session_id, a.id, 1_000)
        .await
        .expect("note");
    assert_eq!(lire().await.0, t0, "dans l'intervalle : aucune écriture");
    let vieillir = || async {
        sqlx::query("UPDATE ent_session SET derniere_signature_le = now() - interval '5 minutes' WHERE id = $1")
            .bind(s.session_id)
            .execute(ent.pool())
            .await
            .expect("forge");
    };
    vieillir().await;
    let ancienne = lire().await.0;
    ent.mob_noter_signature(etab, s.session_id, a.id, 1_000)
        .await
        .expect("note");
    let (le, t) = lire().await;
    assert!(le > ancienne);
    assert_eq!(t, Some(1_000));
    // Rejeu de la même signature (même heure), ou d'une plus ancienne : la fenêtre ne se rouvre pas.
    vieillir().await;
    let ancienne = lire().await.0;
    for rejeu in [1_000, 999, 1] {
        ent.mob_noter_signature(etab, s.session_id, a.id, rejeu)
            .await
            .expect("rejeu");
        assert_eq!(lire().await.0, ancienne, "t = {rejeu} ne rouvre rien");
    }
    // Une heure plus récente la rouvre.
    ent.mob_noter_signature(etab, s.session_id, a.id, 1_001)
        .await
        .expect("nouvelle");
    assert!(lire().await.0 > ancienne);
}

/// Une clé ne s'inscrit que dans les minutes qui suivent l'ouverture de la session : un jeton ancien ne reçoit
/// pas la durée longue.
#[tokio::test]
async fn inscription_refusee_sur_une_session_ancienne() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (email, user) = compte(&ent, etab).await;
    let s = passkey_mobile(&ent, user, &email, etab).await;
    sqlx::query("UPDATE ent_session SET created_at = now() - interval '20 minutes' WHERE id = $1")
        .bind(s.session_id)
        .execute(ent.pool())
        .await
        .expect("forge");
    assert_eq!(
        ent.mob_inscrire_appareil(cmd(etab, user, &s, &CleAppareil::nouvelle(), true))
            .await
            .unwrap_err(),
        ErreurAppareil::SessionAncienne
    );
    assert!(
        duree_accordee(&ent, s.session_id).await <= Duration::hours(13) + Duration::minutes(20)
    );
    let lue = ent
        .resolve_session(&format!("Bearer {}", s.token))
        .await
        .expect("lecture");
    assert!(lue.appareil_id.is_none());
}

/// Une session liée qui n'a pas reçu la durée longue (téléphone sans verrou) ne se prolonge pas à l'usage.
#[tokio::test]
async fn session_liee_sans_duree_longue_ne_se_prolonge_pas() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (email, user) = compte(&ent, etab).await;
    let s = passkey_mobile(&ent, user, &email, etab).await;
    let r = ent
        .mob_inscrire_appareil(cmd(etab, user, &s, &CleAppareil::nouvelle(), false))
        .await
        .expect("inscription");
    assert_eq!(r.duree, DureeAccordee::Web(RaisonDureeWeb::SansVerrou));
    sqlx::query("UPDATE ent_session SET last_seen_at = now() - interval '2 minutes' WHERE id = $1")
        .bind(s.session_id)
        .execute(ent.pool())
        .await
        .expect("forge");
    let avant = duree_accordee(&ent, s.session_id).await;
    let lue = ent
        .resolve_session(&format!("Bearer {}", s.token))
        .await
        .expect("lecture");
    assert_eq!(lue.appareil_id, Some(r.appareil.id));
    assert_eq!(
        duree_accordee(&ent, s.session_id).await,
        avant,
        "aucune prolongation"
    );
    assert!(avant <= Duration::hours(13));
}

#[tokio::test]
async fn politique_par_defaut_puis_definie_et_bornee() {
    let Some(ent) = ent().await else { return };
    let etab = Uuid::new_v4();
    let (_, user) = compte(&ent, etab).await;
    assert_eq!(
        ent.mob_politique(etab).await.expect("défaut"),
        PolitiqueMobile::default()
    );
    let p = PolitiqueMobile {
        verrouillage_min: 2,
        pause_eleves: "recreation".into(),
        presence_grace_personnels_s: 30,
        ..PolitiqueMobile::default()
    };
    ent.mob_definir_politique(etab, user, &p)
        .await
        .expect("définir");
    assert_eq!(ent.mob_politique(etab).await.expect("lue"), p);
    // Une autre établissement garde les défauts.
    assert_eq!(
        ent.mob_politique(Uuid::new_v4()).await.unwrap(),
        PolitiqueMobile::default()
    );
    for mauvaise in [
        PolitiqueMobile {
            verrouillage_min: 0,
            ..PolitiqueMobile::default()
        },
        PolitiqueMobile {
            verrouillage_min: 16,
            ..PolitiqueMobile::default()
        },
        PolitiqueMobile {
            pause_eleves: "jamais".into(),
            ..PolitiqueMobile::default()
        },
        PolitiqueMobile {
            presence_grace_familles_s: 301,
            ..PolitiqueMobile::default()
        },
    ] {
        assert!(ent
            .mob_definir_politique(etab, user, &mauvaise)
            .await
            .is_err());
    }
    assert_eq!(ent.mob_politique(etab).await.expect("inchangée"), p);
}
