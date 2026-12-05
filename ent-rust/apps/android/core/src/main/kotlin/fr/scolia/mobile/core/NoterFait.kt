package fr.scolia.mobile.core

/**
 * « Noter un fait » (discipline, socle 13, lot D1) : logique d'écran pure. Le serveur décide de tout (droit
 * `discipline.observer`, portée sur l'élève, contenu visible de la famille) ; ici on borne la saisie et on dit les choses
 * en clair. Une observation positive est visible de la famille par défaut, une négative non : on ne l'envoie que si le
 * professeur a choisi, sinon le réglage de l'établissement s'applique.
 */
object NoterFait {
    const val TEXTE_MAX = 300

    enum class Sens(val code: String, val libelle: String) {
        POSITIVE("positive", "Positive"),
        NEGATIVE("negative", "À signaler"),
    }

    /** Texte tel que le serveur le recevra : espaces de bord retirés. */
    fun texte(saisie: String): String = saisie.trim()

    fun erreurTexte(saisie: String): String? {
        val t = texte(saisie)
        return when {
            t.isEmpty() -> "Écris ce que tu as constaté."
            t.codePointCount(0, t.length) > TEXTE_MAX -> "$TEXTE_MAX caractères au plus."
            else -> null
        }
    }

    /** Catégories proposées : les actives seulement, dans l'ordre de l'établissement. */
    fun categories(liste: List<CategorieFait>): List<CategorieFait> =
        liste.filter { it.actif }.sortedWith(compareBy({ it.ordre }, { it.libelle }))

    /** Corps à envoyer ; `null` si la saisie est invalide. */
    fun corps(eleveId: String, sens: Sens, categorieId: String?, texte: String, visibleFamille: Boolean?): ObservationBody? {
        if (erreurTexte(texte) != null) return null
        return ObservationBody(listOf(eleveId), sens.code, categorieId, texte(texte), visibleFamille)
    }

    const val MESSAGE_COUPURE = "Le fait n'est peut-être pas parti. Réessaie : il ne sera pas noté deux fois."

    fun confirmation(sens: Sens, visibleFamille: Boolean?, nom: String): String {
        val famille = when (visibleFamille) {
            true -> "La famille le verra."
            false -> "La famille ne le verra pas."
            null -> if (sens == Sens.POSITIVE) "La famille le verra, sauf réglage contraire de l'établissement." else "La famille ne le verra pas, sauf réglage contraire de l'établissement."
        }
        return "Noter ce fait pour $nom ? $famille"
    }
}
