//! Socle 11, lot MB4 : appareil mobile, session liée et présence du titulaire
//! (`docs/socles/11_MB4_LIVRAISON.md`, `docs/socles/11_MOBILE.md` §9.4, R-MO3, R-MO5, R-MO48).
//!
//! Deux éléments :
//!
//! 1. **La couche [`signature_appareil`]**, posée dans [`crate::app`] à l'intérieur de la résolution de session et à
//!    l'extérieur du registre d'idempotence. Elle ne s'applique qu'à une session **liée** à un appareil
//!    (`ent_session.appareil_id`) ; une session web ou une session mobile pas encore liée passe sans rien changer.
//!    Pour une session liée :
//!    - **écriture** (`POST`, `PUT`, `PATCH`, `DELETE`) : `X-ScolIA-Signature` valide **et** `Idempotency-Key` exigés,
//!      sinon `403 appareil.non_lie` (ou `400 idempotence.requise`) ; un jeton copié sans la clé n'écrit jamais ;
//!    - **lecture** : signature valide, ou à défaut une requête signée de la même session il y a moins de 15 minutes
//!      (R-MO5) ; sinon `403 appareil.non_lie` ;
//!    - la signature atteste la présence du titulaire (`p=1`) seulement si l'appareil a déclaré une clé qui l'exige ;
//!      sinon la requête est refusée comme une signature fausse ;
//!    - un appareil qui n'est plus `actif` n'écrit ni ne lit.
//! 2. **Les routes `/mobile/appareils`** : inscrire l'appareil (preuve de possession de la clé, durée mobile accordée si
//!    passkey et verrou), lister « Mes appareils », révoquer, déclarer perdu, et `GET /mobile/politique`.
//!
//! Le geste ★ se déclare par l'extracteur [`PresenceTitulaire`] : une route qui le prend en argument répond
//! `403 presence.requise` quand la session est liée et que la requête n'atteste pas la présence. Une session sans
//! appareil (web) n'est pas concernée : le web a ses propres confirmations.

use crate::auth::{EntSession, SessionPreResolue};
use crate::enveloppe::avec_code;
use crate::AppState;
use axum::body::Body;
use axum::extract::{FromRequestParts, Path, Request, State};
use axum::http::request::Parts;
use axum::http::{Method, Response, StatusCode};
use axum::middleware::Next;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use ent_auth::appareil_signature as sig;
use ent_db::mobile_appareil::{
    AppareilMobile, DureeAccordee, ErreurAppareil, InscriptionAppareil, PolitiqueMobile,
    RaisonDureeWeb, LECTURE_SANS_SIGNATURE_S,
};
use ent_types::erreurs::CodeErreur;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// En-tête de signature de la clé d'appareil.
pub const EN_TETE_SIGNATURE: &str = "x-scolia-signature";

/// Routes qu'une session liée atteint même sans signature (fermer sa propre session ne peut rien voler).
const EXEMPTES: &[&str] = &["/auth/logout"];

/// Signature vérifiée de la requête en cours (extension posée par [`signature_appareil`]).
#[derive(Debug, Clone, Copy)]
pub struct SignatureVerifiee {
    pub appareil_id: Uuid,
    /// La requête atteste la présence du titulaire (clé exigeant la présence, signature `p=1`).
    pub presence: bool,
    /// `false` pour une lecture admise sans signature (fenêtre de 15 minutes).
    pub signee: bool,
}

fn est_ecriture(m: &Method) -> bool {
    matches!(
        *m,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

fn non_lie(msg: &'static str) -> Response<Body> {
    avec_code(CodeErreur::AppareilNonLie, msg)
}

/// Couche de signature (voir l'en-tête du module).
pub async fn signature_appareil(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response<Body> {
    let Some(info) = req
        .extensions()
        .get::<SessionPreResolue>()
        .map(|s| s.0.clone())
    else {
        return next.run(req).await;
    };
    let Some(appareil_id) = info.appareil_id else {
        return next.run(req).await;
    };
    if EXEMPTES.contains(&req.uri().path()) {
        return next.run(req).await;
    }
    let ecriture = est_ecriture(req.method());
    let maintenant = (state.horloge)();

    let appareil = match state
        .ent
        .mob_appareil_par_id(info.etablissement_id, appareil_id)
        .await
    {
        Ok(Some(a)) if a.etat == "actif" && a.compte_id == info.user_id => a,
        Ok(_) => return non_lie("Cet appareil n'est plus associé à votre compte."),
        Err(_) => {
            return avec_code(
                CodeErreur::ServiceMaintenance,
                "Service momentanément indisponible.",
            )
        }
    };

    let en_tete = req
        .headers()
        .get(EN_TETE_SIGNATURE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let cle_idem = req
        .headers()
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim().to_string())
        .unwrap_or_default();

    let Some(en_tete) = en_tete else {
        // Sans signature : écriture jamais ; lecture seulement dans la fenêtre qui suit une requête signée.
        let fenetre_ouverte = !ecriture
            && info
                .derniere_signature_le
                .is_some_and(|t| (maintenant - t).num_seconds().abs() <= LECTURE_SANS_SIGNATURE_S);
        if !fenetre_ouverte {
            return non_lie("La requête n'est pas signée par l'appareil.");
        }
        let mut req = req;
        req.extensions_mut().insert(SignatureVerifiee {
            appareil_id,
            presence: false,
            signee: false,
        });
        return next.run(req).await;
    };

    if ecriture && cle_idem.is_empty() {
        return avec_code(
            CodeErreur::IdempotenceRequise,
            "L'en-tête Idempotency-Key est obligatoire sur une écriture signée.",
        );
    }
    let Ok(e) = sig::lire_en_tete(&en_tete) else {
        return non_lie("Signature d'appareil illisible.");
    };
    if e.empreinte_cle != appareil.cle_empreinte
        || (e.presence && !appareil.cle_presence)
        || sig::heure_dans_la_fenetre(e.heure_ms, maintenant.timestamp_millis()).is_err()
    {
        return non_lie("Signature d'appareil refusée.");
    }

    let (parts, corps) = req.into_parts();
    let octets = if ecriture {
        match axum::body::to_bytes(corps, crate::max_body_bytes()).await {
            Ok(o) => o,
            Err(_) => {
                return avec_code(
                    CodeErreur::CorpsTropGros,
                    "Le contenu envoyé est trop volumineux.",
                )
            }
        }
    } else {
        axum::body::Bytes::new()
    };
    let chemin = parts
        .uri
        .path_and_query()
        .map(|p| p.as_str().to_string())
        .unwrap_or_else(|| parts.uri.path().to_string());
    let message = sig::message_requete(
        parts.method.as_str(),
        &chemin,
        &octets,
        &cle_idem,
        e.heure_ms,
        e.presence,
    );
    if sig::verifier(&appareil.cle_publique, &message, &e.signature).is_err() {
        return non_lie("Signature d'appareil refusée.");
    }
    if state
        .ent
        .mob_noter_signature(
            info.etablissement_id,
            info.session_id,
            appareil_id,
            e.heure_ms,
        )
        .await
        .is_err()
    {
        return avec_code(
            CodeErreur::ServiceMaintenance,
            "Service momentanément indisponible.",
        );
    }
    let corps = if ecriture {
        Body::from(octets)
    } else {
        Body::empty()
    };
    let mut req = Request::from_parts(parts, corps);
    req.extensions_mut().insert(SignatureVerifiee {
        appareil_id,
        presence: e.presence,
        signee: true,
    });
    next.run(req).await
}

/// Extracteur d'un geste ★ : exige la présence du titulaire quand la session est liée à un appareil.
#[derive(Debug, Clone, Copy)]
pub struct PresenceTitulaire;

impl FromRequestParts<AppState> for PresenceTitulaire {
    type Rejection = Response<Body>;

    async fn from_request_parts(parts: &mut Parts, _: &AppState) -> Result<Self, Self::Rejection> {
        let liee = parts
            .extensions
            .get::<SessionPreResolue>()
            .is_some_and(|s| s.0.appareil_id.is_some());
        if !liee {
            return Ok(Self);
        }
        match parts.extensions.get::<SignatureVerifiee>() {
            Some(s) if s.signee && s.presence => Ok(Self),
            _ => Err(avec_code(
                CodeErreur::PresenceRequise,
                "Une confirmation de votre présence est nécessaire.",
            )),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Routes
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InscriptionDto {
    plateforme: String,
    libelle: String,
    #[serde(default)]
    modele_generique: Option<String>,
    version_systeme: String,
    version_appli: String,
    /// SPKI DER (Android) ou point X9.62 non compressé (iOS), en base64.
    cle_publique: String,
    cle_materielle: bool,
    cle_presence: bool,
    verrou_configure: bool,
    /// Heure du serveur estimée par l'appli (ms), signée avec la clé.
    heure_ms: i64,
    /// Signature ECDSA (DER, base64url) de `scolia-enrol-v1`, session, clé canonique, heure.
    preuve: String,
}

#[derive(Serialize)]
struct AppareilDto {
    id: Uuid,
    plateforme: String,
    libelle: String,
    modele_generique: Option<String>,
    version_systeme: String,
    version_appli: String,
    cle_materielle: bool,
    cle_presence: bool,
    verrou_configure: bool,
    signal_modifie: bool,
    attestation: String,
    inscrit_le: DateTime<Utc>,
    dernier_contact_le: DateTime<Utc>,
    etat: String,
    etat_le: DateTime<Utc>,
    revoque_motif: Option<String>,
    /// L'appareil qui fait la requête.
    courant: bool,
}

fn dto(a: AppareilMobile, courant: Option<Uuid>) -> AppareilDto {
    AppareilDto {
        courant: courant == Some(a.id),
        id: a.id,
        plateforme: a.plateforme,
        libelle: a.libelle,
        modele_generique: a.modele_generique,
        version_systeme: a.version_systeme,
        version_appli: a.version_appli,
        cle_materielle: a.cle_materielle,
        cle_presence: a.cle_presence,
        verrou_configure: a.verrou_configure,
        signal_modifie: a.signal_modifie,
        attestation: a.attestation,
        inscrit_le: a.inscrit_le,
        dernier_contact_le: a.dernier_contact_le,
        etat: a.etat,
        etat_le: a.etat_le,
        revoque_motif: a.revoque_motif,
    }
}

#[derive(Serialize)]
struct InscriptionReponse {
    appareil: AppareilDto,
    /// `mobile` (90 jours glissants) ou `web` (durée du web).
    duree: &'static str,
    /// Pourquoi la durée est celle du web : `sans_verrou` ou `sans_passkey`.
    raison: Option<&'static str>,
}

fn texte_propre(v: &str, max: usize) -> Option<String> {
    let t = v.trim();
    (!t.is_empty() && t.chars().count() <= max && !t.chars().any(char::is_control))
        .then(|| t.to_string())
}

fn erreur(e: ErreurAppareil) -> Response<Body> {
    match e {
        ErreurAppareil::SessionInvalide => {
            avec_code(CodeErreur::SessionRevoquee, "Session invalide.")
        }
        // Reconnexion demandée : l'appli revient à l'écran de connexion et recommence l'association.
        ErreurAppareil::SessionAncienne => avec_code(
            CodeErreur::SessionExpiree,
            "Reconnectez-vous pour associer cet appareil.",
        ),
        ErreurAppareil::CleDejaInscrite
        | ErreurAppareil::AppareilNonActif
        | ErreurAppareil::SessionDejaLiee => avec_code(
            CodeErreur::ObjetConflit,
            "Cet appareil ne peut pas être associé tel quel.",
        ),
        ErreurAppareil::TropDAppareils => avec_code(
            CodeErreur::RegleNonRespectee,
            "Trop d'appareils actifs : révoquez-en un avant d'en ajouter.",
        ),
        ErreurAppareil::Introuvable => {
            avec_code(CodeErreur::ObjetIntrouvable, "Élément introuvable.")
        }
        ErreurAppareil::Infra => avec_code(
            CodeErreur::ServiceMaintenance,
            "Service momentanément indisponible.",
        ),
    }
}

async fn inscrire(
    State(state): State<AppState>,
    s: EntSession,
    Json(b): Json<InscriptionDto>,
) -> Response<Body> {
    let invalide = |m: &'static str| avec_code(CodeErreur::ChampInvalide, m);
    if !matches!(b.plateforme.as_str(), "ios" | "android") {
        return invalide("Plateforme inconnue.");
    }
    let (Some(libelle), Some(version_systeme), Some(version_appli)) = (
        texte_propre(&b.libelle, 60),
        texte_propre(&b.version_systeme, 40),
        texte_propre(&b.version_appli, 40),
    ) else {
        return invalide("Libellé ou version invalide.");
    };
    let modele = match b.modele_generique.as_deref() {
        None => None,
        Some(m) => match texte_propre(m, 40) {
            Some(m) => Some(m),
            None => return invalide("Modèle invalide."),
        },
    };
    let Ok(cle) = sig::canoniser_cle_publique_texte(&b.cle_publique) else {
        return invalide("Clé publique invalide.");
    };
    let Ok(empreinte) = sig::empreinte_cle(&cle) else {
        return invalide("Clé publique invalide.");
    };
    // Preuve de possession : la clé privée a signé cette session, cette clé et cette heure.
    if sig::heure_dans_la_fenetre(b.heure_ms, (state.horloge)().timestamp_millis()).is_err() {
        return non_lie("Heure de la preuve hors fenêtre.");
    }
    let Ok(preuve) = base64_url(&b.preuve) else {
        return non_lie("Preuve de possession invalide.");
    };
    let message = sig::message_inscription(&s.session_id.to_string(), &cle, b.heure_ms);
    if sig::verifier(&cle, &message, &preuve).is_err() {
        return non_lie("Preuve de possession invalide.");
    }
    match state
        .ent
        .mob_inscrire_appareil(InscriptionAppareil {
            etablissement_id: s.etablissement_id,
            compte_id: s.user_id,
            session_id: s.session_id,
            plateforme: b.plateforme,
            libelle,
            modele_generique: modele,
            version_systeme,
            version_appli,
            cle_publique: cle,
            cle_empreinte: empreinte,
            cle_materielle: b.cle_materielle,
            cle_presence: b.cle_presence,
            verrou_configure: b.verrou_configure,
        })
        .await
    {
        Ok(r) => {
            let (duree, raison) = match r.duree {
                DureeAccordee::Mobile => ("mobile", None),
                DureeAccordee::Web(RaisonDureeWeb::SansVerrou) => ("web", Some("sans_verrou")),
                DureeAccordee::Web(RaisonDureeWeb::SansPasskey) => ("web", Some("sans_passkey")),
            };
            let id = r.appareil.id;
            (
                StatusCode::CREATED,
                Json(InscriptionReponse {
                    appareil: dto(r.appareil, Some(id)),
                    duree,
                    raison,
                }),
            )
                .into_response()
        }
        Err(e) => erreur(e),
    }
}

fn base64_url(t: &str) -> Result<Vec<u8>, ()> {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(t.trim().trim_end_matches('='))
        .map_err(|_| ())
}

async fn lister(
    State(state): State<AppState>,
    s: EntSession,
    req_info: AppareilCourant,
) -> Response<Body> {
    match state
        .ent
        .mob_lister_appareils(s.etablissement_id, s.user_id)
        .await
    {
        Ok(l) => Json(
            l.into_iter()
                .map(|a| dto(a, req_info.0))
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(e) => erreur(e),
    }
}

/// Appareil qui lie la session de la requête (pour marquer « cet appareil » dans la liste).
struct AppareilCourant(Option<Uuid>);

impl FromRequestParts<AppState> for AppareilCourant {
    type Rejection = Response<Body>;
    async fn from_request_parts(parts: &mut Parts, _: &AppState) -> Result<Self, Self::Rejection> {
        Ok(Self(
            parts
                .extensions
                .get::<SessionPreResolue>()
                .and_then(|s| s.0.appareil_id),
        ))
    }
}

async fn revoquer(
    State(state): State<AppState>,
    s: EntSession,
    courant: AppareilCourant,
    Path(id): Path<Uuid>,
    presence: Result<PresenceTitulaire, Response<Body>>,
) -> Response<Body> {
    agir(state, s, courant, id, false, presence).await
}

async fn perdu(
    State(state): State<AppState>,
    s: EntSession,
    courant: AppareilCourant,
    Path(id): Path<Uuid>,
    presence: Result<PresenceTitulaire, Response<Body>>,
) -> Response<Body> {
    agir(state, s, courant, id, true, presence).await
}

/// Révocation ou perte : geste ★ sauf pour l'appareil courant (se déconnecter de son propre appareil ne demande pas de
/// confirmation de plus que la session déjà signée).
async fn agir(
    state: AppState,
    s: EntSession,
    courant: AppareilCourant,
    id: Uuid,
    perdu: bool,
    presence: Result<PresenceTitulaire, Response<Body>>,
) -> Response<Body> {
    // Une personne qui déclare son téléphone perdu depuis cet appareil-ci n'est pas distinguée : la perte est un geste ★.
    let exige = perdu || courant.0 != Some(id);
    if exige {
        if let Err(refus) = presence {
            return refus;
        }
    }
    match state
        .ent
        .mob_revoquer_appareil(s.etablissement_id, s.user_id, id, perdu)
        .await
    {
        Ok(a) => Json(dto(a, courant.0)).into_response(),
        Err(e) => erreur(e),
    }
}

#[derive(Serialize)]
struct PolitiqueDto {
    verrouillage_min: i16,
    apercus_defaut: String,
    postes_partages: bool,
    refuser_appareil_modifie_c2: bool,
    pause_eleves: String,
    presence_grace_familles_s: i16,
    presence_grace_personnels_s: i16,
}

impl From<PolitiqueMobile> for PolitiqueDto {
    fn from(p: PolitiqueMobile) -> Self {
        Self {
            verrouillage_min: p.verrouillage_min,
            apercus_defaut: p.apercus_defaut,
            postes_partages: p.postes_partages,
            refuser_appareil_modifie_c2: p.refuser_appareil_modifie_c2,
            pause_eleves: p.pause_eleves,
            presence_grace_familles_s: p.presence_grace_familles_s,
            presence_grace_personnels_s: p.presence_grace_personnels_s,
        }
    }
}

async fn politique(State(state): State<AppState>, s: EntSession) -> Response<Body> {
    match state.ent.mob_politique(s.etablissement_id).await {
        Ok(p) => Json(PolitiqueDto::from(p)).into_response(),
        Err(e) => erreur(e),
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/mobile/appareils", post(inscrire).get(lister))
        .route("/mobile/appareils/{id}/revoquer", post(revoquer))
        .route("/mobile/appareils/{id}/perdu", post(perdu))
        .route("/mobile/politique", get(politique))
}
