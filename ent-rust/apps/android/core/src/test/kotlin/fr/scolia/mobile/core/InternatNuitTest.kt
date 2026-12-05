package fr.scolia.mobile.core

import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Appel de nuit du surveillant (socle 41, I6) : décodage du JSON du serveur, requêtes émises, règles d'écran. */
class InternatNuitTest {
    private fun client(s: FauxServeur) = ApiClient(FauxServeur.BASE, s, jeton = { "jeton" }, nouvelleCle = { "cle-neuve" })

    private val vue = """{"appel":{"id":"a1","nuit":"2026-12-04","type_appel":"soir","perimetre":"internat","batiment_id":null,"zone_id":null,"liste_id":null,
        "etat":"ouvert","a_posteriori":false,"ouvert_le":"2026-12-04T20:00:00Z","clos_le":null,"valide_le":null,"nb_attendus":3,"nb_ecarts":null,"complement":0},
        "calcule_le":"2026-12-04T20:01:00Z","nb_pointes":1,"ecarts_avec_attendu_actuel":["e3"],
        "lignes":[
          {"eleve_id":"e2","nom":"Martin","prenom":"Zoé","protege":false,"chambre_code":"B12","lit_numero":2,"statut":"attendu","motif_code":null,"marque":null,"marque_a":null,"conflit":false,"marques_en_conflit":[],"renvoi_infirmerie":false,"corrige":false},
          {"eleve_id":"e1","nom":"Durand","prenom":"Léo","protege":false,"chambre_code":"A03","lit_numero":1,"statut":"attendu","marque":"present","conflit":true,"marques_en_conflit":["present","absent"],"renvoi_infirmerie":false,"corrige":false,"champ_futur":1},
          {"eleve_id":"e3","nom":null,"prenom":null,"protege":true,"chambre_code":null,"lit_numero":null,"statut":"ajoute","marque":null,"conflit":false,"renvoi_infirmerie":false,"corrige":false}]}"""

    @Test
    fun la_vue_decode_s_ordonne_et_masque_les_identites_protegees() = runTest {
        val s = FauxServeur(mapOf("GET /internat/appels/a1" to ReponseHttp(200, vue)))
        val v = client(s).vueAppelNuit("a1")
        assertEquals("1 / 3 pointés", InternatNuit.progression(v))
        val ordre = InternatNuit.ordonner(v.lignes)
        assertEquals(listOf("e1", "e2", "e3"), ordre.map { it.eleveId })
        assertEquals("Léo Durand", InternatNuit.nomAffiche(ordre[0]))
        assertEquals("A03 · lit 1", InternatNuit.placeAffichee(ordre[0]))
        assertEquals("Élève (identité masquée)", InternatNuit.nomAffiche(ordre[2]))
        assertNull(InternatNuit.placeAffichee(ordre[2]))
        assertEquals(listOf("e2", "e3"), InternatNuit.restants(v).map { it.eleveId }.sorted())
    }

    @Test
    fun conflits_et_ecarts_sont_a_surveiller_avant_la_cloture() = runTest {
        val v = client(FauxServeur(mapOf("GET /internat/appels/a1" to ReponseHttp(200, vue)))).vueAppelNuit("a1")
        assertEquals(setOf("e1", "e3"), InternatNuit.aSurveiller(v).map { it.eleveId }.toSet())
        assertTrue(InternatNuit.peutPointer(v.appel))
        assertFalse(InternatNuit.peutPointer(v.appel.copy(etat = "clos")))
        assertFalse(InternatNuit.peutCloturer(v.appel.copy(etat = "valide")))
    }

    @Test
    fun pointer_envoie_la_marque_et_la_cle() = runTest {
        val s = FauxServeur(mapOf("POST /internat/appels/a1/pointages" to ReponseHttp(201,
            """{"fait_id":"f1","eleve_id":"e2","marque":"infirmerie","conflit":false,"renvoi_infirmerie":true}""")))
        val r = client(s).pointerNuit("a1", "e2", "infirmerie", cle = "k1")
        assertTrue(r.renvoiInfirmerie)
        val q = s.recues.single()
        assertEquals("k1", q.entetes["Idempotency-Key"])
        val c = Json.parseToJsonElement(q.corps!!).jsonObject
        assertEquals("e2", c["eleve_id"]!!.jsonPrimitive.content)
        assertEquals("infirmerie", c["marque"]!!.jsonPrimitive.content)
        assertTrue(InternatNuit.intentionPointage("a1", "e2", "present") != InternatNuit.intentionPointage("a1", "e2", "absent"))
    }

    @Test
    fun ouvrir_et_lister_envoient_la_nuit_et_le_type() = runTest {
        val s = FauxServeur(mapOf(
            "GET /internat/appels?nuit=2026-12-04" to ReponseHttp(200,
                """[{"id":"a1","nuit":"2026-12-04","type_appel":"soir","perimetre":"internat","etat":"clos","a_posteriori":false,"ouvert_le":"2026-12-04T20:00:00Z","nb_attendus":3,"nb_ecarts":1}]"""),
            "POST /internat/appels" to ReponseHttp(201, vue),
        ))
        val c = client(s)
        val liste = c.appelsNuit("2026-12-04")
        assertEquals("Clos", InternatNuit.libelleEtat(liste.single().etat))
        assertEquals(1, liste.single().nbEcarts)
        val v = c.ouvrirAppelNuit(OuvertureAppelBody(nuit = "2026-12-04", typeAppel = "soir"), cle = "k2")
        assertEquals("a1", v.appel.id)
        val corps = Json.parseToJsonElement(s.recues.last().corps!!).jsonObject
        assertEquals("soir", corps["type_appel"]!!.jsonPrimitive.content)
        assertEquals("internat", corps["perimetre"]!!.jsonPrimitive.content)
        assertEquals("Appel du soir", InternatNuit.libelleType("soir"))
    }

    @Test
    fun la_cloture_dit_les_cas_ouverts() = runTest {
        val s = FauxServeur(mapOf("POST /internat/appels/a1/cloture" to ReponseHttp(200,
            """{"appel":{"id":"a1","nuit":"2026-12-04","type_appel":"soir","perimetre":"internat","etat":"clos","ouvert_le":"2026-12-04T20:00:00Z","nb_attendus":3,"nb_ecarts":2},"cas_ouverts":["c1","c2"]}""")))
        val r = client(s).cloturerAppelNuit("a1", cle = "k3")
        assertEquals("Appel clos : 2 cas ouverts à suivre sur le web.", InternatNuit.messageCloture(r))
        assertEquals("Appel clos.", InternatNuit.messageCloture(r.copy(casOuverts = emptyList())))
    }

    @Test
    fun la_nuit_apres_minuit_est_celle_de_la_veille() {
        assertEquals("2026-12-04", InternatNuit.nuitEnCours(2026, 12, 4, 22))
        assertEquals("2026-12-04", InternatNuit.nuitEnCours(2026, 12, 5, 2))
        assertEquals("2026-12-31", InternatNuit.nuitEnCours(2027, 1, 1, 0))
        assertEquals("2028-02-29", InternatNuit.nuitEnCours(2028, 3, 1, 5))
        assertEquals("2027-02-28", InternatNuit.nuitEnCours(2027, 3, 1, 5))
        assertEquals("2026-12-05", InternatNuit.nuitEnCours(2026, 12, 5, 6))
    }

    @Test
    fun le_module_n_apparait_que_pour_le_droit_d_appel() {
        fun me(role: String) = Me("u1", "x@y.fr", "e1", role, null)
        assertTrue(Capacites.espacePour(me("surveillant"), listOf(Droit("internat.appel", "etablissement"))).contient(Module.APPEL_NUIT))
        assertFalse(Capacites.espacePour(me("surveillant"), listOf(Droit("internat.lire", "etablissement"))).contient(Module.APPEL_NUIT))
        assertFalse(Capacites.espacePour(me("parent"), emptyList()).contient(Module.APPEL_NUIT))
    }
}
