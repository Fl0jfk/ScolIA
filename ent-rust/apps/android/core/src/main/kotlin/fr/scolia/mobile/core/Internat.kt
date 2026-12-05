package fr.scolia.mobile.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer

// ---------- Internat côté famille et élève (socle 41, lots I2 à I5 ; mobile) ----------
// Sources : `ent-types/src/internat_rentree.rs` (`InstallationFamilleDto`, `CreneauxDto`, `ReservationDto`) et
// `internat_vie.rs` (`PlanningEleveDto`, `SortieGroupeFamilleDto`, `ReponseGroupeDto`). Le serveur décide de tout.
// Une famille ou un élève ne voit que SON enfant : jamais un autre élève, jamais un effectif. Hors périmètre mobile
// (restent sur le web) : vœux de cohabitation et séparations, liaison de nuit, accord reçu hors ligne, fiche de nuit.
// Aucune lecture n'est gardée hors ligne (`/internat/`).

@Serializable
data class CreneauInstallation(
    val jour: String,
    val debut: String,
    val fin: String,
    val places: Int = 0,
    val restantes: Int = 0,
)

@Serializable
data class CreneauxInstallation(
    @SerialName("campagne_id") val campagneId: String,
    val titre: String = "",
    val lieu: String? = null,
    val ouverte: Boolean = false,
    @SerialName("ouverte_du") val ouverteDu: String = "",
    @SerialName("ouverte_au") val ouverteAu: String = "",
    val creneaux: List<CreneauInstallation> = emptyList(),
)

@Serializable
data class ReservationInstallation(
    val id: String,
    @SerialName("campagne_id") val campagneId: String,
    @SerialName("eleve_id") val eleveId: String,
    val jour: String,
    val debut: String,
    val fin: String,
    /** `confirmee` ou `annulee` (autres valeurs rendues telles quelles). */
    val statut: String = "",
    @SerialName("par_l_internat") val parLInternat: Boolean = false,
    @SerialName("remplace_id") val remplaceId: String? = null,
)

/** `GET /internat/installation/famille` : un élément par enfant interne. */
@Serializable
data class InstallationFamille(
    @SerialName("eleve_id") val eleveId: String,
    val prenom: String,
    val creneaux: CreneauxInstallation,
    val reservation: ReservationInstallation? = null,
)

/** `POST /internat/installation/reservations` : le POST vaut confirmation ; un nouvel appel déplace la réservation. */
@Serializable
data class ReserverBody(
    @SerialName("campagne_id") val campagneId: String,
    @SerialName("eleve_id") val eleveId: String,
    val jour: String,
    val debut: String,
)

@Serializable
data class TempsPlanning(
    @SerialName("temps_id") val tempsId: String,
    /** `etude` ou `activite`. */
    val nature: String,
    val libelle: String,
    val lieu: String? = null,
    val debut: String,
    val fin: String,
)

@Serializable
data class SortieDeGroupe(
    @SerialName("sortie_id") val sortieId: String,
    @SerialName("eleve_id") val eleveId: String,
    val titre: String,
    val lieu: String = "",
    val debut: String,
    val fin: String,
    val statut: String = "",
    /** `en_attente`, `autorise`, `refuse`, `non_autorise`, `parti`, `rentre`. */
    val etat: String,
    @SerialName("peut_repondre") val peutRepondre: Boolean = false,
)

/** `GET /internat/eleves/{id}/planning`. */
@Serializable
data class PlanningInternat(
    @SerialName("eleve_id") val eleveId: String,
    @SerialName("etudes_et_activites") val etudesEtActivites: List<TempsPlanning> = emptyList(),
    @SerialName("sorties_groupe") val sortiesGroupe: List<SortieDeGroupe> = emptyList(),
)

@Serializable
data class ReponseSortieBody(val accord: Boolean)

/** Logique d'écran pure (testée hors Android). Aucune règle métier : le serveur valide. */
object Internat {
    const val PREFIXE_CHEMINS = "/internat/"

    fun libelleNature(n: String): String = when (n) {
        "etude" -> "Étude"
        "activite" -> "Activité"
        else -> n
    }

    fun libelleEtatSortie(e: String): String = when (e) {
        "en_attente" -> "Réponse attendue"
        "autorise" -> "Autorisée"
        "refuse" -> "Refusée"
        "non_autorise" -> "Non autorisée"
        "parti" -> "Parti"
        "rentre" -> "Rentré"
        else -> e
    }

    fun libelleStatutReservation(s: String): String = when (s) {
        "confirmee" -> "Confirmée"
        "annulee" -> "Annulée"
        else -> s
    }

    /** `08:00:00` devient `8 h`, `08:30:00` devient `8 h 30` ; un format inattendu est rendu tel quel. */
    fun heure(h: String): String {
        val p = h.split(":")
        val hh = p.getOrNull(0)?.toIntOrNull() ?: return h
        val mm = p.getOrNull(1)?.toIntOrNull() ?: return h
        return if (mm == 0) "$hh h" else "$hh h ${"%02d".format(mm)}"
    }

    /** `2026-12-05T18:30:00Z` devient `05/12 à 18 h 30` (l'heure du serveur, en UTC ; l'écran la convertit s'il le peut). */
    fun jourHeure(iso: String): String {
        if (iso.length < 16) return iso
        return "${iso.substring(8, 10)}/${iso.substring(5, 7)} à ${heure(iso.substring(11, 16))}"
    }

    fun libelleCreneau(c: CreneauInstallation): String = "${c.jour.takeLast(2)}/${c.jour.substring(5, 7)} · ${heure(c.debut)} à ${heure(c.fin)}"

    /** Créneaux encore libres, dans l'ordre du serveur. */
    fun creneauxLibres(c: CreneauxInstallation): List<CreneauInstallation> = c.creneaux.filter { it.restantes > 0 }

    /** La réservation en vigueur ; une annulée ne compte pas. */
    fun reservationEnVigueur(i: InstallationFamille): ReservationInstallation? = i.reservation?.takeIf { it.statut == "confirmee" }

    /** Réservation ou déplacement permis : fenêtre ouverte (le serveur juge de nouveau). */
    fun peutReserver(i: InstallationFamille): Boolean = i.creneaux.ouverte

    fun corpsReservation(i: InstallationFamille, c: CreneauInstallation) = ReserverBody(i.creneaux.campagneId, i.eleveId, c.jour, c.debut)

    fun intentionReservation(c: ReserverBody): String = "internat-reserve:${c.campagneId}\u001F${c.eleveId}\u001F${c.jour}\u001F${c.debut}"

    fun intentionAnnulation(reservationId: String): String = "internat-annule:$reservationId"

    fun intentionReponse(sortieId: String, eleveId: String, accord: Boolean): String = "internat-sortie:$sortieId\u001F$eleveId\u001F$accord"

    /** Sorties dont une réponse est attendue de ce compte, d'abord. */
    fun aRepondre(p: PlanningInternat): List<SortieDeGroupe> = p.sortiesGroupe.filter { it.etat == "en_attente" && it.peutRepondre }

    fun vide(p: PlanningInternat): Boolean = p.etudesEtActivites.isEmpty() && p.sortiesGroupe.isEmpty()
}

// ---------- Appels ----------

suspend fun ApiClient.installationFamille(): List<InstallationFamille> =
    get("/internat/installation/famille", ListSerializer(InstallationFamille.serializer()))

suspend fun ApiClient.reserverInstallation(corps: ReserverBody, cle: String? = null): ReservationInstallation =
    post("/internat/installation/reservations", json.encodeToString(ReserverBody.serializer(), corps), ReservationInstallation.serializer(), cle = cle)

suspend fun ApiClient.annulerReservationInstallation(reservationId: String, cle: String? = null): ReservationInstallation =
    post("/internat/installation/reservations/${ApiClient.seg(reservationId)}/annuler", "{}", ReservationInstallation.serializer(), cle = cle)

suspend fun ApiClient.planningInternat(eleveId: String): PlanningInternat =
    get("/internat/eleves/${ApiClient.seg(eleveId)}/planning", PlanningInternat.serializer())

suspend fun ApiClient.repondreSortieGroupe(sortieId: String, eleveId: String, accord: Boolean, cle: String? = null): SortieDeGroupe =
    post(
        "/internat/sorties-groupe/${ApiClient.seg(sortieId)}/eleves/${ApiClient.seg(eleveId)}/reponse",
        json.encodeToString(ReponseSortieBody.serializer(), ReponseSortieBody(accord)),
        SortieDeGroupe.serializer(),
        cle = cle,
    )
