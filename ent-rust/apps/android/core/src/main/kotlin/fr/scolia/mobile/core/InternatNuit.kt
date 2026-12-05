package fr.scolia.mobile.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer

// ---------- Internat, appel de nuit du surveillant (socle 41, lot I6 ; mobile) ----------
// Sources : `ent-types/src/internat_nuit.rs` (`AppelDto`, `AppelVueDto`, `AppelLigneDto`, `PointageSaisieDto`,
// `PointageResultatDto`, `ClotureResultatDto`). Le serveur décide de tout : liste figée à l'ouverture, droits
// (`internat.appel`), conflits de pointage, cas ouverts à la clôture. Rien n'est gardé hors ligne (`/internat/`).
// Restent sur le web : validation de l'appel (`internat.appel.valider`), correction d'un appel clos ou validé (motif
// obligatoire, R-IT17), « tous présents » d'une chambre, nuits exceptionnelles, retraits, transmission, cas.

@Serializable
data class AppelNuit(
    val id: String,
    val nuit: String,
    @SerialName("type_appel") val typeAppel: String,
    val perimetre: String,
    /** `ouvert`, `clos`, `valide`. */
    val etat: String,
    @SerialName("a_posteriori") val aPosteriori: Boolean = false,
    @SerialName("ouvert_le") val ouvertLe: String = "",
    @SerialName("clos_le") val closLe: String? = null,
    @SerialName("nb_attendus") val nbAttendus: Int = 0,
    @SerialName("nb_ecarts") val nbEcarts: Int? = null,
    val complement: Int = 0,
)

@Serializable
data class LigneAppelNuit(
    @SerialName("eleve_id") val eleveId: String,
    /** Absents pour un élève protégé caché à ce lecteur. */
    val nom: String? = null,
    val prenom: String? = null,
    val protege: Boolean = false,
    @SerialName("chambre_code") val chambreCode: String? = null,
    @SerialName("lit_numero") val litNumero: Int? = null,
    /** `attendu`, `ajoute`, `retire`, `non_attendu`. */
    val statut: String = "attendu",
    @SerialName("motif_code") val motifCode: String? = null,
    val marque: String? = null,
    val conflit: Boolean = false,
    @SerialName("marques_en_conflit") val marquesEnConflit: List<String> = emptyList(),
    @SerialName("renvoi_infirmerie") val renvoiInfirmerie: Boolean = false,
    val corrige: Boolean = false,
)

@Serializable
data class VueAppelNuit(
    val appel: AppelNuit,
    val lignes: List<LigneAppelNuit> = emptyList(),
    @SerialName("nb_pointes") val nbPointes: Int = 0,
    @SerialName("ecarts_avec_attendu_actuel") val ecartsAvecAttenduActuel: List<String> = emptyList(),
)

@Serializable
data class OuvertureAppelBody(
    val nuit: String? = null,
    @SerialName("type_appel") val typeAppel: String,
    val perimetre: String = "internat",
    val complementaire: Boolean = false,
)

@Serializable
data class PointageBody(
    @SerialName("eleve_id") val eleveId: String,
    val marque: String,
)

@Serializable
data class ResultatPointage(
    @SerialName("eleve_id") val eleveId: String,
    val marque: String,
    val conflit: Boolean = false,
    @SerialName("renvoi_infirmerie") val renvoiInfirmerie: Boolean = false,
)

@Serializable
data class ResultatCloture(
    val appel: AppelNuit,
    @SerialName("cas_ouverts") val casOuverts: List<String> = emptyList(),
)

/** Logique d'écran pure (testée hors Android). Aucune règle métier : le serveur valide. */
object InternatNuit {
    /** Les marques proposées au pointage rapide, dans l'ordre d'affichage. Les autres restent sur le web. */
    val MARQUES = listOf("present", "absent", "activite", "infirmerie", "parti", "retard")

    val TYPES_APPEL = listOf("soir", "arrivee", "etude", "extinction", "ronde", "matin", "rassemblement")

    fun libelleMarque(m: String?): String = when (m) {
        null -> "Pas encore pointé"
        "present" -> "Présent"
        "absent" -> "Absent"
        "activite" -> "En activité"
        "infirmerie" -> "À l'infirmerie"
        "parti" -> "Parti"
        "non_attendu_present" -> "Présent (non attendu)"
        "vu" -> "Vu"
        "retard" -> "En retard"
        else -> m
    }

    fun libelleType(t: String): String = when (t) {
        "arrivee" -> "Arrivée"
        "etude" -> "Étude"
        "soir" -> "Appel du soir"
        "extinction" -> "Extinction"
        "ronde" -> "Ronde"
        "matin" -> "Appel du matin"
        "rassemblement" -> "Rassemblement"
        else -> t
    }

    fun libelleEtat(e: String): String = when (e) {
        "ouvert" -> "Ouvert"
        "clos" -> "Clos"
        "valide" -> "Validé"
        else -> e
    }

    /** Un appel de nuit commencé avant 6 h appartient à la nuit de la veille (la nuit se date du soir). */
    fun nuitEnCours(annee: Int, mois: Int, jour: Int, heure: Int): String {
        val (a, m, j) = if (heure >= 6) Triple(annee, mois, jour) else jourPrecedent(annee, mois, jour)
        return "%04d-%02d-%02d".format(a, m, j)
    }

    private fun jourPrecedent(a: Int, m: Int, j: Int): Triple<Int, Int, Int> {
        if (j > 1) return Triple(a, m, j - 1)
        val mp = if (m == 1) 12 else m - 1
        val ap = if (m == 1) a - 1 else a
        val bissextile = (ap % 4 == 0 && ap % 100 != 0) || ap % 400 == 0
        val dernier = when (mp) {
            2 -> if (bissextile) 29 else 28
            4, 6, 9, 11 -> 30
            else -> 31
        }
        return Triple(ap, mp, dernier)
    }

    /** Identité affichable : jamais d'identité inventée pour un élève protégé caché. */
    fun nomAffiche(l: LigneAppelNuit): String {
        val n = listOfNotNull(l.prenom, l.nom).joinToString(" ").trim()
        return if (n.isEmpty()) "Élève (identité masquée)" else n
    }

    fun placeAffichee(l: LigneAppelNuit): String? {
        val c = l.chambreCode ?: return null
        return if (l.litNumero != null) "$c · lit ${l.litNumero}" else c
    }

    /** Chambre puis lit puis nom, pour suivre la ronde ; sans chambre à la fin. */
    fun ordonner(lignes: List<LigneAppelNuit>): List<LigneAppelNuit> =
        lignes.sortedWith(compareBy<LigneAppelNuit>({ it.chambreCode == null }, { it.chambreCode ?: "" }, { it.litNumero ?: Int.MAX_VALUE }, { nomAffiche(it) }))

    /** Élèves à pointer : les lignes encore sans marque. */
    fun restants(v: VueAppelNuit): List<LigneAppelNuit> = v.lignes.filter { it.marque == null }

    fun progression(v: VueAppelNuit): String = "${v.nbPointes} / ${v.lignes.size} pointés"

    /** Le pointage rapide ne vaut que sur un appel ouvert ; clos ou validé : correction sur le web (motif obligatoire). */
    fun peutPointer(a: AppelNuit): Boolean = a.etat == "ouvert"

    fun peutCloturer(a: AppelNuit): Boolean = a.etat == "ouvert"

    /** Lignes à relire avant de clôturer : conflits entre surveillants, et écarts avec l'attendu du moment. */
    fun aSurveiller(v: VueAppelNuit): List<LigneAppelNuit> =
        v.lignes.filter { it.conflit || it.eleveId in v.ecartsAvecAttenduActuel }

    fun intentionOuverture(c: OuvertureAppelBody): String = "internat-appel-ouvre:${c.nuit ?: ""}\u001F${c.typeAppel}\u001F${c.perimetre}\u001F${c.complementaire}"

    fun intentionPointage(appelId: String, eleveId: String, marque: String): String = "internat-pointe:$appelId\u001F$eleveId\u001F$marque"

    fun intentionCloture(appelId: String): String = "internat-cloture:$appelId"

    fun messageCloture(r: ResultatCloture): String =
        if (r.casOuverts.isEmpty()) "Appel clos."
        else "Appel clos : ${r.casOuverts.size} cas ouvert${if (r.casOuverts.size > 1) "s" else ""} à suivre sur le web."
}

// ---------- Appels ----------

suspend fun ApiClient.appelsNuit(nuit: String): List<AppelNuit> =
    get("/internat/appels?nuit=${ApiClient.seg(nuit)}", ListSerializer(AppelNuit.serializer()))

suspend fun ApiClient.ouvrirAppelNuit(corps: OuvertureAppelBody, cle: String? = null): VueAppelNuit =
    post("/internat/appels", json.encodeToString(OuvertureAppelBody.serializer(), corps), VueAppelNuit.serializer(), cle = cle)

suspend fun ApiClient.vueAppelNuit(id: String): VueAppelNuit =
    get("/internat/appels/${ApiClient.seg(id)}", VueAppelNuit.serializer())

suspend fun ApiClient.pointerNuit(appelId: String, eleveId: String, marque: String, cle: String? = null): ResultatPointage =
    post(
        "/internat/appels/${ApiClient.seg(appelId)}/pointages",
        json.encodeToString(PointageBody.serializer(), PointageBody(eleveId, marque)),
        ResultatPointage.serializer(),
        cle = cle,
    )

suspend fun ApiClient.cloturerAppelNuit(appelId: String, cle: String? = null): ResultatCloture =
    post("/internat/appels/${ApiClient.seg(appelId)}/cloture", "{}", ResultatCloture.serializer(), cle = cle)
