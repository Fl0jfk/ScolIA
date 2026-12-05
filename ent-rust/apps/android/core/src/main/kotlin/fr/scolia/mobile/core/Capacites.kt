package fr.scolia.mobile.core

/**
 * Écrans de l'appli quotidienne (D-003). Les tâches complexes restent sur le web.
 * L'ordre de l'énumération est l'ordre d'affichage dans la navigation.
 */
enum class Module(val titre: String) {
    ACCUEIL("Accueil"),
    APPEL("Appel"),
    VIE_SCOLAIRE("Vie scolaire"),
    ABSENCES("Absences"),
    NOTES("Notes"),
    SAISIE_NOTES("Saisir des notes"),
    AGENDA("Cahier de textes"),
    EDT("Emploi du temps"),
    MESSAGERIE("Messages"),
    SIGNALER("Signaler un incident"),
    /** Inclusion (IN10a) : élèves accompagnés par l'AESH connecté. */
    AESH("Mes élèves"),
    /** Inclusion (IN10a) : aménagements de l'élève, ou de l'enfant pour une famille. */
    MES_AMENAGEMENTS("Mes aménagements"),
    /** Absences du personnel (socle 15) : déclarer mon absence, suivre, prolonger, annuler. */
    MES_ABSENCES("Mes absences"),
    /** Absences du personnel (socle 15) : qui est absent, et la file du valideur. */
    ABSENCES_EQUIPE("Absences de l'équipe"),
    /** Personnels (socle 6, P12) : annuaire interne des collègues. */
    ANNUAIRE("Annuaire"),
    /** Personnels (socle 6, P12) : mes services et mes heures. */
    MON_SERVICE("Mon service"),
    PROFIL("Mon compte"),
}

/**
 * Famille de profil : sert uniquement à choisir la **source des données** (l'élève lui-même,
 * l'enfant d'une famille, ou les classes du personnel), jamais à décider des écrans du
 * personnel : ceux-ci découlent des droits renvoyés par le serveur.
 */
enum class Profil { ELEVE, FAMILLE, PERSONNEL }

data class Espace(
    val profil: Profil,
    val modules: List<Module>,
    /** Passkey à enrôler avant tout (D-009) : seul l'écran d'enrôlement est accessible. */
    val enrolementRequis: Boolean,
    /** Le personnel a une portée « mes classes / mes groupes » (cours, appel, cahier de textes). */
    val enseigne: Boolean = false,
    /** Droit `discipline.observer` : « Noter un fait » depuis la fiche d'appel (affichage seulement, le serveur juge). */
    val observe: Boolean = false,
) {
    /** Onglets de la barre du bas (4 au plus + « Plus »). */
    val onglets: List<Module> get() = modules.take(4)
    val autres: List<Module> get() = modules.drop(4)
    fun contient(m: Module) = m in modules
}

/**
 * Déduit les écrans d'après `GET /auth/me` et `GET /roles/mes-droits`.
 *
 * - **Personnel** (tout rôle sauf élève et parent) : écrans calculés **uniquement** à partir des
 *   actions et portées renvoyées par le serveur (D-017) ; aucun nom de rôle n'est codé en dur,
 *   un rôle libre créé par l'établissement obtient donc les bons écrans.
 * - **Élève et famille** : `droits_effectifs` ne renvoie aucun droit pour eux (garde-fou « hors
 *   rôles libres », lien légal) ; seul le type de compte (`/auth/me`) distingue ces deux cas.
 *
 * Ce n'est **que de l'affichage** : chaque appel reste contrôlé par le serveur
 * (D-003, D-017). Un module affiché à tort renverra 403, géré proprement.
 */
object Capacites {
    private const val PORTEE_ETABLISSEMENT = "etablissement"
    private val PORTEES_ENSEIGNANT = setOf("mes_classes", "mes_groupes")

    fun espacePour(me: Me, droits: List<Droit>): Espace {
        val profil = profilDe(me)
        if (me.portee == "enrolement") return Espace(profil, listOf(Module.PROFIL), true)

        val m = linkedSetOf(Module.ACCUEIL)
        var enseigne = false
        var observe = false
        when (profil) {
            Profil.ELEVE -> m += listOf(Module.EDT, Module.AGENDA, Module.NOTES, Module.MESSAGERIE, Module.MES_AMENAGEMENTS)
            Profil.FAMILLE -> m += listOf(Module.ABSENCES, Module.NOTES, Module.AGENDA, Module.MESSAGERIE, Module.EDT, Module.MES_AMENAGEMENTS)
            Profil.PERSONNEL -> {
                fun a(action: String, portee: (String) -> Boolean = { true }) =
                    droits.any { it.action == action && portee(it.portee) }
                enseigne = droits.any { it.portee in PORTEES_ENSEIGNANT }
                observe = a("discipline.observer")
                // Appel : porté par les cours du professeur (mes classes / groupes) ou par la
                // déclaration d'absences. La liste de ses créneaux reste filtrée côté serveur.
                if ((a("absences.lire") && enseigne) || a("absences.declarer")) m += Module.APPEL
                if (a("absences.lire") { it == PORTEE_ETABLISSEMENT } || a("appel.verifier") ||
                    a("absences.justifier") || a("assiduite.signaler")
                ) {
                    m += Module.VIE_SCOLAIRE
                }
                // Saisie de notes sur la grille d'évaluation `/eva/*` (palier « notes eva ») ; l'ancienne route
                // `POST /eleves/{id}/notes` reste fermée (410, V0 D1). Le serveur ne rend que les cours du compte.
                if (a("notes.saisir")) m += Module.SAISIE_NOTES
                if (enseigne) m += Module.AGENDA
                m += listOf(Module.MESSAGERIE, Module.EDT)
                // Absences du personnel (socle 15) : tout agent déclare la sienne, sans droit particulier ; le serveur
                // refuse (403) qui n'a pas d'engagement en cours.
                m += Module.MES_ABSENCES
                // Annuaire interne (P12) : droit `personnels.annuaire` ; mes services : l'enseignant voit ses heures.
                if (a("personnels.annuaire")) m += Module.ANNUAIRE
                if (enseigne) m += Module.MON_SERVICE
                // Qui est absent aujourd'hui (organisation de la journée) et file du valideur : droits du socle 15 ;
                // le serveur filtre (confidentialité renforcée) et refuse (403) le reste.
                if (a("personnels.absences.valider") || a("personnels.absences.lire_organisation") || a("personnels.absences.lire_nature")) {
                    m += Module.ABSENCES_EQUIPE
                }
                // Registre des violations (socle 27) : tout personnel déclare en trente secondes ; le registre reste
                // sur le web. Élèves et familles passent par le guichet des droits.
                if (a("violations.declarer")) m += Module.SIGNALER
                // Inclusion (IN10a) : aucun droit n'est émis pour l'AESH (le serveur juge sur l'affectation en cours) ;
                // « Mes élèves » est proposé au personnel qui n'a ni appel, ni vie scolaire, ni saisie de notes.
                if (Module.APPEL !in m && Module.VIE_SCOLAIRE !in m && !a("notes.saisir")) m += Module.AESH
            }
        }
        m += Module.PROFIL
        return Espace(profil, ordreNavigation(m.sortedBy { it.ordinal }), false, enseigne, observe)
    }

    /** Élève (compte lié à un élève) ou parent ; tout autre compte est du personnel. */
    fun profilDe(me: Me): Profil {
        val role = me.role.lowercase()
        return when {
            role == "eleve" || me.eleveId != null -> Profil.ELEVE
            role == "parent" -> Profil.FAMILLE
            else -> Profil.PERSONNEL
        }
    }

    /** Les actions du quotidien d'abord (appel pour un professeur, absences pour une famille). */
    private fun ordreNavigation(modules: List<Module>): List<Module> {
        val prioritaires = listOf(
            Module.ACCUEIL, Module.APPEL, Module.VIE_SCOLAIRE, Module.ABSENCES,
            Module.MESSAGERIE, Module.NOTES, Module.EDT, Module.AGENDA, Module.SAISIE_NOTES, Module.ABSENCES_EQUIPE, Module.SIGNALER,
        )
        val tri = modules.sortedBy { mod -> prioritaires.indexOf(mod).let { if (it < 0) Int.MAX_VALUE else it } }
        // « Mon compte » toujours en dernier.
        return tri.filter { it != Module.PROFIL } + modules.filter { it == Module.PROFIL }
    }
}

/**
 * Bandeaux de sécurité de la coquille (M3 et M5 de MB1), calculés ici pour être testés hors Android.
 * Ils informent sans bloquer : le serveur reste seul juge de la durée de session (MB0, DS2).
 */
enum class Avertissement(val titre: String, val texte: String) {
    /** Session ouverte sans passkey : le serveur lui donne la durée du web (quelques heures), pas celle du mobile. */
    SESSION_COURTE(
        "Session courte",
        "Vous êtes connecté sans passkey : la session expirera dans quelques heures. Connectez-vous avec une passkey (à créer dans « Mon compte » si besoin) pour rester connecté sur ce téléphone.",
    ),

    /** Aucun code ni biométrie sur l'appareil : ScolIA ne peut pas se verrouiller (D-011). */
    APPAREIL_SANS_VERROU(
        "Téléphone sans verrouillage",
        "Ce téléphone n'a ni code ni empreinte : ScolIA ne peut pas se verrouiller. Activez un verrouillage d'écran dans les réglages pour protéger les données des élèves.",
    );

    companion object {
        fun pour(me: Me, appareilSansVerrou: Boolean): List<Avertissement> = buildList {
            if (me.portee == "complete" && me.assurance != "passkey") add(SESSION_COURTE)
            if (appareilSansVerrou) add(APPAREIL_SANS_VERROU)
        }
    }
}
