import XCTest
@testable import ScolIACore

/// Socle 11, MB4 : format de signature d'appareil identique au serveur (vecteur doré partagé avec Kotlin et Rust) et
/// jointe aux requêtes authentifiées. La vérification ECDSA elle-même est faite par Rust et Kotlin sur le même vecteur ;
/// ici (Foundation seule, aussi sous Linux) on contrôle les octets signés et l'en-tête.
private final class Enregistreur: Transport, @unchecked Sendable {
    var recues: [RequeteHttp] = []
    func executer(_ r: RequeteHttp) async throws -> ReponseHttp {
        recues.append(r)
        return ReponseHttp(statut: 200, corps: Data("{}".utf8))
    }
}

private final class CleDeTest: SignataireAppareil, @unchecked Sendable {
    let clePublique: Data
    let materielle = false
    let presenceDisponible = true
    var messages: [Data] = []
    var presences: [Bool] = []
    init(_ cle: Data) { clePublique = cle }
    func signer(_ message: Data, presence: Bool) async throws -> Data {
        messages.append(message); presences.append(presence)
        return Data([0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x01])
    }
}

final class AppareilTests: XCTestCase {
    private func vecteur() throws -> [String: Any] {
        let u = ContratMb2Tests.dossier.appendingPathComponent("signature/vecteur_v1.json")
        return try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: u)) as? [String: Any])
    }

    func testSha256ConnuEtMultiBlocs() {
        XCTAssertEqual(SignatureAppareil.hex(Sha256.condense(Data("abc".utf8))), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        XCTAssertEqual(SignatureAppareil.hex(Sha256.condense(Data())), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        XCTAssertEqual(
            SignatureAppareil.hex(Sha256.condense(Data("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq".utf8))),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1")
    }

    func testVecteurDoreDuServeur() throws {
        let v = try vecteur()
        let spki = try XCTUnwrap(Data(base64Encoded: v["cle_publique_spki"] as! String))
        XCTAssertEqual(try SignatureAppareil.cleCanonique(spki), v["cle_canonique"] as? String)
        XCTAssertEqual(try SignatureAppareil.empreinte(spki), v["kid"] as? String)
        // La forme brute d'iOS (point non compressé) donne la même clé canonique.
        XCTAssertEqual(try SignatureAppareil.cleCanonique(spki.suffix(65)), v["cle_canonique"] as? String)
        let r = v["requete"] as! [String: Any]
        let message = SignatureAppareil.message(
            methode: r["methode"] as! String, cheminEtRequete: r["chemin"] as! String, corps: Data((r["corps"] as! String).utf8),
            cleIdempotence: r["cle_idempotence"] as! String, heureMs: (r["t"] as! NSNumber).int64Value, presence: r["presence"] as! Bool)
        XCTAssertEqual(String(decoding: message, as: UTF8.self), r["message"] as? String)
        let i = v["inscription"] as! [String: Any]
        let m = SignatureAppareil.messageInscription(sessionId: i["session_id"] as! String, cleCanonique: v["cle_canonique"] as! String, heureMs: (i["t"] as! NSNumber).int64Value)
        XCTAssertEqual(String(decoding: m, as: UTF8.self), i["message"] as? String)
        let entete = SignatureAppareil.enTeteValeur(kid: v["kid"] as! String, heureMs: (r["t"] as! NSNumber).int64Value, presence: true,
                                                    signatureDer: try XCTUnwrap(Data(base64URL: r["signature"] as! String)))
        XCTAssertEqual(entete, r["en_tete"] as? String)
    }

    func testCleHorsFormatRefusee() {
        XCTAssertThrowsError(try SignatureAppareil.cleCanonique(Data(count: 40)))
        XCTAssertThrowsError(try SignatureAppareil.cleCanonique(Data(count: 65)))  // ne commence pas par 0x04
    }

    func testRequeteAuthentifieeSigneeAvecLaBonneCleEtLaPresence() async throws {
        let v = try vecteur()
        let spki = try XCTUnwrap(Data(base64Encoded: v["cle_publique_spki"] as! String))
        let cle = CleDeTest(spki)
        let t = Enregistreur()
        let c = ApiClient(baseURL: FauxServeur.base, transport: t, jeton: { "jeton" }, nouvelleCle: { "cle-1" },
                          signataire: cle, horloge: HorlogeServeur(base: { 1000 }))
        _ = try await c.getBrut("/notifications?page=2")
        _ = try? await c.appareilPerdu("0b6f3f0e-2c1d-4a52-9d1e-5f3a1c2b7d10")
        XCTAssertEqual(cle.presences, [false, true])
        let entete0 = try XCTUnwrap(t.recues[0].entetes[SignatureAppareil.enTete])
        XCTAssertTrue(entete0.hasPrefix("v1; kid=\(v["kid"] as! String); t=1000; p=0; sig="))
        XCTAssertEqual(String(decoding: cle.messages[0], as: UTF8.self),
                       "scolia-sig-v1\nGET\n/notifications?page=2\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\n\n1000\n0")
        XCTAssertTrue(try XCTUnwrap(t.recues[1].entetes[SignatureAppareil.enTete]).contains("; p=1; "))
        XCTAssertEqual(t.recues[1].entetes["Idempotency-Key"], "cle-1")
    }

    func testSansCleOuSansJetonAucuneSignature() async throws {
        let t = Enregistreur()
        _ = try await ApiClient(baseURL: FauxServeur.base, transport: t, jeton: { "j" }).getBrut("/auth/me")
        XCTAssertNil(t.recues[0].entetes[SignatureAppareil.enTete])
        let cle = CleDeTest(Data(count: 65))
        let t2 = Enregistreur()
        let _: EtablissementPublic? = try? await ApiClient(baseURL: FauxServeur.base, transport: t2, jeton: { nil }, signataire: cle).get("/auth/etablissement", authentifie: false)
        XCTAssertNil(t2.recues.first?.entetes[SignatureAppareil.enTete])
    }
}

private extension Data {
    init?(base64URL s: String) {
        var b = s.replacingOccurrences(of: "-", with: "+").replacingOccurrences(of: "_", with: "/")
        while b.count % 4 != 0 { b += "=" }
        self.init(base64Encoded: b)
    }
}
