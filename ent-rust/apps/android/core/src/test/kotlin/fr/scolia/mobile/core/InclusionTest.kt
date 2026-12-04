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

/** Inclusion (socle 35, IN10a) : décodage du JSON tel que le serveur le sérialise, requêtes émises, règles de saisie. */
class InclusionTest {
    private fun client(s: FauxServeur) = ApiClient(FauxServeur.BASE, s, jeton = { "jeton" }, nouvelleCle = { "cle-neuve" })

    private val accompagne = """[{"accompagnement_id":"a1","eleve_id":"e1","nom":"Durand","prenom":"Léa","type_accompagnement":"individuelle",
        "plages":[{"nature":"classe","jour_semaine":1,"debut":"08:00:00","fin":"09:30:00"}],
        "mesures":[{"code":"tiers_temps","libelle":"Tiers-temps"}],"champ_futur":1}]"""

    @Test
    fun mes_accompagnes_decode_la_reponse_du_serveur() = runTest {
        val s = FauxServeur(mapOf("GET /inclusion/mes-accompagnes" to ReponseHttp(200, accompagne)))
        val l = client(s).mesAccompagnes()
        assertEquals(1, l.size)
        assertEquals("Léa", l[0].prenom)
        assertEquals("lundi de 8 h à 9 h 30", Inclusion.libellePlage(l[0].plages[0]))
        assertEquals("Tiers-temps", l[0].mesures[0].libelle)
        assertEquals("Accompagnement individuel", Inclusion.libelleType(l[0].typeAccompagnement))
    }

    @Test
    fun noter_envoie_le_texte_net_avec_la_cle_et_lit_le_201() = runTest {
        val s = FauxServeur(mapOf("POST /inclusion/accompagnements/a1/notes" to ReponseHttp(201, """{"id":"n1"}""")))
        val corps = Inclusion.corpsNote("  Bonne journée  ")
        val cree = client(s).noterAccompagnement("a1", corps, cle = "k1")
        assertEquals("n1", cree.id)
        val r = s.recues.single()
        assertEquals("k1", r.entetes["Idempotency-Key"])
        assertEquals("Bonne journée", Json.parseToJsonElement(r.corps!!).jsonObject["texte"]!!.jsonPrimitive.content)
    }

    @Test
    fun notes_decode_la_liste() = runTest {
        val s = FauxServeur(mapOf("GET /inclusion/accompagnements/a1/notes" to ReponseHttp(200, """[{"id":"n1","cree_le":"2026-12-03T09:00:00Z","texte":"RAS"}]""")))
        assertEquals("RAS", client(s).notesAccompagnement("a1")[0].texte)
    }

    @Test
    fun lire_les_mesures_accuse_sans_cle_reutilisee() = runTest {
        val s = FauxServeur(mapOf("POST /inclusion/mesures/lecture" to ReponseHttp(200, """[{"code":"tiers_temps","libelle":"Tiers-temps"}]""")))
        val l = client(s).lireMesures("e1")
        assertEquals("tiers_temps", l[0].code)
        val r = s.recues.single()
        assertEquals("e1", Json.parseToJsonElement(r.corps!!).jsonObject["eleve_id"]!!.jsonPrimitive.content)
        assertNotNull(r.entetes["Idempotency-Key"], "une clé neuve est tirée à chaque ouverture")
    }

    @Test
    fun mes_mesures_exige_l_eleve_et_garde_l_avis_vide_pour_la_famille() = runTest {
        val s = FauxServeur(mapOf("GET /inclusion/mes-mesures?eleve=e1" to ReponseHttp(200,
            """[{"code":"tiers_temps","libelle":"Tiers-temps","explication":"Plus de temps","avis":null}]""")))
        val l = client(s).mesMesures("e1")
        assertEquals("Plus de temps", l[0].explication)
        assertNull(l[0].avis)
    }

    @Test
    fun la_note_se_controle_comme_le_serveur() {
        assertEquals("Écrivez la note.", Inclusion.erreurNote("   "))
        assertNull(Inclusion.erreurNote("a".repeat(600)))
        assertTrue(Inclusion.erreurNote("a".repeat(601)) != null)
        // Un emoji compte pour un caractère, pas pour deux unités UTF-16.
        assertNull(Inclusion.erreurNote("😀".repeat(600)))
        // Aucun caractère de contrôle n'est réécrit : le serveur ne les refuse pas pour cette route.
        assertEquals("a\tb", Inclusion.net(" a\tb "))
    }

    @Test
    fun l_intention_depend_de_l_accompagnement_et_du_texte() {
        val c = Inclusion.corpsNote("x")
        assertTrue(Inclusion.intentionNote("a1", c) != Inclusion.intentionNote("a2", c))
        assertTrue(Inclusion.intentionNote("a1", c) != Inclusion.intentionNote("a1", Inclusion.corpsNote("y")))
    }

    @Test
    fun donner_un_retour_envoie_l_avis_et_lit_le_201() = runTest {
        val s = FauxServeur(mapOf("POST /inclusion/mesures/retour" to ReponseHttp(201, """{"id":"r1"}""")))
        val cree = client(s).donnerRetour(DonnerRetourBody("e1", "tiers_temps", "gene"))
        assertEquals("r1", cree.id)
        val c = Json.parseToJsonElement(s.recues.single().corps!!).jsonObject
        assertEquals("e1", c["eleve_id"]!!.jsonPrimitive.content)
        assertEquals("tiers_temps", c["code"]!!.jsonPrimitive.content)
        assertEquals("gene", c["avis"]!!.jsonPrimitive.content)
    }

    @Test
    fun les_avis_ont_un_libelle_et_l_inconnu_reste_tel_quel() {
        assertEquals(listOf("aide", "gene", "ne_sait_pas"), Inclusion.AVIS)
        assertTrue(Inclusion.AVIS.all { Inclusion.libelleAvis(it) != it })
        assertEquals("utile", Inclusion.libelleAvis("utile"))
    }
}
