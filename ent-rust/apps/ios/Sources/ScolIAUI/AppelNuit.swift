#if os(iOS)
import ScolIACore
import SwiftUI

// Appel de nuit du surveillant (socle 41, I6), miroir d'`ecrans/AppelNuit.kt`. Le serveur fige la liste, juge le droit
// et le périmètre, détecte les conflits entre surveillants. Rien n'est gardé hors ligne. Validation, corrections d'un
// appel clos, « tous présents » d'une chambre, nuits exceptionnelles et cas : sur le web.

private func direct<T>(_ v: T) -> Lecture<T> { Lecture(valeur: v, horsLigne: false, horodatage: Date()) }

@MainActor
private func ecrireNuit(_ modele: AppModele, _ action: () async throws -> Void) async -> String? {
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

private func nuitMaintenant() -> String {
    let c = Calendar.current.dateComponents([.year, .month, .day, .hour], from: Date())
    return InternatNuit.nuitEnCours(annee: c.year ?? 1970, mois: c.month ?? 1, jour: c.day ?? 1, heure: c.hour ?? 12)
}

struct EcranAppelNuit: View {
    let modele: AppModele
    @State private var ouvert: String?

    var body: some View {
        Group {
            if let id = ouvert {
                VueAppel(modele: modele, id: id) { ouvert = nil }
            } else {
                ListeAppels(modele: modele) { ouvert = $0 }
            }
        }
        .navigationTitle("Appel de nuit")
    }
}

private struct ListeAppels: View {
    let modele: AppModele
    let ouvrir: (String) -> Void
    @State private var nuit = nuitMaintenant()
    @State private var version = 0
    @State private var message: String?
    @State private var envoi = false

    var body: some View {
        List {
            Section("Nuit du \(nuit)") {
                if let m = message { MessageErreur(texte: m) }
                Chargeur(modele: modele, cle: "appels-nuit-\(nuit)#\(version)", charger: {
                    let client = modele.client!
                    do { return direct(try await client.appelsNuit(nuit)) } catch ErreurApi.interdit { return direct([AppelNuit]()) }
                }) { (appels: [AppelNuit], _) in
                    if appels.isEmpty { Text("Aucun appel ouvert pour cette nuit.") }
                    ForEach(appels) { a in
                        VStack(alignment: .leading, spacing: 8) {
                            Ligne(titre: InternatNuit.libelleType(a.typeAppel) + (a.complement > 0 ? " (complémentaire)" : ""),
                                  detail: "\(a.nbAttendus) attendus" + (a.nbEcarts.map { " · \($0) écart\($0 > 1 ? "s" : "")" } ?? ""),
                                  droite: InternatNuit.libelleEtat(a.etat))
                            Button(InternatNuit.peutPointer(a) ? "Pointer" : "Consulter") { ouvrir(a.id) }
                                .buttonStyle(.bordered)
                                .accessibilityIdentifier("appel-\(a.id)")
                        }
                    }
                }
            }
            Section("Ouvrir un appel") {
                ForEach(["soir", "extinction", "ronde", "matin"], id: \.self) { t in
                    Button(InternatNuit.libelleType(t)) { ouvrirAppel(t) }
                        .buttonStyle(.borderedProminent).disabled(envoi)
                        .accessibilityIdentifier("ouvre-\(t)")
                }
            }
        }
    }

    private func ouvrirAppel(_ type: String) {
        envoi = true
        let corps = OuvertureAppelBody(nuit: nuit, typeAppel: type)
        Task { @MainActor in
            var cree: String?
            let retour = await ecrireNuit(modele) {
                cree = try await modele.cles.executer(InternatNuit.intentionOuverture(corps)) { k in
                    try await modele.client!.ouvrirAppelNuit(corps, cle: k)
                }.appel.id
            }
            envoi = false
            message = retour
            if retour == nil, let cree { ouvrir(cree) } else { version += 1 }
        }
    }
}

private struct VueAppel: View {
    let modele: AppModele
    let id: String
    let retour: () -> Void
    @State private var version = 0
    @State private var message: String?
    @State private var clore = false
    @State private var envoi = false

    var body: some View {
        List {
            Button("Retour aux appels", action: retour).accessibilityIdentifier("retour-appels")
            if let m = message { MessageErreur(texte: m) }
            Chargeur(modele: modele, cle: "appel-nuit-\(id)#\(version)", charger: {
                let client = modele.client!
                do { return direct(Optional(try await client.vueAppelNuit(id))) }
                catch ErreurApi.interdit { return direct(VueAppelNuit?.none) }
                catch ErreurApi.introuvable { return direct(VueAppelNuit?.none) }
            }) { (v: VueAppelNuit?, _) in
                if let v {
                    Section("\(InternatNuit.libelleType(v.appel.typeAppel)) · \(InternatNuit.libelleEtat(v.appel.etat))") {
                        Text(InternatNuit.progression(v))
                        if v.appel.aPosteriori { Text("Appel saisi après la nuit.").font(.footnote) }
                        let surveiller = InternatNuit.aSurveiller(v)
                        if !surveiller.isEmpty {
                            Text("À relire : " + surveiller.map(InternatNuit.nomAffiche).joined(separator: ", ")).foregroundStyle(.red)
                        }
                    }
                    Section {
                        let peut = InternatNuit.peutPointer(v.appel)
                        ForEach(InternatNuit.ordonner(v.lignes)) { l in
                            LigneEleve(modele: modele, appelId: v.appel.id, ligne: l, peut: peut, occupe: envoi) { retour in message = retour; version += 1 }
                        }
                    }
                    Section {
                        if InternatNuit.peutCloturer(v.appel) {
                            Button("Clore l'appel") { clore = true }
                                .buttonStyle(.borderedProminent).disabled(envoi)
                                .accessibilityIdentifier("cloture-\(id)")
                                .confirmationDialog("Clore l'appel ?", isPresented: $clore, titleVisibility: .visible) {
                                    Button("Clore") { cloturer() }
                                } message: {
                                    Text("\(v.lignes.count - v.nbPointes) élève(s) non pointé(s) seront signalés comme écarts.")
                                }
                        } else {
                            Text("Pour corriger un appel clos ou validé, utilisez l'ENT sur le web (un motif est obligatoire).").font(.footnote)
                        }
                    }
                } else {
                    Text("Appel non disponible.")
                }
            }
        }
    }

    private func cloturer() {
        envoi = true
        Task { @MainActor in
            var dit: String?
            let erreur = await ecrireNuit(modele) {
                dit = InternatNuit.messageCloture(try await modele.cles.executer(InternatNuit.intentionCloture(id)) { k in
                    try await modele.client!.cloturerAppelNuit(id, cle: k)
                })
            }
            envoi = false
            message = erreur ?? dit
            version += 1
        }
    }
}

private struct LigneEleve: View {
    let modele: AppModele
    let appelId: String
    let ligne: LigneAppelNuit
    let peut: Bool
    let occupe: Bool
    let termine: (String?) -> Void
    @State private var envoi = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Ligne(titre: InternatNuit.nomAffiche(ligne), detail: detail, droite: InternatNuit.libelleMarque(ligne.marque))
            if peut {
                HStack {
                    ForEach(["present", "absent"], id: \.self) { m in
                        Button(InternatNuit.libelleMarque(m)) { pointer(m) }
                            .buttonStyle(m == "present" ? .borderedProminent : .bordered)
                            .disabled(envoi || occupe)
                            .accessibilityIdentifier("pointe-\(ligne.eleveId)-\(m)")
                    }
                }
                Menu("Autre marque") {
                    ForEach(["activite", "infirmerie", "parti", "retard"], id: \.self) { m in
                        Button(InternatNuit.libelleMarque(m)) { pointer(m) }
                    }
                }
                .disabled(envoi || occupe)
                .accessibilityIdentifier("autre-\(ligne.eleveId)")
            }
        }
    }

    private var detail: String? {
        var parts: [String] = []
        if let p = InternatNuit.placeAffichee(ligne) { parts.append(p) }
        if ligne.statut == "ajoute" { parts.append("nuit exceptionnelle") }
        if ligne.statut == "retire" { parts.append("retiré de l'attendu") }
        if ligne.conflit { parts.append("pointages contradictoires") }
        if ligne.renvoiInfirmerie { parts.append("infirmerie") }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }

    private func pointer(_ marque: String) {
        envoi = true
        Task { @MainActor in
            let retour = await ecrireNuit(modele) {
                _ = try await modele.cles.executer(InternatNuit.intentionPointage(appelId, ligne.eleveId, marque)) { k in
                    try await modele.client!.pointerNuit(appelId, eleveId: ligne.eleveId, marque: marque, cle: k)
                }
            }
            envoi = false
            termine(retour)
        }
    }
}
#endif
