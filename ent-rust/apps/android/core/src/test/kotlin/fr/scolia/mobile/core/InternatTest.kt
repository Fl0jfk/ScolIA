package fr.scolia.mobile.core

import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Internat famille et élève (socle 41) : décodage du JSON du serveur, requêtes émises, règles d'écran. */
class InternatTest {
    private fun client(s: FauxServeur) = ApiClient(FauxServeur.BASE, s, jeton = { "jeton" }, nouvelleCle = { "cle-neuve" })

    private val famille = """[{"eleve_id":"e1","prenom":"Léa","creneaux":{"campagne_id":"c1","titre":"Installation de la rentrée","lieu":"Hall","ouverte":true,
        "ouverte_du":"2026-08-20","ouverte_au":"2026-08-30","creneaux":[
          {"jour":"2026-09-01","debut":"09:00:00","fin":"09:30:00","places":4,"restantes":0},
          {"jour":"2026-09-01","debut":"09:30:00","fin":"10:00:00","places":4,"restantes":2}]},
        "reservation":{"id":"r1","campagne_id":"c1","eleve_id":"e1","jour":"2026-09-01","debut":"09:00:00","fin":"09:30:00","statut":"confirmee","par_l_internat":false,"remplace_id":null}}]"""

    @Test
    fun l_installation_decode_et_ne_propose_que_les_creneaux_libres() = runTest {
        val s = FauxServeur(mapOf("GET /internat/installation/famille" to ReponseHttp(200, famille)))
        val l = client(s).installationFamille().single()
        assertEquals("Léa", l.prenom)
        assertEquals(1, Internat.creneauxLibres(l.creneaux).size)
        assertEquals("01/09 · 9 h 30 à 10 h", Internat.libelleCreneau(Internat.creneauxLibres(l.creneaux).single()))
        assertEquals("r1", Internat.reservationEnVigueur(l)!!.id)
        assertTrue(Internat.peutReserver(l))
    }

    @Test
    fun reserver_envoie_le_creneau_et_la_cle() = runTest {
        val i = Json { ignoreUnknownKeys = true }.decodeFromString(ListSerializerInstallation, famille).single()
        val corps = Internat.corpsReservation(i, Internat.creneauxLibres(i.creneaux).single())
        val s = FauxServeur(mapOf("POST /internat/installation/reservations" to ReponseHttp(200,
            """{"id":"r2","campagne_id":"c1","eleve_id":"e1","jour":"2026-09-01","debut":"09:30:00","fin":"10:00:00","statut":"confirmee","par_l_internat":false,"remplace_id":"r1"}""")))
        val r = client(s).reserverInstallation(corps, cle = "k1")
        assertEquals("r1", r.remplaceId)
        val q = s.recues.single()
        assertEquals("k1", q.entetes["Idempotency-Key"])
        val c = Json.parseToJsonElement(q.corps!!).jsonObject
        assertEquals("c1", c["campagne_id"]!!.jsonPrimitive.content)
        assertEquals("09:30:00", c["debut"]!!.jsonPrimitive.content)
        assertTrue(Internat.intentionReservation(corps) != Internat.intentionReservation(corps.copy(debut = "10:00:00")))
    }

    @Test
    fun une_reservation_annulee_ne_compte_pas_et_l_annulation_part() = runTest {
        val s = FauxServeur(mapOf("POST /internat/installation/reservations/r1/annuler" to ReponseHttp(200,
            """{"id":"r1","campagne_id":"c1","eleve_id":"e1","jour":"2026-09-01","debut":"09:00:00","fin":"09:30:00","statut":"annulee","par_l_internat":false}""")))
        val r = client(s).annulerReservationInstallation("r1", cle = "k2")
        assertEquals("Annulée", Internat.libelleStatutReservation(r.statut))
        val i = InstallationFamille("e1", "Léa", CreneauxInstallation("c1"), r)
        assertNull(Internat.reservationEnVigueur(i))
        assertFalse(Internat.peutReserver(i), "fenêtre fermée par défaut")
    }

    @Test
    fun le_planning_decode_et_signale_les_sorties_a_repondre() = runTest {
        val s = FauxServeur(mapOf("GET /internat/eleves/e1/planning" to ReponseHttp(200,
            """{"eleve_id":"e1","etudes_et_activites":[{"temps_id":"t1","nature":"etude","libelle":"Étude surveillée","lieu":null,"debut":"2026-12-07T17:00:00Z","fin":"2026-12-07T18:30:00Z"}],
               "sorties_groupe":[{"sortie_id":"g1","eleve_id":"e1","titre":"Cinéma","lieu":"Ville","debut":"2026-12-10T18:00:00Z","fin":"2026-12-10T22:00:00Z","statut":"planifiee","etat":"en_attente","peut_repondre":true},
                                 {"sortie_id":"g2","eleve_id":"e1","titre":"Match","lieu":"Stade","debut":"2026-12-12T18:00:00Z","fin":"2026-12-12T22:00:00Z","statut":"planifiee","etat":"autorise","peut_repondre":false}]}""")))
        val p = client(s).planningInternat("e1")
        assertEquals("Étude", Internat.libelleNature(p.etudesEtActivites.single().nature))
        assertEquals("07/12 à 17 h", Internat.jourHeure(p.etudesEtActivites.single().debut))
        assertEquals(listOf("g1"), Internat.aRepondre(p).map { it.sortieId })
        assertEquals("Autorisée", Internat.libelleEtatSortie("autorise"))
        assertFalse(Internat.vide(p))
    }

    @Test
    fun repondre_a_une_sortie_envoie_l_accord() = runTest {
        val s = FauxServeur(mapOf("POST /internat/sorties-groupe/g1/eleves/e1/reponse" to ReponseHttp(200,
            """{"sortie_id":"g1","eleve_id":"e1","titre":"Cinéma","lieu":"Ville","debut":"2026-12-10T18:00:00Z","fin":"2026-12-10T22:00:00Z","statut":"planifiee","etat":"autorise","peut_repondre":true}""")))
        val r = client(s).repondreSortieGroupe("g1", "e1", true, cle = "k3")
        assertEquals("autorise", r.etat)
        val c = Json.parseToJsonElement(s.recues.single().corps!!).jsonObject
        assertEquals("true", c["accord"]!!.jsonPrimitive.content)
        assertTrue(Internat.intentionReponse("g1", "e1", true) != Internat.intentionReponse("g1", "e1", false))
    }

    @Test
    fun les_chemins_de_l_internat_sont_hors_cache() {
        assertEquals("/internat/", Internat.PREFIXE_CHEMINS)
        assertNotNull(Internat.heure("x"))
    }

    private fun me(role: String, eleve: String? = null) = Me("u1", "x@y.fr", "e1", role, eleve)

    @Test
    fun l_internat_se_montre_aux_eleves_et_aux_familles_seulement() {
        assertTrue(Capacites.espacePour(me("parent"), emptyList()).contient(Module.INTERNAT))
        assertTrue(Capacites.espacePour(me("eleve", "el1"), emptyList()).contient(Module.INTERNAT))
        assertFalse(Capacites.espacePour(me("prof"), listOf(Droit("absences.lire", "mes_classes"))).contient(Module.INTERNAT))
    }

    private val ListSerializerInstallation = kotlinx.serialization.builtins.ListSerializer(InstallationFamille.serializer())
}
