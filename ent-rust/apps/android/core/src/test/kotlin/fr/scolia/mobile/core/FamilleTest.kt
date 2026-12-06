package fr.scolia.mobile.core

import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Discipline (vue famille, D3c) et évaluations (relevé expliqué, à venir, rattrapages, V7) : décodage du JSON tel que le
 * serveur le sérialise, requêtes émises, mise en forme. Aucun calcul de moyenne : tout vient du serveur.
 */
class FamilleTest {
    private fun client(s: FauxServeur) = ApiClient(FauxServeur.BASE, s, jeton = { "jeton" }, nouvelleCle = { "cle-neuve" })

    private val procedure = """[{"id":"p1","numero":"PRO-2026-001","etat":"information_emise","qualite":"representant_legal",
        "faits_reproches":"Bousculade dans la cour.","notification_effective_le":"2026-12-01T09:00:00Z",
        "fin_delai_defense":"2026-12-08","decision_possible_le":"2026-12-09","peut_deposer":true,
        "pieces":[{"exemplaire_id":"x1","nature":"information_prealable","titre":"Information préalable","contenu":"Texte",
          "vos_droits":"Vous pouvez consulter le dossier.","emise_le":"2026-12-01T09:00:00Z","mode":"coffre","etat":"emise"}],
        "mes_observations":[{"id":"d1","nature":"ecrite","par_la_famille":true,"texte":"Mon message","cree_le":"2026-12-02T10:00:00Z","champ_futur":1}],
        "sanction":null,"champ_futur":true}]"""

    @Test
    fun les_procedures_se_decodent_et_se_lisent_en_mots_simples() = runTest {
        val s = FauxServeur(mapOf("GET /eleves/e1/discipline/procedures-famille" to ReponseHttp(200, procedure)))
        val l = client(s).proceduresFamille("e1")
        assertEquals(1, l.size)
        val p = l[0]
        assertEquals("PRO-2026-001", p.numero)
        assertTrue(p.peutDeposer)
        assertNull(p.sanction)
        assertEquals("Mon message", p.mesObservations[0].texte)
        assertTrue(FamilleDiscipline.piecesAOuvrir(p))
        assertEquals("En cours : vous pouvez présenter votre défense", FamilleDiscipline.libelleEtat(p.etat))
        assertEquals("À remettre", FamilleDiscipline.libelleRemise("emise"))
        assertEquals("autre_chose", FamilleDiscipline.libelleEtat("autre_chose"))
    }

    @Test
    fun une_decision_se_decode_avec_son_delai_de_recours() = runTest {
        val s = FauxServeur(mapOf("GET /eleves/e1/discipline/procedures-famille" to ReponseHttp(200,
            """[{"id":"p2","numero":"PRO-2","etat":"notifiee","peut_deposer":false,"pieces":[],
            "sanction":{"categorie":"exclusion_temporaire","libelle":"Exclusion temporaire de la classe","duree_jours":3,
            "debut":"2026-12-10","fin":"2026-12-12","sursis":"aucun","decision_le":"2026-12-09","recours_jusqu_au":"2027-02-09","efface_prevu_le":null}}]""")))
        val p = client(s).proceduresFamille("e1")[0]
        assertEquals(3, p.sanction!!.dureeJours)
        assertEquals("2027-02-09", p.sanction!!.recoursJusquAu)
        assertTrue(FamilleDiscipline.close(p.etat))
        assertTrue(!FamilleDiscipline.piecesAOuvrir(p))
    }

    @Test
    fun ouvrir_les_pieces_poste_sans_cle_reutilisee() = runTest {
        val s = FauxServeur(mapOf("POST /discipline/procedures/p1/famille/ouvrir" to ReponseHttp(200,
            """{"id":"p1","numero":"PRO-2026-001","etat":"information_emise","pieces":[{"exemplaire_id":"x1","nature":"information_prealable","titre":"T","emise_le":"2026-12-01T09:00:00Z","etat":"presentee"}]}""")))
        val p = client(s).ouvrirPieces("p1")
        assertEquals("presentee", p.pieces[0].etat)
        assertNotNull(s.recues.single().entetes["Idempotency-Key"])
    }

    @Test
    fun deposer_envoie_le_texte_net_avec_la_cle() = runTest {
        val s = FauxServeur(mapOf("POST /discipline/procedures/p1/observations" to ReponseHttp(201,
            """{"id":"d2","nature":"ecrite","par_la_famille":true,"texte":"Bonjour","cree_le":"2026-12-03T08:00:00Z"}""")))
        val corps = FamilleDiscipline.corpsObservations("ecrite", "  Bonjour  ")
        val d = client(s).deposerObservations("p1", corps, cle = "k1")
        assertEquals("d2", d.id)
        val r = s.recues.single()
        assertEquals("k1", r.entetes["Idempotency-Key"])
        val c = Json.parseToJsonElement(r.corps!!).jsonObject
        assertEquals("Bonjour", c["texte"]!!.jsonPrimitive.content)
        assertEquals("ecrite", c["nature"]!!.jsonPrimitive.content)
    }

    @Test
    fun les_observations_se_controlent_comme_l_ecran_web() {
        assertEquals("Choisissez ce que vous déposez.", FamilleDiscipline.erreurObservations("", "x"))
        assertEquals("Écrivez votre message.", FamilleDiscipline.erreurObservations("ecrite", "   "))
        assertNull(FamilleDiscipline.erreurObservations("ecrite", "Bonjour"))
        assertNull(FamilleDiscipline.erreurObservations("ecrite", "😀".repeat(FamilleDiscipline.TEXTE_MAX)))
        assertTrue(FamilleDiscipline.erreurObservations("ecrite", "a".repeat(FamilleDiscipline.TEXTE_MAX + 1)) != null)
        assertTrue(FamilleDiscipline.DEPOTS.all { FamilleDiscipline.libelleDepot(it.first) == it.second })
        val c = FamilleDiscipline.corpsObservations("ecrite", "x")
        assertTrue(FamilleDiscipline.intention("p1", c) != FamilleDiscipline.intention("p2", c))
    }

    // ---------- Évaluations ----------

    private val releve = """{"eleve_id":"e1","periode_id":"t1","periode_libelle":"Trimestre 1","echelle_m":20000,
        "etat_periode":"ouverte","provisoire":true,"mention_provisoire":"Moyenne provisoire","calendrier":{"date_debut":"2026-09-01","date_fin":"2026-12-18","date_arret":null,"date_conseil":"2026-12-15"},
        "matieres":[{"matiere_id":"m1","matiere_libelle":"Mathématiques","moyenne_m":14500,"coef_m":3000,"hors_moyenne_generale":false,
          "explication":["2 notes comptent, coefficients 1 et 2."],
          "resultats":[{"evaluation_id":"v1","titre":"Contrôle 1","date_eval":"2026-10-10","statut":"note","abreviation":"","valeur_m":13000,"bareme_m":20000,"coef_m":1000,
             "commentaire":"Bien","stats":{"effectif":24,"moyenne_m":11250,"min_m":4000,"max_m":19000,"mediane_m":11000},"revision_possible":true},
            {"evaluation_id":"v2","titre":"Contrôle 2","date_eval":"2026-11-10","statut":"absent","abreviation":"Abs","valeur_m":null,"bareme_m":20000,"coef_m":2000,"commentaire":null,"stats":null,"revision_possible":false}]}],
        "moyenne_generale_m":14500,"explication_generale":["Moyenne des matières pondérée par les coefficients."],
        "retirees":[{"evaluation_id":"v3","titre":"DS","date_eval":"2026-11-20","matiere_libelle":"Histoire","mention":"résultats retirés pour vérification"}],"champ_futur":1}"""

    @Test
    fun le_releve_se_decode_sans_rien_recalculer() = runTest {
        val s = FauxServeur(mapOf("GET /eva/v7/eleves/e1/releve?periode_id=t1" to ReponseHttp(200, releve)))
        val r = client(s).releveExplique("e1", "t1")
        assertTrue(r.provisoire)
        assertEquals("14,5", FamilleEvaluations.moyenne(r.moyenneGeneraleM))
        val m = r.matieres[0]
        assertEquals("14,5", FamilleEvaluations.moyenne(m.moyenneM))
        assertEquals("13,0 / 20,0", FamilleEvaluations.texteResultat(m.resultats[0]))
        assertEquals("Abs", FamilleEvaluations.texteResultat(m.resultats[1]))
        assertEquals("—", FamilleEvaluations.moyenne(null))
        assertEquals("Classe (24 élèves notés) : moyenne 11,3, de 4,0 à 19,0, médiane 11,0", FamilleEvaluations.phraseStats(m.resultats[0].stats!!))
        assertEquals(1, r.retirees.size)
        assertTrue(m.resultats[0].revisionPossible)
    }

    @Test
    fun les_points_arrondissent_au_dixieme_en_virgule_francaise() {
        assertEquals("12,5", FamilleEvaluations.points(12500))
        assertEquals("0,0", FamilleEvaluations.points(0))
        assertEquals("12,3", FamilleEvaluations.points(12250))
        assertEquals("12,0", FamilleEvaluations.points(11950))
        assertEquals("−1,5", FamilleEvaluations.points(-1500))
        assertEquals("0,0", FamilleEvaluations.points(-10))
    }

    @Test
    fun la_mediane_n_est_dite_que_si_le_serveur_l_envoie() {
        val s = StatsFamille(effectif = 12, moyenneM = 10000, minM = 5000, maxM = 15000)
        assertTrue(!FamilleEvaluations.phraseStats(s).contains("médiane"))
    }

    @Test
    fun a_venir_decode_evaluations_rattrapages_et_dispenses() = runTest {
        val s = FauxServeur(mapOf("GET /eva/v7/eleves/e1/a-venir" to ReponseHttp(200,
            """{"eleve_id":"e1","jour":"2026-12-06",
            "evaluations":[{"evaluation_id":"v9","titre":"Contrôle 3","date_eval":"2026-12-10","matiere_libelle":"Maths","bareme_m":20000,"coef_m":1000}],
            "rattrapages":[{"rattrapage_id":"r1","evaluation_titre":"Contrôle 2","matiere_libelle":"Maths","nature":"rattrapage","prevu_le":"2026-12-12","heure":"13:30:00","lieu":"Salle 12","modalite":"Sur table","echeance":"2026-12-19"}],
            "dispenses":[{"matiere_libelle":"EPS","nature":"medicale","libelle":"Dispense d'EPS","du":"2026-12-01","au":null}]}""")))
        val a = client(s).aVenir("e1")
        assertEquals(1, a.evaluations.size)
        assertEquals("Rattrapage", FamilleEvaluations.libelleNatureRattrapage(a.rattrapages[0].nature))
        assertEquals("13:30", FamilleEvaluations.heureCourte(a.rattrapages[0].heure!!))
        assertNull(a.dispenses[0].au)
        assertTrue(!FamilleEvaluations.avenirVide(a))
        assertTrue(FamilleEvaluations.avenirVide(AVenir("e1", "2026-12-06")))
        assertEquals("À passer", FamilleEvaluations.libelleNatureRattrapage("inconnu"))
    }

    @Test
    fun la_periode_par_defaut_est_celle_du_jour_sinon_la_plus_recente() = runTest {
        val s = FauxServeur(mapOf("GET /evaluations/periodes" to ReponseHttp(200,
            """[{"id":"t1","code":"T1","libelle":"Trimestre 1","date_debut":"2026-09-01","date_fin":"2026-12-18","statut":"ouverte"},
            {"id":"t2","code":"T2","libelle":"Trimestre 2","date_debut":"2026-12-19","date_fin":"2027-03-20","statut":"ouverte"}]""")))
        val l = client(s).periodesNotes()
        assertEquals("t1", FamilleEvaluations.periodeParDefaut(l, "2026-12-06")!!.id)
        assertEquals("t2", FamilleEvaluations.periodeParDefaut(l, "2027-07-01")!!.id)
        assertNull(FamilleEvaluations.periodeParDefaut(emptyList(), "2026-12-06"))
    }

    @Test
    fun le_glossaire_se_decode() = runTest {
        val s = FauxServeur(mapOf("GET /eva/v7/glossaire" to ReponseHttp(200,
            """[{"categorie":"statut","terme":"Absent","abreviation":"Abs","definition":"L'élève était absent."}]""")))
        val g = client(s).glossaire()
        assertEquals("Abs", g[0].abreviation)
        assertEquals("Statuts d'un résultat", FamilleEvaluations.libelleCategorieGlossaire(g[0].categorie))
    }
}
