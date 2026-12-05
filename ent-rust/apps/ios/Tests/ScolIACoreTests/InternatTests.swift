import XCTest
@testable import ScolIACore

/// Internat famille et élève (socle 41), miroir d'`InternatTest.kt`.
final class InternatTests: XCTestCase {
    func client(_ s: FauxServeur) -> ApiClient {
        ApiClient(baseURL: FauxServeur.base, transport: s, jeton: { "jeton" }, nouvelleCle: { "cle-neuve" })
    }

    func corps(_ r: RequeteHttp) throws -> [String: Any] {
        try JSONSerialization.jsonObject(with: r.corps ?? Data()) as? [String: Any] ?? [:]
    }

    func me(_ role: String, eleve: String? = nil) -> Me {
        Me(userId: "u", email: "x", etablissementId: "e", role: role, eleveId: eleve, passkeyCount: 1, portee: "complete")
    }

    let famille = """
    [{"eleve_id":"e1","prenom":"Léa","creneaux":{"campagne_id":"c1","titre":"Installation de la rentrée","lieu":"Hall","ouverte":true,
      "ouverte_du":"2026-08-20","ouverte_au":"2026-08-30","creneaux":[
        {"jour":"2026-09-01","debut":"09:00:00","fin":"09:30:00","places":4,"restantes":0},
        {"jour":"2026-09-01","debut":"09:30:00","fin":"10:00:00","places":4,"restantes":2}]},
      "reservation":{"id":"r1","campagne_id":"c1","eleve_id":"e1","jour":"2026-09-01","debut":"09:00:00","fin":"09:30:00","statut":"confirmee","par_l_internat":false,"remplace_id":null}}]
    """

    func testInstallationDecodeEtNeProposeQueLesCreneauxLibres() async throws {
        let s = FauxServeur(["GET /internat/installation/famille": (200, famille)])
        let l = try await client(s).installationFamille()
        let i = try XCTUnwrap(l.first)
        XCTAssertEqual(i.prenom, "Léa")
        XCTAssertEqual(Internat.creneauxLibres(i.creneaux).count, 1)
        XCTAssertEqual(Internat.libelleCreneau(Internat.creneauxLibres(i.creneaux)[0]), "01/09 · 9 h 30 à 10 h")
        XCTAssertEqual(Internat.reservationEnVigueur(i)?.id, "r1")
        XCTAssertTrue(Internat.peutReserver(i))
    }

    func testReserverEnvoieLeCreneauEtLaCle() async throws {
        let s = FauxServeur([
            "GET /internat/installation/famille": (200, famille),
            "POST /internat/installation/reservations": (200, #"{"id":"r2","campagne_id":"c1","eleve_id":"e1","jour":"2026-09-01","debut":"09:30:00","fin":"10:00:00","statut":"confirmee","par_l_internat":false,"remplace_id":"r1"}"#),
        ])
        let c = client(s)
        let i = try await c.installationFamille()[0]
        let b = Internat.corpsReservation(i, Internat.creneauxLibres(i.creneaux)[0])
        let r = try await c.reserverInstallation(b, cle: "k1")
        XCTAssertEqual(r.remplaceId, "r1")
        let q = try XCTUnwrap(s.recues.last)
        XCTAssertEqual(q.entetes["Idempotency-Key"], "k1")
        XCTAssertEqual(try corps(q)["campagne_id"] as? String, "c1")
        XCTAssertEqual(try corps(q)["debut"] as? String, "09:30:00")
        XCTAssertNotEqual(Internat.intentionReservation(b), Internat.intentionReservation(ReserverBody(campagneId: "c1", eleveId: "e1", jour: "2026-09-01", debut: "10:00:00")))
    }

    func testUneReservationAnnuleeNeComptePas() async throws {
        let s = FauxServeur(["POST /internat/installation/reservations/r1/annuler": (200, #"{"id":"r1","campagne_id":"c1","eleve_id":"e1","jour":"2026-09-01","debut":"09:00:00","fin":"09:30:00","statut":"annulee","par_l_internat":false}"#)])
        let r = try await client(s).annulerReservationInstallation("r1", cle: "k2")
        XCTAssertEqual(Internat.libelleStatutReservation(r.statut), "Annulée")
        let i = InstallationFamille(eleveId: "e1", prenom: "Léa", creneaux: CreneauxInstallation(campagneId: "c1"), reservation: r)
        XCTAssertNil(Internat.reservationEnVigueur(i))
        XCTAssertFalse(Internat.peutReserver(i), "fenêtre fermée par défaut")
    }

    func testLePlanningDecodeEtSignaleLesSortiesARepondre() async throws {
        let s = FauxServeur(["GET /internat/eleves/e1/planning": (200, """
        {"eleve_id":"e1","etudes_et_activites":[{"temps_id":"t1","nature":"etude","libelle":"Étude surveillée","lieu":null,"debut":"2026-12-07T17:00:00Z","fin":"2026-12-07T18:30:00Z"}],
         "sorties_groupe":[{"sortie_id":"g1","eleve_id":"e1","titre":"Cinéma","lieu":"Ville","debut":"2026-12-10T18:00:00Z","fin":"2026-12-10T22:00:00Z","statut":"planifiee","etat":"en_attente","peut_repondre":true},
                           {"sortie_id":"g2","eleve_id":"e1","titre":"Match","lieu":"Stade","debut":"2026-12-12T18:00:00Z","fin":"2026-12-12T22:00:00Z","statut":"planifiee","etat":"autorise","peut_repondre":false}]}
        """)])
        let p = try await client(s).planningInternat("e1")
        XCTAssertEqual(Internat.libelleNature(p.etudesEtActivites[0].nature), "Étude")
        XCTAssertEqual(Internat.jourHeure(p.etudesEtActivites[0].debut), "07/12 à 17 h")
        XCTAssertEqual(Internat.aRepondre(p).map(\.sortieId), ["g1"])
        XCTAssertEqual(Internat.libelleEtatSortie("autorise"), "Autorisée")
        XCTAssertFalse(Internat.vide(p))
    }

    func testRepondreAUneSortieEnvoieL_accord() async throws {
        let s = FauxServeur(["POST /internat/sorties-groupe/g1/eleves/e1/reponse": (200, #"{"sortie_id":"g1","eleve_id":"e1","titre":"Cinéma","lieu":"Ville","debut":"2026-12-10T18:00:00Z","fin":"2026-12-10T22:00:00Z","statut":"planifiee","etat":"autorise","peut_repondre":true}"#)])
        let r = try await client(s).repondreSortieGroupe("g1", eleveId: "e1", accord: true, cle: "k3")
        XCTAssertEqual(r.etat, "autorise")
        XCTAssertEqual(try corps(try XCTUnwrap(s.recues.first))["accord"] as? Bool, true)
        XCTAssertNotEqual(Internat.intentionReponse("g1", "e1", true), Internat.intentionReponse("g1", "e1", false))
    }

    func testLesCheminsDeLInternatSontHorsCache() {
        XCTAssertEqual(Internat.prefixeChemins, "/internat/")
    }

    func testL_internatSeMontreAuxElevesEtAuxFamillesSeulement() {
        XCTAssertTrue(Capacites.espace(me: me("parent"), droits: []).contient(.internat))
        XCTAssertTrue(Capacites.espace(me: me("eleve", eleve: "el1"), droits: []).contient(.internat))
        XCTAssertFalse(Capacites.espace(me: me("prof"), droits: [Droit(action: "absences.lire", portee: "mes_classes")]).contient(.internat))
    }
}
