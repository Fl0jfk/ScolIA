package fr.scolia.mobile.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

// ---------- Factures et solde de la famille (socle 24, lecture seule) ----------
// Source : `ent-types/src/finances.rs` (`EspaceFamilleFinancesDto`, `CompteFoyerDto`, `FactureResumeDto`,
// `EcheanceFoyerDto`, `EcheanceDto`, `MandatResumeDto`). Le serveur ne rend que les foyers dont l'appelant est
// payeur ; l'IBAN arrive déjà masqué. Aucun paiement, aucun mandat, aucune demande de répartition depuis le mobile
// (D-003) : ces gestes restent sur le web. Données financières : jamais en cache hors ligne.

@Serializable
data class FactureResume(
    val id: String,
    val numero: String = "",
    @SerialName("type_piece") val typePiece: String = "facture",
    val statut: String = "",
    val libelle: String = "",
    @SerialName("annee_scolaire") val anneeScolaire: String? = null,
    @SerialName("total_centimes") val totalCentimes: Long = 0,
    @SerialName("regle_centimes") val regleCentimes: Long = 0,
    @SerialName("reste_centimes") val resteCentimes: Long = 0,
    @SerialName("emise_at") val emiseAt: String? = null,
)

@Serializable
data class EcheanceFinances(
    val rang: Int = 0,
    val libelle: String = "",
    @SerialName("date_echeance") val dateEcheance: String,
    @SerialName("montant_centimes") val montantCentimes: Long = 0,
    @SerialName("couvert_centimes") val couvertCentimes: Long = 0,
    /** `payee`, `en_retard` ou `a_venir`. */
    val etat: String = "a_venir",
    val prelevement: String? = null,
)

@Serializable
data class EcheanceFoyer(
    @SerialName("facture_numero") val factureNumero: String = "",
    val echeance: EcheanceFinances,
)

@Serializable
data class MandatResume(
    @SerialName("iban_masque") val ibanMasque: String = "",
    val titulaire: String = "",
    val statut: String = "",
)

@Serializable
data class CompteFoyer(
    @SerialName("foyer_id") val foyerId: String,
    val foyer: String = "",
    /** `prelevement` ou `manuel`. */
    @SerialName("mode_paiement") val modePaiement: String = "manuel",
    /** Positif : la famille doit ce montant ; négatif ou nul : rien à payer. */
    @SerialName("solde_centimes") val soldeCentimes: Long = 0,
    @SerialName("credit_centimes") val creditCentimes: Long = 0,
    val factures: List<FactureResume> = emptyList(),
    val echeances: List<EcheanceFoyer> = emptyList(),
    val mandats: List<MandatResume> = emptyList(),
)

@Serializable
data class EspaceFinancesFamille(val comptes: List<CompteFoyer> = emptyList())

/** Logique d'écran pure, testée hors Android. Aucune règle métier : le serveur calcule soldes et échéances. */
object FinancesFamille {
    /** « 1 234,56 € » (espace insécable avant le symbole et entre les milliers), sans dépendre de la locale. */
    fun euros(centimes: Long): String {
        val signe = if (centimes < 0) "-" else ""
        val abs = if (centimes < 0) -centimes else centimes
        val entiers = (abs / 100).toString().reversed().chunked(3).joinToString(" ").reversed()
        return "$signe$entiers,${"%02d".format(abs % 100)} €"
    }

    fun libelleSolde(c: CompteFoyer): String = when {
        c.soldeCentimes > 0 -> "Reste à payer : ${euros(c.soldeCentimes)}"
        c.creditCentimes > 0 -> "Rien à payer · crédit de ${euros(c.creditCentimes)}"
        else -> "Rien à payer"
    }

    fun libelleMode(m: String): String = when (m) {
        "prelevement" -> "Prélèvement"
        "manuel" -> "Paiement manuel"
        else -> "Mode de paiement inconnu"
    }

    fun libelleStatut(f: FactureResume): String {
        val piece = if (f.typePiece == "avoir") "Avoir" else "Facture"
        val etat = when (f.statut) {
            "emise" -> "à régler"
            "soldee" -> "réglée"
            "annulee" -> "annulée"
            else -> f.statut.replace('_', ' ')
        }
        return if (f.typePiece == "avoir") piece else if (etat.isBlank()) piece else "$piece $etat"
    }

    fun libelleEtatEcheance(etat: String): String = when (etat) {
        "payee" -> "Payée"
        "en_retard" -> "En retard"
        "a_venir" -> "À venir"
        else -> "État inconnu"
    }

    /** Brouillons : pièces non émises, jamais montrées à la famille même si le serveur en rendait une. */
    fun facturesVisibles(c: CompteFoyer): List<FactureResume> =
        c.factures.filter { it.statut != "brouillon" }.sortedByDescending { it.emiseAt.orEmpty() }

    /** Échéances à régler (non payées), les plus anciennes d'abord : les retards se lisent en premier. */
    fun echeancesARegler(c: CompteFoyer): List<EcheanceFoyer> =
        c.echeances.filter { it.echeance.etat != "payee" }.sortedBy { it.echeance.dateEcheance }

    fun enRetard(c: CompteFoyer): Boolean = c.echeances.any { it.echeance.etat == "en_retard" }
}

suspend fun ApiClient.financesFamille(): EspaceFinancesFamille =
    get("/finances/famille", EspaceFinancesFamille.serializer())
