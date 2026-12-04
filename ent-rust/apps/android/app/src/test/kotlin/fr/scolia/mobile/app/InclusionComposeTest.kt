package fr.scolia.mobile.app

import android.app.Application
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ApplicationProvider
import fr.scolia.mobile.app.ecrans.EcranMesAccompagnes
import fr.scolia.mobile.app.ecrans.EcranMesAmenagements
import fr.scolia.mobile.app.ui.ThemeScolIA
import fr.scolia.mobile.core.ApiClient
import fr.scolia.mobile.core.CacheMemoire
import fr.scolia.mobile.core.Capacites
import fr.scolia.mobile.core.EtatConnexion
import fr.scolia.mobile.core.LecteurHorsLigne
import fr.scolia.mobile.core.Me
import fr.scolia.mobile.core.Rattachement
import fr.scolia.mobile.core.ReponseHttp
import fr.scolia.mobile.core.RequeteHttp
import fr.scolia.mobile.core.Transport
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import kotlin.test.assertTrue

/** Serveur factice de l'inclusion : statut et corps par « MÉTHODE /chemin », journal des écritures. */
private class FauxInclusion(private val accompagnes: String, private val mesures: String = "[]") : Transport {
    val ecritures = mutableListOf<String>()
    val lectures = mutableListOf<String>()
    override suspend fun executer(requete: RequeteHttp): ReponseHttp {
        val chemin = "/" + requete.url.substringAfter("://").substringAfter('/')
        lectures += "${requete.methode} $chemin"
        return when {
            requete.methode == "GET" && chemin == "/inclusion/mes-accompagnes" -> ReponseHttp(200, accompagnes)
            requete.methode == "GET" && chemin == "/inclusion/accompagnements/a1/notes" -> ReponseHttp(200, "[]")
            requete.methode == "POST" && chemin == "/inclusion/accompagnements/a1/notes" -> {
                ecritures += requete.corps.orEmpty()
                ReponseHttp(201, """{"id":"n1"}""")
            }
            requete.methode == "POST" && chemin == "/inclusion/mesures/retour" -> {
                ecritures += requete.corps.orEmpty()
                ReponseHttp(201, """{"id":"r1"}""")
            }
            requete.methode == "GET" && chemin.startsWith("/inclusion/mes-mesures") -> ReponseHttp(200, mesures)
            else -> ReponseHttp(404, """{"error":"inconnu"}""")
        }
    }
}

private const val UN_ACCOMPAGNE = """[{"accompagnement_id":"a1","eleve_id":"e1","nom":"Durand","prenom":"Léa",
 "type_accompagnement":"individuelle","plages":[{"nature":"classe","jour_semaine":1,"debut":"08:00:00","fin":"09:30:00"}],
 "mesures":[{"code":"tiers_temps","libelle":"Tiers-temps"}]}]"""

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = Application::class)
class InclusionComposeTest {
    @get:Rule val rule = createComposeRule()
    private lateinit var modele: AppModele
    private val rattachement = Rattachement("https://lpnb.scolia.fr", "lpnb", "Lycée Pierre Nord")

    @Before
    fun prepare() {
        modele = AppModele(ApplicationProvider.getApplicationContext())
    }

    private fun brancher(api: FauxInclusion, role: String, eleveId: String? = null): EtatConnexion.Connecte {
        val client = ApiClient(rattachement.baseUrl, api, { "jeton-test" })
        val m = Me("u1", "x@lpnb.fr", "e", role, eleveId, 1, "complete", "passkey", "mobile", false)
        val c = EtatConnexion.Connecte(m, Capacites.espacePour(m, emptyList()))
        modele.brancherPourTest(rattachement, client, LecteurHorsLigne(client, CacheMemoire(), { "t" }), c)
        return c
    }

    private fun attendreTexte(t: String) = rule.waitUntil(5_000) { rule.onAllNodesWithText(t, substring = true).fetchSemanticsNodes().isNotEmpty() }

    @Test
    fun l_aesh_note_apres_confirmation_et_le_texte_part_net() {
        val api = FauxInclusion(UN_ACCOMPAGNE)
        brancher(api, "aesh")
        rule.setContent { ThemeScolIA { EcranMesAccompagnes(modele) } }
        attendreTexte("Léa Durand")
        rule.onNodeWithTag("accompagne-a1").performClick()
        attendreTexte("Tiers-temps")
        attendreTexte("lundi de 8 h à 9 h 30")
        rule.onNodeWithTag("note-texte").performTextInput("  Bonne journée  ")
        rule.onNodeWithTag("note-envoyer").performScrollTo().performClick()
        rule.onNodeWithText("Enregistrer cette note ?").assertIsDisplayed()
        assertTrue(api.ecritures.isEmpty(), "rien n'est envoyé avant la confirmation")
        rule.onNodeWithTag("note-confirmer").performClick()
        rule.waitUntil(5_000) { api.ecritures.isNotEmpty() }
        val corps = api.ecritures.single()
        assertTrue(corps.contains("\"Bonne journée\""), corps)
    }

    @Test
    fun une_note_vide_est_refusee_sans_envoi() {
        val api = FauxInclusion(UN_ACCOMPAGNE)
        brancher(api, "aesh")
        rule.setContent { ThemeScolIA { EcranMesAccompagnes(modele) } }
        attendreTexte("Léa Durand")
        rule.onNodeWithTag("accompagne-a1").performClick()
        attendreTexte("Ajouter une note")
        rule.onNodeWithTag("note-envoyer").performScrollTo().performClick()
        attendreTexte("Écrivez la note.")
        assertTrue(api.ecritures.isEmpty())
    }

    @Test
    fun sans_accompagnement_l_ecran_est_vide_sans_erreur() {
        brancher(FauxInclusion("[]"), "aesh")
        rule.setContent { ThemeScolIA { EcranMesAccompagnes(modele) } }
        attendreTexte("Aucun élève accompagné.")
    }

    @Test
    fun la_famille_ne_voit_jamais_l_avis_de_l_eleve() {
        val api = FauxInclusion("[]", """[{"code":"tiers_temps","libelle":"Tiers-temps","explication":"Plus de temps","avis":"utile"}]""")
        val c = brancher(api, "eleve", "e1")
        rule.setContent { ThemeScolIA { EcranMesAmenagements(modele, c) } }
        attendreTexte("Tiers-temps")
        attendreTexte("Mon avis : utile")
        assertTrue(api.lectures.any { it == "GET /inclusion/mes-mesures?eleve=e1" })
    }

    @Test
    fun l_eleve_donne_son_avis() {
        val mesure = """[{"code":"tiers_temps","libelle":"Tiers-temps","explication":"Plus de temps","avis":null}]"""
        val api = FauxInclusion("[]", mesure)
        val c = brancher(api, "eleve", "e1")
        rule.setContent { ThemeScolIA { EcranMesAmenagements(modele, c) } }
        attendreTexte("Tiers-temps")
        rule.onNodeWithTag("avis-tiers_temps-gene").performScrollTo().performClick()
        rule.waitUntil(5_000) { api.ecritures.isNotEmpty() }
        val corps = api.ecritures.single()
        assertTrue(corps.contains("\"gene\"") && corps.contains("\"eleve_id\":\"e1\""), corps)
    }
}
