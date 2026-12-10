import Foundation

// Socle 11, lot MB4 : appareil et session liée (cœur Swift, miroir de `Appareil.kt`).
//
// La clé privée ECDSA P-256 de l'appareil vit dans la Secure Enclave et n'en sort jamais ; ce cœur ne connaît que le
// protocole `SignataireAppareil`. Le serveur ne stocke que la clé publique. Chaque requête d'une session liée porte
// `X-ScolIA-Signature` ; format : `ent-auth/src/appareil_signature.rs` (vecteur doré `contrat/mobile/signature/vecteur_v1.json`).

/// Clé d'appareil fournie par la plateforme (Secure Enclave). Aucune clé privée ne traverse ce protocole.
public protocol SignataireAppareil: Sendable {
    /// Clé publique : point X9.62 non compressé (65 octets, `x963Representation`) ou SPKI DER.
    var clePublique: Data { get }
    /// Clé dans la Secure Enclave.
    var materielle: Bool { get }
    /// La clé exige Face ID / Touch ID / le code pour signer un geste ★ (R-MO48).
    var presenceDisponible: Bool { get }
    /// Signe `message` (ECDSA SHA-256) et rend la signature **DER**. `presence` : demander la confirmation du titulaire.
    func signer(_ message: Data, presence: Bool) async throws -> Data
}

/// Heure du serveur estimée côté appli (fenêtre ±120 s) : l'horloge de l'iPhone corrigée de l'écart connu.
public final class HorlogeServeur: @unchecked Sendable {
    private let base: @Sendable () -> Int64
    private var decalageMs: Int64 = 0
    private let verrou = NSLock()

    public init(base: @escaping @Sendable () -> Int64 = { Int64(Date().timeIntervalSince1970 * 1000) }) { self.base = base }

    public func maintenant() -> Int64 {
        verrou.lock(); defer { verrou.unlock() }
        return base() + decalageMs
    }

    /// À appeler avec l'heure du serveur lue sur une réponse (en-tête `Date`).
    public func caler(heureServeurMs: Int64) {
        verrou.lock(); defer { verrou.unlock() }
        decalageMs = heureServeurMs - base()
    }
}

/// Format de signature v1, strictement identique au serveur.
public enum SignatureAppareil {
    public static let enTete = "X-ScolIA-Signature"
    static let longueurPoint = 65
    static let prefixeSpki: [UInt8] = [
        0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01,
        0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
    ]

    /// Point non compressé (65 octets) d'une clé SPKI P-256 ou déjà brute.
    public static func pointNonCompresse(_ cle: Data) throws -> Data {
        let o = [UInt8](cle)
        let point: [UInt8]
        if o.count == longueurPoint {
            point = o
        } else if o.count == prefixeSpki.count + longueurPoint, Array(o[0..<prefixeSpki.count]) == prefixeSpki {
            point = Array(o[prefixeSpki.count...])
        } else {
            throw ErreurApi.format
        }
        guard point[0] == 4 else { throw ErreurApi.format }
        return Data(point)
    }

    /// Forme canonique du serveur : point non compressé en base64url sans remplissage.
    public static func cleCanonique(_ cle: Data) throws -> String { base64url(try pointNonCompresse(cle)) }

    /// `kid` : SHA-256 hexadécimal du point non compressé.
    public static func empreinte(_ cle: Data) throws -> String { hex(Sha256.condense(try pointNonCompresse(cle))) }

    public static func message(methode: String, cheminEtRequete: String, corps: Data, cleIdempotence: String, heureMs: Int64, presence: Bool) -> Data {
        let t = "scolia-sig-v1\n\(methode.uppercased())\n\(cheminEtRequete)\n\(hex(Sha256.condense(corps)))\n\(cleIdempotence)\n\(heureMs)\n\(presence ? 1 : 0)"
        return Data(t.utf8)
    }

    public static func messageInscription(sessionId: String, cleCanonique: String, heureMs: Int64) -> Data {
        Data("scolia-enrol-v1\n\(sessionId)\n\(cleCanonique)\n\(heureMs)".utf8)
    }

    public static func enTeteValeur(kid: String, heureMs: Int64, presence: Bool, signatureDer: Data) -> String {
        "v1; kid=\(kid); t=\(heureMs); p=\(presence ? 1 : 0); sig=\(base64url(signatureDer))"
    }

    public static func base64url(_ d: Data) -> String {
        d.base64EncodedString().replacingOccurrences(of: "+", with: "-").replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }

    static func hex(_ d: Data) -> String { d.map { String(format: "%02x", $0) }.joined() }
}

/// SHA-256 en Swift pur (le cœur est en Foundation seule, sans CryptoKit, pour compiler aussi sous Linux).
enum Sha256 {
    private static let k: [UInt32] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ]

    private static func tourner(_ x: UInt32, _ n: UInt32) -> UInt32 { (x >> n) | (x << (32 - n)) }

    static func condense(_ data: Data) -> Data {
        var h: [UInt32] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19]
        var m = [UInt8](data)
        let bits = UInt64(m.count) * 8
        m.append(0x80)
        while m.count % 64 != 56 { m.append(0) }
        for i in (0..<8).reversed() { m.append(UInt8((bits >> UInt64(i * 8)) & 0xff)) }
        var w = [UInt32](repeating: 0, count: 64)
        for bloc in stride(from: 0, to: m.count, by: 64) {
            for i in 0..<16 {
                let j = bloc + i * 4
                w[i] = UInt32(m[j]) << 24 | UInt32(m[j + 1]) << 16 | UInt32(m[j + 2]) << 8 | UInt32(m[j + 3])
            }
            for i in 16..<64 {
                let s0 = tourner(w[i - 15], 7) ^ tourner(w[i - 15], 18) ^ (w[i - 15] >> 3)
                let s1 = tourner(w[i - 2], 17) ^ tourner(w[i - 2], 19) ^ (w[i - 2] >> 10)
                w[i] = w[i - 16] &+ s0 &+ w[i - 7] &+ s1
            }
            var a = h[0], b = h[1], c = h[2], d = h[3], e = h[4], f = h[5], g = h[6], hh = h[7]
            for i in 0..<64 {
                let s1 = tourner(e, 6) ^ tourner(e, 11) ^ tourner(e, 25)
                let ch = (e & f) ^ (~e & g)
                let t1 = hh &+ s1 &+ ch &+ k[i] &+ w[i]
                let s0 = tourner(a, 2) ^ tourner(a, 13) ^ tourner(a, 22)
                let maj = (a & b) ^ (a & c) ^ (b & c)
                let t2 = s0 &+ maj
                hh = g; g = f; f = e; e = d &+ t1; d = c; c = b; b = a; a = t1 &+ t2
            }
            h[0] = h[0] &+ a; h[1] = h[1] &+ b; h[2] = h[2] &+ c; h[3] = h[3] &+ d
            h[4] = h[4] &+ e; h[5] = h[5] &+ f; h[6] = h[6] &+ g; h[7] = h[7] &+ hh
        }
        var out = Data()
        for v in h { for i in (0..<4).reversed() { out.append(UInt8((v >> UInt32(i * 8)) & 0xff)) } }
        return out
    }
}

public struct AppareilMobile: Codable, Identifiable, Sendable {
    public let id: String
    public let plateforme: String
    public let libelle: String
    public let modeleGenerique: String?
    public let versionSysteme: String
    public let versionAppli: String
    public let cleMaterielle: Bool
    public let clePresence: Bool
    public let verrouConfigure: Bool
    public let signalModifie: Bool
    public let attestation: String
    public let inscritLe: String
    public let dernierContactLe: String
    public let etat: String
    public let etatLe: String
    public let revoqueMotif: String?
    public let courant: Bool
}

public struct InscriptionAppareil: Codable, Sendable {
    public let appareil: AppareilMobile
    /// `mobile` (90 jours glissants) ou `web` (durée du web).
    public let duree: String
    /// Pourquoi la durée est celle du web : `sans_verrou` ou `sans_passkey`.
    public let raison: String?
}

public struct PolitiqueMobile: Codable, Sendable {
    public let verrouillageMin: Int
    public let apercusDefaut: String
    public let postesPartages: Bool
    public let refuserAppareilModifieC2: Bool
    public let pauseEleves: String
    public let presenceGraceFamillesS: Int
    public let presenceGracePersonnelsS: Int
}

/// Description de l'appareil envoyée à l'inscription (libellé court, jamais de numéro de série ni d'identifiant matériel).
public struct DescriptionAppareil: Sendable {
    public let plateforme: String
    public let libelle: String
    public let modeleGenerique: String?
    public let versionSysteme: String
    public let versionAppli: String
    public let verrouConfigure: Bool

    public init(plateforme: String = "ios", libelle: String, modeleGenerique: String? = nil, versionSysteme: String, versionAppli: String, verrouConfigure: Bool) {
        self.plateforme = plateforme; self.libelle = libelle; self.modeleGenerique = modeleGenerique
        self.versionSysteme = versionSysteme; self.versionAppli = versionAppli; self.verrouConfigure = verrouConfigure
    }
}

private struct InscriptionAppareilCorps: Encodable {
    let plateforme: String
    let libelle: String
    let modeleGenerique: String?
    let versionSysteme: String
    let versionAppli: String
    let clePublique: String
    let cleMaterielle: Bool
    let clePresence: Bool
    let verrouConfigure: Bool
    let heureMs: Int64
    let preuve: String
}

extension ApiClient {
    /// Associe cet appareil à la session courante : preuve de possession de la clé (signature de la session, de la clé et
    /// de l'heure), puis durée longue (MB4) si le verrou est configuré et la session de niveau passkey. À appeler juste
    /// après la connexion (au-delà de 15 minutes le serveur répond `session.expiree`).
    public func inscrireAppareil(cle: SignataireAppareil, description: DescriptionAppareil, horloge: HorlogeServeur) async throws -> InscriptionAppareil {
        guard let session = try await sessions().first(where: { $0.courante }) else { throw ErreurApi.format }
        let canonique = try SignatureAppareil.cleCanonique(cle.clePublique)
        let t = horloge.maintenant()
        let preuve = try await cle.signer(SignatureAppareil.messageInscription(sessionId: session.id, cleCanonique: canonique, heureMs: t), presence: false)
        let corps = InscriptionAppareilCorps(
            plateforme: description.plateforme, libelle: description.libelle, modeleGenerique: description.modeleGenerique,
            versionSysteme: description.versionSysteme, versionAppli: description.versionAppli,
            clePublique: cle.clePublique.base64EncodedString(), cleMaterielle: cle.materielle, clePresence: cle.presenceDisponible,
            verrouConfigure: description.verrouConfigure, heureMs: t, preuve: SignatureAppareil.base64url(preuve))
        return try decoder(try await envoyer("POST", "/mobile/appareils", corps: try Self.encodeur.encode(corps)))
    }

    /// « Mes appareils » : appareils associés au compte, avec l'état de chacun.
    public func mesAppareils() async throws -> [AppareilMobile] { try await get("/mobile/appareils") }

    /// Révoque un appareil (geste ★ : demande la présence du titulaire sauf pour l'appareil courant).
    public func revoquerAppareil(_ id: String) async throws -> AppareilMobile {
        try decoder(try await envoyer("POST", "/mobile/appareils/\(seg(id))/revoquer", corps: Data("{}".utf8)))
    }

    /// Déclare un appareil perdu (geste ★ toujours) : révocation et sessions coupées côté serveur.
    public func appareilPerdu(_ id: String) async throws -> AppareilMobile {
        try decoder(try await envoyer("POST", "/mobile/appareils/\(seg(id))/perdu", corps: Data("{}".utf8)))
    }

    public func politiqueMobile() async throws -> PolitiqueMobile { try await get("/mobile/politique") }
}
