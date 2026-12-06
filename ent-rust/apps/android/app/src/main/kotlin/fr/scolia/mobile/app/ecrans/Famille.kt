package fr.scolia.mobile.app.ecrans

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import fr.scolia.mobile.app.AppModele
import fr.scolia.mobile.app.ui.Chargeur
import fr.scolia.mobile.app.ui.DIALOGUE_SECURISE
import fr.scolia.mobile.app.ui.Ligne
import fr.scolia.mobile.app.ui.MessageErreur
import fr.scolia.mobile.app.ui.MiseAJour
import fr.scolia.mobile.app.ui.Titre
import fr.scolia.mobile.app.ui.dateFr
import fr.scolia.mobile.core.AVenir
import fr.scolia.mobile.core.EntreeGlossaire
import fr.scolia.mobile.core.ErreurApi
import fr.scolia.mobile.core.EtatConnexion
import fr.scolia.mobile.core.FamilleDiscipline
import fr.scolia.mobile.core.FamilleEvaluations
import fr.scolia.mobile.core.Lecture
import fr.scolia.mobile.core.MatiereReleve
import fr.scolia.mobile.core.PeriodeNotes
import fr.scolia.mobile.core.ProcedureFamille
import fr.scolia.mobile.core.Profil
import fr.scolia.mobile.core.ReleveV7
import fr.scolia.mobile.core.aVenir
import fr.scolia.mobile.core.deposerObservations
import fr.scolia.mobile.core.glossaire
import fr.scolia.mobile.core.ouvrirPieces
import fr.scolia.mobile.core.periodesNotes
import fr.scolia.mobile.core.proceduresFamille
import fr.scolia.mobile.core.releveExplique
import kotlinx.coroutines.launch
import java.time.LocalDate

// Relevé expliqué et discipline vus par la famille et l'élève (socles 21 V7 et 13 D3c). Données sensibles : lues à chaque
// ouverture auprès du serveur (jamais via le cache hors ligne), rien n'est calculé ici (moyennes, explications,
// statistiques, délais viennent du serveur). Un 403 se lit « information non disponible ».

private const val INDISPONIBLE = "Information non disponible."

private fun <T> direct(v: T): Lecture<T> = Lecture(v, false, System.currentTimeMillis())

private suspend fun <T> ouvertSinon(vide: T, lire: suspend () -> T): T = try {
    lire()
} catch (e: ErreurApi.Interdit) {
    vide
} catch (e: ErreurApi.Introuvable) {
    vide
}

// ---------- Relevé expliqué ----------

@Composable
fun EcranReleve(modele: AppModele, c: EtatConnexion.Connecte) {
    Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Titre("Relevé expliqué")
        when (c.espace.profil) {
            Profil.ELEVE -> c.me.eleveId?.let { ReleveEleve(modele, it) } ?: Text("Compte élève non lié.")
            Profil.FAMILLE -> AvecEnfants(modele) { e ->
                if (e.peutVoirNotes) ReleveEleve(modele, e.id) else Text("Votre compte n'a pas accès aux notes de cet enfant.")
            }
            else -> Text(INDISPONIBLE)
        }
    }
}

@Composable
private fun ReleveEleve(modele: AppModele, eleveId: String) {
    val client = modele.client!!
    var choisie by rememberSaveable(eleveId) { mutableStateOf<String?>(null) }
    Chargeur("periodes", modele::sessionPerdue, { direct(ouvertSinon<List<PeriodeNotes>>(emptyList()) { client.periodesNotes() }) }) { periodes, _ ->
        if (periodes.isEmpty()) {
            Text("Aucune période de notes pour le moment.")
        } else {
            val actuelle = periodes.firstOrNull { it.id == choisie }
                ?: FamilleEvaluations.periodeParDefaut(periodes, LocalDate.now().toString())!!
            if (periodes.size > 1) {
                LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(periodes, key = { it.id }) { p ->
                        FilterChip(
                            selected = p.id == actuelle.id,
                            onClick = { choisie = p.id },
                            label = { Text(p.libelle) },
                            modifier = Modifier.heightIn(min = 48.dp).testTag("periode-${p.id}"),
                        )
                    }
                }
            }
            Chargeur(eleveId + actuelle.id, modele::sessionPerdue, { direct(client.releveExplique(eleveId, actuelle.id)) }) { r, _ ->
                ContenuReleve(r)
            }
        }
    }
    HorizontalDivider(Modifier.padding(vertical = 8.dp))
    Titre("Ce qui vient")
    Chargeur("a-venir-$eleveId", modele::sessionPerdue, { direct(client.aVenir(eleveId)) }) { a, _ -> ContenuAVenir(a) }
    HorizontalDivider(Modifier.padding(vertical = 8.dp))
    Glossaire(modele)
}

@Composable
private fun ContenuReleve(r: ReleveV7) {
    if (r.provisoire) {
        Card(Modifier.fillMaxWidth()) {
            Text(
                r.mentionProvisoire ?: "Moyenne provisoire : elle peut encore changer jusqu'à l'arrêt des notes de la classe.",
                modifier = Modifier.padding(12.dp).testTag("releve-provisoire"),
            )
        }
    }
    Ligne("Moyenne générale", null, FamilleEvaluations.moyenne(r.moyenneGeneraleM))
    r.explicationGenerale.forEach { Text(it, style = MaterialTheme.typography.bodyMedium) }
    r.calendrier?.let { cal ->
        cal.dateArret?.let { Text("Arrêt des notes le ${dateFr(it)}.", style = MaterialTheme.typography.bodySmall) }
        cal.dateConseil?.let { Text("Conseil de classe le ${dateFr(it)}.", style = MaterialTheme.typography.bodySmall) }
    }
    if (r.matieres.isEmpty()) Text("Aucune note publiée pour cette période.")
    r.matieres.forEach { m -> CarteMatiere(m) }
    if (r.retirees.isNotEmpty()) {
        Titre("Résultats retirés pour vérification")
        r.retirees.forEach { Ligne(it.titre, "${it.matiereLibelle} · ${dateFr(it.dateEval)} · ${it.mention}") }
    }
}

@Composable
private fun CarteMatiere(m: MatiereReleve) {
    Card(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Ligne(m.matiereLibelle, if (m.horsMoyenneGenerale) "Ne compte pas dans la moyenne générale" else null, FamilleEvaluations.moyenne(m.moyenneM))
            m.explication.forEach { Text(it, style = MaterialTheme.typography.bodyMedium) }
            m.resultats.forEach { r ->
                HorizontalDivider()
                Ligne(r.titre, dateFr(r.dateEval), FamilleEvaluations.texteResultat(r))
                r.commentaire?.takeIf { it.isNotBlank() }?.let { Text(it, style = MaterialTheme.typography.bodyMedium) }
                // Des statistiques, jamais un classement : aucun rang n'existe dans les données.
                r.stats?.let { Text(FamilleEvaluations.phraseStats(it), style = MaterialTheme.typography.bodySmall) }
            }
        }
    }
}

@Composable
private fun ContenuAVenir(a: AVenir) {
    if (FamilleEvaluations.avenirVide(a)) Text("Rien d'annoncé pour les prochaines semaines.")
    if (a.evaluations.isNotEmpty()) {
        Text("Évaluations annoncées", style = MaterialTheme.typography.titleMedium)
        a.evaluations.forEach { Ligne(it.titre, "${it.matiereLibelle} · le ${dateFr(it.dateEval)}") }
    }
    if (a.rattrapages.isNotEmpty()) {
        Text("Rattrapages et évaluations de remplacement", style = MaterialTheme.typography.titleMedium)
        a.rattrapages.forEach { r ->
            val quand = buildString {
                append("le ${dateFr(r.prevuLe)}")
                r.heure?.let { append(" à ${FamilleEvaluations.heureCourte(it)}") }
                r.lieu?.takeIf { it.isNotBlank() }?.let { append(" · $it") }
            }
            Ligne("${FamilleEvaluations.libelleNatureRattrapage(r.nature)} : ${r.evaluationTitre}", "${r.matiereLibelle} · $quand")
            if (r.modalite.isNotBlank()) Text(r.modalite, style = MaterialTheme.typography.bodySmall)
            Text("À passer au plus tard le ${dateFr(r.echeance)}.", style = MaterialTheme.typography.bodySmall)
        }
    }
    if (a.dispenses.isNotEmpty()) {
        Text("Dispenses", style = MaterialTheme.typography.titleMedium)
        a.dispenses.forEach { d ->
            Ligne(d.libelle.ifBlank { d.matiereLibelle }, "${d.matiereLibelle} · du ${dateFr(d.du)}" + (d.au?.let { " au ${dateFr(it)}" } ?: ""))
        }
    }
}

@Composable
private fun Glossaire(modele: AppModele) {
    val client = modele.client!!
    var ouvert by rememberSaveable { mutableStateOf(false) }
    OutlinedButton(onClick = { ouvert = !ouvert }, modifier = Modifier.heightIn(min = 48.dp).testTag("glossaire-bouton")) {
        Text(if (ouvert) "Masquer le glossaire" else "Comprendre les abréviations")
    }
    if (ouvert) {
        Chargeur("glossaire", modele::sessionPerdue, { direct(ouvertSinon<List<EntreeGlossaire>>(emptyList()) { client.glossaire() }) }) { liste, _ ->
            liste.groupBy { it.categorie }.forEach { (cat, entrees) ->
                Text(FamilleEvaluations.libelleCategorieGlossaire(cat), style = MaterialTheme.typography.titleMedium)
                entrees.forEach { e ->
                    Ligne(e.terme + (e.abreviation.takeIf { it.isNotBlank() }?.let { " ($it)" } ?: ""), e.definition)
                }
            }
        }
    }
}

// ---------- Discipline : procédures vues par la famille ----------

@Composable
fun EcranDiscipline(modele: AppModele, c: EtatConnexion.Connecte) {
    Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Titre("Discipline")
        when (c.espace.profil) {
            Profil.ELEVE -> c.me.eleveId?.let { ProceduresEleve(modele, it) } ?: Text("Compte élève non lié.")
            Profil.FAMILLE -> AvecEnfants(modele) { e -> ProceduresEleve(modele, e.id) }
            else -> Text(INDISPONIBLE)
        }
    }
}

@Composable
private fun ProceduresEleve(modele: AppModele, eleveId: String) {
    val client = modele.client!!
    var version by remember(eleveId) { mutableIntStateOf(0) }
    Chargeur(eleveId + version, modele::sessionPerdue, { direct(ouvertSinon<List<ProcedureFamille>>(emptyList()) { client.proceduresFamille(eleveId) }) }) { liste, _ ->
        if (liste.isEmpty()) Text("Aucune procédure disciplinaire ne vous concerne.")
        liste.forEach { p -> CarteProcedure(modele, p) { version++ } }
    }
}

@Composable
private fun CarteProcedure(modele: AppModele, p: ProcedureFamille, recharger: () -> Unit) {
    val client = modele.client!!
    val portee = rememberCoroutineScope()
    var envoi by remember(p.id) { mutableStateOf(false) }
    var erreur by remember(p.id) { mutableStateOf<String?>(null) }
    var depot by remember(p.id) { mutableStateOf(false) }
    Card(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text("Procédure ${p.numero}", style = MaterialTheme.typography.titleMedium)
            Text(FamilleDiscipline.libelleEtat(p.etat), style = MaterialTheme.typography.bodyLarge)
            p.faitsReproches?.takeIf { it.isNotBlank() }?.let { Text("Ce qui est reproché : $it") }
            p.notificationEffectiveLe?.let { Text("Information notifiée le ${dateFr(it)}.", style = MaterialTheme.typography.bodyMedium) }
            p.finDelaiDefense?.let { Text("Vous pouvez présenter votre défense jusqu'au ${dateFr(it)}.", style = MaterialTheme.typography.bodyMedium) }
            p.decisionPossibleLe?.let { Text("Une décision peut être prise à partir du ${dateFr(it)}.", style = MaterialTheme.typography.bodyMedium) }
            p.sanction?.let { s ->
                Text("Décision du ${dateFr(s.decisionLe)} : ${s.libelle}", style = MaterialTheme.typography.titleSmall)
                s.recoursJusquAu?.let { Text("Recours possible jusqu'au ${dateFr(it)}.") }
            }
            if (p.pieces.isNotEmpty()) {
                HorizontalDivider()
                Text("Pièces qui vous sont adressées", style = MaterialTheme.typography.titleSmall)
                p.pieces.forEach { x ->
                    Ligne(x.titre, "Émise le ${dateFr(x.emiseLe)} · ${FamilleDiscipline.libelleRemise(x.etat)}")
                    if (x.contenu.isNotBlank()) Text(x.contenu)
                    if (x.vosDroits.isNotBlank()) Text(x.vosDroits, style = MaterialTheme.typography.bodySmall)
                }
                if (FamilleDiscipline.piecesAOuvrir(p)) {
                    Text("L'ouverture est confirmée par la clé d'accès de cette session : c'est elle qui date la remise.", style = MaterialTheme.typography.bodySmall)
                    Button(
                        enabled = !envoi,
                        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("pieces-ouvrir-${p.id}"),
                        onClick = {
                            envoi = true
                            erreur = null
                            portee.launch {
                                try {
                                    client.ouvrirPieces(p.id)
                                    recharger()
                                } catch (e: ErreurApi.NonAuthentifie) {
                                    modele.sessionPerdue()
                                } catch (e: ErreurApi.AppliTropAncienne) {
                                    MiseAJour.exiger(e.message)
                                } catch (e: kotlinx.coroutines.CancellationException) {
                                    throw e
                                } catch (e: Exception) {
                                    erreur = e.message ?: "Les pièces n'ont pas pu être ouvertes."
                                } finally {
                                    envoi = false
                                }
                            }
                        },
                    ) { Text("Ouvrir mes pièces") }
                }
            }
            if (p.mesObservations.isNotEmpty()) {
                HorizontalDivider()
                Text("Ce que vous avez déposé", style = MaterialTheme.typography.titleSmall)
                p.mesObservations.forEach { o ->
                    Ligne(FamilleDiscipline.libelleDepot(o.nature), "Le ${dateFr(o.creeLe)}")
                    o.texte?.takeIf { it.isNotBlank() }?.let { Text(it) }
                }
            }
            MessageErreur(erreur)
            if (p.peutDeposer) {
                OutlinedButton(
                    onClick = { depot = true },
                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("observations-${p.id}"),
                ) { Text("Présenter mes observations") }
            }
        }
    }
    if (depot) {
        DialogueObservations(modele, p, fermer = { depot = false }, depose = {
            depot = false
            recharger()
        })
    }
}

@Composable
private fun DialogueObservations(modele: AppModele, p: ProcedureFamille, fermer: () -> Unit, depose: () -> Unit) {
    val client = modele.client!!
    val portee = rememberCoroutineScope()
    var nature by remember { mutableStateOf("") }
    var texte by remember { mutableStateOf("") }
    var tente by remember { mutableStateOf(false) }
    var envoi by remember { mutableStateOf(false) }
    var erreur by remember { mutableStateOf<String?>(null) }
    val erreurSaisie = FamilleDiscipline.erreurObservations(nature, texte)
    AlertDialog(
        properties = DIALOGUE_SECURISE,
        onDismissRequest = { if (!envoi) fermer() },
        title = { Text("Présenter mes observations") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Votre message est versé au dossier : il ne pourra pas être modifié.")
                FamilleDiscipline.DEPOTS.forEach { (code, libelle) ->
                    FilterChip(
                        selected = nature == code,
                        onClick = { nature = code },
                        label = { Text(libelle) },
                        modifier = Modifier.heightIn(min = 48.dp).testTag("depot-$code"),
                    )
                }
                OutlinedTextField(
                    texte, { texte = it.take(FamilleDiscipline.TEXTE_MAX + 20) },
                    label = { Text("Votre message") },
                    isError = tente && erreurSaisie != null,
                    supportingText = { Text(erreurSaisie.takeIf { tente } ?: "") },
                    minLines = 4,
                    modifier = Modifier.fillMaxWidth().testTag("depot-texte"),
                )
                MessageErreur(erreur)
            }
        },
        confirmButton = {
            TextButton(
                enabled = !envoi,
                modifier = Modifier.testTag("depot-envoyer"),
                onClick = {
                    tente = true
                    if (erreurSaisie == null) {
                        val corps = FamilleDiscipline.corpsObservations(nature, texte)
                        envoi = true
                        erreur = null
                        portee.launch {
                            try {
                                modele.cles.executer(FamilleDiscipline.intention(p.id, corps)) { k ->
                                    client.deposerObservations(p.id, corps, k)
                                }
                                depose()
                            } catch (e: ErreurApi.NonAuthentifie) {
                                modele.sessionPerdue()
                            } catch (e: ErreurApi.AppliTropAncienne) {
                                MiseAJour.exiger(e.message)
                            } catch (e: kotlinx.coroutines.CancellationException) {
                                throw e
                            } catch (e: ErreurApi.HorsLigne) {
                                erreur = FamilleDiscipline.MESSAGE_COUPURE
                            } catch (e: Exception) {
                                // Refus du serveur (délai de défense échu, droit retiré…) : texte conservé pour correction.
                                erreur = e.message ?: "Votre message n'est pas parti."
                            } finally {
                                envoi = false
                            }
                        }
                    }
                },
            ) { Text("Envoyer") }
        },
        dismissButton = { TextButton(enabled = !envoi, onClick = fermer) { Text("Annuler") } },
    )
}
