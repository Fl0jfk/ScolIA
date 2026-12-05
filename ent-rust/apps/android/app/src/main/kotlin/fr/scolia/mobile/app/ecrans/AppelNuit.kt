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
import fr.scolia.mobile.core.AppelNuit
import fr.scolia.mobile.core.ErreurApi
import fr.scolia.mobile.core.InternatNuit
import fr.scolia.mobile.core.Lecture
import fr.scolia.mobile.core.LigneAppelNuit
import fr.scolia.mobile.core.OuvertureAppelBody
import fr.scolia.mobile.core.VueAppelNuit
import fr.scolia.mobile.core.appelsNuit
import fr.scolia.mobile.core.cloturerAppelNuit
import fr.scolia.mobile.core.ouvrirAppelNuit
import fr.scolia.mobile.core.pointerNuit
import fr.scolia.mobile.core.vueAppelNuit
import kotlinx.coroutines.launch
import java.util.Calendar

// Appel de nuit du surveillant (socle 41, I6). Le serveur fige la liste, juge le droit et le périmètre, détecte les
// conflits entre surveillants. Rien n'est gardé hors ligne. Validation, corrections d'un appel clos, « tous présents »
// d'une chambre, nuits exceptionnelles et cas : sur le web.

private fun <T> directNuit(v: T): Lecture<T> = Lecture(v, false, System.currentTimeMillis())

private suspend fun ecrireNuit(modele: AppModele, action: suspend () -> Unit): String? =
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
        e.message ?: "L'opération n'a pas abouti. Réessayez."
    }

private fun nuitMaintenant(): String {
    val c = Calendar.getInstance()
    return InternatNuit.nuitEnCours(c.get(Calendar.YEAR), c.get(Calendar.MONTH) + 1, c.get(Calendar.DAY_OF_MONTH), c.get(Calendar.HOUR_OF_DAY))
}

@Composable
fun EcranAppelNuit(modele: AppModele) {
    var ouvert by remember { mutableStateOf<String?>(null) }
    val id = ouvert
    if (id == null) ListeAppels(modele) { ouvert = it } else VueAppel(modele, id) { ouvert = null }
}

@Composable
private fun ListeAppels(modele: AppModele, ouvrir: (String) -> Unit) {
    val client = modele.client!!
    val nuit = remember { nuitMaintenant() }
    var version by remember { mutableIntStateOf(0) }
    var message by remember { mutableStateOf<String?>(null) }
    var envoi by remember { mutableStateOf(false) }
    val portee = rememberCoroutineScope()
    Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Titre("Appel de nuit · $nuit")
        message?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        Chargeur("appels-nuit-$nuit-$version", modele::sessionPerdue, {
            directNuit(try { client.appelsNuit(nuit) } catch (e: ErreurApi.Interdit) { emptyList<AppelNuit>() })
        }) { appels, _ ->
            if (appels.isEmpty()) Text("Aucun appel ouvert pour cette nuit.")
            appels.forEach { a ->
                Ligne(
                    InternatNuit.libelleType(a.typeAppel) + if (a.complement > 0) " (complémentaire)" else "",
                    "${a.nbAttendus} attendus" + (a.nbEcarts?.let { " · $it écart${if (it > 1) "s" else ""}" } ?: ""),
                    InternatNuit.libelleEtat(a.etat),
                )
                OutlinedButton(
                    onClick = { ouvrir(a.id) },
                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("appel-${a.id}"),
                ) { Text(if (InternatNuit.peutPointer(a)) "Pointer" else "Consulter") }
                HorizontalDivider()
            }
        }
        Titre("Ouvrir un appel")
        listOf("soir", "extinction", "ronde", "matin").forEach { t ->
            Button(
                enabled = !envoi,
                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("ouvre-$t"),
                onClick = {
                    envoi = true
                    portee.launch {
                        var cree: String? = null
                        val corps = OuvertureAppelBody(nuit = nuit, typeAppel = t)
                        val retour = ecrireNuit(modele) {
                            cree = modele.cles.executer(InternatNuit.intentionOuverture(corps)) { k -> modele.client!!.ouvrirAppelNuit(corps, k) }.appel.id
                        }
                        envoi = false
                        message = retour
                        if (retour == null) cree?.let(ouvrir) else version++
                    }
                },
            ) { Text(InternatNuit.libelleType(t)) }
        }
    }
}

@Composable
private fun VueAppel(modele: AppModele, id: String, retour: () -> Unit) {
    val client = modele.client!!
    var version by remember { mutableIntStateOf(0) }
    var message by remember { mutableStateOf<String?>(null) }
    var clore by remember { mutableStateOf(false) }
    var envoi by remember { mutableStateOf(false) }
    val portee = rememberCoroutineScope()
    Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedButton(onClick = retour, modifier = Modifier.heightIn(min = 48.dp)) { Text("Retour aux appels") }
        message?.let { Text(it, color = MaterialTheme.colorScheme.error) }
        Chargeur("appel-nuit-$id-$version", modele::sessionPerdue, {
            directNuit<VueAppelNuit?>(try { client.vueAppelNuit(id) } catch (e: ErreurApi.Interdit) { null } catch (e: ErreurApi.Introuvable) { null })
        }) { v, _ ->
            if (v == null) {
                Text("Appel non disponible.")
            } else {
                Titre("${InternatNuit.libelleType(v.appel.typeAppel)} · ${InternatNuit.libelleEtat(v.appel.etat)}")
                Text(InternatNuit.progression(v))
                if (v.appel.aPosteriori) Text("Appel saisi après la nuit.", style = MaterialTheme.typography.bodySmall)
                val surveiller = InternatNuit.aSurveiller(v)
                if (surveiller.isNotEmpty()) {
                    Text(
                        "À relire : ${surveiller.joinToString(", ") { InternatNuit.nomAffiche(it) }}",
                        color = MaterialTheme.colorScheme.error,
                    )
                }
                val peut = InternatNuit.peutPointer(v.appel)
                InternatNuit.ordonner(v.lignes).forEach { l ->
                    LigneEleve(modele, v.appel.id, l, peut, envoi) { m -> message = m; version++ }
                }
                if (InternatNuit.peutCloturer(v.appel)) {
                    Button(
                        enabled = !envoi,
                        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("cloture-$id"),
                        onClick = { clore = true },
                    ) { Text("Clore l'appel") }
                } else {
                    Text("Pour corriger un appel clos ou validé, utilisez l'ENT sur le web (un motif est obligatoire).", style = MaterialTheme.typography.bodySmall)
                }
                if (clore) {
                    AlertDialog(
                        properties = DIALOGUE_SECURISE,
                        onDismissRequest = { if (!envoi) clore = false },
                        title = { Text("Clore l'appel ?") },
                        text = { Text("${v.lignes.size - v.nbPointes} élève(s) non pointé(s) seront signalés comme écarts.") },
                        confirmButton = {
                            TextButton(enabled = !envoi, onClick = {
                                envoi = true
                                portee.launch {
                                    var dit: String? = null
                                    val erreur = ecrireNuit(modele) {
                                        dit = InternatNuit.messageCloture(modele.cles.executer(InternatNuit.intentionCloture(id)) { k -> modele.client!!.cloturerAppelNuit(id, k) })
                                    }
                                    envoi = false
                                    clore = false
                                    message = erreur ?: dit
                                    version++
                                }
                            }) { Text("Clore") }
                        },
                        dismissButton = { TextButton(enabled = !envoi, onClick = { clore = false }) { Text("Annuler") } },
                    )
                }
            }
        }
    }
}

@Composable
private fun LigneEleve(modele: AppModele, appelId: String, l: LigneAppelNuit, peut: Boolean, occupe: Boolean, termine: (String?) -> Unit) {
    var envoi by remember(l.eleveId) { mutableStateOf(false) }
    val portee = rememberCoroutineScope()
    val suite = buildString {
        InternatNuit.placeAffichee(l)?.let { append(it) }
        if (l.statut == "ajoute") append(if (isEmpty()) "Nuit exceptionnelle" else " · nuit exceptionnelle")
        if (l.statut == "retire") append(if (isEmpty()) "Retiré de l'attendu" else " · retiré de l'attendu")
        if (l.conflit) append(" · pointages contradictoires")
        if (l.renvoiInfirmerie) append(" · infirmerie")
    }.ifEmpty { null }
    Ligne(InternatNuit.nomAffiche(l), suite, InternatNuit.libelleMarque(l.marque))
    if (peut) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            listOf("present", "absent").forEach { m ->
                val agir = {
                    envoi = true
                    portee.launch {
                        val retour = ecrireNuit(modele) {
                            modele.cles.executer(InternatNuit.intentionPointage(appelId, l.eleveId, m)) { k -> modele.client!!.pointerNuit(appelId, l.eleveId, m, k) }
                        }
                        envoi = false
                        termine(retour)
                    }
                    Unit
                }
                val modif = Modifier.weight(1f).heightIn(min = 48.dp).testTag("pointe-${l.eleveId}-$m")
                if (m == "present") Button(enabled = !envoi && !occupe, onClick = { agir() }, modifier = modif) { Text(InternatNuit.libelleMarque(m)) }
                else OutlinedButton(enabled = !envoi && !occupe, onClick = { agir() }, modifier = modif) { Text(InternatNuit.libelleMarque(m)) }
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            listOf("activite", "infirmerie", "parti", "retard").forEach { m ->
                TextButton(
                    enabled = !envoi && !occupe,
                    modifier = Modifier.weight(1f).heightIn(min = 48.dp).testTag("pointe-${l.eleveId}-$m"),
                    onClick = {
                        envoi = true
                        portee.launch {
                            val retour = ecrireNuit(modele) {
                                modele.cles.executer(InternatNuit.intentionPointage(appelId, l.eleveId, m)) { k -> modele.client!!.pointerNuit(appelId, l.eleveId, m, k) }
                            }
                            envoi = false
                            termine(retour)
                        }
                    },
                ) { Text(InternatNuit.libelleMarque(m).substringAfter("À l'").substringAfter("En ").replaceFirstChar { it.uppercase() }) }
            }
        }
    }
    HorizontalDivider()
}
