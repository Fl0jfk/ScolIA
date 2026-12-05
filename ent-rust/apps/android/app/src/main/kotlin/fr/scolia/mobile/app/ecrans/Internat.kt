package fr.scolia.mobile.app.ecrans

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import fr.scolia.mobile.app.AppModele
import fr.scolia.mobile.app.ui.Chargeur
import fr.scolia.mobile.app.ui.DIALOGUE_SECURISE
import fr.scolia.mobile.app.ui.Ligne
import fr.scolia.mobile.app.ui.MiseAJour
import fr.scolia.mobile.app.ui.Titre
import fr.scolia.mobile.core.CreneauInstallation
import fr.scolia.mobile.core.ErreurApi
import fr.scolia.mobile.core.EtatConnexion
import fr.scolia.mobile.core.InstallationFamille
import fr.scolia.mobile.core.Internat
import fr.scolia.mobile.core.Lecture
import fr.scolia.mobile.core.PlanningInternat
import fr.scolia.mobile.core.Profil
import fr.scolia.mobile.core.SortieDeGroupe
import fr.scolia.mobile.core.annulerReservationInstallation
import fr.scolia.mobile.core.installationFamille
import fr.scolia.mobile.core.planningInternat
import fr.scolia.mobile.core.repondreSortieGroupe
import fr.scolia.mobile.core.reserverInstallation
import kotlinx.coroutines.launch

// Internat, côté famille et élève (socle 41). L'élève ou la famille ne voit que SON enfant ; le serveur décide de tout
// (fenêtre de réservation, places, droit de répondre à une sortie). Rien n'est gardé hors ligne. Un 403 ou un 404 se lit
// « aucune information d'internat », sans révéler d'existence. Vœux, liaison de nuit et accords hors ligne : web.

private fun <T> directInternat(v: T): Lecture<T> = Lecture(v, false, System.currentTimeMillis())

private fun libelleErreur(e: Exception): String = e.message ?: "L'opération n'a pas abouti. Réessayez."

/** Exécute une écriture : session perdue, appli trop ancienne, sinon le message du serveur (`null` : réussi). */
private suspend fun ecrireInternat(modele: AppModele, action: suspend () -> Unit): String? =
    try {
        action()
        null
    } catch (e: ErreurApi.NonAuthentifie) {
        modele.sessionPerdue()
        null
    } catch (e: ErreurApi.AppliTropAncienne) {
        MiseAJour.exiger(e.message)
        null
    } catch (e: kotlinx.coroutines.CancellationException) {
        throw e
    } catch (e: Exception) {
        libelleErreur(e)
    }

@Composable
fun EcranInternat(modele: AppModele, c: EtatConnexion.Connecte) {
    Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        when (c.espace.profil) {
            Profil.ELEVE -> c.me.eleveId?.let { PlanningDe(modele, it) } ?: Text("Compte élève non lié.")
            Profil.FAMILLE -> {
                Installation(modele)
                AvecEnfants(modele) { e -> PlanningDe(modele, e.id) }
            }
            else -> Text("Information non disponible.")
        }
    }
}

// ---------- Installation de la rentrée (famille) ----------

@Composable
private fun Installation(modele: AppModele) {
    val client = modele.client!!
    var version by remember { mutableIntStateOf(0) }
    var message by remember { mutableStateOf<String?>(null) }
    Chargeur("installation-$version", modele::sessionPerdue, {
        directInternat(try { client.installationFamille() } catch (e: ErreurApi.Interdit) { emptyList() } catch (e: ErreurApi.Introuvable) { emptyList() })
    }) { liste, _ ->
        if (liste.isNotEmpty()) Titre("Installation de la rentrée")
        message?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        liste.forEach { i -> InstallationDe(modele, i) { message = it; version++ } }
    }
}

@Composable
private fun InstallationDe(modele: AppModele, i: InstallationFamille, termine: (String?) -> Unit) {
    val reservation = Internat.reservationEnVigueur(i)
    var choix by remember(i.eleveId) { mutableStateOf<CreneauInstallation?>(null) }
    var envoi by remember(i.eleveId) { mutableStateOf(false) }
    val portee = rememberCoroutineScope()
    Ligne("${i.prenom} · ${i.creneaux.titre}", i.creneaux.lieu)
    if (reservation != null) {
        Ligne("Créneau réservé", "${Internat.libelleCreneau(CreneauInstallation(reservation.jour, reservation.debut, reservation.fin))}")
        OutlinedButton(
            enabled = !envoi,
            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("annule-reservation-${reservation.id}"),
            onClick = {
                envoi = true
                portee.launch {
                    val retour = ecrireInternat(modele) {
                        modele.cles.executer(Internat.intentionAnnulation(reservation.id)) { k -> modele.client!!.annulerReservationInstallation(reservation.id, k) }
                    }
                    envoi = false
                    termine(retour)
                }
            },
        ) { Text("Annuler la réservation") }
    }
    if (!Internat.peutReserver(i)) {
        Text("La réservation est ouverte du ${i.creneaux.ouverteDu} au ${i.creneaux.ouverteAu}.", style = MaterialTheme.typography.bodySmall)
    } else {
        val libres = Internat.creneauxLibres(i.creneaux)
        if (libres.isEmpty()) Text("Aucun créneau libre.")
        libres.forEach { cr ->
            OutlinedButton(
                onClick = { choix = cr },
                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("creneau-${cr.jour}-${cr.debut}"),
            ) { Text("${Internat.libelleCreneau(cr)} (${cr.restantes} place${if (cr.restantes > 1) "s" else ""})") }
        }
    }
    choix?.let { cr ->
        AlertDialog(
            properties = DIALOGUE_SECURISE,
            onDismissRequest = { if (!envoi) choix = null },
            title = { Text(if (reservation == null) "Réserver ce créneau ?" else "Déplacer la réservation ?") },
            text = { Text("${i.prenom} : ${Internat.libelleCreneau(cr)}.") },
            confirmButton = {
                TextButton(enabled = !envoi, onClick = {
                    envoi = true
                    portee.launch {
                        val corps = Internat.corpsReservation(i, cr)
                        val retour = ecrireInternat(modele) {
                            modele.cles.executer(Internat.intentionReservation(corps)) { k -> modele.client!!.reserverInstallation(corps, k) }
                        }
                        envoi = false
                        choix = null
                        termine(retour)
                    }
                }) { Text("Confirmer") }
            },
            dismissButton = { TextButton(enabled = !envoi, onClick = { choix = null }) { Text("Annuler") } },
        )
    }
    HorizontalDivider()
}

// ---------- Planning de l'enfant ----------

@Composable
private fun PlanningDe(modele: AppModele, eleveId: String) {
    val client = modele.client!!
    var version by remember { mutableIntStateOf(0) }
    var message by remember { mutableStateOf<String?>(null) }
    Chargeur("planning-$eleveId-$version", modele::sessionPerdue, {
        directInternat<PlanningInternat?>(try { client.planningInternat(eleveId) } catch (e: ErreurApi.Interdit) { null } catch (e: ErreurApi.Introuvable) { null })
    }) { p, _ ->
        Titre("Études, activités et sorties")
        message?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        if (p == null || Internat.vide(p)) {
            Text("Aucune information d'internat à afficher.")
        } else {
            p.etudesEtActivites.forEach { t ->
                Ligne("${Internat.libelleNature(t.nature)} · ${t.libelle}", t.lieu, "${Internat.jourHeure(t.debut)}")
            }
            if (p.etudesEtActivites.isNotEmpty() && p.sortiesGroupe.isNotEmpty()) HorizontalDivider()
            p.sortiesGroupe.forEach { s -> SortieLigne(modele, s) { message = it; version++ } }
        }
    }
}

@Composable
private fun SortieLigne(modele: AppModele, s: SortieDeGroupe, termine: (String?) -> Unit) {
    var envoi by remember(s.sortieId, s.eleveId) { mutableStateOf(false) }
    val portee = rememberCoroutineScope()
    Ligne("${s.titre} · ${s.lieu}", "${Internat.jourHeure(s.debut)} → ${Internat.jourHeure(s.fin)}", Internat.libelleEtatSortie(s.etat))
    if (s.etat == "en_attente" && s.peutRepondre) {
        listOf(true to "J'autorise", false to "Je refuse").forEach { (accord, texte) ->
            val modif = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("sortie-${s.sortieId}-$accord")
            val agir = {
                envoi = true
                portee.launch {
                    val retour = ecrireInternat(modele) {
                        modele.cles.executer(Internat.intentionReponse(s.sortieId, s.eleveId, accord)) { k -> modele.client!!.repondreSortieGroupe(s.sortieId, s.eleveId, accord, k) }
                    }
                    envoi = false
                    termine(retour)
                }
                Unit
            }
            if (accord) Button(enabled = !envoi, onClick = { agir() }, modifier = modif) { Text(texte) }
            else OutlinedButton(enabled = !envoi, onClick = { agir() }, modifier = modif) { Text(texte) }
        }
    }
    HorizontalDivider()
}
