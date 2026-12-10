#if os(iOS)
import ScolIACore
import SwiftUI

private func direct<T>(_ v: T) -> Lecture<T> { Lecture(valeur: v, horsLigne: false, horodatage: Date()) }

/// « Mes appareils » dans « Mon compte » (socle 11, MB4) : les appareils associés au compte, avec l'état de chacun, et deux
/// gestes ★ confirmés : retirer un appareil ou le déclarer perdu. Le serveur redemande la présence du titulaire (Face ID
/// ou code) : la signature de la requête l'atteste, l'appli n'a rien à décider.
struct SectionMesAppareils: View {
    let modele: AppModele
    @State private var erreur: String?
    @State private var rechargement = 0
    @State private var aRetirer: AppareilMobile?
    @State private var perdu: AppareilMobile?

    var body: some View {
        Section("Mes appareils") {
            Chargeur(modele: modele, cle: "appareils#\(rechargement)", charger: { direct(try await modele.client!.mesAppareils()) }) { appareils, _ in
                if appareils.isEmpty { Text("Aucun appareil associé.") }
                ForEach(appareils) { a in
                    HStack {
                        // Libellé choisi par la personne : texte brut uniquement (E8).
                        Ligne(titre: String(a.libelle.prefix(60)) + (a.courant ? " (cet appareil)" : ""),
                              detail: "\(a.plateforme == "ios" ? "iPhone" : "Android") · vu le \(dateFr(a.dernierContactLe))"
                                + (a.etat == "perdu" ? " · déclaré perdu" : a.etat == "actif" ? "" : " · révoqué")
                                + (a.signalModifie ? " · appareil modifié" : ""))
                        if a.etat == "actif" {
                            Button("Retirer", role: .destructive) { aRetirer = a }.buttonStyle(.borderless)
                            Button("Perdu", role: .destructive) { perdu = a }.buttonStyle(.borderless)
                        }
                    }
                }
            }
            if let e = erreur { MessageErreur(texte: e) }
        }
        .confirmationDialog("Retirer cet appareil ?", isPresented: Binding(get: { aRetirer != nil }, set: { if !$0 { aRetirer = nil } }),
                            titleVisibility: .visible, presenting: aRetirer) { a in
            Button("Retirer", role: .destructive) { agir { _ = try await modele.client!.revoquerAppareil(a.id) } }
        } message: { a in
            Text("« \(String(a.libelle.prefix(60))) » ne pourra plus utiliser votre compte. Il faudra vous reconnecter pour l'associer de nouveau.")
        }
        .confirmationDialog("Déclarer cet appareil perdu ?", isPresented: Binding(get: { perdu != nil }, set: { if !$0 { perdu = nil } }),
                            titleVisibility: .visible, presenting: perdu) { a in
            Button("Déclarer perdu", role: .destructive) { agir { _ = try await modele.client!.appareilPerdu(a.id) } }
        } message: { a in
            Text("« \(String(a.libelle.prefix(60))) » sera retiré et ses sessions coupées immédiatement.")
        }
    }

    private func agir(_ bloc: @escaping () async throws -> Void) {
        erreur = nil
        Task { @MainActor in
            do {
                try await bloc()
                rechargement += 1
            } catch ErreurApi.nonAuthentifie {
                modele.sessionPerdue()
            } catch {
                erreur = error.localizedDescription
            }
        }
    }
}
#endif
