import Foundation

/// Mes absences (absences du personnel, socle 15, lot A12) : logique d'écran pure, miroir de `AbsencesPersonnel.kt`.
/// Aucune règle métier ici : le serveur juge (droit, état, dates, chevauchements, circuit). Ce fichier lit les saisies de
/// l'agent (`JJ/MM/AAAA`, `HH:MM`), refuse tout de suite ce que le serveur refuserait, et dit les états en clair.
public enum AbsencesPersonnel {
    public static let texteMax = 200

    /// Message après une erreur de transport : la réponse a pu se perdre **après** l'enregistrement.
    public static let messageCoupure = "La connexion a échoué : l'absence n'est peut-être pas partie. Renvoyez-la sans rien modifier (elle ne sera pas enregistrée deux fois)."

    /// Fuseau d'affichage : jour de l'établissement (heure de Paris, §15 du socle 15).
    public static let fuseau = TimeZone(identifier: "Europe/Paris")!

    private static var calendrier: Calendar {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = fuseau
        return c
    }

    /// Saisie d'un formulaire de déclaration, telle que tapée.
    public struct Saisie: Equatable, Sendable {
        public var debut: String
        public var fin: String
        public var heureDebut: String
        public var heureFin: String
        public var natureCode: String?
        public var texteLibre: String
        public var finProvisoire: Bool

        public init(debut: String, fin: String, heureDebut: String = "", heureFin: String = "", natureCode: String? = nil,
                    texteLibre: String = "", finProvisoire: Bool = false) {
            self.debut = debut
            self.fin = fin
            self.heureDebut = heureDebut
            self.heureFin = heureFin
            self.natureCode = natureCode
            self.texteLibre = texteLibre
            self.finProvisoire = finProvisoire
        }
    }

    private static func chiffres(_ s: Substring) -> Bool { !s.isEmpty && s.allSatisfy { $0.isASCII && $0.isNumber } }

    /// `05/12/2026` (ou `5/12/2026`) → `2026-12-05` ; `nil` : illisible ou inexistant (année sur quatre chiffres).
    public static func jourDepuisSaisie(_ saisie: String) -> String? {
        let p = saisie.trimmingCharacters(in: .whitespaces).split(separator: "/", omittingEmptySubsequences: false)
        guard p.count == 3, (1...2).contains(p[0].count), (1...2).contains(p[1].count), p[2].count == 4,
              p.allSatisfy({ chiffres($0) }), let j = Int(p[0]), let m = Int(p[1]), let a = Int(p[2]) else { return nil }
        let c = DateComponents(calendar: calendrier, timeZone: fuseau, year: a, month: m, day: j)
        guard let d = calendrier.date(from: c) else { return nil }
        let r = calendrier.dateComponents([.year, .month, .day], from: d)
        guard r.year == a, r.month == m, r.day == j else { return nil } // 31/02 ne devient pas 03/03
        return String(format: "%04d-%02d-%02d", a, m, j)
    }

    /// `8:30`, `08h30`, `08:30` → `08:30:00` ; `nil` : illisible.
    public static func heureDepuisSaisie(_ saisie: String) -> String? {
        let t = saisie.trimmingCharacters(in: .whitespaces).lowercased().replacingOccurrences(of: "h", with: ":")
        let p = t.split(separator: ":", omittingEmptySubsequences: false)
        guard p.count == 2, (1...2).contains(p[0].count), p[1].count == 2, p.allSatisfy({ chiffres($0) }),
              let h = Int(p[0]), let m = Int(p[1]), (0...23).contains(h), (0...59).contains(m) else { return nil }
        return String(format: "%02d:%02d:00", h, m)
    }

    /// Texte tel que le serveur le recevra : une seule ligne, caractères de contrôle changés en espace.
    public static func net(_ s: String) -> String {
        var sortie = String.UnicodeScalarView()
        for u in s.unicodeScalars { sortie.append(u.properties.generalCategory == .control ? " " : u) }
        return String(sortie).trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// Longueur comptée comme le serveur (scalaires Unicode, pas graphèmes).
    private static func longueur(_ s: String) -> Int { net(s).unicodeScalars.count }

    /// Premier défaut de la saisie, dit simplement ; `nil` : recevable (le serveur reste juge).
    public static func erreur(_ s: Saisie, natures: [NatureAbsence]) -> String? {
        guard let d = jourDepuisSaisie(s.debut) else { return "Premier jour d'absence : écrivez-le comme 05/12/2026." }
        guard let f = jourDepuisSaisie(s.fin) else { return "Dernier jour d'absence : écrivez-le comme 05/12/2026." }
        if f < d { return "Le dernier jour ne peut pas précéder le premier." }
        let hd = !s.heureDebut.trimmingCharacters(in: .whitespaces).isEmpty
        let hf = !s.heureFin.trimmingCharacters(in: .whitespaces).isEmpty
        if hd != hf { return "Indiquez les deux heures (début et fin), ou aucune pour une journée entière." }
        if hd {
            guard let a = heureDepuisSaisie(s.heureDebut) else { return "Heure de début : écrivez-la comme 08:30." }
            guard let b = heureDepuisSaisie(s.heureFin) else { return "Heure de fin : écrivez-la comme 12:00." }
            if d == f && b <= a { return "Le même jour, la fin doit suivre le début." }
        }
        let libre = net(s.texteLibre)
        if !libre.isEmpty {
            guard let n = natures.first(where: { $0.code == s.natureCode }), n.texteLibrePermis else {
                return "Pas de précision écrite pour ce motif : choisissez-en un autre ou laissez vide."
            }
            if longueur(libre) > texteMax { return "Précision : \(texteMax) caractères au plus." }
        }
        return nil
    }

    /// Corps de `POST /personnels/absences` ; suppose `erreur` nulle.
    public static func corps(_ s: Saisie) -> DeclarerAbsenceBody {
        let libre = net(s.texteLibre)
        let heures = !s.heureDebut.trimmingCharacters(in: .whitespaces).isEmpty && !s.heureFin.trimmingCharacters(in: .whitespaces).isEmpty
        return DeclarerAbsenceBody(
            natureCode: (s.natureCode?.isEmpty ?? true) ? nil : s.natureCode,
            debut: jourDepuisSaisie(s.debut) ?? "",
            fin: jourDepuisSaisie(s.fin) ?? "",
            heureDebut: heures ? heureDepuisSaisie(s.heureDebut) : nil,
            heureFin: heures ? heureDepuisSaisie(s.heureFin) : nil,
            texteLibre: libre.isEmpty ? nil : libre,
            finProvisoire: s.finProvisoire)
    }

    /// Intention d'écriture (clé d'idempotence gardée après un échec incertain) : le même contenu, la même intention.
    public static func intention(_ c: DeclarerAbsenceBody) -> String {
        ["absence", c.natureCode ?? "", c.debut, c.fin, c.heureDebut ?? "", c.heureFin ?? "", c.texteLibre ?? "", String(c.finProvisoire)]
            .joined(separator: "\u{1F}")
    }

    public static func intentionChangerFin(_ action: String, _ id: String, _ c: ChangerFinAbsenceBody) -> String {
        [action, id, c.fin, c.heureFin ?? ""].joined(separator: "\u{1F}")
    }

    /// Corps de prolongation ou de reprise anticipée ; `nil` si la date est illisible.
    public static func corpsFin(_ saisie: String) -> ChangerFinAbsenceBody? {
        jourDepuisSaisie(saisie).map { ChangerFinAbsenceBody(fin: $0) }
    }

    public static func libelleEtat(_ etat: String) -> String {
        switch etat {
        case "signalee": return "Signalée par un collègue : à confirmer"
        case "declaree": return "Déclarée, en attente de la direction"
        case "en_instruction": return "En cours d'examen"
        case "validee": return "Validée"
        case "refusee": return "Refusée par la direction"
        case "prise_en_compte": return "Prise en compte"
        case "decision_employeur": return "En attente de la décision de l'employeur"
        case "contestee": return "Contestée"
        case "traitee": return "Traitée"
        case "close": return "Terminée"
        case "annulee": return "Annulée"
        default: return "État inconnu"
        }
    }

    /// États où l'agent peut encore prolonger ou écourter (table `modifier` du serveur).
    private static let etatsModifiables: Set<String> = ["signalee", "declaree", "en_instruction", "validee", "prise_en_compte", "decision_employeur", "traitee"]

    /// Instant d'un `DateTime<Utc>` du serveur (avec ou sans fraction de seconde).
    public static func instant(_ iso: String) -> Date? {
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withInternetDateTime]
        if let d = f.date(from: iso) { return d }
        f.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return f.date(from: iso)
    }

    /// L'agent annule la sienne **avant son début** (le serveur juge l'heure : ici, simple aide d'affichage).
    public static func peutAnnuler(_ a: AbsencePersonnel, maintenant: Date = Date()) -> Bool {
        (etatsModifiables.union(["refusee", "contestee"])).contains(a.etat) && (instant(a.debut).map { $0 > maintenant } ?? false)
    }

    public static func peutChangerFin(_ a: AbsencePersonnel, maintenant: Date = Date()) -> Bool {
        etatsModifiables.contains(a.etat) && (instant(a.fin).map { $0 > maintenant } ?? true)
    }

    public static func peutConfirmer(_ a: AbsencePersonnel) -> Bool { a.etat == "signalee" }

    /// Absence en cours ou à venir (les autres vont dans « Passées »).
    public static func estAVenir(_ a: AbsencePersonnel, maintenant: Date = Date()) -> Bool {
        a.etat != "annulee" && (instant(a.fin).map { $0 > maintenant } ?? true)
    }

    private static func jourFr(_ d: Date) -> String {
        let c = calendrier.dateComponents([.year, .month, .day], from: d)
        return String(format: "%02d/%02d/%04d", c.day ?? 0, c.month ?? 0, c.year ?? 0)
    }

    private static func heureFr(_ d: Date) -> String {
        let c = calendrier.dateComponents([.hour, .minute], from: d)
        return String(format: "%02d:%02d", c.hour ?? 0, c.minute ?? 0)
    }

    private static func estMinuit(_ d: Date) -> Bool {
        let c = calendrier.dateComponents([.hour, .minute, .second], from: d)
        return c.hour == 0 && c.minute == 0 && c.second == 0
    }

    /// Dernier jour réellement absent : la fin du serveur est **exclusive** (minuit du lendemain pour une journée entière).
    private static func dernierJour(_ fin: Date) -> Date {
        estMinuit(fin) ? (calendrier.date(byAdding: .day, value: -1, to: fin) ?? fin) : fin
    }

    /// La période en clair, en jour de l'établissement :
    /// `Du 05/12/2026 au 07/12/2026`, `Le 05/12/2026`, `Le 05/12/2026, de 08:30 à 12:00`.
    public static func periode(_ a: AbsencePersonnel) -> String { periode(debut: a.debut, fin: a.fin, finProvisoire: a.finProvisoire) }

    public static func periode(debut: String, fin: String, finProvisoire: Bool = false) -> String {
        guard let d = instant(debut), let f = instant(fin) else { return "Dates inconnues" }
        let jourEntier = estMinuit(d) && estMinuit(f)
        let j1 = jourFr(d)
        let j2 = jourFr(dernierJour(f))
        let suite = finProvisoire ? " (fin provisoire)" : ""
        if jourEntier && j1 == j2 { return "Le \(j1)\(suite)" }
        if jourEntier { return "Du \(j1) au \(j2)\(suite)" }
        if j1 == jourFr(f) { return "Le \(j1), de \(heureFr(d)) à \(heureFr(f))\(suite)" }
        return "Du \(j1) à \(heureFr(d)) au \(j2) à \(heureFr(f))\(suite)"
    }

    /// Dernier jour réellement absent, au format de saisie (pré-remplit « prolonger » / « reprendre plus tôt »).
    public static func dernierJourSaisie(_ a: AbsencePersonnel) -> String {
        guard let f = instant(a.fin) else { return "" }
        return jourFr(dernierJour(f))
    }

    /// Résumé court d'une absence pour une ligne de liste.
    public static func titre(_ a: AbsencePersonnel) -> String {
        if let n = a.natureLibelle, !n.isEmpty { return n }
        return "Absence"
    }

    // MARK: Absences de l'équipe (direction, valideurs, vie scolaire)

    public static let noteMax = 1000

    /// Jour de l'établissement (Paris) au format `AAAA-MM-JJ`.
    public static func aujourdhui(maintenant: Date = Date()) -> String {
        let c = calendrier.dateComponents([.year, .month, .day], from: maintenant)
        return String(format: "%04d-%02d-%02d", c.year ?? 0, c.month ?? 0, c.day ?? 0)
    }

    /// Jour suivant ou précédent d'un `AAAA-MM-JJ` ; `nil` si illisible.
    public static func jourDecale(_ iso: String, _ jours: Int) -> String? {
        let p = iso.split(separator: "-", omittingEmptySubsequences: false)
        guard p.count == 3, p[0].count == 4, p[1].count == 2, p[2].count == 2, p.allSatisfy({ chiffres($0) }),
              let a = Int(p[0]), let m = Int(p[1]), let j = Int(p[2]),
              let d = calendrier.date(from: DateComponents(calendar: calendrier, timeZone: fuseau, year: a, month: m, day: j)),
              let r = calendrier.date(byAdding: .day, value: jours, to: d) else { return nil }
        return aujourdhui(maintenant: r)
    }

    /// Le jour en clair (`lundi 07/12/2026`) pour l'en-tête de la liste.
    public static func jourLisible(_ iso: String) -> String {
        guard let fr = jourDepuisSaisie(String(iso.split(separator: "-").reversed().joined(separator: "/"))),
              fr == iso,
              let d = instant("\(iso)T12:00:00Z") else { return iso }
        var cal = calendrier
        cal.locale = Locale(identifier: "fr_FR")
        let noms = ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"]
        let jour = noms[(cal.component(.weekday, from: d) - 1 + 7) % 7]
        return "\(jour) \(jourFr(d))"
    }

    /// Une ligne de « qui est absent » : le nom, la période, et « à confirmer » tant que l'agent n'a pas confirmé.
    public static func ligneEquipe(_ a: AbsenceOrganisation) -> String {
        let nom = (a.agentLabel?.trimmingCharacters(in: .whitespaces)).flatMap { $0.isEmpty ? nil : $0 } ?? "Un agent"
        return nom + " · " + periode(debut: a.debut, fin: a.fin) + (a.confirmee ? "" : " · à confirmer")
    }

    /// L'absence attend une décision du valideur (états `declaree` et `en_instruction`).
    public static func peutDecider(_ a: AbsencePersonnel) -> Bool { a.etat == "declaree" || a.etat == "en_instruction" }

    /// Note de refus : facultative, 1 000 caractères au plus. `nil` : recevable.
    public static func erreurNote(_ note: String) -> String? {
        longueur(note) > noteMax ? "Note : \(noteMax) caractères au plus." : nil
    }

    public static func noteOuNil(_ note: String) -> String? {
        let n = net(note)
        return n.isEmpty ? nil : n
    }

    public static func intentionDecision(_ action: String, _ id: String, _ note: String? = nil) -> String {
        [action, id, note ?? ""].joined(separator: "\u{1F}")
    }
}
