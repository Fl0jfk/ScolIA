package fr.scolia.mobile.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer

// ---------- Discipline : vue famille (socle 13, lot D3c) ----------
// Sources : `ent-types/src/discipline_d3.rs` (`ProcedureFamilleDto`), routes de `ent-api/src/discipline_d3.rs`.
// Ces données sont sensibles : lues **à chaque ouverture** auprès du serveur (jamais via le cache hors ligne) et jamais
// dans les journaux. Le serveur décide de tout : ce qui est visible, la date de remise des pièces, la recevabilité des
// observations. La remise des pièces est confirmée par la passkey de la session (le serveur le sait).

@Serializable
data class PieceFamille(
    @SerialName("exemplaire_id") val exemplaireId: String,
    val nature: String,
    val titre: String,
    val contenu: String = "",
    @SerialName("vos_droits") val vosDroits: String = "",
    @SerialName("emise_le") val emiseLe: String,
    val mode: String = "",
    val etat: String,
)

@Serializable
data class SanctionFamille(
    val categorie: String,
    val libelle: String,
    @SerialName("duree_jours") val dureeJours: Int? = null,
    val debut: String? = null,
    val fin: String? = null,
    val sursis: String = "aucun",
    @SerialName("decision_le") val decisionLe: String,
    @SerialName("recours_jusqu_au") val recoursJusquAu: String? = null,
    @SerialName("efface_prevu_le") val effacePrevuLe: String? = null,
)

/** Ce que la famille a déjà déposé (le serveur ne rend ici que ses propres dépôts). */
@Serializable
data class DefenseFamille(
    val id: String,
    val nature: String,
    @SerialName("par_la_famille") val parLaFamille: Boolean = false,
    val texte: String? = null,
    @SerialName("cree_le") val creeLe: String,
)

/** `GET /eleves/{id}/discipline/procedures-famille`. */
@Serializable
data class ProcedureFamille(
    val id: String,
    val numero: String,
    val etat: String,
    val qualite: String = "",
    @SerialName("faits_reproches") val faitsReproches: String? = null,
    @SerialName("notification_effective_le") val notificationEffectiveLe: String? = null,
    @SerialName("fin_delai_defense") val finDelaiDefense: String? = null,
    @SerialName("decision_possible_le") val decisionPossibleLe: String? = null,
    @SerialName("peut_deposer") val peutDeposer: Boolean = false,
    val pieces: List<PieceFamille> = emptyList(),
    @SerialName("mes_observations") val mesObservations: List<DefenseFamille> = emptyList(),
    val sanction: SanctionFamille? = null,
)

/** `POST /discipline/procedures/{id}/observations`. */
@Serializable
data class ObservationsBody(val nature: String, val texte: String)

/** Logique d'écran pure (testée hors Android). Aucune règle métier : le serveur valide. */
object FamilleDiscipline {
    const val TEXTE_MAX = 4000

    /** Chemins de ce lot : aucune lecture ne doit passer par le cache hors ligne. */
    const val PREFIXE_CHEMINS = "/discipline/"

    /** Ce que la famille peut déposer, dans l'ordre d'affichage (code, libellé). */
    val DEPOTS = listOf(
        "ecrite" to "Mes observations écrites",
        "rendez_vous_demande" to "Je demande à être reçu(e)",
    )

    /** Message après une erreur de transport : l'issue est incertaine, un rejeu de la même clé est sans danger. */
    const val MESSAGE_COUPURE = "La connexion a échoué : votre message n'est peut-être pas parti. Rouvrez la procédure pour le vérifier avant de le renvoyer."

    fun net(s: String): String = s.trim()

    /** `null` : recevable. Le serveur reste juge (délai de défense, droit de déposer). */
    fun erreurObservations(nature: String, texte: String): String? {
        val n = net(texte).let { it.codePointCount(0, it.length) }
        return when {
            nature.isEmpty() -> "Choisissez ce que vous déposez."
            n == 0 -> "Écrivez votre message."
            n > TEXTE_MAX -> "Un message de $TEXTE_MAX caractères au plus."
            else -> null
        }
    }

    fun corpsObservations(nature: String, texte: String) = ObservationsBody(nature, net(texte))

    /** Intention d'écriture : le même message pour la même procédure. */
    fun intention(procedureId: String, corps: ObservationsBody): String =
        "observations:$procedureId\u001F${corps.nature}\u001F${corps.texte}"

    /** Lecture de la procédure par la famille, en mots simples. Une valeur inconnue est rendue telle quelle. */
    fun libelleEtat(code: String): String = when (code) {
        "engagee", "information_emise" -> "En cours : vous pouvez présenter votre défense"
        "conseil_saisi" -> "Le conseil de discipline est saisi"
        "decidee", "notifiee" -> "Décision prise"
        "classee" -> "Classée : aucune sanction"
        "abandonnee" -> "Abandonnée"
        "suspendue" -> "Suspendue"
        else -> code
    }

    fun libelleRemise(code: String): String = when (code) {
        "emise" -> "À remettre"
        "presentee" -> "Présentée"
        "avisee" -> "Avisée"
        "distribuee" -> "Distribuée"
        "non_reclamee" -> "Non réclamée"
        "retournee" -> "Retournée"
        "refusee" -> "Refusée"
        else -> code
    }

    fun libelleDepot(nature: String): String = DEPOTS.firstOrNull { it.first == nature }?.second ?: nature

    /** Des pièces à ouvrir : la remise est datée par l'ouverture, pas par l'émission. */
    fun piecesAOuvrir(p: ProcedureFamille): Boolean = p.pieces.any { it.etat == "emise" }

    /** Une procédure close n'appelle plus d'action de la famille. */
    fun close(etat: String): Boolean = etat in setOf("notifiee", "classee", "abandonnee")
}

// ---------- Appels ----------

suspend fun ApiClient.proceduresFamille(eleveId: String): List<ProcedureFamille> =
    get("/eleves/${ApiClient.seg(eleveId)}/discipline/procedures-famille", ListSerializer(ProcedureFamille.serializer()))

/** Confirmée par la passkey de la session ; une clé neuve à chaque ouverture. */
suspend fun ApiClient.ouvrirPieces(procedureId: String): ProcedureFamille =
    post("/discipline/procedures/${ApiClient.seg(procedureId)}/famille/ouvrir", "{}", ProcedureFamille.serializer())

suspend fun ApiClient.deposerObservations(procedureId: String, corps: ObservationsBody, cle: String? = null): DefenseFamille =
    post(
        "/discipline/procedures/${ApiClient.seg(procedureId)}/observations",
        json.encodeToString(ObservationsBody.serializer(), corps),
        DefenseFamille.serializer(),
        cle = cle,
    )
