package fr.scolia.mobile.core

import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject

// Modèles JSON de l'API ScolIA (`ent-rust/crates/ent-api`). Copie des DTO serveur :
// mêmes noms de champs (snake_case via @SerialName). Les dates restent des chaînes
// ISO 8601 (`2026-11-06`, `2026-11-06T08:00:00Z`) ; les états restent des chaînes
// comme dans `ent-types`. Les UUID sont des chaînes.
//
// Source : `ent-types/src/{auth,appel,edt}.rs`, `ent-api/src/dto.rs`, `routes.rs`, `roles.rs`.

// ---------- Session et identité ----------

/** Corps de `POST /auth/login`. `client = "mobile"` : session longue (D-011). */
@Serializable
data class LoginBody(
    val email: String,
    val password: String,
    @SerialName("etablissement_id") val etablissementId: String? = null,
    @OptIn(ExperimentalSerializationApi::class)
    @EncodeDefault val client: String = CLIENT_MOBILE,
) {
    override fun toString() = "LoginBody(email=$email, password=<masqué>)"
}

/** Corps de `POST /auth/passkey/login/start`. */
@Serializable
data class PasskeyLoginStartBody(
    val email: String,
    @SerialName("etablissement_id") val etablissementId: String? = null,
    @OptIn(ExperimentalSerializationApi::class)
    @EncodeDefault val client: String = CLIENT_MOBILE,
)

/** Corps de `POST /auth/passkey/login/finish`. `credential` : JSON WebAuthn standard. */
@Serializable
data class PasskeyLoginFinishBody(val token: String, val credential: JsonObject)

/** Session ouverte : jeton opaque à envoyer en `Authorization: Bearer`. */
@Serializable
data class AuthSession(
    val token: String,
    @SerialName("user_id") val userId: String,
    val email: String,
    @SerialName("etablissement_id") val etablissementId: String,
    val role: String,
    @SerialName("expires_at") val expiresAt: String,
) {
    override fun toString() = "AuthSession(token=<masqué>, userId=$userId, role=$role)"
}

/** Défi passkey (options WebAuthn produites par `webauthn-rs` + jeton opaque). */
@Serializable
data class PasskeyChallenge(
    val token: String,
    val options: JsonObject,
    @SerialName("expires_at") val expiresAt: String? = null,
)

/** Réponse de `POST /auth/login` : session à plat, ou second facteur passkey exigé. */
@Serializable
data class LoginResponse(
    @SerialName("mfa_required") val mfaRequired: Boolean,
    val token: String? = null,
    @SerialName("user_id") val userId: String? = null,
    val email: String? = null,
    @SerialName("etablissement_id") val etablissementId: String? = null,
    val role: String? = null,
    @SerialName("expires_at") val expiresAt: String? = null,
    val passkey: PasskeyChallenge? = null,
) {
    /** Session à plat si la connexion est complète. */
    fun session(): AuthSession? {
        if (mfaRequired) return null
        return AuthSession(
            token ?: return null, userId ?: return null, email ?: return null,
            etablissementId ?: return null, role ?: return null, expiresAt ?: return null,
        )
    }

    override fun toString() = "LoginResponse(mfaRequired=$mfaRequired, role=$role)"
}

/** Réponse de `GET /auth/me`. */
@Serializable
data class Me(
    @SerialName("user_id") val userId: String,
    val email: String,
    @SerialName("etablissement_id") val etablissementId: String,
    val role: String,
    @SerialName("eleve_id") val eleveId: String? = null,
    @SerialName("passkey_count") val passkeyCount: Long = 0,
    /** `complete` ou `enrolement` (passkey à enrôler avant tout, D-009). */
    val portee: String = "complete",
    /** `mot_de_passe`, `passkey` ou `sso`. */
    val assurance: String = "",
    /** `web` ou `mobile`. */
    val client: String = "",
    @SerialName("passkey_obligatoire") val passkeyObligatoire: Boolean = false,
)

/** Droit effectif (`GET /roles/mes-droits`, D-017). */
@Serializable
data class Droit(
    val action: String,
    /** `etablissement`, `mes_classes`, `mes_groupes`, `designes`. */
    val portee: String,
    val cibles: List<String> = emptyList(),
)

/** Établissement servi par l'adresse (`GET /auth/etablissement`, D-012). */
@Serializable
data class EtablissementPublic(val id: String, val slug: String, val nom: String)

/** Session d'un appareil (`GET /auth/sessions`). */
@Serializable
data class SessionAppareil(
    val id: String,
    val client: String,
    val assurance: String,
    val appareil: String? = null,
    @SerialName("created_at") val createdAt: String,
    @SerialName("last_seen_at") val lastSeenAt: String,
    @SerialName("expires_at") val expiresAt: String,
    val courante: Boolean,
)

/** Réponse de `POST /devices/push` (MB0, DS3 : jamais le jeton, seulement l'identifiant de l'inscription). */
@Serializable
data class PushDevice(val id: String, val platform: String? = null)

/** Corps de `POST /devices/push`. */
@Serializable
data class PushDeviceBody(
    val platform: String,
    val token: String,
    @SerialName("app_id") val appId: String? = null,
)

// ---------- Emploi du temps et appel ----------

/** Créneau d'EDT. `jour_semaine` : 1 = lundi … 7 = dimanche (ISO). */
@Serializable
data class EdtCreneau(
    val id: String,
    val classe: String,
    @SerialName("matiere_libelle") val matiereLibelle: String,
    @SerialName("prof_user_id") val profUserId: String,
    @SerialName("prof_label") val profLabel: String? = null,
    @SerialName("jour_semaine") val jourSemaine: Int,
    @SerialName("heure_debut") val heureDebut: String,
    @SerialName("heure_fin") val heureFin: String,
    val salle: String? = null,
    @SerialName("semaine_ab") val semaineAb: String = "",
)

@Serializable
data class OuvrirAppelBody(
    @SerialName("creneau_id") val creneauId: String,
    val jour: String,
)

/** `etat` : `present` | `absent` | `retard`. */
@Serializable
data class MarquerAppelLigneBody(
    @SerialName("eleve_id") val eleveId: String,
    val etat: String,
)

@Serializable
data class AppelLigne(
    @SerialName("eleve_id") val eleveId: String,
    @SerialName("eleve_label") val eleveLabel: String? = null,
    val etat: String,
)

/** Appel. `statut` : `ouvert` | `clos`. */
@Serializable
data class Appel(
    val id: String,
    val classe: String,
    val jour: String,
    val statut: String,
    @SerialName("creneau_id") val creneauId: String? = null,
    @SerialName("matiere_libelle") val matiereLibelle: String? = null,
    val lignes: List<AppelLigne> = emptyList(),
) {
    val estClos: Boolean get() = statut == "clos"
}

/** États possibles d'une ligne d'appel, dans l'ordre d'affichage. */
enum class EtatAppel(val code: String, val libelle: String) {
    PRESENT("present", "Présent"),
    ABSENT("absent", "Absent"),
    RETARD("retard", "En retard");

    companion object {
        fun depuis(code: String): EtatAppel? = entries.firstOrNull { it.code == code }
    }
}

// ---------- Famille, absences ----------

@Serializable
data class EnfantFamille(
    val id: String,
    val nom: String,
    val prenom: String,
    val classe: String? = null,
    val status: String = "",
    val lien: String = "",
    @SerialName("peut_voir_notes") val peutVoirNotes: Boolean = false,
    @SerialName("peut_voir_vs") val peutVoirVs: Boolean = false,
    @SerialName("peut_justifier_absence") val peutJustifierAbsence: Boolean = false,
    @SerialName("peut_autoriser_sorties") val peutAutoriserSorties: Boolean = false,
) {
    val nomComplet: String get() = "$prenom $nom"
}

@Serializable
data class Absence(
    val id: String,
    @SerialName("etablissement_id") val etablissementId: String = "",
    @SerialName("eleve_id") val eleveId: String,
    @SerialName("eleve_label") val eleveLabel: String? = null,
    val debut: String,
    val fin: String,
    val motif: String = "",
    val statut: String,
    @SerialName("motif_justif") val motifJustif: String? = null,
    @SerialName("decision_note") val decisionNote: String? = null,
)

@Serializable
data class JustifierAbsenceBody(@SerialName("motif_justif") val motifJustif: String)

@Serializable
data class CarnetEntree(
    val id: String,
    @SerialName("eleve_id") val eleveId: String,
    @SerialName("date_entree") val dateEntree: String,
    val categorie: String = "",
    val titre: String,
    val corps: String = "",
    @SerialName("visible_famille") val visibleFamille: Boolean = true,
    @SerialName("signe_at") val signeAt: String? = null,
)

/** Résumé famille d'un enfant (`GET /famille/enfants/{id}/resume`). */
@Serializable
data class FamilleResume(
    @SerialName("eleve_id") val eleveId: String,
    @SerialName("absences_a_justifier") val absencesAJustifier: List<Absence> = emptyList(),
    @SerialName("carnet_a_signer") val carnetASigner: List<CarnetEntree> = emptyList(),
    val notes: List<Note> = emptyList(),
)

// ---------- Notes, devoirs, cahier de textes ----------

@Serializable
data class Note(
    val id: String,
    @SerialName("eleve_id") val eleveId: String,
    @SerialName("matiere_id") val matiereId: String,
    @SerialName("matiere_libelle") val matiereLibelle: String? = null,
    val valeur: Double,
    val sur: Double,
    @SerialName("date_note") val dateNote: String,
    val libelle: String? = null,
    @SerialName("devoir_id") val devoirId: String? = null,
    @SerialName("periode_id") val periodeId: String? = null,
)

@Serializable
data class NotePeriode(
    val id: String,
    val code: String,
    val libelle: String,
    @SerialName("date_debut") val dateDebut: String,
    @SerialName("date_fin") val dateFin: String,
    val statut: String,
)

@Serializable
data class MoyenneMatiere(
    @SerialName("matiere_id") val matiereId: String,
    @SerialName("matiere_libelle") val matiereLibelle: String? = null,
    @SerialName("periode_id") val periodeId: String,
    @SerialName("moyenne_sur_20") val moyenneSur20: Double,
)

@Serializable
data class Devoir(
    val id: String,
    @SerialName("periode_id") val periodeId: String,
    @SerialName("matiere_id") val matiereId: String,
    @SerialName("matiere_libelle") val matiereLibelle: String? = null,
    val classe: String,
    val titre: String,
    @SerialName("date_devoir") val dateDevoir: String,
    val coef: Double = 1.0,
    val sur: Double = 20.0,
)

/** Entrée du cahier de textes (`GET /cahier-texte`). */
@Serializable
data class CahierTexte(
    val id: String,
    val classe: String,
    @SerialName("matiere_libelle") val matiereLibelle: String,
    val titre: String,
    val consigne: String,
    @SerialName("pour_le") val pourLe: String,
    @SerialName("cree_le") val creeLe: String,
    @SerialName("created_at") val createdAt: String = "",
)

// ---------- Messagerie ----------

@Serializable
data class MsgFil(
    val id: String,
    @SerialName("eleve_id") val eleveId: String,
    @SerialName("eleve_label") val eleveLabel: String? = null,
    val sujet: String,
    @SerialName("created_by_user_id") val createdByUserId: String,
    @SerialName("created_at") val createdAt: String,
    @SerialName("last_message_at") val lastMessageAt: String,
    val archive: Boolean = false,
    @SerialName("modele_id") val modeleId: String? = null,
    val priorite: String = "normale",
    val dossier: String? = null,
    @SerialName("nb_non_lus") val nbNonLus: Long = 0,
)

@Serializable
data class MsgPiece(
    val id: String,
    @SerialName("message_id") val messageId: String,
    val nom: String,
    @SerialName("mime_type") val mimeType: String,
    @SerialName("taille_octets") val tailleOctets: Int,
    @SerialName("created_at") val createdAt: String,
)

@Serializable
data class Message(
    val id: String,
    @SerialName("fil_id") val filId: String,
    @SerialName("auteur_user_id") val auteurUserId: String,
    @SerialName("auteur_label") val auteurLabel: String? = null,
    val corps: String,
    @SerialName("created_at") val createdAt: String,
    @SerialName("lu_par_moi") val luParMoi: Boolean = false,
    @SerialName("nb_accuses") val nbAccuses: Long = 0,
    val pieces: List<MsgPiece> = emptyList(),
)

@Serializable
data class FilDetail(val fil: MsgFil, val messages: List<Message> = emptyList())

@Serializable
data class RepondreFilBody(val corps: String)

// ---------- Annonces et notifications ----------

@Serializable
data class Annonce(
    val id: String,
    val titre: String,
    val corps: String,
    val audience: String = "",
    @SerialName("cible_classe") val cibleClasse: String? = null,
    @SerialName("auteur_user_id") val auteurUserId: String = "",
    @SerialName("created_at") val createdAt: String,
)

@Serializable
data class Notification(
    val id: String,
    @SerialName("eleve_id") val eleveId: String? = null,
    val kind: String,
    val titre: String,
    val corps: String,
    val lu: Boolean,
    @SerialName("created_at") val createdAt: String,
)

// ---------- Saisie de notes (professeur) ----------

/** Élève tel que renvoyé dans un effectif de classe (champs utiles au mobile). */
@Serializable
data class EleveEffectif(
    val id: String,
    val nom: String,
    val prenom: String,
    val classe: String? = null,
    val status: String = "",
)

/** `GET /classes/{classe}/effectif?jour=`. */
@Serializable
data class Effectif(val classe: String, val jour: String, val eleves: List<EleveEffectif> = emptyList())

/** Corps de `POST /eleves/{id}/notes`. */

const val CLIENT_MOBILE = "mobile"

// ---------- Signaler un incident (registre des violations, socle 27, complément G5) ----------
// Source : `ent-types/src/rgpd_violations.rs` (`DeclarationBody`, `MaDeclarationDto`).

/** Corps de `POST /rgpd/violations/declarations` : une phrase obligatoire, des précisions facultatives. */
@Serializable
data class DeclarationIncidentBody(
    val intitule: String,
    val description: String? = null,
    /** Avis du déclarant : aucune donnée personnelle touchée. La direction requalifie ; l'horloge ne s'éteint pas. */
    @SerialName("incident_securite") val incidentSecurite: Boolean = false,
)

/** Ce que voit le déclarant (R-RG32) : la référence et l'avancement, rien d'autre. */
@Serializable
data class MaDeclaration(
    val id: String,
    val reference: String,
    val intitule: String,
    @SerialName("connue_le") val connueLe: String,
    /** `recue`, `en_cours` ou `close`. */
    val avancement: String,
    val message: String = "",
)

// ---------- Mes absences (absences du personnel, socle 15) ----------
// Source : `ent-types/src/absences_personnels.rs` (`DeclarerAbsenceBody`, `AbsenceDto`, `NatureDto`, `DeclarationDto`).

/** Une nature d'absence proposée à l'agent pour son engagement (liste courte, dans ses mots). */
@Serializable
data class NatureAbsence(
    val code: String,
    val libelle: String,
    val famille: String = "",
    /** Le texte libre est permis pour cette nature (jamais pour une nature sensible). */
    @SerialName("texte_libre_permis") val texteLibrePermis: Boolean = false,
    @SerialName("piece_attendue") val pieceAttendue: String = "",
)

/** Corps de `POST /personnels/absences` : l'agent connecté déclare sa propre absence (dates inclusives). */
@Serializable
data class DeclarerAbsenceBody(
    @SerialName("nature_code") val natureCode: String? = null,
    /** `AAAA-MM-JJ`, jour de l'établissement. */
    val debut: String,
    val fin: String,
    /** `HH:MM:SS` ; sans heures : journée entière. */
    @SerialName("heure_debut") val heureDebut: String? = null,
    @SerialName("heure_fin") val heureFin: String? = null,
    @SerialName("texte_libre") val texteLibre: String? = null,
    /** « Je prolongerai » : la fin est une estimation. */
    @SerialName("fin_provisoire") val finProvisoire: Boolean = false,
)

/** Une absence vue par l'agent lui-même (cercle RH). */
@Serializable
data class AbsencePersonnel(
    val id: String,
    @SerialName("agent_id") val agentId: String = "",
    /** Nom de l'agent (lu par la direction et les valideurs ; l'agent se reconnaît). */
    @SerialName("agent_label") val agentLabel: String? = null,
    /** `signalee`, `declaree`, `en_instruction`, `validee`, `refusee`, `annulee`… */
    val etat: String,
    val debut: String,
    val fin: String,
    @SerialName("fin_provisoire") val finProvisoire: Boolean = false,
    @SerialName("nature_code") val natureCode: String? = null,
    @SerialName("nature_libelle") val natureLibelle: String? = null,
    @SerialName("texte_libre") val texteLibre: String? = null,
    /** `interne` : la direction décide ; `externe` : l'employeur décide. */
    val decision: String = "interne",
    @SerialName("confirmee_par") val confirmeePar: String? = null,
)

/** Réponse d'une déclaration : une absence par engagement touché, et les chevauchements à confirmer. */
@Serializable
data class DeclarationAbsence(
    val absences: List<AbsencePersonnel> = emptyList(),
    val chevauchements: List<String> = emptyList(),
)

/** Corps de `POST /personnels/absences/{id}/prolonger` ou `/ecourter` : nouvelle dernière journée (inclusive). */
@Serializable
data class ChangerFinAbsenceBody(
    val fin: String,
    @SerialName("heure_fin") val heureFin: String? = null,
)

/** Corps de `POST /personnels/absences/{id}/confirmer` : l'agent confirme une absence signalée et précise la nature. */
@Serializable
data class ConfirmerAbsenceBody(
    @SerialName("nature_code") val natureCode: String? = null,
)

/** Corps des décisions (`annuler`, `valider`, `refuser`) : tous les champs sont facultatifs. */
@Serializable
data class DecisionAbsenceBody(
    @SerialName("raison_code") val raisonCode: String? = null,
    /** Note de 1 000 caractères, visible des seuls instructeurs. */
    val note: String? = null,
)

/** Une absence vue par ceux qui organisent la journée (R-AP3) : **aucune nature**, aucun motif, aucun traitement. */
@Serializable
data class AbsenceOrganisation(
    val id: String,
    @SerialName("agent_id") val agentId: String = "",
    @SerialName("agent_label") val agentLabel: String? = null,
    val debut: String,
    val fin: String,
    /** `false` : signalée seulement, à ne pas annoncer à l'extérieur (R-AP46). */
    val confirmee: Boolean = true,
)

// ---------- Annuaire et mon service (personnels, socle 6, lot P12) ----------
// Source : `ent-types/src/personnels.rs` (`AgentResumeDto`) et `personnels_services.rs` (`MesServicesDto`, `ServiceDto`).

/** Une ligne de l'annuaire interne : jamais de téléphone ; l'e-mail est réservé à l'annuaire interne. */
@Serializable
data class AgentResume(
    @SerialName("agent_id") val agentId: String,
    @SerialName("nom_affiche") val nomAffiche: String,
    @SerialName("fonction_libelle") val fonctionLibelle: String? = null,
    /** `prevu`, `actif`, `suspendu`, `parti`. */
    val etat: String = "actif",
    val email: String? = null,
    @SerialName("identite_restreinte") val identiteRestreinte: Boolean = false,
)

/** Un service de l'agent connecté (matière, modalité, volume horaire). */
@Serializable
data class ServiceAgent(
    val id: String,
    @SerialName("matiere_libelle") val matiereLibelle: String = "",
    val modalite: String = "",
    val code: String? = null,
    @SerialName("heures_hebdo") val heuresHebdo: Double? = null,
    @SerialName("heures_annuelles") val heuresAnnuelles: Double? = null,
    val du: String? = null,
    val au: String? = null,
    val etat: String = "",
    val vacant: Boolean = false,
)

/** Alerte de cohérence : jamais bloquante. */
@Serializable
data class AlerteService(val code: String)

/** `GET /personnels/moi/services` : mes services, mes heures attribuées et dues. */
@Serializable
data class MesServices(
    val le: String,
    val services: List<ServiceAgent> = emptyList(),
    @SerialName("heures_attribuees") val heuresAttribuees: Double = 0.0,
    @SerialName("heures_dues") val heuresDues: Double? = null,
    val alertes: List<AlerteService> = emptyList(),
)

// ---------- Discipline : noter un fait (socle 13, lot D1) ----------
// Source : `ent-types/src/discipline_d1.rs`, `ent-db::discipline_d1` (`CategorieFait`, `Observation`).

/** Une catégorie de fait de l'établissement. Les drapeaux légaux (engagement, conseil) restent au serveur. */
@Serializable
data class CategorieFait(
    val id: String,
    @SerialName("code_scolia") val codeScolia: String,
    val libelle: String,
    val actif: Boolean = true,
    val ordre: Int = 0,
)

/** Corps de `POST /discipline/observations` : `sens` = `positive` ou `negative` ; `visible_famille` absent = réglage de l'établissement. */
@Serializable
data class ObservationBody(
    val eleves: List<String>,
    val sens: String,
    @SerialName("categorie_id") val categorieId: String? = null,
    val texte: String,
    @SerialName("visible_famille") val visibleFamille: Boolean? = null,
)

/** L'observation enregistrée pour un élève. */
@Serializable
data class ObservationFait(
    val id: String,
    @SerialName("eleve_id") val eleveId: String,
    val sens: String,
    @SerialName("categorie_id") val categorieId: String? = null,
    val texte: String,
    @SerialName("visible_famille") val visibleFamille: Boolean = false,
    val etat: String = "",
)
