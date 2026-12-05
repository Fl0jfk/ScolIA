package fr.scolia.mobile.core

import java.time.DateTimeException
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/**
 * Mes absences (absences du personnel, socle 15, lot A12) : logique d'écran pure, testée hors Android. Aucune règle
 * métier ici : le serveur juge (droit, état, dates, chevauchements, circuit). Ce fichier ne fait que lire les saisies
 * de l'agent (`JJ/MM/AAAA`, `HH:MM`), refuser tout de suite ce que le serveur refuserait, et dire les états en clair.
 * Miroir : `AbsencesPersonnel.swift`.
 */
object AbsencesPersonnel {
    const val TEXTE_MAX = 200

    /** Fuseau d'affichage : jour de l'établissement (heure de Paris, §15 du socle 15). */
    val FUSEAU: ZoneId = ZoneId.of("Europe/Paris")

    private val JOUR_FR = DateTimeFormatter.ofPattern("dd/MM/uuuu")

    /** `05/12/2026` (ou `5/12/26` refusé : année sur quatre chiffres) → `2026-12-05` ; `null` : illisible ou inexistant. */
    fun jourDepuisSaisie(saisie: String): String? {
        val t = saisie.trim()
        val p = t.split('/')
        if (p.size != 3 || p[0].length !in 1..2 || p[1].length !in 1..2 || p[2].length != 4) return null
        if (p.any { s -> s.any { !it.isDigit() } }) return null
        return try {
            LocalDate.of(p[2].toInt(), p[1].toInt(), p[0].toInt()).toString()
        } catch (_: DateTimeException) {
            null
        }
    }

    /** `8:30`, `08h30`, `08:30` → `08:30:00` ; `null` : illisible. */
    fun heureDepuisSaisie(saisie: String): String? {
        val t = saisie.trim().lowercase().replace('h', ':')
        val p = t.split(':')
        if (p.size != 2 || p[0].length !in 1..2 || p[1].length != 2 || p.any { s -> s.any { !it.isDigit() } }) return null
        return try {
            LocalTime.of(p[0].toInt(), p[1].toInt()).toString().let { if (it.length == 5) "$it:00" else it }
        } catch (_: DateTimeException) {
            null
        }
    }

    /** Saisie d'un formulaire de déclaration, telle que tapée. */
    data class Saisie(
        val debut: String,
        val fin: String,
        val heureDebut: String = "",
        val heureFin: String = "",
        val natureCode: String? = null,
        val texteLibre: String = "",
        val finProvisoire: Boolean = false,
    )

    /** Texte tel que le serveur le recevra : une seule ligne, caractères de contrôle changés en espace. */
    fun net(s: String): String = buildString {
        s.forEach { c -> append(if (c.isISOControl()) ' ' else c) }
    }.trim()

    private fun longueur(s: String): Int = net(s).let { it.codePointCount(0, it.length) }

    /** Premier défaut de la saisie, dit simplement ; `null` : recevable (le serveur reste juge). */
    fun erreur(s: Saisie, natures: List<NatureAbsence>): String? {
        val d = jourDepuisSaisie(s.debut) ?: return "Premier jour d'absence : écrivez-le comme 05/12/2026."
        val f = jourDepuisSaisie(s.fin) ?: return "Dernier jour d'absence : écrivez-le comme 05/12/2026."
        if (f < d) return "Le dernier jour ne peut pas précéder le premier."
        val hd = s.heureDebut.isNotBlank()
        val hf = s.heureFin.isNotBlank()
        if (hd != hf) return "Indiquez les deux heures (début et fin), ou aucune pour une journée entière."
        if (hd) {
            val a = heureDepuisSaisie(s.heureDebut) ?: return "Heure de début : écrivez-la comme 08:30."
            val b = heureDepuisSaisie(s.heureFin) ?: return "Heure de fin : écrivez-la comme 12:00."
            if (d == f && b <= a) return "Le même jour, la fin doit suivre le début."
        }
        val libre = net(s.texteLibre)
        if (libre.isNotEmpty()) {
            val nature = natures.firstOrNull { it.code == s.natureCode }
            if (nature == null || !nature.texteLibrePermis) return "Pas de précision écrite pour ce motif : choisissez-en un autre ou laissez vide."
            if (longueur(libre) > TEXTE_MAX) return "Précision : $TEXTE_MAX caractères au plus."
        }
        return null
    }

    /** Corps de `POST /personnels/absences` ; suppose [erreur] nulle. */
    fun corps(s: Saisie): DeclarerAbsenceBody {
        val libre = net(s.texteLibre)
        val heures = s.heureDebut.isNotBlank() && s.heureFin.isNotBlank()
        return DeclarerAbsenceBody(
            natureCode = s.natureCode?.takeIf { it.isNotBlank() },
            debut = jourDepuisSaisie(s.debut)!!,
            fin = jourDepuisSaisie(s.fin)!!,
            heureDebut = if (heures) heureDepuisSaisie(s.heureDebut) else null,
            heureFin = if (heures) heureDepuisSaisie(s.heureFin) else null,
            texteLibre = libre.ifEmpty { null },
            finProvisoire = s.finProvisoire,
        )
    }

    /** Intention d'écriture (clé d'idempotence gardée après un échec incertain) : le même contenu, la même intention. */
    fun intention(c: DeclarerAbsenceBody): String =
        listOf("absence", c.natureCode.orEmpty(), c.debut, c.fin, c.heureDebut.orEmpty(), c.heureFin.orEmpty(), c.texteLibre.orEmpty(), c.finProvisoire)
            .joinToString("\u001F")

    fun intentionChangerFin(action: String, id: String, c: ChangerFinAbsenceBody): String =
        listOf(action, id, c.fin, c.heureFin.orEmpty()).joinToString("\u001F")

    /** Corps de prolongation ou de reprise anticipée ; `null` si la date est illisible. */
    fun corpsFin(saisie: String): ChangerFinAbsenceBody? = jourDepuisSaisie(saisie)?.let { ChangerFinAbsenceBody(fin = it) }

    /** Message après une erreur de transport : la réponse a pu se perdre **après** l'enregistrement. */
    const val MESSAGE_COUPURE =
        "La connexion a échoué : l'absence n'est peut-être pas partie. Renvoyez-la sans rien modifier (elle ne sera pas enregistrée deux fois)."

    fun libelleEtat(etat: String): String = when (etat) {
        "signalee" -> "Signalée par un collègue : à confirmer"
        "declaree" -> "Déclarée, en attente de la direction"
        "en_instruction" -> "En cours d'examen"
        "validee" -> "Validée"
        "refusee" -> "Refusée par la direction"
        "prise_en_compte" -> "Prise en compte"
        "decision_employeur" -> "En attente de la décision de l'employeur"
        "contestee" -> "Contestée"
        "traitee" -> "Traitée"
        "close" -> "Terminée"
        "annulee" -> "Annulée"
        else -> "État inconnu"
    }

    /** États où l'agent peut encore prolonger ou écourter (table `modifier` du serveur). */
    private val ETATS_MODIFIABLES = setOf("signalee", "declaree", "en_instruction", "validee", "prise_en_compte", "decision_employeur", "traitee")

    /** L'agent annule la sienne **avant son début** (le serveur juge l'heure : ici, simple aide d'affichage). */
    fun peutAnnuler(a: AbsencePersonnel, maintenant: Instant = Instant.now()): Boolean =
        a.etat in (ETATS_MODIFIABLES + "refusee" + "contestee") && instantOu(a.debut)?.isAfter(maintenant) == true

    fun peutChangerFin(a: AbsencePersonnel, maintenant: Instant = Instant.now()): Boolean =
        a.etat in ETATS_MODIFIABLES && instantOu(a.fin)?.isAfter(maintenant) != false

    fun peutConfirmer(a: AbsencePersonnel): Boolean = a.etat == "signalee"

    /** Absence en cours ou à venir (les autres vont dans « Passées »). */
    fun estAVenir(a: AbsencePersonnel, maintenant: Instant = Instant.now()): Boolean =
        a.etat != "annulee" && instantOu(a.fin)?.isAfter(maintenant) != false

    private fun instantOu(iso: String): Instant? = try {
        Instant.parse(iso)
    } catch (_: Exception) {
        null
    }

    /**
     * La période en clair, en jour de l'établissement. La fin du serveur est **exclusive** : une journée entière finit
     * à minuit, le lendemain ; on affiche le dernier jour réellement absent.
     * `Du 05/12/2026 au 07/12/2026`, `Le 05/12/2026`, `Le 05/12/2026, de 08:30 à 12:00`.
     */
    fun periode(a: AbsencePersonnel): String {
        val d = instantOu(a.debut)?.atZone(FUSEAU) ?: return "Dates inconnues"
        val fFin = instantOu(a.fin)?.atZone(FUSEAU) ?: return "Dates inconnues"
        val jourEntier = d.toLocalTime() == LocalTime.MIDNIGHT && fFin.toLocalTime() == LocalTime.MIDNIGHT
        val dernier = if (fFin.toLocalTime() == LocalTime.MIDNIGHT) fFin.toLocalDate().minusDays(1) else fFin.toLocalDate()
        val j1 = d.toLocalDate().format(JOUR_FR)
        val j2 = dernier.format(JOUR_FR)
        val heure = DateTimeFormatter.ofPattern("HH:mm")
        val suite = if (a.finProvisoire) " (fin provisoire)" else ""
        return when {
            jourEntier && j1 == j2 -> "Le $j1$suite"
            jourEntier -> "Du $j1 au $j2$suite"
            d.toLocalDate() == fFin.toLocalDate() -> "Le $j1, de ${d.format(heure)} à ${fFin.format(heure)}$suite"
            else -> "Du $j1 à ${d.format(heure)} au $j2 à ${fFin.format(heure)}$suite"
        }
    }

    /** Dernier jour réellement absent, au format de saisie (pré-remplit « prolonger » / « reprendre plus tôt »). */
    fun dernierJourSaisie(a: AbsencePersonnel): String {
        val f = instantOu(a.fin)?.atZone(FUSEAU) ?: return ""
        val dernier = if (f.toLocalTime() == LocalTime.MIDNIGHT) f.toLocalDate().minusDays(1) else f.toLocalDate()
        return dernier.format(JOUR_FR)
    }

    /** Résumé court d'une absence pour une ligne de liste. */
    fun titre(a: AbsencePersonnel): String = a.natureLibelle?.takeIf { it.isNotBlank() } ?: "Absence"
}
