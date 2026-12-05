package fr.scolia.mobile.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import java.time.DayOfWeek
import java.time.LocalDate

// ---------- Restauration (socle 40, lots R0 et R1 ; mobile : menus et droit au repas) ----------
// Sources : `GET /menus-cantine` (menus publiés seulement pour une famille ou un élève), `GET /repas/activites`,
// `GET /eleves/{id}/repas/droits` (R1, phrase fixe par jour), dispenses de R0 (`/eleves/{id}/repas/dispenses`).
// Le serveur décide de tout : heure limite (9 h 30 le jour même), horizon de 92 jours, cause codée, jamais de motif libre.
// Les allergènes et consignes alimentaires ne sont pas exposés aux familles par l'API actuelle (ils vivent au socle 34,
// audience « restauration », côté cuisine) : le mobile n'en affiche ni n'en invente aucun. Le champ libre « notes » du
// menu est montré tel que le cuisinier l'a publié.

@Serializable
data class MenuCantine(
    val id: String,
    val jour: String,
    val entree: String = "",
    val plat: String = "",
    val dessert: String = "",
    val notes: String = "",
    val publie: Boolean = false,
)

@Serializable
data class ActiviteRepas(
    val id: String,
    val code: String = "",
    val libelle: String,
    val kind: String = "",
    val actif: Boolean = true,
)

/** Une ligne du calendrier des droits : `statut` vaut `du`, `non_du`, `hors_droit` ou `rien`. */
@Serializable
data class LigneDroitRepas(
    val jour: String,
    @SerialName("activite_id") val activiteId: String,
    val statut: String,
    val cause: String? = null,
    val causes: List<String> = emptyList(),
    val explication: String = "",
)

@Serializable
data class DispenseRepas(
    val id: String,
    @SerialName("eleve_id") val eleveId: String,
    @SerialName("activite_id") val activiteId: String,
    @SerialName("activite_label") val activiteLabel: String? = null,
    val jour: String,
    val cause: String = "autre",
    @SerialName("cause_libelle") val causeLibelle: String = "",
    val source: String = "",
    val annulee: Boolean = false,
)

@Serializable
data class PoserDispenseBody(
    @SerialName("activite_id") val activiteId: String,
    val jour: String,
    val cause: String,
)

/** Logique d'écran pure (testée hors Android). Aucune règle métier : le serveur valide. */
object Restauration {
    /** Causes que la famille peut annoncer ; les autres (sortie, voyage, stage) viennent des socles sources. */
    val CAUSES_FAMILLE = listOf("absence_annoncee", "panier_fourni", "rendez_vous", "autre")

    fun libelleCause(c: String): String = when (c) {
        "absence_annoncee" -> "Absence annoncée"
        "panier_fourni", "panier_famille" -> "Repas fourni par la famille"
        "rendez_vous" -> "Rendez-vous"
        "sortie_scolaire" -> "Sortie scolaire"
        "voyage" -> "Voyage"
        "stage" -> "Stage"
        "autre" -> "Autre cause"
        else -> c
    }

    fun libelleStatut(s: String): String = when (s) {
        "du" -> "Repas prévu"
        "non_du" -> "Pas de repas"
        "hors_droit" -> "Hors droit"
        "rien" -> "Aucun droit"
        else -> s
    }

    /** Lundi de la semaine de `jour`. */
    fun lundi(jour: LocalDate): LocalDate = jour.with(DayOfWeek.MONDAY)

    /** Du lundi au vendredi. */
    fun joursOuvres(lundi: LocalDate): List<LocalDate> = (0L..4L).map { lundi.plusDays(it) }

    private val JOURS = listOf("lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche")

    fun libelleJour(d: LocalDate): String = "${JOURS[d.dayOfWeek.value - 1]} ${"%02d".format(d.dayOfMonth)}/${"%02d".format(d.monthValue)}"

    /** Un menu est montré s'il a au moins un plat ; un jour sans menu publié se lit « Menu non publié ». */
    fun menuDuJour(menus: List<MenuCantine>, jour: LocalDate): MenuCantine? =
        menus.firstOrNull { it.jour.take(10) == jour.toString() && it.publie }

    fun lignes(m: MenuCantine): List<Pair<String, String>> =
        listOf("Entrée" to m.entree, "Plat" to m.plat, "Dessert" to m.dessert).filter { it.second.isNotBlank() }

    /** Cause envoyée : le serveur retient `autre` pour une absence de cause, jamais un texte libre. */
    fun erreurDispense(cause: String): String? = if (cause in CAUSES_FAMILLE) null else "Cause inconnue."

    fun corpsDispense(activiteId: String, jour: String, cause: String) = PoserDispenseBody(activiteId, jour.take(10), cause)

    fun intentionDispense(eleveId: String, c: PoserDispenseBody): String =
        "repas-dispense:$eleveId\u001F${c.activiteId}\u001F${c.jour}\u001F${c.cause}"

    fun intentionAnnulation(eleveId: String, dispenseId: String): String = "repas-annule:$eleveId\u001F$dispenseId"

    /** Dispense à montrer : non annulée, du jour courant ou à venir, la plus proche d'abord. */
    fun dispensesAVenir(l: List<DispenseRepas>, aujourdhui: LocalDate): List<DispenseRepas> =
        l.filter { !it.annulee && it.jour.take(10) >= aujourdhui.toString() }.sortedBy { it.jour }

    /** Dispense déjà posée pour ce jour et ce service (un jour ne se pose qu'une fois). */
    fun dispenseDuJour(l: List<DispenseRepas>, activiteId: String, jour: String): DispenseRepas? =
        l.firstOrNull { !it.annulee && it.activiteId == activiteId && it.jour.take(10) == jour.take(10) }
}

// ---------- Appels ----------

suspend fun ApiClient.menusCantine(debut: String, fin: String): List<MenuCantine> =
    get("/menus-cantine?debut=${ApiClient.q(debut)}&fin=${ApiClient.q(fin)}", ListSerializer(MenuCantine.serializer()))

suspend fun ApiClient.activitesRepas(): List<ActiviteRepas> = get("/repas/activites", ListSerializer(ActiviteRepas.serializer()))

suspend fun ApiClient.droitsRepas(eleveId: String, du: String, au: String): List<LigneDroitRepas> =
    get("/eleves/${ApiClient.seg(eleveId)}/repas/droits?du=${ApiClient.q(du)}&au=${ApiClient.q(au)}", ListSerializer(LigneDroitRepas.serializer()))

suspend fun ApiClient.dispensesRepas(eleveId: String): List<DispenseRepas> =
    get("/eleves/${ApiClient.seg(eleveId)}/repas/dispenses", ListSerializer(DispenseRepas.serializer()))

suspend fun ApiClient.poserDispenseRepas(eleveId: String, corps: PoserDispenseBody, cle: String? = null): DispenseRepas =
    post("/eleves/${ApiClient.seg(eleveId)}/repas/dispenses", json.encodeToString(PoserDispenseBody.serializer(), corps), DispenseRepas.serializer(), cle = cle)

suspend fun ApiClient.annulerDispenseRepas(eleveId: String, dispenseId: String, cle: String? = null): DispenseRepas =
    post("/eleves/${ApiClient.seg(eleveId)}/repas/dispenses/${ApiClient.seg(dispenseId)}/annuler", "{}", DispenseRepas.serializer(), cle = cle)
