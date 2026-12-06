import XCTest
@testable import ScolIACore

/// Factures et solde de la famille (socle 24), miroir de `FinancesTest.kt`.
final class FinancesTests: XCTestCase {
    func me(_ role: String, eleve: String? = nil) -> Me {
        Me(userId: "u", email: "x", etablissementId: "e", role: role, eleveId: eleve, passkeyCount: 1, portee: "complete")
    }

    let reponse = """
    {"comptes":[{"foyer_id":"f1","foyer":"Famille Potter","mode_paiement":"prelevement",
      "solde_centimes":123450,"credit_centimes":0,
      "factures":[
        {"id":"a","numero":"F-2027-001","type_piece":"facture","origine":null,"statut":"emise","foyer_id":"f1","foyer":"Famille Potter",
         "libelle":"Scolarité T2","annee_scolaire":"2026-2027","total_centimes":123450,"regle_centimes":0,"reste_centimes":123450,
         "facture_origine_id":null,"created_at":"2027-01-02T08:00:00Z","emise_at":"2027-01-03T08:00:00Z"},
        {"id":"b","numero":"","type_piece":"facture","statut":"brouillon","libelle":"Brouillon","annee_scolaire":null,"total_centimes":500,"regle_centimes":0,"reste_centimes":500,"emise_at":null}],
      "echeances":[
        {"facture_id":"a","facture_numero":"F-2027-001","echeance":{"id":"x","rang":2,"libelle":"Échéance 2","date_echeance":"2027-02-05","montant_centimes":61725,"couvert_centimes":0,"etat":"a_venir","prelevement":null}},
        {"facture_id":"a","facture_numero":"F-2027-001","echeance":{"id":"y","rang":1,"libelle":"Échéance 1","date_echeance":"2027-01-05","montant_centimes":61725,"couvert_centimes":1000,"etat":"en_retard","prelevement":null}},
        {"facture_id":"a","facture_numero":"F-2026-009","echeance":{"id":"z","rang":0,"libelle":"Acompte","date_echeance":"2026-09-05","montant_centimes":5000,"couvert_centimes":5000,"etat":"payee","prelevement":"execute"}}],
      "mandats":[{"id":"m","rum":"RUM1","iban_masque":"FR76 •••• 0189","titulaire":"J. Potter","statut":"actif","signe_at":"2026-09-01T08:00:00Z"}]}],
     "paiement_en_ligne":{"actif":false,"prestataire":null,"message":"Paiement en ligne indisponible"}}
    """

    func client(_ s: FauxServeur) -> ApiClient {
        ApiClient(baseURL: FauxServeur.base, transport: s, jeton: { "jeton" }, nouvelleCle: { "cle-neuve" })
    }

    func testDecodeLaReponseDuServeur() async throws {
        let s = FauxServeur(["GET /finances/famille": (200, reponse)])
        let c = try XCTUnwrap(try await client(s).financesFamille().comptes.first)
        XCTAssertEqual(c.foyer, "Famille Potter")
        XCTAssertEqual(c.soldeCentimes, 123450)
        XCTAssertEqual(c.mandats.first?.ibanMasque, "FR76 •••• 0189")
        XCTAssertEqual(c.echeances.count, 3)
    }

    func testEurosSansDependreDeLaLocale() {
        XCTAssertEqual(FinancesFamille.euros(123450), "1\u{00A0}234,50\u{00A0}€")
        XCTAssertEqual(FinancesFamille.euros(5), "0,05\u{00A0}€")
        XCTAssertEqual(FinancesFamille.euros(123456700), "1\u{00A0}234\u{00A0}567,00\u{00A0}€")
        XCTAssertEqual(FinancesFamille.euros(-1200), "-12,00\u{00A0}€")
    }

    func testSoldeCreditEtRienAPayer() {
        let base = CompteFoyer(foyerId: "f", foyer: "Foyer")
        XCTAssertEqual(FinancesFamille.libelleSolde(CompteFoyer(foyerId: "f", soldeCentimes: 1200)), "Reste à payer : 12,00\u{00A0}€")
        XCTAssertEqual(FinancesFamille.libelleSolde(CompteFoyer(foyerId: "f", creditCentimes: 300)), "Rien à payer · crédit de 3,00\u{00A0}€")
        XCTAssertEqual(FinancesFamille.libelleSolde(base), "Rien à payer")
        XCTAssertEqual(FinancesFamille.libelleMode("prelevement"), "Prélèvement")
    }

    func testBrouillonsCachesEcheancesEnRetardDAbord() async throws {
        let s = FauxServeur(["GET /finances/famille": (200, reponse)])
        let c = try XCTUnwrap(try await client(s).financesFamille().comptes.first)
        XCTAssertEqual(FinancesFamille.facturesVisibles(c).map(\.numero), ["F-2027-001"], "le brouillon n'est jamais montré")
        XCTAssertEqual(FinancesFamille.libelleStatut(c.factures[0]), "Facture à régler")
        XCTAssertEqual(FinancesFamille.echeancesARegler(c).map(\.echeance.libelle), ["Échéance 1", "Échéance 2"])
        XCTAssertTrue(FinancesFamille.enRetard(c))
        XCTAssertEqual(FinancesFamille.libelleEtatEcheance("en_retard"), "En retard")
        XCTAssertEqual(FinancesFamille.libelleStatut(FactureResume(id: "a", typePiece: "avoir", statut: "emise")), "Avoir")
    }

    func testModuleReserveALaFamille() {
        let famille = Capacites.espace(me: me("parent"), droits: [])
        XCTAssertTrue(famille.contient(.finances))
        XCTAssertFalse(famille.onglets.contains(.finances), "rangé dans « Plus »")
        XCTAssertFalse(Capacites.espace(me: me("eleve", eleve: "el1"), droits: []).contient(.finances))
        XCTAssertFalse(Capacites.espace(me: me("prof"), droits: [Droit(action: "absences.lire", portee: "mes_classes")]).contient(.finances))
        XCTAssertEqual(famille.modules.last, .profil)
    }
}
