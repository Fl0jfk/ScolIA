package fr.scolia.mobile.app.ecrans

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import fr.scolia.mobile.app.AppModele
import fr.scolia.mobile.app.ui.Chargeur
import fr.scolia.mobile.app.ui.DIALOGUE_SECURISE
import fr.scolia.mobile.app.ui.Ligne
import fr.scolia.mobile.app.ui.MessageErreur
import fr.scolia.mobile.app.ui.Titre
import fr.scolia.mobile.app.ui.dateFr
import fr.scolia.mobile.core.AppareilMobile
import fr.scolia.mobile.core.ErreurApi
import fr.scolia.mobile.core.Lecture
import fr.scolia.mobile.core.appareilPerdu
import fr.scolia.mobile.core.mesAppareils
import fr.scolia.mobile.core.revoquerAppareil
import kotlinx.coroutines.launch

/**
 * « Mes appareils » dans « Mon compte » (socle 11, MB4) : les appareils associés au compte, avec l'état de chacun, et deux
 * gestes ★ confirmés : révoquer un appareil, ou le déclarer perdu. Le serveur redemande la présence du titulaire (biométrie
 * ou code de l'appareil) : la signature de la requête l'atteste, l'appli n'a rien à décider.
 */
@Composable
fun SectionMesAppareils(modele: AppModele) {
    val client = modele.client ?: return
    val portee = rememberCoroutineScope()
    var erreur by remember { mutableStateOf<String?>(null) }
    var aRevoquer by remember { mutableStateOf<AppareilMobile?>(null) }
    var perdu by remember { mutableStateOf<AppareilMobile?>(null) }
    Titre("Mes appareils")
    Chargeur("appareils", modele::sessionPerdue, { Lecture(client.mesAppareils(), false, System.currentTimeMillis()) }) { appareils, recharger ->
        fun agir(bloc: suspend () -> Unit) {
            erreur = null
            portee.launch {
                try {
                    bloc()
                    recharger()
                } catch (e: ErreurApi.NonAuthentifie) {
                    modele.sessionPerdue()
                } catch (e: kotlinx.coroutines.CancellationException) {
                    throw e
                } catch (e: ErreurApi) {
                    erreur = e.message ?: "Action impossible."
                } catch (e: Exception) {
                    erreur = e.message ?: "Action impossible."
                }
            }
        }
        if (appareils.isEmpty()) Text("Aucun appareil associé.")
        appareils.forEach { a ->
            Row(Modifier.fillMaxWidth()) {
                Column(Modifier.weight(1f)) {
                    // Libellé choisi par la personne : texte brut uniquement (E8).
                    val etat = when (a.etat) {
                        "actif" -> ""
                        "perdu" -> " · déclaré perdu"
                        else -> " · révoqué"
                    }
                    Ligne(
                        a.libelle.take(60) + if (a.courant) " (cet appareil)" else "",
                        "${if (a.plateforme == "ios") "iPhone" else "Android"} · vu le ${dateFr(a.dernierContactLe)}$etat" +
                            if (a.signalModifie) " · appareil modifié" else "",
                    )
                }
                if (a.etat == "actif") {
                    TextButton(onClick = { aRevoquer = a }, modifier = Modifier.heightIn(min = 48.dp)) { Text("Retirer") }
                    TextButton(onClick = { perdu = a }, modifier = Modifier.heightIn(min = 48.dp)) { Text("Perdu") }
                }
            }
            HorizontalDivider()
        }
        aRevoquer?.let { a ->
            AlertDialog(
                properties = DIALOGUE_SECURISE,
                onDismissRequest = { aRevoquer = null },
                title = { Text("Retirer cet appareil ?") },
                text = { Text("« ${a.libelle.take(60)} » ne pourra plus utiliser votre compte. Il faudra vous reconnecter pour l'associer de nouveau.") },
                confirmButton = { TextButton(onClick = { aRevoquer = null; agir { client.revoquerAppareil(a.id) } }) { Text("Retirer") } },
                dismissButton = { TextButton(onClick = { aRevoquer = null }) { Text("Annuler") } },
            )
        }
        perdu?.let { a ->
            AlertDialog(
                properties = DIALOGUE_SECURISE,
                onDismissRequest = { perdu = null },
                title = { Text("Déclarer cet appareil perdu ?") },
                text = { Text("« ${a.libelle.take(60)} » sera retiré et ses sessions coupées immédiatement. Pensez à changer votre mot de passe si besoin.") },
                confirmButton = { TextButton(onClick = { perdu = null; agir { client.appareilPerdu(a.id) } }) { Text("Déclarer perdu") } },
                dismissButton = { TextButton(onClick = { perdu = null }) { Text("Annuler") } },
            )
        }
    }
    MessageErreur(erreur)
}
