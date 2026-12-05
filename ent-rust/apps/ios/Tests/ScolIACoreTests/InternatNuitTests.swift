import XCTest
@testable import ScolIACore

/// Appel de nuit du surveillant (socle 41, I6), miroir d'`InternatNuitTest.kt`.
final class InternatNuitTests: XCTestCase {
    func client(_ s: FauxServeur) -> ApiClient {
        ApiClient(baseURL: FauxServeur.base, transport: s, jeton: { "jeton" }, nouvelleCle: { "cle-neuve" })
    }

    func corps(_ r: RequeteHttp) throws -> [String: Any] {
        try JSONSerialization.jsonObject(with: r.corps ?? Data()) as? [String: Any] ?? [:]
    }

    func me(_ role: String) -> Me {
        Me(userId: "u", email: "x", etablissementId: "e", role: role, eleveId: nil, passkeyCount: 1, portee: "complete")
    }

    let vue = """
    {"appel":{"id":"a1","nuit":"2026-12-04","type_appel":"soir","perimetre":"internat","batiment_id":null,"zone_id":null,"liste_id":null,
      "etat":"ouvert","a_posteriori":false,"ouvert_le":"2026-12-04T20:00:00Z","clos_le":null,"valide_le":null,"nb_attendus":3,"nb_ecarts":null,"complement":0},
     "calcule_le":"2026-12-04T20:01:00Z","nb_pointes":1,"ecarts_avec_attendu_actuel":["e3"],
     "lignes":[
      {"eleve_id":"e2","nom":"Martin","prenom":"Zoé","protege":false,"chambre_code":"B12","lit_numero":2,"statut":"attendu","motif_code":null,"marque":null,"marque_a":null,"conflit":false,"marques_en_conflit":[],"renvoi_infirmerie":false,"corrige":false},
      {"eleve_id":"e1","nom":"Durand","prenom":"Léo","protege":false,"chambre_code":"A03","lit_numero":1,"statut":"attendu","marque":"present","conflit":true,"marques_en_conflit":["present","absent"],"renvoi_infirmerie":false,"corrige":false,"champ_futur":1},
      {"eleve_id":"e3","nom":null,"prenom":null,"protege":true,"chambre_code":null,"lit_numero":null,"statut":"ajoute","marque":null,"conflit":false,"renvoi_infirmerie":false,"corrige":false}]}
    """

    func testLaVueDecodeSOrdonneEtMasqueLesIdentitesProtegees() async throws {
        let s = FauxServeur(["GET /internat/appels/a1": (200, vue)])
        let v = try await client(s).vueAppelNuit("a1")
        XCTAssertEqual(InternatNuit.progression(v), "1 / 3 pointés")
        let ordre = InternatNuit.ordonner(v.lignes)
        XCTAssertEqual(ordre.map(\.eleveId), ["e1", "e2", "e3"])
        XCTAssertEqual(InternatNuit.nomAffiche(ordre[0]), "Léo Durand")
        XCTAssertEqual(InternatNuit.placeAffichee(ordre[0]), "A03 · lit 1")
        XCTAssertEqual(InternatNuit.nomAffiche(ordre[2]), "Élève (identité masquée)")
        XCTAssertNil(InternatNuit.placeAffichee(ordre[2]))
        XCTAssertEqual(Set(InternatNuit.restants(v).map(\.eleveId)), ["e2", "e3"])
    }

    func testConflitsEtEcartsSontASurveillerAvantLaCloture() async throws {
        let v = try await client(FauxServeur(["GET /internat/appels/a1": (200, vue)])).vueAppelNuit("a1")
        XCTAssertEqual(Set(InternatNuit.aSurveiller(v).map(\.eleveId)), ["e1", "e3"])
        XCTAssertTrue(InternatNuit.peutPointer(v.appel))
        XCTAssertFalse(InternatNuit.peutPointer(AppelNuit(id: "a", etat: "clos")))
        XCTAssertFalse(InternatNuit.peutCloturer(AppelNuit(id: "a", etat: "valide")))
    }

    func testPointerEnvoieLaMarqueEtLaCle() async throws {
        let s = FauxServeur(["POST /internat/appels/a1/pointages": (201, #"{"fait_id":"f1","eleve_id":"e2","marque":"infirmerie","conflit":false,"renvoi_infirmerie":true}"#)])
        let r = try await client(s).pointerNuit("a1", eleveId: "e2", marque: "infirmerie", cle: "k1")
        XCTAssertTrue(r.renvoiInfirmerie)
        let q = try XCTUnwrap(s.recues.first)
        XCTAssertEqual(q.entetes["Idempotency-Key"], "k1")
        XCTAssertEqual(try corps(q)["eleve_id"] as? String, "e2")
        XCTAssertEqual(try corps(q)["marque"] as? String, "infirmerie")
        XCTAssertNotEqual(InternatNuit.intentionPointage("a1", "e2", "present"), InternatNuit.intentionPointage("a1", "e2", "absent"))
    }

    func testOuvrirEtListerEnvoientLaNuitEtLeType() async throws {
        let s = FauxServeur([
            "GET /internat/appels?nuit=2026-12-04": (200, #"[{"id":"a1","nuit":"2026-12-04","type_appel":"soir","perimetre":"internat","etat":"clos","a_posteriori":false,"ouvert_le":"2026-12-04T20:00:00Z","nb_attendus":3,"nb_ecarts":1}]"#),
            "POST /internat/appels": (201, vue),
        ])
        let c = client(s)
        let liste = try await c.appelsNuit("2026-12-04")
        XCTAssertEqual(InternatNuit.libelleEtat(liste[0].etat), "Clos")
        XCTAssertEqual(liste[0].nbEcarts, 1)
        let v = try await c.ouvrirAppelNuit(OuvertureAppelBody(nuit: "2026-12-04", typeAppel: "soir"), cle: "k2")
        XCTAssertEqual(v.appel.id, "a1")
        let b = try corps(try XCTUnwrap(s.recues.last))
        XCTAssertEqual(b["type_appel"] as? String, "soir")
        XCTAssertEqual(b["perimetre"] as? String, "internat")
        XCTAssertEqual(InternatNuit.libelleType("soir"), "Appel du soir")
    }

    func testLaClotureDitLesCasOuverts() async throws {
        let s = FauxServeur(["POST /internat/appels/a1/cloture": (200, #"{"appel":{"id":"a1","nuit":"2026-12-04","type_appel":"soir","perimetre":"internat","etat":"clos","ouvert_le":"2026-12-04T20:00:00Z","nb_attendus":3,"nb_ecarts":2},"cas_ouverts":["c1","c2"]}"#)])
        let r = try await client(s).cloturerAppelNuit("a1", cle: "k3")
        XCTAssertEqual(InternatNuit.messageCloture(r), "Appel clos : 2 cas ouverts à suivre sur le web.")
        XCTAssertEqual(InternatNuit.messageCloture(ResultatCloture(appel: r.appel, casOuverts: [])), "Appel clos.")
    }

    func testLaNuitApresMinuitEstCelleDeLaVeille() {
        XCTAssertEqual(InternatNuit.nuitEnCours(annee: 2026, mois: 12, jour: 4, heure: 22), "2026-12-04")
        XCTAssertEqual(InternatNuit.nuitEnCours(annee: 2026, mois: 12, jour: 5, heure: 2), "2026-12-04")
        XCTAssertEqual(InternatNuit.nuitEnCours(annee: 2027, mois: 1, jour: 1, heure: 0), "2026-12-31")
        XCTAssertEqual(InternatNuit.nuitEnCours(annee: 2028, mois: 3, jour: 1, heure: 5), "2028-02-29")
        XCTAssertEqual(InternatNuit.nuitEnCours(annee: 2027, mois: 3, jour: 1, heure: 5), "2027-02-28")
        XCTAssertEqual(InternatNuit.nuitEnCours(annee: 2026, mois: 12, jour: 5, heure: 6), "2026-12-05")
    }

    func testLeModuleNApparaitQuePourLeDroitDAppel() {
        XCTAssertTrue(Capacites.espace(me: me("surveillant"), droits: [Droit(action: "internat.appel", portee: "etablissement")]).contient(.appelNuit))
        XCTAssertFalse(Capacites.espace(me: me("surveillant"), droits: [Droit(action: "internat.lire", portee: "etablissement")]).contient(.appelNuit))
        XCTAssertFalse(Capacites.espace(me: me("parent"), droits: []).contient(.appelNuit))
    }
}
