package fr.scolia.mobile.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import java.security.MessageDigest
import java.util.Base64

/*
 * Socle 11, lot MB4 : appareil et session liée (cœur Kotlin).
 *
 * La clé privée ECDSA P-256 de l'appareil vit dans le Keystore (StrongBox si possible) et n'en sort jamais ; ce cœur ne
 * connaît que l'interface [SignataireAppareil]. Le serveur ne stocke que la clé publique. Chaque requête d'une session
 * liée porte `X-ScolIA-Signature` ; le format est celui de `ent-auth/src/appareil_signature.rs` (vecteur doré :
 * `contrat/mobile/signature_appareil.json`).
 */

/** Clé d'appareil, fournie par la plateforme (Keystore). Aucune clé privée ne traverse cette interface. */
interface SignataireAppareil {
    /** Clé publique, SPKI DER (ce que donne `PublicKey.getEncoded()` sous Android). */
    val clePubliqueSpki: ByteArray

    /** Clé dans une puce dédiée (StrongBox / TEE). */
    val materielle: Boolean

    /** La clé exige un geste biométrique ou le code de l'appareil pour signer une requête ★ (R-MO48). */
    val presenceDisponible: Boolean

    /** Signe `message` (ECDSA, SHA-256) et rend la signature DER. `presence` : afficher la confirmation du titulaire. */
    suspend fun signer(message: ByteArray, presence: Boolean): ByteArray
}

/** Heure du serveur estimée côté appli (fenêtre ±120 s) : l'horloge du téléphone corrigée de l'écart connu. */
class HorlogeServeur(private val base: () -> Long = System::currentTimeMillis) {
    @Volatile
    private var decalageMs: Long = 0

    fun maintenant(): Long = base() + decalageMs

    /** À appeler avec l'heure du serveur lue sur une réponse (en-tête `Date`). */
    fun caler(heureServeurMs: Long) {
        decalageMs = heureServeurMs - base()
    }
}

/** Format de signature v1, strictement identique au serveur. */
object SignatureAppareil {
    const val EN_TETE = "X-ScolIA-Signature"
    private const val POINT = 65
    private val PREFIXE_SPKI = byteArrayOf(
        0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86.toByte(), 0x48, 0xce.toByte(), 0x3d, 0x02, 0x01,
        0x06, 0x08, 0x2a, 0x86.toByte(), 0x48, 0xce.toByte(), 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
    )

    private fun hex(o: ByteArray) = o.joinToString("") { "%02x".format(it) }
    private fun sha256(o: ByteArray) = MessageDigest.getInstance("SHA-256").digest(o)
    private fun b64url(o: ByteArray) = Base64.getUrlEncoder().withoutPadding().encodeToString(o)

    /** Point X9.62 non compressé (65 octets) d'une clé SPKI P-256 ou déjà brute. */
    fun pointNonCompresse(cle: ByteArray): ByteArray {
        val point = when {
            cle.size == POINT -> cle
            cle.size == PREFIXE_SPKI.size + POINT && cle.copyOfRange(0, PREFIXE_SPKI.size).contentEquals(PREFIXE_SPKI) ->
                cle.copyOfRange(PREFIXE_SPKI.size, cle.size)
            else -> throw ErreurApi.Format("Clé d'appareil invalide.")
        }
        if (point[0] != 4.toByte()) throw ErreurApi.Format("Clé d'appareil invalide.")
        return point
    }

    /** Forme canonique du serveur : point non compressé en base64url sans remplissage. */
    fun cleCanonique(cle: ByteArray): String = b64url(pointNonCompresse(cle))

    /** `kid` : SHA-256 hexadécimal du point non compressé. */
    fun empreinte(cle: ByteArray): String = hex(sha256(pointNonCompresse(cle)))

    fun message(methode: String, cheminEtRequete: String, corps: ByteArray, cleIdempotence: String, heureMs: Long, presence: Boolean): ByteArray =
        "scolia-sig-v1\n${methode.uppercase()}\n$cheminEtRequete\n${hex(sha256(corps))}\n$cleIdempotence\n$heureMs\n${if (presence) 1 else 0}"
            .toByteArray(Charsets.UTF_8)

    fun messageInscription(sessionId: String, cleCanonique: String, heureMs: Long): ByteArray =
        "scolia-enrol-v1\n$sessionId\n$cleCanonique\n$heureMs".toByteArray(Charsets.UTF_8)

    fun enTete(kid: String, heureMs: Long, presence: Boolean, signatureDer: ByteArray): String =
        "v1; kid=$kid; t=$heureMs; p=${if (presence) 1 else 0}; sig=${b64url(signatureDer)}"

    fun base64url(o: ByteArray): String = b64url(o)
}

@Serializable
data class AppareilMobile(
    val id: String,
    val plateforme: String,
    val libelle: String,
    @SerialName("modele_generique") val modeleGenerique: String? = null,
    @SerialName("version_systeme") val versionSysteme: String,
    @SerialName("version_appli") val versionAppli: String,
    @SerialName("cle_materielle") val cleMaterielle: Boolean,
    @SerialName("cle_presence") val clePresence: Boolean,
    @SerialName("verrou_configure") val verrouConfigure: Boolean,
    @SerialName("signal_modifie") val signalModifie: Boolean,
    val attestation: String,
    @SerialName("inscrit_le") val inscritLe: String,
    @SerialName("dernier_contact_le") val dernierContactLe: String,
    val etat: String,
    @SerialName("etat_le") val etatLe: String,
    @SerialName("revoque_motif") val revoqueMotif: String? = null,
    val courant: Boolean,
)

@Serializable
data class InscriptionAppareil(
    val appareil: AppareilMobile,
    /** `mobile` (90 jours glissants) ou `web` (durée du web). */
    val duree: String,
    /** Pourquoi la durée est celle du web : `sans_verrou` ou `sans_passkey`. */
    val raison: String? = null,
)

@Serializable
data class PolitiqueMobile(
    @SerialName("verrouillage_min") val verrouillageMin: Int,
    @SerialName("apercus_defaut") val apercusDefaut: String,
    @SerialName("postes_partages") val postesPartages: Boolean,
    @SerialName("refuser_appareil_modifie_c2") val refuserAppareilModifieC2: Boolean,
    @SerialName("pause_eleves") val pauseEleves: String,
    @SerialName("presence_grace_familles_s") val presenceGraceFamillesS: Int,
    @SerialName("presence_grace_personnels_s") val presenceGracePersonnelsS: Int,
)

@Serializable
internal data class InscriptionAppareilBody(
    val plateforme: String,
    val libelle: String,
    @SerialName("modele_generique") val modeleGenerique: String? = null,
    @SerialName("version_systeme") val versionSysteme: String,
    @SerialName("version_appli") val versionAppli: String,
    @SerialName("cle_publique") val clePublique: String,
    @SerialName("cle_materielle") val cleMaterielle: Boolean,
    @SerialName("cle_presence") val clePresence: Boolean,
    @SerialName("verrou_configure") val verrouConfigure: Boolean,
    @SerialName("heure_ms") val heureMs: Long,
    val preuve: String,
)

/** Description de l'appareil envoyée à l'inscription (libellé court, jamais de numéro de série ni d'identifiant matériel). */
data class DescriptionAppareil(
    val plateforme: String,
    val libelle: String,
    val modeleGenerique: String?,
    val versionSysteme: String,
    val versionAppli: String,
    val verrouConfigure: Boolean,
)

/**
 * Associe cet appareil à la session courante : preuve de possession de la clé (signature de la session, de la clé et de
 * l'heure), puis durée longue (MB4) si le verrou est configuré et la session de niveau passkey.
 * À appeler juste après la connexion (le serveur refuse une session de plus de 15 minutes : `session.expiree`).
 */
suspend fun ApiClient.inscrireAppareil(
    cle: SignataireAppareil,
    description: DescriptionAppareil,
    horloge: HorlogeServeur,
): InscriptionAppareil {
    val session = sessions().firstOrNull { it.courante } ?: throw ErreurApi.Format("Session courante introuvable.")
    val canonique = SignatureAppareil.cleCanonique(cle.clePubliqueSpki)
    val t = horloge.maintenant()
    val preuve = cle.signer(SignatureAppareil.messageInscription(session.id, canonique, t), false)
    val corps = InscriptionAppareilBody(
        plateforme = description.plateforme,
        libelle = description.libelle,
        modeleGenerique = description.modeleGenerique,
        versionSysteme = description.versionSysteme,
        versionAppli = description.versionAppli,
        clePublique = Base64.getEncoder().encodeToString(cle.clePubliqueSpki),
        cleMaterielle = cle.materielle,
        clePresence = cle.presenceDisponible,
        verrouConfigure = description.verrouConfigure,
        heureMs = t,
        preuve = SignatureAppareil.base64url(preuve),
    )
    return post(
        "/mobile/appareils",
        json.encodeToString(InscriptionAppareilBody.serializer(), corps),
        InscriptionAppareil.serializer(),
    )
}

/** « Mes appareils » : appareils associés au compte, avec l'état de chacun. */
suspend fun ApiClient.mesAppareils(): List<AppareilMobile> =
    get("/mobile/appareils", ListSerializer(AppareilMobile.serializer()))

/** Révoque un appareil (geste ★ : demande la présence du titulaire sauf pour l'appareil courant). */
suspend fun ApiClient.revoquerAppareil(id: String): AppareilMobile =
    post("/mobile/appareils/${ApiClient.seg(id)}/revoquer", "{}", AppareilMobile.serializer())

/** Déclare un appareil perdu (geste ★ toujours) : révocation et sessions coupées côté serveur. */
suspend fun ApiClient.appareilPerdu(id: String): AppareilMobile =
    post("/mobile/appareils/${ApiClient.seg(id)}/perdu", "{}", AppareilMobile.serializer())

suspend fun ApiClient.politiqueMobile(): PolitiqueMobile =
    get("/mobile/politique", PolitiqueMobile.serializer())
