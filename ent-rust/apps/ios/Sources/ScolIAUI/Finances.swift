#if os(iOS)
import ScolIACore
import SwiftUI

/// Factures et solde de la famille (socle 24), miroir de `Finances.kt` : lecture seule. Le serveur ne rend que les
/// foyers dont le compte est payeur ; un parent qui ne paie pas voit une liste vide. Payer, signer un mandat ou
/// demander une répartition restent sur le web (D-003). Données financières : jamais mises en cache hors ligne.
struct EcranFinances: View {
    let modele: AppModele

    var body: some View {
        List {
            Chargeur(modele: modele, cle: "finances-famille", charger: {
                let espace: EspaceFinancesFamille
                do { espace = try await modele.client!.financesFamille() } catch ErreurApi.interdit { espace = EspaceFinancesFamille() }
                return Lecture(valeur: espace, horsLigne: false, horodatage: Date())
            }) { espace, _ in
                if espace.comptes.isEmpty {
                    Text("Aucun compte de paiement n'est rattaché à votre accès.").accessibilityIdentifier("finances-vide")
                }
                ForEach(espace.comptes, id: \.foyerId) { SectionCompte(compte: $0) }
                Text("Pour payer, signer un mandat de prélèvement ou demander une répartition entre les deux parents, utilisez le site ScolIA.")
                    .font(.footnote).foregroundStyle(.secondary)
            }
        }
        .navigationTitle("Factures et solde")
    }
}

private struct SectionCompte: View {
    let compte: CompteFoyer

    var body: some View {
        Section(compte.foyer) {
            VStack(alignment: .leading, spacing: 4) {
                Text(FinancesFamille.libelleSolde(compte)).font(.title3).bold()
                Text(FinancesFamille.libelleMode(compte.modePaiement)).font(.subheadline)
                ForEach(compte.mandats, id: \.ibanMasque) { m in
                    Text("Mandat \(m.ibanMasque) · \(m.titulaire)").font(.footnote).foregroundStyle(.secondary)
                }
            }
            .accessibilityIdentifier("finances-compte")
        }
        let aRegler = FinancesFamille.echeancesARegler(compte)
        if !aRegler.isEmpty {
            Section("Échéances à régler") {
                ForEach(Array(aRegler.enumerated()), id: \.offset) { _, e in
                    Ligne(
                        titre: "\(e.echeance.libelle.isEmpty ? "Échéance \(e.echeance.rang)" : e.echeance.libelle) · \(dateFr(e.echeance.dateEcheance))",
                        detail: "Facture \(e.factureNumero) · \(FinancesFamille.libelleEtatEcheance(e.echeance.etat))",
                        droite: FinancesFamille.euros(e.echeance.montantCentimes - e.echeance.couvertCentimes)
                    )
                }
            }
        }
        let factures = FinancesFamille.facturesVisibles(compte)
        if !factures.isEmpty {
            Section("Factures") {
                ForEach(factures, id: \.id) { f in
                    Ligne(
                        titre: f.libelle.isEmpty ? f.numero : f.libelle,
                        detail: "\(FinancesFamille.libelleStatut(f)) · \(f.numero)" + (f.emiseAt.map { " · émise le \(dateFr($0))" } ?? ""),
                        droite: FinancesFamille.euros(f.totalCentimes)
                    )
                }
            }
        }
    }
}
#endif
