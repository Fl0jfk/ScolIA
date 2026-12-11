package fr.scolia.mobile.core

import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.long
import java.io.File
import java.security.KeyFactory
import java.security.KeyPairGenerator
import java.security.Signature
import java.security.spec.ECGenParameterSpec
import java.security.spec.X509EncodedKeySpec
import java.util.Base64
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Socle 11, MB4 : signature d'appareil, identique au serveur (vecteur doré) et jointe aux requêtes authentifiées. */
class AppareilTest {
    private val dossier: File = File(System.getProperty("scolia.contrat") ?: "../../../contrat/mobile").canonicalFile
    private val vecteur by lazy { Json.parseToJsonElement(File(dossier, "signature/vecteur_v1.json").readText()).jsonObject }

    private fun verifie(spki: ByteArray, message: ByteArray, der: ByteArray): Boolean {
        val pub = KeyFactory.getInstance("EC").generatePublic(X509EncodedKeySpec(spki))
        return Signature.getInstance("SHA256withECDSA").run { initVerify(pub); update(message); verify(der) }
    }

    private fun txt(o: kotlinx.serialization.json.JsonObject, k: String) = o.getValue(k).jsonPrimitive.content

    @Test
    fun le_vecteur_dore_du_serveur_est_reproduit() {
        val spki = Base64.getDecoder().decode(txt(vecteur, "cle_publique_spki"))
        assertEquals(txt(vecteur, "cle_canonique"), SignatureAppareil.cleCanonique(spki))
        assertEquals(txt(vecteur, "kid"), SignatureAppareil.empreinte(spki))
        val r = vecteur.getValue("requete").jsonObject
        val message = SignatureAppareil.message(
            txt(r, "methode"), txt(r, "chemin"), txt(r, "corps").toByteArray(), txt(r, "cle_idempotence"),
            r.getValue("t").jsonPrimitive.long, r.getValue("presence").jsonPrimitive.boolean,
        )
        assertEquals(txt(r, "message"), String(message, Charsets.UTF_8))
        val sig = Base64.getUrlDecoder().decode(txt(r, "signature"))
        assertTrue(verifie(spki, message, sig))
        val i = vecteur.getValue("inscription").jsonObject
        val m = SignatureAppareil.messageInscription(txt(i, "session_id"), txt(vecteur, "cle_canonique"), i.getValue("t").jsonPrimitive.long)
        assertEquals(txt(i, "message"), String(m, Charsets.UTF_8))
        assertTrue(verifie(spki, m, Base64.getUrlDecoder().decode(txt(i, "preuve"))))
    }

    @Test
    fun une_cle_qui_n_est_pas_p256_est_refusee() {
        val e = runCatching { SignatureAppareil.cleCanonique(ByteArray(40)) }.exceptionOrNull()
        assertTrue(e is ErreurApi.Format)
    }

    /** Clé logicielle de test (le Keystore n'existe pas sur la JVM). */
    private class CleDeTest : SignataireAppareil {
        private val paire = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1")) }.generateKeyPair()
        override val clePubliqueSpki: ByteArray = paire.public.encoded
        override val materielle = false
        override val presenceDisponible = true
        val presences = mutableListOf<Boolean>()
        override suspend fun signer(message: ByteArray, presence: Boolean): ByteArray {
            presences += presence
            return Signature.getInstance("SHA256withECDSA").run { initSign(paire.private); update(message); sign() }
        }
    }

    private class Enregistreur : Transport {
        val recues = mutableListOf<RequeteHttp>()
        override suspend fun executer(requete: RequeteHttp): ReponseHttp {
            recues += requete
            return ReponseHttp(200, "{}")
        }
    }

    private fun champs(en: String): Map<String, String> =
        en.split(";").map { it.trim() }.drop(1).associate { it.substringBefore("=") to it.substringAfter("=") }

    @Test
    fun les_requetes_authentifiees_portent_une_signature_verifiable() = runTest {
        val cle = CleDeTest()
        val t = Enregistreur()
        val c = ApiClient(FauxServeur.BASE, t, { "jeton" }, appli = "android/1.0 (build 1)", nouvelleCle = { "cle-1" }, signataire = cle, horloge = HorlogeServeur { 1_000L })
        c.getBrut("/notifications?page=2")
        c.post("/appels", """{"a":"é"}""", kotlinx.serialization.json.JsonElement.serializer())
        val lecture = t.recues[0]
        val ecriture = t.recues[1]
        for ((req, chemin, corps, cleIdem) in listOf(
            listOf(lecture, "/notifications?page=2", "", ""),
            listOf(ecriture, "/appels", """{"a":"é"}""", "cle-1"),
        ).map { Quad(it[0] as RequeteHttp, it[1] as String, it[2] as String, it[3] as String) }) {
            val f = champs(req.entetes.getValue(SignatureAppareil.EN_TETE))
            assertEquals(SignatureAppareil.empreinte(cle.clePubliqueSpki), f["kid"])
            assertEquals("0", f["p"])
            val msg = SignatureAppareil.message(req.methode, chemin, corps.toByteArray(), cleIdem, f.getValue("t").toLong(), false)
            assertTrue(verifie(cle.clePubliqueSpki, msg, Base64.getUrlDecoder().decode(f.getValue("sig"))))
        }
        assertEquals(listOf(false, false), cle.presences)
    }

    private data class Quad(val a: RequeteHttp, val b: String, val c: String, val d: String)

    @Test
    fun les_gestes_etoile_demandent_la_presence_du_titulaire() = runTest {
        val cle = CleDeTest()
        val t = Enregistreur()
        val c = ApiClient(FauxServeur.BASE, t, { "jeton" }, nouvelleCle = { "k" }, signataire = cle)
        runCatching { c.perdu("0b6f3f0e-2c1d-4a52-9d1e-5f3a1c2b7d10") }
        assertEquals(listOf(true), cle.presences)
        assertEquals("1", champs(t.recues.single().entetes.getValue(SignatureAppareil.EN_TETE))["p"])
        assertTrue(t.recues.single().url.endsWith("/mobile/appareils/0b6f3f0e-2c1d-4a52-9d1e-5f3a1c2b7d10/perdu"))
    }

    @Test
    fun sans_cle_ou_sans_jeton_aucune_signature() = runTest {
        val t = Enregistreur()
        ApiClient(FauxServeur.BASE, t, { "jeton" }).getBrut("/auth/me")
        assertFalse(t.recues.single().entetes.containsKey(SignatureAppareil.EN_TETE))
        val t2 = Enregistreur()
        ApiClient(FauxServeur.BASE, t2, { null }, signataire = CleDeTest()).run { runCatching { getBrut("/auth/etablissement", authentifie = false) } }
        assertFalse(t2.recues.single().entetes.containsKey(SignatureAppareil.EN_TETE))
    }
}

private suspend fun ApiClient.perdu(id: String) = appareilPerdu(id)
