import XCTest
@testable import ScolIACore

/// Inclusion (socle 35, IN10a), miroir d'`InclusionTest.kt` : JSON tel que le serveur le sérialise, requêtes émises, règles de saisie.
final class InclusionTests: XCTestCase {
    func client(_ s: FauxServeur) -> ApiClient {
        ApiClient(baseURL: FauxServeur.base, transport: s, jeton: { "jeton" }, nouvelleCle: { "cle-neuve" })
    }

    func corps(_ r: RequeteHttp) throws -> [String: Any] {
        try JSONSerialization.jsonObject(with: r.corps ?? Data()) as? [String: Any] ?? [:]
    }

    let accompagne = """
    [{"accompagnement_id":"a1","eleve_id":"e1","nom":"Durand","prenom":"Léa","type_accompagnement":"individuelle",
      "plages":[{"nature":"classe","jour_semaine":1,"debut":"08:00:00","fin":"09:30:00"}],
      "mesures":[{"code":"tiers_temps","libelle":"Tiers-temps"}],"champ_futur":1}]
    """

    func testMesAccompagnesDecodeLaReponseDuServeur() async throws {
        let s = FauxServeur(["GET /inclusion/mes-accompagnes": (200, accompagne)])
        let l = try await client(s).mesAccompagnes()
        XCTAssertEqual(l.count, 1)
        XCTAssertEqual(l[0].prenom, "Léa")
        XCTAssertEqual(Inclusion.libellePlage(l[0].plages[0]), "lundi de 8 h à 9 h 30")
        XCTAssertEqual(l[0].mesures[0].libelle, "Tiers-temps")
        XCTAssertEqual(Inclusion.libelleType(l[0].typeAccompagnement), "Accompagnement individuel")
    }

    func testNoterEnvoieLeTexteNetAvecLaCleEtLitLe201() async throws {
        let s = FauxServeur(["POST /inclusion/accompagnements/a1/notes": (201, #"{"id":"n1"}"#)])
        let cree = try await client(s).noterAccompagnement("a1", Inclusion.corpsNote("  Bonne journée  "), cle: "k1")
        XCTAssertEqual(cree.id, "n1")
        let r = try XCTUnwrap(s.recues.first)
        XCTAssertEqual(r.entetes["Idempotency-Key"], "k1")
        XCTAssertEqual(try corps(r)["texte"] as? String, "Bonne journée")
    }

    func testNotesDecodeLaListe() async throws {
        let s = FauxServeur(["GET /inclusion/accompagnements/a1/notes": (200, #"[{"id":"n1","cree_le":"2026-12-03T09:00:00Z","texte":"RAS"}]"#)])
        let l = try await client(s).notesAccompagnement("a1")
        XCTAssertEqual(l[0].texte, "RAS")
    }

    func testLireLesMesuresAccuseAvecUneCleNeuve() async throws {
        let s = FauxServeur(["POST /inclusion/mesures/lecture": (200, #"[{"code":"tiers_temps","libelle":"Tiers-temps"}]"#)])
        let l = try await client(s).lireMesures("e1")
        XCTAssertEqual(l[0].code, "tiers_temps")
        let r = try XCTUnwrap(s.recues.first)
        XCTAssertEqual(try corps(r)["eleve_id"] as? String, "e1")
        XCTAssertNotNil(r.entetes["Idempotency-Key"])
    }

    func testMesMesuresExigeL_eleveEtGardeLAvisVide() async throws {
        let s = FauxServeur(["GET /inclusion/mes-mesures?eleve=e1": (200, #"[{"code":"tiers_temps","libelle":"Tiers-temps","explication":"Plus de temps","avis":null}]"#)])
        let l = try await client(s).mesMesures("e1")
        XCTAssertEqual(l[0].explication, "Plus de temps")
        XCTAssertNil(l[0].avis)
    }

    func testDonnerUnRetourEnvoieL_avisEtLit201() async throws {
        let s = FauxServeur(["POST /inclusion/mesures/retour": (201, #"{"id":"r1"}"#)])
        let cree = try await client(s).donnerRetour(DonnerRetourBody(eleveId: "e1", code: "tiers_temps", avis: "gene"))
        XCTAssertEqual(cree.id, "r1")
        let r = try XCTUnwrap(s.recues.first)
        let c = try corps(r)
        XCTAssertEqual(c["eleve_id"] as? String, "e1")
        XCTAssertEqual(c["code"] as? String, "tiers_temps")
        XCTAssertEqual(c["avis"] as? String, "gene")
    }

    func testLesAvisOntUnLibelleEtL_inconnuResteTelQuel() {
        XCTAssertEqual(Inclusion.avis, ["aide", "gene", "ne_sait_pas"])
        XCTAssertTrue(Inclusion.avis.allSatisfy { Inclusion.libelleAvis($0) != $0 })
        XCTAssertEqual(Inclusion.libelleAvis("utile"), "utile")
    }

    func testLaNoteSeControleCommeLeServeur() {
        XCTAssertEqual(Inclusion.erreurNote("   "), "Écrivez la note.")
        XCTAssertNil(Inclusion.erreurNote(String(repeating: "a", count: 600)))
        XCTAssertNotNil(Inclusion.erreurNote(String(repeating: "a", count: 601)))
        XCTAssertNil(Inclusion.erreurNote(String(repeating: "😀", count: 600)))
        XCTAssertEqual(Inclusion.net(" a\tb "), "a\tb")
    }

    func testL_intentionDependDeLAccompagnementEtDuTexte() {
        let c = Inclusion.corpsNote("x")
        XCTAssertNotEqual(Inclusion.intentionNote("a1", c), Inclusion.intentionNote("a2", c))
        XCTAssertNotEqual(Inclusion.intentionNote("a1", c), Inclusion.intentionNote("a1", Inclusion.corpsNote("y")))
    }
}
