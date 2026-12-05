package fr.scolia.mobile.core

import java.time.LocalDate
import java.time.format.DateTimeFormatter

/**
 * Annuaire interne et « Mon service » (personnels, socle 6, lot P12) : logique d'écran pure. Le serveur décide de tout
 * (droit `personnels.annuaire`, états visibles, jamais de téléphone) ; ici on ne fait que préparer la recherche et dire
 * les heures en clair. Miroir : `Annuaire.swift`.
 */
object Annuaire {
    const val RECHERCHE_MAX = 100
    const val LIMITE = 50

    /** Recherche telle que le serveur la recevra : une ligne, caractères de contrôle changés en espace, bornée. */
    fun recherche(saisie: String): String =
        buildString { saisie.forEach { c -> append(if (c.isISOControl()) ' ' else c) } }.trim().take(RECHERCHE_MAX)

    /** Une ligne d'annuaire : le nom, la fonction ; un agent qui n'est pas en poste est dit. */
    fun ligne(a: AgentResume): String {
        val fonction = a.fonctionLibelle?.takeIf { it.isNotBlank() }
        val etat = when (a.etat) {
            "prevu" -> "arrivée prévue"
            "suspendu" -> "accès suspendu"
            "parti" -> "parti"
            else -> null
        }
        return listOfNotNull(a.nomAffiche, fonction, etat).joinToString(" · ")
    }

    /** Heures en clair : `3 h`, `1,5 h`. */
    fun heures(h: Double): String {
        val t = if (h % 1.0 == 0.0) h.toLong().toString() else "%.2f".format(java.util.Locale.FRANCE, h).trimEnd('0').trimEnd(',')
        return "$t h"
    }

    private val JOUR = DateTimeFormatter.ofPattern("dd/MM/uuuu")

    private fun jour(iso: String?): String? = iso?.let { runCatching { LocalDate.parse(it.take(10)).format(JOUR) }.getOrNull() }

    /** Une ligne de service : `Mathématiques · 3 h par semaine · du 01/09/2026 au 04/07/2027`. */
    fun ligneService(s: ServiceAgent): String {
        val titre = s.matiereLibelle.ifBlank { "Service" }
        val volume = s.heuresHebdo?.let { "${heures(it)} par semaine" } ?: s.heuresAnnuelles?.let { "${heures(it)} par an" }
        val du = jour(s.du)
        val au = jour(s.au)
        val periode = when {
            du != null && au != null -> "du $du au $au"
            du != null -> "depuis le $du"
            au != null -> "jusqu'au $au"
            else -> null
        }
        return listOfNotNull(titre, volume, periode, if (s.vacant) "sans intervenant" else null).joinToString(" · ")
    }

    /** Heures attribuées et dues : `18 h attribuées sur 18 h dues`, ou sans la part due si elle n'est pas renseignée. */
    fun bilanHeures(m: MesServices): String =
        m.heuresDues?.let { "${heures(m.heuresAttribuees)} attribuées sur ${heures(it)} dues" } ?: "${heures(m.heuresAttribuees)} attribuées"

    fun libelleAlerte(code: String): String = when (code) {
        "hors_engagement" -> "Un service dépasse votre engagement."
        "heures_depassees" -> "Vous avez plus d'heures attribuées que d'heures dues."
        "doublon_probable" -> "Deux services se ressemblent : à vérifier avec la direction."
        "vacant" -> "Un service n'a pas d'intervenant."
        else -> "Point à vérifier avec la direction."
    }
}
