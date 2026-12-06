#if os(iOS)
import ScolIACore
import SwiftUI

// Relevé expliqué et discipline vus par la famille et l'élève (socles 21 V7 et 13 D3c), miroir de `Famille.kt`. Données
// sensibles : lues à chaque ouverture auprès du serveur (jamais via le cache hors ligne), contenu masqué pendant une
// recopie d'écran ; rien n'est calculé ici (moyennes, explications, statistiques, délais viennent du serveur). Un 403 se
// lit « information non disponible ».

private let indisponible = "Information non disponible."

private func direct<T>(_ v: T) -> Lecture<T> { Lecture(valeur: v, horsLigne: false, horodatage: Date()) }

private func ouvertSinon<T>(_ vide: T, _ lire: () async throws -> T) async throws -> T {
    do { return try await lire() } catch ErreurApi.interdit { return vide } catch ErreurApi.introuvable { return vide }
}

private func aujourdHuiIso() -> String {
    let f = DateFormatter()
    f.calendar = Calendar(identifier: .iso8601)
    f.locale = Locale(identifier: "en_US_POSIX")
    f.dateFormat = "yyyy-MM-dd"
    return f.string(from: Date())
}

/// Masque le contenu quand l'écran est recopié ou enregistré.
private struct MasqueCaptureFamille: ViewModifier {
    @State private var capture = UIScreen.main.isCaptured
    func body(content: Content) -> some View {
        content
            .overlay { if capture { Color(.systemBackground).ignoresSafeArea().overlay { Text("Contenu masqué pendant la recopie de l'écran.").padding() } } }
            .onReceive(NotificationCenter.default.publisher(for: UIScreen.capturedDidChangeNotification)) { _ in capture = UIScreen.main.isCaptured }
    }
}

private extension View {
    func masqueSiCaptureFamille() -> some View { modifier(MasqueCaptureFamille()) }
}

// MARK: - Relevé expliqué

struct EcranReleve: View {
    let modele: AppModele
    let me: Me
    let espace: Espace

    var body: some View {
        Group {
            switch espace.profil {
            case .eleve:
                if let id = me.eleveId { ReleveEleve(modele: modele, eleveId: id) } else { Text("Compte élève non lié.") }
            case .famille:
                AvecEnfants(modele: modele) { e in
                    if e.peutVoirNotes { ReleveEleve(modele: modele, eleveId: e.id) } else { Text("Votre compte n'a pas accès aux notes de cet enfant.") }
                }
            case .personnel:
                Text(indisponible)
            }
        }
        .navigationTitle("Relevé expliqué")
        .masqueSiCaptureFamille()
    }
}

private struct ReleveEleve: View {
    let modele: AppModele
    let eleveId: String
    @State private var choisie: String?
    @State private var glossaireOuvert = false

    var body: some View {
        List {
            Chargeur(modele: modele, cle: "periodes", charger: { direct(try await ouvertSinon([PeriodeNotes]()) { try await modele.client!.periodesNotes() }) }) { periodes, _ in
                if periodes.isEmpty {
                    Text("Aucune période de notes pour le moment.")
                } else if let actuelle = periodes.first(where: { $0.id == choisie }) ?? FamilleEvaluations.periodeParDefaut(periodes, jour: aujourdHuiIso()) {
                    if periodes.count > 1 {
                        Picker("Période", selection: Binding(get: { actuelle.id }, set: { choisie = $0 })) {
                            ForEach(periodes) { Text($0.libelle).tag($0.id) }
                        }
                        .pickerStyle(.segmented)
                    }
                    Chargeur(modele: modele, cle: eleveId + actuelle.id, charger: { direct(try await modele.client!.releveExplique(eleveId, periode: actuelle.id)) }) { r, _ in
                        ContenuReleve(releve: r)
                    }
                }
            }
            Section("Ce qui vient") {
                Chargeur(modele: modele, cle: "a-venir-\(eleveId)", charger: { direct(try await modele.client!.aVenir(eleveId)) }) { a, _ in
                    ContenuAVenir(aVenir: a)
                }
            }
            Section {
                Button(glossaireOuvert ? "Masquer le glossaire" : "Comprendre les abréviations") { glossaireOuvert.toggle() }
                    .accessibilityIdentifier("glossaire-bouton")
                if glossaireOuvert { GlossaireListe(modele: modele) }
            }
        }
    }
}

private struct ContenuReleve: View {
    let releve: ReleveV7

    var body: some View {
        if releve.provisoire {
            Text(releve.mentionProvisoire ?? "Moyenne provisoire : elle peut encore changer jusqu'à l'arrêt des notes de la classe.")
                .font(.callout)
                .accessibilityIdentifier("releve-provisoire")
        }
        Ligne(titre: "Moyenne générale", detail: nil, droite: FamilleEvaluations.moyenne(releve.moyenneGeneraleM))
        ForEach(releve.explicationGenerale, id: \.self) { Text($0).font(.subheadline) }
        if let cal = releve.calendrier {
            if let d = cal.dateArret { Text("Arrêt des notes le \(dateFr(d)).").font(.caption) }
            if let d = cal.dateConseil { Text("Conseil de classe le \(dateFr(d)).").font(.caption) }
        }
        if releve.matieres.isEmpty { Text("Aucune note publiée pour cette période.") }
        ForEach(releve.matieres, id: \.matiereLibelle) { m in
            Section(m.matiereLibelle) {
                Ligne(titre: m.matiereLibelle, detail: m.horsMoyenneGenerale ? "Ne compte pas dans la moyenne générale" : nil, droite: FamilleEvaluations.moyenne(m.moyenneM))
                ForEach(m.explication, id: \.self) { Text($0).font(.subheadline) }
                ForEach(m.resultats) { r in
                    VStack(alignment: .leading, spacing: 2) {
                        Ligne(titre: r.titre, detail: dateFr(r.dateEval), droite: FamilleEvaluations.texteResultat(r))
                        if let c = r.commentaire, !c.isEmpty { Text(c).font(.subheadline) }
                        // Des statistiques, jamais un classement : aucun rang n'existe dans les données.
                        if let s = r.stats { Text(FamilleEvaluations.phraseStats(s)).font(.caption) }
                    }
                }
            }
        }
        if !releve.retirees.isEmpty {
            Section("Résultats retirés pour vérification") {
                ForEach(releve.retirees) { Ligne(titre: $0.titre, detail: "\($0.matiereLibelle) · \(dateFr($0.dateEval)) · \($0.mention)") }
            }
        }
    }
}

private struct ContenuAVenir: View {
    let aVenir: AVenir

    var body: some View {
        if FamilleEvaluations.avenirVide(aVenir) { Text("Rien d'annoncé pour les prochaines semaines.") }
        ForEach(aVenir.evaluations) { Ligne(titre: $0.titre, detail: "\($0.matiereLibelle) · le \(dateFr($0.dateEval))") }
        ForEach(aVenir.rattrapages) { r in
            VStack(alignment: .leading, spacing: 2) {
                Ligne(titre: "\(FamilleEvaluations.libelleNatureRattrapage(r.nature)) : \(r.evaluationTitre)", detail: "\(r.matiereLibelle) · \(quand(r))")
                if !r.modalite.isEmpty { Text(r.modalite).font(.caption) }
                Text("À passer au plus tard le \(dateFr(r.echeance)).").font(.caption)
            }
        }
        ForEach(Array(aVenir.dispenses.enumerated()), id: \.offset) { _, d in
            Ligne(titre: d.libelle.isEmpty ? d.matiereLibelle : d.libelle,
                  detail: "\(d.matiereLibelle) · du \(dateFr(d.du))" + (d.au.map { " au \(dateFr($0))" } ?? ""))
        }
    }

    private func quand(_ r: RattrapageFamille) -> String {
        var t = "le \(dateFr(r.prevuLe))"
        if let h = r.heure { t += " à \(FamilleEvaluations.heureCourte(h))" }
        if let l = r.lieu, !l.isEmpty { t += " · \(l)" }
        return t
    }
}

private struct GlossaireListe: View {
    let modele: AppModele

    var body: some View {
        Chargeur(modele: modele, cle: "glossaire", charger: { direct(try await ouvertSinon([EntreeGlossaire]()) { try await modele.client!.glossaire() }) }) { liste, _ in
            ForEach(Array(Set(liste.map(\.categorie))).sorted(), id: \.self) { cat in
                Text(FamilleEvaluations.libelleCategorieGlossaire(cat)).font(.headline)
                ForEach(liste.filter { $0.categorie == cat }, id: \.terme) { e in
                    Ligne(titre: e.terme + (e.abreviation.isEmpty ? "" : " (\(e.abreviation))"), detail: e.definition)
                }
            }
        }
    }
}

// MARK: - Discipline : procédures vues par la famille

struct EcranDiscipline: View {
    let modele: AppModele
    let me: Me
    let espace: Espace

    var body: some View {
        Group {
            switch espace.profil {
            case .eleve:
                if let id = me.eleveId { ProceduresEleve(modele: modele, eleveId: id) } else { Text("Compte élève non lié.") }
            case .famille:
                AvecEnfants(modele: modele) { e in ProceduresEleve(modele: modele, eleveId: e.id) }
            case .personnel:
                Text(indisponible)
            }
        }
        .navigationTitle("Discipline")
        .masqueSiCaptureFamille()
    }
}

private struct ProceduresEleve: View {
    let modele: AppModele
    let eleveId: String
    @State private var version = 0

    var body: some View {
        List {
            Chargeur(modele: modele, cle: "procedures-\(eleveId)#\(version)", charger: {
                direct(try await ouvertSinon([ProcedureFamille]()) { try await modele.client!.proceduresFamille(eleveId) })
            }) { liste, _ in
                if liste.isEmpty { Text("Aucune procédure disciplinaire ne vous concerne.") }
                ForEach(liste) { p in CarteProcedure(modele: modele, procedure: p, recharger: { version += 1 }) }
            }
        }
    }
}

private struct CarteProcedure: View {
    let modele: AppModele
    let procedure: ProcedureFamille
    let recharger: () -> Void
    @State private var envoi = false
    @State private var erreur: String?
    @State private var depot = false

    var body: some View {
        Section("Procédure \(procedure.numero)") {
            Text(FamilleDiscipline.libelleEtat(procedure.etat)).font(.headline)
            if let f = procedure.faitsReproches, !f.isEmpty { Text("Ce qui est reproché : \(f)") }
            if let d = procedure.notificationEffectiveLe { Text("Information notifiée le \(dateFr(d)).").font(.subheadline) }
            if let d = procedure.finDelaiDefense { Text("Vous pouvez présenter votre défense jusqu'au \(dateFr(d)).").font(.subheadline) }
            if let d = procedure.decisionPossibleLe { Text("Une décision peut être prise à partir du \(dateFr(d)).").font(.subheadline) }
            if let s = procedure.sanction {
                Text("Décision du \(dateFr(s.decisionLe)) : \(s.libelle)").font(.headline)
                if let r = s.recoursJusquAu { Text("Recours possible jusqu'au \(dateFr(r)).") }
            }
            if !procedure.pieces.isEmpty {
                Text("Pièces qui vous sont adressées").font(.headline)
                ForEach(procedure.pieces) { x in
                    VStack(alignment: .leading, spacing: 2) {
                        Ligne(titre: x.titre, detail: "Émise le \(dateFr(x.emiseLe)) · \(FamilleDiscipline.libelleRemise(x.etat))")
                        if !x.contenu.isEmpty { Text(x.contenu) }
                        if !x.vosDroits.isEmpty { Text(x.vosDroits).font(.caption) }
                    }
                }
                if FamilleDiscipline.piecesAOuvrir(procedure) {
                    Text("L'ouverture est confirmée par la clé d'accès de cette session : c'est elle qui date la remise.").font(.caption)
                    Button("Ouvrir mes pièces") { ouvrir() }
                        .buttonStyle(.borderedProminent)
                        .disabled(envoi)
                        .accessibilityIdentifier("pieces-ouvrir-\(procedure.id)")
                }
            }
            if !procedure.mesObservations.isEmpty {
                Text("Ce que vous avez déposé").font(.headline)
                ForEach(procedure.mesObservations) { o in
                    VStack(alignment: .leading, spacing: 2) {
                        Ligne(titre: FamilleDiscipline.libelleDepot(o.nature), detail: "Le \(dateFr(o.creeLe))")
                        if let t = o.texte, !t.isEmpty { Text(t) }
                    }
                }
            }
            if let e = erreur { MessageErreur(texte: e) }
            if procedure.peutDeposer {
                Button("Présenter mes observations") { depot = true }
                    .buttonStyle(.bordered)
                    .accessibilityIdentifier("observations-\(procedure.id)")
            }
        }
        .sheet(isPresented: $depot) {
            DepotObservations(modele: modele, procedure: procedure, fermer: { depot = false }, depose: {
                depot = false
                recharger()
            })
        }
    }

    private func ouvrir() {
        envoi = true
        erreur = nil
        Task { @MainActor in
            defer { envoi = false }
            do {
                _ = try await modele.client!.ouvrirPieces(procedure.id)
                recharger()
            } catch ErreurApi.nonAuthentifie {
                modele.sessionPerdue()
            } catch ErreurApi.appliTropAncienne(let m) {
                modele.miseAJourRequise = m
            } catch {
                erreur = error.localizedDescription
            }
        }
    }
}

private struct DepotObservations: View {
    let modele: AppModele
    let procedure: ProcedureFamille
    let fermer: () -> Void
    let depose: () -> Void
    @State private var nature = ""
    @State private var texte = ""
    @State private var tente = false
    @State private var envoi = false
    @State private var erreur: String?

    private var erreurSaisie: String? { FamilleDiscipline.erreurObservations(nature: nature, texte: texte) }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Text("Votre message est versé au dossier : il ne pourra pas être modifié.")
                    Picker("Ce que vous déposez", selection: $nature) {
                        Text("Choisir…").tag("")
                        ForEach(FamilleDiscipline.depots, id: \.code) { Text($0.libelle).tag($0.code) }
                    }
                    TextField("Votre message", text: $texte, axis: .vertical).lineLimit(4...10)
                        .accessibilityIdentifier("depot-texte")
                    if tente, let e = erreurSaisie { Text(e).font(.footnote).foregroundStyle(.red) }
                }
                if let e = erreur { Section { MessageErreur(texte: e) } }
            }
            .navigationTitle("Mes observations")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Annuler", action: fermer).disabled(envoi) }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Envoyer") { envoyer() }.disabled(envoi).accessibilityIdentifier("depot-envoyer")
                }
            }
        }
    }

    private func envoyer() {
        tente = true
        guard erreurSaisie == nil else { return }
        let corps = FamilleDiscipline.corpsObservations(nature: nature, texte: texte)
        envoi = true
        erreur = nil
        Task { @MainActor in
            defer { envoi = false }
            do {
                _ = try await modele.cles.executer(FamilleDiscipline.intention(procedure.id, corps)) { k in
                    try await modele.client!.deposerObservations(procedure.id, corps, cle: k)
                }
                depose()
            } catch ErreurApi.nonAuthentifie {
                modele.sessionPerdue()
            } catch ErreurApi.appliTropAncienne(let m) {
                modele.miseAJourRequise = m
            } catch ErreurApi.horsLigne {
                erreur = FamilleDiscipline.messageCoupure
            } catch {
                // Refus du serveur (délai de défense échu, droit retiré…) : texte conservé pour correction.
                erreur = error.localizedDescription
            }
        }
    }
}
#endif
