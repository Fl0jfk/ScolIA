#if os(iOS)
import ScolIACore
import SwiftUI

// Internat, côté famille et élève (socle 41), miroir d'`Internat.kt`. L'élève ou la famille ne voit que SON enfant ; le
// serveur décide de tout (fenêtre de réservation, places, droit de répondre à une sortie). Rien n'est gardé hors ligne.
// Un 403 ou un 404 se lit « aucune information d'internat ». Vœux, liaison de nuit et accords hors ligne : web.

private func direct<T>(_ v: T) -> Lecture<T> { Lecture(valeur: v, horsLigne: false, horodatage: Date()) }

private func ouvertSinon<T>(_ vide: T, _ lire: () async throws -> T) async throws -> T {
    do { return try await lire() } catch ErreurApi.interdit { return vide } catch ErreurApi.introuvable { return vide }
}

@MainActor
private func ecrireInternat(_ modele: AppModele, _ action: () async throws -> Void) async -> String? {
    do {
        try await action()
        return nil
    } catch ErreurApi.nonAuthentifie {
        modele.sessionPerdue()
        return nil
    } catch ErreurApi.appliTropAncienne(let m) {
        modele.miseAJourRequise = m
        return nil
    } catch is CancellationError {
        return nil
    } catch {
        return error.localizedDescription
    }
}

struct EcranInternat: View {
    let modele: AppModele
    let me: Me
    let espace: Espace

    var body: some View {
        List {
            switch espace.profil {
            case .eleve:
                if let id = me.eleveId { PlanningDe(modele: modele, eleveId: id) } else { Text("Compte élève non lié.") }
            case .famille:
                Installation(modele: modele)
                AvecEnfants(modele: modele) { e in PlanningDe(modele: modele, eleveId: e.id) }
            case .personnel:
                Text("Information non disponible.")
            }
        }
        .navigationTitle("Internat")
    }
}

// MARK: - Installation de la rentrée (famille)

private struct Installation: View {
    let modele: AppModele
    @State private var version = 0
    @State private var message: String?

    var body: some View {
        Chargeur(modele: modele, cle: "installation#\(version)", charger: {
            direct(try await ouvertSinon([InstallationFamille]()) { try await modele.client!.installationFamille() })
        }) { liste, _ in
            if !liste.isEmpty {
                Section("Installation de la rentrée") {
                    if let m = message { MessageErreur(texte: m) }
                    ForEach(liste) { i in InstallationDe(modele: modele, installation: i) { retour in message = retour; version += 1 } }
                }
            }
        }
    }
}

private struct InstallationDe: View {
    let modele: AppModele
    let installation: InstallationFamille
    let termine: (String?) -> Void
    @State private var choix: CreneauInstallation?
    @State private var envoi = false

    var body: some View {
        let reservation = Internat.reservationEnVigueur(installation)
        VStack(alignment: .leading, spacing: 8) {
            Ligne(titre: "\(installation.prenom) · \(installation.creneaux.titre)", detail: installation.creneaux.lieu)
            if let r = reservation {
                Ligne(titre: "Créneau réservé", detail: Internat.libelleCreneau(CreneauInstallation(jour: r.jour, debut: r.debut, fin: r.fin)))
                Button("Annuler la réservation") { annuler(r) }
                    .buttonStyle(.bordered).disabled(envoi)
                    .accessibilityIdentifier("annule-reservation-\(r.id)")
            }
            if !Internat.peutReserver(installation) {
                Text("La réservation est ouverte du \(installation.creneaux.ouverteDu) au \(installation.creneaux.ouverteAu).").font(.footnote)
            } else {
                let libres = Internat.creneauxLibres(installation.creneaux)
                if libres.isEmpty { Text("Aucun créneau libre.") }
                ForEach(libres, id: \.debut) { cr in
                    Button("\(Internat.libelleCreneau(cr)) (\(cr.restantes) place\(cr.restantes > 1 ? "s" : ""))") { choix = cr }
                        .buttonStyle(.bordered)
                        .accessibilityIdentifier("creneau-\(cr.jour)-\(cr.debut)")
                }
            }
        }
        .confirmationDialog(reservation == nil ? "Réserver ce créneau ?" : "Déplacer la réservation ?",
                            isPresented: Binding(get: { choix != nil }, set: { if !$0 { choix = nil } }), titleVisibility: .visible) {
            if let cr = choix { Button("Confirmer") { reserver(cr) } }
        } message: {
            if let cr = choix { Text("\(installation.prenom) : \(Internat.libelleCreneau(cr)).") }
        }
    }

    private func reserver(_ cr: CreneauInstallation) {
        envoi = true
        let corps = Internat.corpsReservation(installation, cr)
        Task { @MainActor in
            let retour = await ecrireInternat(modele) {
                _ = try await modele.cles.executer(Internat.intentionReservation(corps)) { k in
                    try await modele.client!.reserverInstallation(corps, cle: k)
                }
            }
            envoi = false
            choix = nil
            termine(retour)
        }
    }

    private func annuler(_ r: ReservationInstallation) {
        envoi = true
        Task { @MainActor in
            let retour = await ecrireInternat(modele) {
                _ = try await modele.cles.executer(Internat.intentionAnnulation(r.id)) { k in
                    try await modele.client!.annulerReservationInstallation(r.id, cle: k)
                }
            }
            envoi = false
            termine(retour)
        }
    }
}

// MARK: - Planning de l'enfant

private struct PlanningDe: View {
    let modele: AppModele
    let eleveId: String
    @State private var version = 0
    @State private var message: String?

    var body: some View {
        Section("Études, activités et sorties") {
            Chargeur(modele: modele, cle: "planning-\(eleveId)#\(version)", charger: {
                direct(try await ouvertSinon(PlanningInternat?.none) { try await modele.client!.planningInternat(eleveId) })
            }) { (p: PlanningInternat?, _) in
                if let m = message { MessageErreur(texte: m) }
                if let p, !Internat.vide(p) {
                    ForEach(p.etudesEtActivites) { t in
                        Ligne(titre: "\(Internat.libelleNature(t.nature)) · \(t.libelle)", detail: t.lieu, droite: Internat.jourHeure(t.debut))
                    }
                    ForEach(p.sortiesGroupe) { s in
                        SortieLigne(modele: modele, sortie: s) { retour in message = retour; version += 1 }
                    }
                } else {
                    Text("Aucune information d'internat à afficher.")
                }
            }
        }
    }
}

private struct SortieLigne: View {
    let modele: AppModele
    let sortie: SortieDeGroupe
    let termine: (String?) -> Void
    @State private var envoi = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Ligne(titre: "\(sortie.titre) · \(sortie.lieu)", detail: "\(Internat.jourHeure(sortie.debut)) → \(Internat.jourHeure(sortie.fin))",
                  droite: Internat.libelleEtatSortie(sortie.etat))
            if sortie.etat == "en_attente" && sortie.peutRepondre {
                Button("J'autorise") { repondre(true) }
                    .buttonStyle(.borderedProminent).disabled(envoi)
                    .accessibilityIdentifier("sortie-\(sortie.sortieId)-true")
                Button("Je refuse") { repondre(false) }
                    .buttonStyle(.bordered).disabled(envoi)
                    .accessibilityIdentifier("sortie-\(sortie.sortieId)-false")
            }
        }
    }

    private func repondre(_ accord: Bool) {
        envoi = true
        Task { @MainActor in
            let retour = await ecrireInternat(modele) {
                _ = try await modele.cles.executer(Internat.intentionReponse(sortie.sortieId, sortie.eleveId, accord)) { k in
                    try await modele.client!.repondreSortieGroupe(sortie.sortieId, eleveId: sortie.eleveId, accord: accord, cle: k)
                }
            }
            envoi = false
            termine(retour)
        }
    }
}
#endif
