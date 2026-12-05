package fr.scolia.mobile.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer

// ---------- Inclusion (socle 35, lot IN10a) ----------
// Sources : `ent-db/src/inclusion_in3b.rs`, `inclusion_in4a.rs`, `inclusion_in11b.rs`. Le serveur décide de tout ;
// ces données (aménagements, notes d'accompagnement) sont de la santé indirecte : jamais en cache hors ligne,
// jamais dans les journaux (voir `docs/socles/35_INCLUSION_IN10A_CONCEPTION.md`).

/** Plage d'accompagnement. `jour_semaine` de 1 (lundi) à 7 ; `debut` et `fin` au format `HH:MM:SS`. */
@Serializable
data class PlageAccompagnement(
    val nature: String,
    @SerialName("jour_semaine") val jourSemaine: Int,
    val debut: String,
    val fin: String,
)

@Serializable
data class MesureServie(val code: String, val libelle: String)

/** `GET /inclusion/mes-accompagnes` : un élève accompagné par l'AESH connecté. */
@Serializable
data class MonAccompagne(
    @SerialName("accompagnement_id") val accompagnementId: String,
    @SerialName("eleve_id") val eleveId: String,
    val nom: String,
    val prenom: String,
    @SerialName("type_accompagnement") val typeAccompagnement: String,
    val plages: List<PlageAccompagnement> = emptyList(),
    val mesures: List<MesureServie> = emptyList(),
)

/** `GET /inclusion/accompagnements/{id}/notes`. */
@Serializable
data class NoteAccompagnement(
    val id: String,
    @SerialName("cree_le") val creeLe: String,
    val texte: String,
)

@Serializable
data class NouvelleNoteBody(val texte: String)

@Serializable
data class CreeBody(val id: String)

@Serializable
data class AccuserLectureBody(@SerialName("eleve_id") val eleveId: String)

/** `GET /inclusion/mes-mesures?eleve=` : `avis` reste vide pour la famille (confidentialité de l'élève). */
@Serializable
data class MaMesure(
    val code: String,
    val libelle: String,
    val explication: String = "",
    val avis: String? = null,
)

/** `POST /inclusion/mesures/retour` : l'avis de l'élève sur une mesure (`aide`, `gene` ou `ne_sait_pas`). */
@Serializable
data class DonnerRetourBody(
    @SerialName("eleve_id") val eleveId: String,
    val code: String,
    val avis: String,
)

/** Logique d'écran pure (testée hors Android). Aucune règle métier : le serveur valide. */
object Inclusion {
    const val NOTE_MAX = 600

    /** Message après une erreur de transport : l'issue est incertaine, et un rejeu de clé est refusé (409). */
    const val MESSAGE_COUPURE_NOTE = "La connexion a échoué : la note n'est peut-être pas partie. Ouvrez la liste des notes pour le vérifier avant de la renvoyer."

    /** Chemins de ce lot : aucune lecture ne doit passer par le cache hors ligne. */
    const val PREFIXE_CHEMINS = "/inclusion/"

    /** Texte tel que le serveur le recevra : espaces de bord retirés (le serveur n'impose rien d'autre sur les caractères). */
    fun net(s: String): String = s.trim()

    private fun longueur(s: String): Int = net(s).let { it.codePointCount(0, it.length) }

    /** 1 à 600 caractères Unicode. Le refus « nomme un diagnostic » ne se vérifie que côté serveur. `null` : recevable. */
    fun erreurNote(texte: String): String? {
        val n = longueur(texte)
        return when {
            n == 0 -> "Écrivez la note."
            n > NOTE_MAX -> "Une note de $NOTE_MAX caractères au plus."
            else -> null
        }
    }

    fun corpsNote(texte: String) = NouvelleNoteBody(net(texte))

    /** Intention d'écriture : le même texte pour le même accompagnement. */
    fun intentionNote(accompagnementId: String, corps: NouvelleNoteBody): String = "note-aesh:$accompagnementId\u001F${corps.texte}"

    /** Les trois avis que le serveur accepte, dans l'ordre d'affichage. */
    val AVIS = listOf("aide", "gene", "ne_sait_pas")

    /** Libellé d'un avis ; une valeur inconnue est rendue telle quelle (le serveur est la référence). */
    fun libelleAvis(avis: String): String = when (avis) {
        "aide" -> "Cette mesure m'aide"
        "gene" -> "Cette mesure me gêne"
        "ne_sait_pas" -> "Je ne sais pas"
        else -> avis
    }

    fun libelleJour(jour: Int): String = when (jour) {
        1 -> "lundi"
        2 -> "mardi"
        3 -> "mercredi"
        4 -> "jeudi"
        5 -> "vendredi"
        6 -> "samedi"
        7 -> "dimanche"
        else -> "jour inconnu"
    }

    /** `08:00:00` devient `8 h`, `08:30:00` devient `8 h 30`. Un format inattendu est rendu tel quel. */
    fun heure(h: String): String {
        val p = h.split(":")
        val hh = p.getOrNull(0)?.toIntOrNull() ?: return h
        val mm = p.getOrNull(1)?.toIntOrNull() ?: return h
        return if (mm == 0) "$hh h" else "$hh h ${mm.toString().padStart(2, '0')}"
    }

    fun libellePlage(p: PlageAccompagnement): String = "${libelleJour(p.jourSemaine)} de ${heure(p.debut)} à ${heure(p.fin)}"

    fun libelleType(type: String): String = when (type) {
        "individuelle" -> "Accompagnement individuel"
        "mutualisee" -> "Accompagnement mutualisé"
        "collective" -> "Accompagnement collectif"
        else -> "Accompagnement"
    }
}

// ---------- Appels ----------

suspend fun ApiClient.mesAccompagnes(): List<MonAccompagne> =
    get("/inclusion/mes-accompagnes", ListSerializer(MonAccompagne.serializer()))

suspend fun ApiClient.notesAccompagnement(accompagnementId: String): List<NoteAccompagnement> =
    get("/inclusion/accompagnements/${ApiClient.seg(accompagnementId)}/notes", ListSerializer(NoteAccompagnement.serializer()))

suspend fun ApiClient.noterAccompagnement(accompagnementId: String, corps: NouvelleNoteBody, cle: String? = null): CreeBody =
    post(
        "/inclusion/accompagnements/${ApiClient.seg(accompagnementId)}/notes",
        json.encodeToString(NouvelleNoteBody.serializer(), corps),
        CreeBody.serializer(),
        cle = cle,
    )

/** Professeur : ouvre les mesures de l'élève et accuse lecture. Une clé neuve à chaque ouverture (jamais rejouée). */
suspend fun ApiClient.lireMesures(eleveId: String): List<MesureServie> =
    post(
        "/inclusion/mesures/lecture",
        json.encodeToString(AccuserLectureBody.serializer(), AccuserLectureBody(eleveId)),
        ListSerializer(MesureServie.serializer()),
    )

suspend fun ApiClient.mesMesures(eleveId: String): List<MaMesure> =
    get("/inclusion/mes-mesures?eleve=${ApiClient.q(eleveId)}", ListSerializer(MaMesure.serializer()))

/** Élève seulement (le serveur refuse la famille). Un avis peut légitimement se répéter : une clé neuve à chaque envoi. */
suspend fun ApiClient.donnerRetour(corps: DonnerRetourBody): CreeBody =
    post(
        "/inclusion/mesures/retour",
        json.encodeToString(DonnerRetourBody.serializer(), corps),
        CreeBody.serializer(),
    )
