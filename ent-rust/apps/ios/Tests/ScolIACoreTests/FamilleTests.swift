import XCTest
@testable import ScolIACore

/// Discipline (vue famille, D3c) et évaluations (relevé expliqué, à venir, rattrapages, V7), miroir de `FamilleTest.kt` :
/// JSON tel que le serveur le sérialise, requêtes émises, mise en forme. Aucun calcul de moyenne : tout vient du serveur.
final class FamilleTests: XCTestCase {
    func client(_ s: FauxServeur) -> ApiClient {
        ApiClient(baseURL: FauxServeur.base, transport: s, jeton: { "jeton" }, nouvelleCle: { "cle-neuve" })
    }

    func corps(_ r: RequeteHttp) throws -> [String: Any] {
        try JSONSerialization.jsonObject(with: r.corps ?? Data()) as? [String: Any] ?? [:]
    }

    let procedure = """
    [{"id":"p1","numero":"PRO-2026-001","etat":"information_emise","qualite":"representant_legal",
      "faits_reproches":"Bousculade dans la cour.","notification_effective_le":"2026-12-01T09:00:00Z",
      "fin_delai_defense":"2026-12-08","decision_possible_le":"2026-12-09","peut_deposer":true,
      "pieces":[{"exemplaire_id":"x1","nature":"information_prealable","titre":"Information préalable","contenu":"Texte",
        "vos_droits":"Vous pouvez consulter le dossier.","emise_le":"2026-12-01T09:00:00Z","mode":"coffre","etat":"emise"}],
      "mes_observations":[{"id":"d1","nature":"ecrite","par_la_famille":true,"texte":"Mon message","cree_le":"2026-12-02T10:00:00Z","champ_futur":1}],
      "sanction":null,"champ_futur":true}]
    """

    func testLesProceduresSeDecodentEtSeLisentEnMotsSimples() async throws {
        let s = FauxServeur(["GET /eleves/e1/discipline/procedures-famille": (200, procedure)])
        let l = try await client(s).proceduresFamille("e1")
        XCTAssertEqual(l.count, 1)
        let p = l[0]
        XCTAssertEqual(p.numero, "PRO-2026-001")
        XCTAssertTrue(p.peutDeposer)
        XCTAssertNil(p.sanction)
        XCTAssertEqual(p.mesObservations[0].texte, "Mon message")
        XCTAssertTrue(FamilleDiscipline.piecesAOuvrir(p))
        XCTAssertEqual(FamilleDiscipline.libelleEtat(p.etat), "En cours : vous pouvez présenter votre défense")
        XCTAssertEqual(FamilleDiscipline.libelleRemise("emise"), "À remettre")
        XCTAssertEqual(FamilleDiscipline.libelleEtat("autre_chose"), "autre_chose")
    }

    func testUneDecisionSeDecodeAvecSonDelaiDeRecours() async throws {
        let s = FauxServeur(["GET /eleves/e1/discipline/procedures-famille": (200, """
        [{"id":"p2","numero":"PRO-2","etat":"notifiee","qualite":"eleve","faits_reproches":null,"notification_effective_le":null,
          "fin_delai_defense":null,"decision_possible_le":null,"peut_deposer":false,"pieces":[],"mes_observations":[],
          "sanction":{"categorie":"exclusion_temporaire","libelle":"Exclusion temporaire de la classe","duree_jours":3,
          "debut":"2026-12-10","fin":"2026-12-12","sursis":"aucun","decision_le":"2026-12-09","recours_jusqu_au":"2027-02-09","efface_prevu_le":null}}]
        """)])
        let p = try await client(s).proceduresFamille("e1")[0]
        XCTAssertEqual(p.sanction?.dureeJours, 3)
        XCTAssertEqual(p.sanction?.recoursJusquAu, "2027-02-09")
        XCTAssertTrue(FamilleDiscipline.close(p.etat))
        XCTAssertFalse(FamilleDiscipline.piecesAOuvrir(p))
    }

    func testOuvrirLesPiecesPosteAvecUneCleNeuve() async throws {
        let s = FauxServeur(["POST /discipline/procedures/p1/famille/ouvrir": (200, """
        {"id":"p1","numero":"PRO-2026-001","etat":"information_emise","qualite":"eleve","faits_reproches":null,"notification_effective_le":null,
         "fin_delai_defense":null,"decision_possible_le":null,"peut_deposer":true,
         "pieces":[{"exemplaire_id":"x1","nature":"information_prealable","titre":"T","contenu":"","vos_droits":"","emise_le":"2026-12-01T09:00:00Z","mode":"coffre","etat":"presentee"}],
         "mes_observations":[],"sanction":null}
        """)])
        let p = try await client(s).ouvrirPieces("p1")
        XCTAssertEqual(p.pieces[0].etat, "presentee")
        XCTAssertNotNil(try XCTUnwrap(s.recues.first).entetes["Idempotency-Key"])
    }

    func testDeposerEnvoieLeTexteNetAvecLaCle() async throws {
        let s = FauxServeur(["POST /discipline/procedures/p1/observations": (201,
            #"{"id":"d2","nature":"ecrite","par_la_famille":true,"texte":"Bonjour","cree_le":"2026-12-03T08:00:00Z"}"#)])
        let d = try await client(s).deposerObservations("p1", FamilleDiscipline.corpsObservations(nature: "ecrite", texte: "  Bonjour  "), cle: "k1")
        XCTAssertEqual(d.id, "d2")
        let r = try XCTUnwrap(s.recues.first)
        XCTAssertEqual(r.entetes["Idempotency-Key"], "k1")
        XCTAssertEqual(try corps(r)["texte"] as? String, "Bonjour")
        XCTAssertEqual(try corps(r)["nature"] as? String, "ecrite")
    }

    func testLesObservationsSeControlentCommeLEcranWeb() {
        XCTAssertEqual(FamilleDiscipline.erreurObservations(nature: "", texte: "x"), "Choisissez ce que vous déposez.")
        XCTAssertEqual(FamilleDiscipline.erreurObservations(nature: "ecrite", texte: "   "), "Écrivez votre message.")
        XCTAssertNil(FamilleDiscipline.erreurObservations(nature: "ecrite", texte: "Bonjour"))
        XCTAssertNil(FamilleDiscipline.erreurObservations(nature: "ecrite", texte: String(repeating: "😀", count: FamilleDiscipline.texteMax)))
        XCTAssertNotNil(FamilleDiscipline.erreurObservations(nature: "ecrite", texte: String(repeating: "a", count: FamilleDiscipline.texteMax + 1)))
        XCTAssertTrue(FamilleDiscipline.depots.allSatisfy { FamilleDiscipline.libelleDepot($0.code) == $0.libelle })
        let c = FamilleDiscipline.corpsObservations(nature: "ecrite", texte: "x")
        XCTAssertNotEqual(FamilleDiscipline.intention("p1", c), FamilleDiscipline.intention("p2", c))
    }

    // MARK: - Évaluations

    let releve = """
    {"eleve_id":"e1","periode_id":"t1","periode_libelle":"Trimestre 1","echelle_m":20000,"etat_periode":"ouverte",
     "provisoire":true,"mention_provisoire":"Moyenne provisoire",
     "calendrier":{"date_debut":"2026-09-01","date_fin":"2026-12-18","date_arret":null,"date_conseil":"2026-12-15"},
     "matieres":[{"matiere_id":"m1","matiere_libelle":"Mathématiques","moyenne_m":14500,"coef_m":3000,"hors_moyenne_generale":false,
       "explication":["2 notes comptent, coefficients 1 et 2."],
       "resultats":[{"evaluation_id":"v1","titre":"Contrôle 1","date_eval":"2026-10-10","statut":"note","abreviation":"","valeur_m":13000,"bareme_m":20000,"coef_m":1000,
          "commentaire":"Bien","stats":{"effectif":24,"moyenne_m":11250,"min_m":4000,"max_m":19000,"mediane_m":11000},"revision_possible":true},
         {"evaluation_id":"v2","titre":"Contrôle 2","date_eval":"2026-11-10","statut":"absent","abreviation":"Abs","valeur_m":null,"bareme_m":20000,"coef_m":2000,
          "commentaire":null,"stats":null,"revision_possible":false}]}],
     "moyenne_generale_m":14500,"explication_generale":["Moyenne des matières pondérée par les coefficients."],
     "retirees":[{"evaluation_id":"v3","titre":"DS","date_eval":"2026-11-20","matiere_libelle":"Histoire","mention":"résultats retirés pour vérification"}],
     "champ_futur":1}
    """

    func testLeReleveSeDecodeSansRienRecalculer() async throws {
        let s = FauxServeur(["GET /eva/v7/eleves/e1/releve?periode_id=t1": (200, releve)])
        let r = try await client(s).releveExplique("e1", periode: "t1")
        XCTAssertTrue(r.provisoire)
        XCTAssertEqual(FamilleEvaluations.moyenne(r.moyenneGeneraleM), "14,5")
        let m = r.matieres[0]
        XCTAssertEqual(FamilleEvaluations.moyenne(m.moyenneM), "14,5")
        XCTAssertEqual(FamilleEvaluations.texteResultat(m.resultats[0]), "13,0 / 20,0")
        XCTAssertEqual(FamilleEvaluations.texteResultat(m.resultats[1]), "Abs")
        XCTAssertEqual(FamilleEvaluations.moyenne(nil), "—")
        XCTAssertEqual(FamilleEvaluations.phraseStats(try XCTUnwrap(m.resultats[0].stats)),
                       "Classe (24 élèves notés) : moyenne 11,3, de 4,0 à 19,0, médiane 11,0")
        XCTAssertEqual(r.retirees.count, 1)
        XCTAssertTrue(m.resultats[0].revisionPossible)
    }

    func testLesPointsArrondissentAuDixiemeEnVirguleFrancaise() {
        XCTAssertEqual(FamilleEvaluations.points(12500), "12,5")
        XCTAssertEqual(FamilleEvaluations.points(0), "0,0")
        XCTAssertEqual(FamilleEvaluations.points(12250), "12,3")
        XCTAssertEqual(FamilleEvaluations.points(11950), "12,0")
        XCTAssertEqual(FamilleEvaluations.points(-1500), "−1,5")
        XCTAssertEqual(FamilleEvaluations.points(-10), "0,0")
    }

    func testLaMedianeNEstDiteQueSiLeServeurLEnvoie() {
        let s = StatsFamille(effectif: 12, moyenneM: 10000, minM: 5000, maxM: 15000)
        XCTAssertFalse(FamilleEvaluations.phraseStats(s).contains("médiane"))
    }

    func testAVenirDecodeEvaluationsRattrapagesEtDispenses() async throws {
        let s = FauxServeur(["GET /eva/v7/eleves/e1/a-venir": (200, """
        {"eleve_id":"e1","jour":"2026-12-06",
         "evaluations":[{"evaluation_id":"v9","titre":"Contrôle 3","date_eval":"2026-12-10","matiere_libelle":"Maths","bareme_m":20000,"coef_m":1000}],
         "rattrapages":[{"rattrapage_id":"r1","evaluation_titre":"Contrôle 2","matiere_libelle":"Maths","nature":"rattrapage","prevu_le":"2026-12-12",
           "heure":"13:30:00","lieu":"Salle 12","modalite":"Sur table","echeance":"2026-12-19"}],
         "dispenses":[{"matiere_libelle":"EPS","nature":"medicale","libelle":"Dispense d'EPS","du":"2026-12-01","au":null}]}
        """)])
        let a = try await client(s).aVenir("e1")
        XCTAssertEqual(a.evaluations.count, 1)
        XCTAssertEqual(FamilleEvaluations.libelleNatureRattrapage(a.rattrapages[0].nature), "Rattrapage")
        XCTAssertEqual(FamilleEvaluations.heureCourte(try XCTUnwrap(a.rattrapages[0].heure)), "13:30")
        XCTAssertNil(a.dispenses[0].au)
        XCTAssertFalse(FamilleEvaluations.avenirVide(a))
        XCTAssertTrue(FamilleEvaluations.avenirVide(AVenir(eleveId: "e1", jour: "2026-12-06")))
        XCTAssertEqual(FamilleEvaluations.libelleNatureRattrapage("inconnu"), "À passer")
    }

    func testLaPeriodeParDefautEstCelleDuJourSinonLaPlusRecente() async throws {
        let s = FauxServeur(["GET /evaluations/periodes": (200, """
        [{"id":"t1","code":"T1","libelle":"Trimestre 1","date_debut":"2026-09-01","date_fin":"2026-12-18","statut":"ouverte"},
         {"id":"t2","code":"T2","libelle":"Trimestre 2","date_debut":"2026-12-19","date_fin":"2027-03-20","statut":"ouverte"}]
        """)])
        let l = try await client(s).periodesNotes()
        XCTAssertEqual(FamilleEvaluations.periodeParDefaut(l, jour: "2026-12-06")?.id, "t1")
        XCTAssertEqual(FamilleEvaluations.periodeParDefaut(l, jour: "2027-07-01")?.id, "t2")
        XCTAssertNil(FamilleEvaluations.periodeParDefaut([], jour: "2026-12-06"))
    }

    func testLeGlossaireSeDecode() async throws {
        let s = FauxServeur(["GET /eva/v7/glossaire": (200,
            #"[{"categorie":"statut","terme":"Absent","abreviation":"Abs","definition":"L'élève était absent."}]"#)])
        let g = try await client(s).glossaire()
        XCTAssertEqual(g[0].abreviation, "Abs")
        XCTAssertEqual(FamilleEvaluations.libelleCategorieGlossaire(g[0].categorie), "Statuts d'un résultat")
    }
}
