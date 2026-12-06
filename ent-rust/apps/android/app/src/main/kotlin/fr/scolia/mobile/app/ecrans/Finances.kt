package fr.scolia.mobile.app.ecrans

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Card
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import fr.scolia.mobile.app.AppModele
import fr.scolia.mobile.app.ui.Chargeur
import fr.scolia.mobile.app.ui.Ligne
import fr.scolia.mobile.app.ui.Titre
import fr.scolia.mobile.app.ui.dateFr
import fr.scolia.mobile.core.CompteFoyer
import fr.scolia.mobile.core.ErreurApi
import fr.scolia.mobile.core.EspaceFinancesFamille
import fr.scolia.mobile.core.FinancesFamille
import fr.scolia.mobile.core.Lecture
import fr.scolia.mobile.core.financesFamille

/**
 * Factures et solde de la famille (socle 24) : lecture seule. Le serveur ne rend que les foyers dont le compte est
 * payeur ; un parent qui ne paie pas voit une liste vide. Payer, signer un mandat ou demander une répartition
 * restent sur le web (D-003). Données financières : jamais mises en cache hors ligne.
 */
@Composable
fun EcranFinances(modele: AppModele) {
    val client = modele.client!!
    Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Titre("Factures et solde")
        Chargeur("finances-famille", modele::sessionPerdue, {
            val espace = try {
                client.financesFamille()
            } catch (e: ErreurApi.Interdit) {
                EspaceFinancesFamille()
            }
            Lecture(espace, false, System.currentTimeMillis())
        }) { espace, _ ->
            if (espace.comptes.isEmpty()) Text("Aucun compte de paiement n'est rattaché à votre accès.", Modifier.testTag("finances-vide"))
            espace.comptes.forEach { CarteCompte(it) }
            Text(
                "Pour payer, signer un mandat de prélèvement ou demander une répartition entre les deux parents, utilisez le site ScolIA.",
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }
}

@Composable
private fun CarteCompte(c: CompteFoyer) {
    Card(Modifier.fillMaxWidth().testTag("finances-compte")) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(c.foyer, style = MaterialTheme.typography.titleMedium)
            Text(FinancesFamille.libelleSolde(c), style = MaterialTheme.typography.titleLarge)
            Text(FinancesFamille.libelleMode(c.modePaiement), style = MaterialTheme.typography.bodyMedium)
            c.mandats.forEach { Text("Mandat ${it.ibanMasque} · ${it.titulaire}", style = MaterialTheme.typography.bodySmall) }

            val aRegler = FinancesFamille.echeancesARegler(c)
            if (aRegler.isNotEmpty()) {
                HorizontalDivider()
                Text("Échéances à régler", style = MaterialTheme.typography.titleSmall)
                aRegler.forEach { e ->
                    Ligne(
                        "${e.echeance.libelle.ifBlank { "Échéance ${e.echeance.rang}" }} · ${dateFr(e.echeance.dateEcheance)}",
                        "Facture ${e.factureNumero} · ${FinancesFamille.libelleEtatEcheance(e.echeance.etat)}",
                        FinancesFamille.euros(e.echeance.montantCentimes - e.echeance.couvertCentimes),
                    )
                }
            }
            val factures = FinancesFamille.facturesVisibles(c)
            if (factures.isNotEmpty()) {
                HorizontalDivider()
                Text("Factures", style = MaterialTheme.typography.titleSmall)
                factures.forEach { f ->
                    Ligne(
                        f.libelle.ifBlank { f.numero },
                        "${FinancesFamille.libelleStatut(f)} · ${f.numero}" + (f.emiseAt?.let { " · émise le ${dateFr(it)}" } ?: ""),
                        FinancesFamille.euros(f.totalCentimes),
                    )
                }
            }
        }
    }
}
