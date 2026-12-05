package fr.scolia.mobile.app.ecrans

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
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
import fr.scolia.mobile.core.ActiviteRepas
import fr.scolia.mobile.core.DispenseRepas
import fr.scolia.mobile.core.ErreurApi
import fr.scolia.mobile.core.EtatConnexion
import fr.scolia.mobile.core.Lecture
import fr.scolia.mobile.core.LigneDroitRepas
import fr.scolia.mobile.core.Profil
import fr.scolia.mobile.core.Restauration
import fr.scolia.mobile.core.activitesRepas
import fr.scolia.mobile.core.annulerDispenseRepas
import fr.scolia.mobile.core.dispensesRepas
import fr.scolia.mobile.core.droitsRepas
import fr.scolia.mobile.core.menusCantine
import fr.scolia.mobile.core.poserDispenseRepas
import kotlinx.coroutines.launch
import java.time.LocalDate
import java.time.ZoneId

// Restauration (socle 40) : menus publiés de la semaine, puis droit au repas de l'élève ou de l'enfant (R1) et dispenses
// (R0). Le serveur décide de tout : heure limite, horizon, droit. Aucun allergène n'est exposé aux familles par l'API :
// rien n'est affiché ni deviné. Le droit et les dispenses ne passent pas par le cache hors ligne.

private fun aujourdhui(): LocalDate = LocalDate.now(ZoneId.of("Europe/Paris"))

private fun <T> directRepas(v: T): Lecture<T> = Lecture(v, false, System.currentTimeMillis())

@Composable
fun EcranRepas(modele: AppModele, c: EtatConnexion.Connecte) {
    var lundi by remember { mutableStateOf(Restauration.lundi(aujourdhui())) }
    Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { lundi = lundi.minusWeeks(1) }, modifier = Modifier.heightIn(min = 48.dp).testTag("semaine-precedente")) { Text("Semaine précédente") }
            OutlinedButton(onClick = { lundi = lundi.plusWeeks(1) }, modifier = Modifier.heightIn(min = 48.dp).testTag("semaine-suivante")) { Text("Semaine suivante") }
        }
        MenusDeLaSemaine(modele, lundi)
        Titre("Mon droit au repas")
        when (c.espace.profil) {
            Profil.ELEVE -> c.me.eleveId?.let { DroitDe(modele, it, lundi) } ?: Text("Compte élève non lié.")
            Profil.FAMILLE -> AvecEnfants(modele) { e -> DroitDe(modele, e.id, lundi) }
            else -> Text("Information non disponible.")
        }
    }
}

@Composable
private fun MenusDeLaSemaine(modele: AppModele, lundi: LocalDate) {
    val client = modele.client!!
    val vendredi = lundi.plusDays(4)
    Chargeur("menus-$lundi", modele::sessionPerdue, {
        directRepas(try { client.menusCantine(lundi.toString(), vendredi.toString()) } catch (e: ErreurApi.Interdit) { emptyList() })
    }) { menus, _ ->
        Titre("Menus du ${Restauration.libelleJour(lundi)} au ${Restauration.libelleJour(vendredi)}")
        Restauration.joursOuvres(lundi).forEach { j ->
            val m = Restauration.menuDuJour(menus, j)
            if (m == null) {
                Ligne(Restauration.libelleJour(j), "Menu non publié")
            } else {
                Ligne(Restauration.libelleJour(j), Restauration.lignes(m).joinToString(" · ") { it.second }.ifBlank { "Menu non publié" })
                if (m.notes.isNotBlank()) Text(m.notes, style = MaterialTheme.typography.bodySmall)
            }
            HorizontalDivider()
        }
    }
}

private data class DonneesDroit(val droits: List<LigneDroitRepas>, val dispenses: List<DispenseRepas>, val activites: List<ActiviteRepas>)

@Composable
private fun DroitDe(modele: AppModele, eleveId: String, lundi: LocalDate) {
    val client = modele.client!!
    var version by remember { mutableIntStateOf(0) }
    var message by remember { mutableStateOf<String?>(null) }
    Chargeur("droit-$eleveId-$lundi-$version", modele::sessionPerdue, {
        directRepas(
            try {
                DonneesDroit(
                    client.droitsRepas(eleveId, lundi.toString(), lundi.plusDays(4).toString()),
                    client.dispensesRepas(eleveId),
                    client.activitesRepas(),
                )
            } catch (e: ErreurApi.Interdit) {
                DonneesDroit(emptyList(), emptyList(), emptyList())
            },
        )
    }) { d, _ ->
        message?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        if (d.droits.isEmpty()) Text("Aucun droit au repas à afficher pour cette semaine.")
        d.droits.forEach { l ->
            val activite = d.activites.firstOrNull { it.id == l.activiteId }?.libelle ?: "Repas"
            val dispense = Restauration.dispenseDuJour(d.dispenses, l.activiteId, l.jour)
            val jour = LocalDate.parse(l.jour.take(10))
            Ligne("${Restauration.libelleJour(jour)} · $activite", l.explication.ifBlank { Restauration.libelleStatut(l.statut) }, Restauration.libelleStatut(l.statut))
            if (dispense != null) {
                Text("Dispense posée : ${Restauration.libelleCause(dispense.cause)}", style = MaterialTheme.typography.bodySmall)
                AnnulerDispense(modele, eleveId, dispense) { message = it; version++ }
            } else if (l.statut == "du" && jour >= aujourdhui()) {
                PoserDispense(modele, eleveId, l, activite) { message = it; version++ }
            }
            HorizontalDivider()
        }
        Text("L'heure limite et les règles sont celles de l'établissement : le serveur confirme chaque demande.", style = MaterialTheme.typography.bodySmall)
    }
}

private fun libelleErreur(e: Exception): String = e.message ?: "L'opération n'a pas abouti. Réessayez."

@Composable
private fun PoserDispense(modele: AppModele, eleveId: String, l: LigneDroitRepas, activite: String, termine: (String?) -> Unit) {
    var dialogue by remember(l.jour, l.activiteId) { mutableStateOf(false) }
    var cause by remember(l.jour, l.activiteId) { mutableStateOf<String?>(null) }
    var envoi by remember(l.jour, l.activiteId) { mutableStateOf(false) }
    val portee = rememberCoroutineScope()
    OutlinedButton(onClick = { dialogue = true }, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("dispense-${l.jour}-${l.activiteId}")) { Text("Ne mangera pas") }
    if (dialogue) {
        AlertDialog(
            properties = DIALOGUE_SECURISE,
            onDismissRequest = { if (!envoi) dialogue = false },
            title = { Text("Dispense du ${Restauration.libelleJour(LocalDate.parse(l.jour.take(10)))}") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(activite)
                    Restauration.CAUSES_FAMILLE.forEach { c ->
                        val modif = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("cause-$c")
                        if (c == cause) Button(onClick = {}, modifier = modif) { Text(Restauration.libelleCause(c)) }
                        else OutlinedButton(onClick = { cause = c }, modifier = modif) { Text(Restauration.libelleCause(c)) }
                    }
                    Text("Aucun texte libre : la cause est choisie dans la liste.", style = MaterialTheme.typography.bodySmall)
                }
            },
            confirmButton = {
                TextButton(
                    enabled = cause != null && !envoi,
                    onClick = {
                        val c = cause ?: return@TextButton
                        envoi = true
                        portee.launch {
                            val corps = Restauration.corpsDispense(l.activiteId, l.jour, c)
                            var retour: String? = null
                            try {
                                modele.cles.executer(Restauration.intentionDispense(eleveId, corps)) { k -> modele.client!!.poserDispenseRepas(eleveId, corps, k) }
                            } catch (e: ErreurApi.NonAuthentifie) {
                                modele.sessionPerdue()
                            } catch (e: ErreurApi.AppliTropAncienne) {
                                MiseAJour.exiger(e.message)
                            } catch (e: kotlinx.coroutines.CancellationException) {
                                throw e
                            } catch (e: Exception) {
                                retour = libelleErreur(e)
                            }
                            envoi = false
                            dialogue = false
                            termine(retour)
                        }
                    },
                ) { Text("Confirmer") }
            },
            dismissButton = { TextButton(enabled = !envoi, onClick = { dialogue = false }) { Text("Annuler") } },
        )
    }
}

@Composable
private fun AnnulerDispense(modele: AppModele, eleveId: String, d: DispenseRepas, termine: (String?) -> Unit) {
    var envoi by remember(d.id) { mutableStateOf(false) }
    val portee = rememberCoroutineScope()
    OutlinedButton(
        enabled = !envoi,
        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("annule-${d.id}"),
        onClick = {
            envoi = true
            portee.launch {
                var retour: String? = null
                try {
                    modele.cles.executer(Restauration.intentionAnnulation(eleveId, d.id)) { k -> modele.client!!.annulerDispenseRepas(eleveId, d.id, k) }
                } catch (e: ErreurApi.NonAuthentifie) {
                    modele.sessionPerdue()
                } catch (e: ErreurApi.AppliTropAncienne) {
                    MiseAJour.exiger(e.message)
                } catch (e: kotlinx.coroutines.CancellationException) {
                    throw e
                } catch (e: Exception) {
                    retour = libelleErreur(e)
                }
                envoi = false
                termine(retour)
            }
        },
    ) { Text("Annuler la dispense") }
}
