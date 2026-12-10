//! Socle 11, lot MB4 : clé d'appareil et signature des requêtes (`docs/socles/11_MB4_LIVRAISON.md`).
//!
//! L'appli crée à la première connexion une paire de clés **ECDSA P-256** dans le Keystore (Android) ou la Secure
//! Enclave (iOS) ; seule la clé publique quitte l'appareil. Chaque écriture, chaque lot hors ligne et chaque
//! renouvellement de bail porte un en-tête `X-ScolIA-Signature` (format proche de DPoP, RFC 9449) :
//!
//! ```text
//! X-ScolIA-Signature: v1; kid=<empreinte de la clé>; t=<ms depuis 1970>; p=<0|1>; sig=<ECDSA SHA-256 DER, base64url>
//! ```
//!
//! Le message signé est, octet pour octet :
//!
//! ```text
//! scolia-sig-v1\n<MÉTHODE>\n<chemin?requête>\n<sha256 hexadécimal du corps>\n<Idempotency-Key ou vide>\n<t>\n<p>
//! ```
//!
//! - `t` est l'heure **du serveur** estimée par l'appli (en-tête `Date` de la dernière réponse) ; le serveur refuse
//!   un écart supérieur à [`FENETRE_MS`] (une signature capturée ne sert plus au-delà, et l'`Idempotency-Key`
//!   signée empêche de rejouer l'écriture dans la fenêtre : la même clé rejoue la réponse, jamais l'effet) ;
//! - `p=1` atteste que **le titulaire était présent** (biométrie ou code de l'appareil à cet instant : clé créée avec
//!   `userPresence` / `setUserAuthenticationParameters(0, …)`). Le serveur n'accorde cette valeur qu'à un appareil dont la
//!   clé a été déclarée à l'inscription comme exigeant la présence (R-MO48) ;
//! - le corps est lié par son empreinte, le chemin avec sa requête : la signature ne vaut que pour cette requête.
//!
//! La clé publique est reçue en SPKI DER (Android `getEncoded()`) ou en point non compressé X9.62 de 65 octets (iOS
//! `SecKeyCopyExternalRepresentation`), et conservée sous une seule forme : le point non compressé en base64url sans
//! remplissage. L'**empreinte** de la clé (`kid`) est le SHA-256 hexadécimal de ce point.
//!
//! Ce module ne touche ni réseau ni base : fonctions pures, testées par des vecteurs et par des signatures produites
//! avec la même bibliothèque que celle qui vérifie.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use openssl::bn::BigNumContext;
use openssl::ec::{EcGroup, EcKey, EcPoint, PointConversionForm};
use openssl::ecdsa::EcdsaSig;
use openssl::nid::Nid;
use openssl::pkey::PKey;
use sha2::{Digest, Sha256};

/// Écart maximal toléré entre l'heure signée et l'heure du serveur (millisecondes).
pub const FENETRE_MS: i64 = 120_000;
/// Longueur d'un point P-256 non compressé.
const POINT_LONGUEUR: usize = 65;
/// Taille maximale d'un en-tête de signature accepté (garde-fou avant tout décodage).
const EN_TETE_MAX: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErreurSignature {
    /// En-tête absent, trop long ou mal formé.
    EnTeteInvalide,
    /// Clé publique illisible ou qui n'est pas sur la courbe P-256.
    CleInvalide,
    /// Heure signée hors de la fenêtre.
    HeureHorsFenetre,
    /// La signature ne correspond pas au message.
    SignatureFausse,
}

/// En-tête décodé (aucune vérification cryptographique à ce stade).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnTeteSignature {
    pub empreinte_cle: String,
    pub heure_ms: i64,
    pub presence: bool,
    pub signature: Vec<u8>,
}

/// Décode `v1; kid=…; t=…; p=…; sig=…` (ordre libre, aucun champ en double, aucun champ inconnu).
pub fn lire_en_tete(brut: &str) -> Result<EnTeteSignature, ErreurSignature> {
    if brut.len() > EN_TETE_MAX || !brut.is_ascii() {
        return Err(ErreurSignature::EnTeteInvalide);
    }
    let mut morceaux = brut.split(';').map(str::trim);
    if morceaux.next() != Some("v1") {
        return Err(ErreurSignature::EnTeteInvalide);
    }
    let (mut kid, mut t, mut p, mut sig) = (None, None, None, None);
    for m in morceaux {
        let (cle, valeur) = m.split_once('=').ok_or(ErreurSignature::EnTeteInvalide)?;
        let place = match cle {
            "kid" => &mut kid,
            "t" => &mut t,
            "p" => &mut p,
            "sig" => &mut sig,
            _ => return Err(ErreurSignature::EnTeteInvalide),
        };
        if place.replace(valeur).is_some() {
            return Err(ErreurSignature::EnTeteInvalide);
        }
    }
    let kid = kid.ok_or(ErreurSignature::EnTeteInvalide)?;
    if kid.len() != 64
        || !kid
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(ErreurSignature::EnTeteInvalide);
    }
    let heure_ms: i64 = t
        .ok_or(ErreurSignature::EnTeteInvalide)?
        .parse()
        .map_err(|_| ErreurSignature::EnTeteInvalide)?;
    let presence = match p.ok_or(ErreurSignature::EnTeteInvalide)? {
        "0" => false,
        "1" => true,
        _ => return Err(ErreurSignature::EnTeteInvalide),
    };
    let signature = URL_SAFE_NO_PAD
        .decode(sig.ok_or(ErreurSignature::EnTeteInvalide)?)
        .map_err(|_| ErreurSignature::EnTeteInvalide)?;
    if signature.is_empty() || signature.len() > 80 {
        return Err(ErreurSignature::EnTeteInvalide);
    }
    Ok(EnTeteSignature {
        empreinte_cle: kid.to_string(),
        heure_ms,
        presence,
        signature,
    })
}

/// Message signé d'une requête (voir l'en-tête du module).
pub fn message_requete(
    methode: &str,
    chemin_et_requete: &str,
    corps: &[u8],
    cle_idempotence: &str,
    heure_ms: i64,
    presence: bool,
) -> Vec<u8> {
    format!(
        "scolia-sig-v1\n{}\n{}\n{}\n{}\n{}\n{}",
        methode.to_ascii_uppercase(),
        chemin_et_requete,
        hex::encode(Sha256::digest(corps)),
        cle_idempotence,
        heure_ms,
        u8::from(presence)
    )
    .into_bytes()
}

/// Message signé à l'inscription d'un appareil : preuve de possession de la clé publique envoyée, liée à la session
/// qui l'inscrit et à l'heure.
pub fn message_inscription(session_id: &str, cle_canonique: &str, heure_ms: i64) -> Vec<u8> {
    format!("scolia-enrol-v1\n{session_id}\n{cle_canonique}\n{heure_ms}").into_bytes()
}

fn groupe() -> Result<EcGroup, ErreurSignature> {
    EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).map_err(|_| ErreurSignature::CleInvalide)
}

/// Forme canonique (point non compressé, base64url sans remplissage) d'une clé publique reçue en SPKI DER ou en point
/// X9.62 brut ; refuse tout ce qui n'est pas un point valide de P-256.
pub fn canoniser_cle_publique(octets: &[u8]) -> Result<String, ErreurSignature> {
    let g = groupe()?;
    let mut ctx = BigNumContext::new().map_err(|_| ErreurSignature::CleInvalide)?;
    let point = if octets.len() == POINT_LONGUEUR && octets[0] == 4 {
        EcPoint::from_bytes(&g, octets, &mut ctx).map_err(|_| ErreurSignature::CleInvalide)?
    } else {
        let cle = PKey::public_key_from_der(octets).map_err(|_| ErreurSignature::CleInvalide)?;
        let ec = cle.ec_key().map_err(|_| ErreurSignature::CleInvalide)?;
        if ec.group().curve_name() != Some(Nid::X9_62_PRIME256V1) {
            return Err(ErreurSignature::CleInvalide);
        }
        ec.public_key()
            .to_owned(&g)
            .map_err(|_| ErreurSignature::CleInvalide)?
    };
    let cle = EcKey::from_public_key(&g, &point).map_err(|_| ErreurSignature::CleInvalide)?;
    cle.check_key().map_err(|_| ErreurSignature::CleInvalide)?;
    let brut = point
        .to_bytes(&g, PointConversionForm::UNCOMPRESSED, &mut ctx)
        .map_err(|_| ErreurSignature::CleInvalide)?;
    Ok(URL_SAFE_NO_PAD.encode(brut))
}

/// Même chose depuis le texte reçu (base64 standard ou url-safe, avec ou sans remplissage).
pub fn canoniser_cle_publique_texte(texte: &str) -> Result<String, ErreurSignature> {
    let t = texte.trim().trim_end_matches('=');
    if t.is_empty() || t.len() > 400 {
        return Err(ErreurSignature::CleInvalide);
    }
    let t = t.replace('+', "-").replace('/', "_");
    let octets = URL_SAFE_NO_PAD
        .decode(t)
        .map_err(|_| ErreurSignature::CleInvalide)?;
    canoniser_cle_publique(&octets)
}

/// Empreinte (`kid`) d'une clé canonique : SHA-256 hexadécimal du point non compressé.
pub fn empreinte_cle(cle_canonique: &str) -> Result<String, ErreurSignature> {
    let octets = URL_SAFE_NO_PAD
        .decode(cle_canonique)
        .map_err(|_| ErreurSignature::CleInvalide)?;
    if octets.len() != POINT_LONGUEUR {
        return Err(ErreurSignature::CleInvalide);
    }
    Ok(hex::encode(Sha256::digest(octets)))
}

/// Vérifie `signature` (ECDSA SHA-256, DER) de `message` par la clé canonique.
pub fn verifier(
    cle_canonique: &str,
    message: &[u8],
    signature: &[u8],
) -> Result<(), ErreurSignature> {
    let octets = URL_SAFE_NO_PAD
        .decode(cle_canonique)
        .map_err(|_| ErreurSignature::CleInvalide)?;
    let g = groupe()?;
    let mut ctx = BigNumContext::new().map_err(|_| ErreurSignature::CleInvalide)?;
    let point =
        EcPoint::from_bytes(&g, &octets, &mut ctx).map_err(|_| ErreurSignature::CleInvalide)?;
    let cle = EcKey::from_public_key(&g, &point).map_err(|_| ErreurSignature::CleInvalide)?;
    let sig = EcdsaSig::from_der(signature).map_err(|_| ErreurSignature::SignatureFausse)?;
    let condense = Sha256::digest(message);
    match sig.verify(&condense, &cle) {
        Ok(true) => Ok(()),
        _ => Err(ErreurSignature::SignatureFausse),
    }
}

/// Contrôle de l'heure signée contre l'heure du serveur.
pub fn heure_dans_la_fenetre(heure_ms: i64, maintenant_ms: i64) -> Result<(), ErreurSignature> {
    if (heure_ms - maintenant_ms).abs() <= FENETRE_MS {
        Ok(())
    } else {
        Err(ErreurSignature::HeureHorsFenetre)
    }
}

/// Outils de test (clé d'appareil simulée) : **jamais** compilés dans le binaire de production.
#[cfg(any(test, feature = "test-outils"))]
pub mod testeur {
    use super::*;

    /// Appareil simulé : paire P-256 en mémoire.
    pub struct CleAppareil {
        ec: EcKey<openssl::pkey::Private>,
    }

    impl CleAppareil {
        pub fn nouvelle() -> Self {
            Self {
                ec: EcKey::generate(&groupe().expect("groupe")).expect("génération"),
            }
        }
        /// Clé publique au format Android (SPKI DER, base64 standard).
        pub fn publique_spki_b64(&self) -> String {
            let pkey = PKey::from_ec_key(self.ec.clone()).expect("pkey");
            base64::engine::general_purpose::STANDARD.encode(pkey.public_key_to_der().expect("der"))
        }
        /// Clé publique au format iOS (point X9.62 non compressé, base64url).
        pub fn publique_x962_b64(&self) -> String {
            let g = groupe().expect("groupe");
            let mut ctx = BigNumContext::new().expect("ctx");
            URL_SAFE_NO_PAD.encode(
                self.ec
                    .public_key()
                    .to_bytes(&g, PointConversionForm::UNCOMPRESSED, &mut ctx)
                    .expect("point"),
            )
        }
        pub fn cle_canonique(&self) -> String {
            canoniser_cle_publique_texte(&self.publique_x962_b64()).expect("canonique")
        }
        pub fn empreinte(&self) -> String {
            empreinte_cle(&self.cle_canonique()).expect("empreinte")
        }
        pub fn signer(&self, message: &[u8]) -> Vec<u8> {
            let condense = Sha256::digest(message);
            EcdsaSig::sign(&condense, &self.ec)
                .expect("signature")
                .to_der()
                .expect("der")
        }
        /// En-tête `X-ScolIA-Signature` complet pour une requête.
        pub fn en_tete(
            &self,
            methode: &str,
            chemin: &str,
            corps: &[u8],
            cle_idempotence: &str,
            heure_ms: i64,
            presence: bool,
        ) -> String {
            let m = message_requete(methode, chemin, corps, cle_idempotence, heure_ms, presence);
            format!(
                "v1; kid={}; t={heure_ms}; p={}; sig={}",
                self.empreinte(),
                u8::from(presence),
                URL_SAFE_NO_PAD.encode(self.signer(&m))
            )
        }
        /// Preuve de possession pour l'inscription.
        pub fn preuve_inscription(&self, session_id: &str, heure_ms: i64) -> String {
            let m = message_inscription(session_id, &self.cle_canonique(), heure_ms);
            URL_SAFE_NO_PAD.encode(self.signer(&m))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testeur::CleAppareil;
    use super::*;

    #[test]
    fn les_deux_formats_de_cle_donnent_la_meme_forme_canonique() {
        let k = CleAppareil::nouvelle();
        let a = canoniser_cle_publique_texte(&k.publique_spki_b64()).expect("spki");
        let b = canoniser_cle_publique_texte(&k.publique_x962_b64()).expect("x962");
        assert_eq!(a, b);
        assert_eq!(empreinte_cle(&a).unwrap().len(), 64);
    }

    #[test]
    fn une_cle_hors_courbe_ou_mal_formee_est_refusee() {
        // Point de 65 octets qui n'est pas sur la courbe.
        let mut faux = vec![4u8];
        faux.extend([7u8; 64]);
        assert_eq!(
            canoniser_cle_publique(&faux),
            Err(ErreurSignature::CleInvalide)
        );
        assert_eq!(
            canoniser_cle_publique_texte("pas du base64 !"),
            Err(ErreurSignature::CleInvalide)
        );
        assert_eq!(
            canoniser_cle_publique_texte(""),
            Err(ErreurSignature::CleInvalide)
        );
        // Une clé P-384 n'est pas acceptée.
        let g = EcGroup::from_curve_name(Nid::SECP384R1).unwrap();
        let k384 = PKey::from_ec_key(EcKey::generate(&g).unwrap()).unwrap();
        assert_eq!(
            canoniser_cle_publique(&k384.public_key_to_der().unwrap()),
            Err(ErreurSignature::CleInvalide)
        );
    }

    #[test]
    fn signature_valide_puis_refus_si_un_octet_change() {
        let k = CleAppareil::nouvelle();
        let t = 1_800_000_000_000;
        let corps = br#"{"a":1}"#;
        let h = k.en_tete("post", "/mobile/x?y=1", corps, "cle-1", t, true);
        let e = lire_en_tete(&h).expect("en-tête");
        assert_eq!(e.empreinte_cle, k.empreinte());
        assert!(e.presence);
        let ok = message_requete(
            "POST",
            "/mobile/x?y=1",
            corps,
            "cle-1",
            e.heure_ms,
            e.presence,
        );
        assert_eq!(verifier(&k.cle_canonique(), &ok, &e.signature), Ok(()));
        // Chaque composante est liée.
        for (m, c, b, i, p) in [
            ("PUT", "/mobile/x?y=1", &corps[..], "cle-1", true),
            ("POST", "/mobile/x?y=2", corps, "cle-1", true),
            ("POST", "/mobile/x?y=1", b"{\"a\":2}", "cle-1", true),
            ("POST", "/mobile/x?y=1", corps, "cle-2", true),
            ("POST", "/mobile/x?y=1", corps, "cle-1", false),
        ] {
            let faux = message_requete(m, c, b, i, e.heure_ms, p);
            assert_eq!(
                verifier(&k.cle_canonique(), &faux, &e.signature),
                Err(ErreurSignature::SignatureFausse)
            );
        }
        let autre_heure = message_requete("POST", "/mobile/x?y=1", corps, "cle-1", t + 1, true);
        assert_eq!(
            verifier(&k.cle_canonique(), &autre_heure, &e.signature),
            Err(ErreurSignature::SignatureFausse)
        );
    }

    #[test]
    fn une_autre_cle_ne_verifie_pas() {
        let (a, b) = (CleAppareil::nouvelle(), CleAppareil::nouvelle());
        let m = message_requete("POST", "/x", b"", "", 1, false);
        let sig = a.signer(&m);
        assert_eq!(
            verifier(&b.cle_canonique(), &m, &sig),
            Err(ErreurSignature::SignatureFausse)
        );
        assert_eq!(
            verifier(&a.cle_canonique(), &m, b"pas du der"),
            Err(ErreurSignature::SignatureFausse)
        );
    }

    #[test]
    fn en_tete_strict() {
        let k = CleAppareil::nouvelle();
        let bon = k.en_tete("POST", "/x", b"", "", 5, false);
        assert!(lire_en_tete(&bon).is_ok());
        for mauvais in [
            "",
            "v2; kid=aa; t=1; p=0; sig=AA",
            &bon.replace("p=0", "p=2"),
            &bon.replace("t=5", "t=cinq"),
            &format!("{bon}; t=6"),
            &format!("{bon}; extra=1"),
            &bon.replace(&k.empreinte(), &k.empreinte().to_uppercase()),
            &bon.replace(&k.empreinte(), "abc"),
            &"v1; ".repeat(200),
            "v1; kid=é; t=1; p=0; sig=AA",
        ] {
            assert_eq!(
                lire_en_tete(mauvais),
                Err(ErreurSignature::EnTeteInvalide),
                "{mauvais}"
            );
        }
    }

    #[test]
    fn fenetre_d_heure() {
        let n = 1_800_000_000_000;
        assert!(heure_dans_la_fenetre(n - FENETRE_MS, n).is_ok());
        assert!(heure_dans_la_fenetre(n + FENETRE_MS, n).is_ok());
        assert_eq!(
            heure_dans_la_fenetre(n + FENETRE_MS + 1, n),
            Err(ErreurSignature::HeureHorsFenetre)
        );
        assert_eq!(
            heure_dans_la_fenetre(n - FENETRE_MS - 1, n),
            Err(ErreurSignature::HeureHorsFenetre)
        );
    }

    #[test]
    fn preuve_d_inscription_liee_a_la_session_et_a_la_cle() {
        let k = CleAppareil::nouvelle();
        let p = URL_SAFE_NO_PAD
            .decode(k.preuve_inscription("s-1", 10))
            .unwrap();
        let bon = message_inscription("s-1", &k.cle_canonique(), 10);
        assert_eq!(verifier(&k.cle_canonique(), &bon, &p), Ok(()));
        let autre_session = message_inscription("s-2", &k.cle_canonique(), 10);
        assert!(verifier(&k.cle_canonique(), &autre_session, &p).is_err());
    }

    /// Vecteur doré partagé avec les cœurs Kotlin et Swift (`contrat/mobile/signature/vecteur_v1.json`) : si le format
    /// change côté serveur, ce test et ceux des applis deviennent rouges ensemble.
    #[test]
    fn le_vecteur_dore_des_applis_est_valide() {
        use base64::engine::general_purpose::STANDARD;
        let chemin = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../contrat/mobile/signature/vecteur_v1.json"
        );
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(chemin).expect("vecteur")).unwrap();
        let t = |p: &serde_json::Value| p.as_str().unwrap().to_string();
        let spki = STANDARD.decode(t(&v["cle_publique_spki"])).unwrap();
        let canon = canoniser_cle_publique(&spki).unwrap();
        assert_eq!(canon, t(&v["cle_canonique"]));
        assert_eq!(empreinte_cle(&canon).unwrap(), t(&v["kid"]));
        let r = &v["requete"];
        let corps = t(&r["corps"]);
        let message = message_requete(
            &t(&r["methode"]),
            &t(&r["chemin"]),
            corps.as_bytes(),
            &t(&r["cle_idempotence"]),
            r["t"].as_i64().unwrap(),
            r["presence"].as_bool().unwrap(),
        );
        assert_eq!(message, t(&r["message"]).into_bytes());
        let en_tete = lire_en_tete(&t(&r["en_tete"])).unwrap();
        assert_eq!(en_tete.empreinte_cle, t(&v["kid"]));
        verifier(&canon, &message, &en_tete.signature).unwrap();
        let i = &v["inscription"];
        let m = message_inscription(&t(&i["session_id"]), &canon, i["t"].as_i64().unwrap());
        assert_eq!(m, t(&i["message"]).into_bytes());
        let preuve = URL_SAFE_NO_PAD.decode(t(&i["preuve"])).unwrap();
        verifier(&canon, &m, &preuve).unwrap();
    }
}
