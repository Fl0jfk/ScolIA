import Foundation

/// Annuaire interne et « Mon service » (personnels, socle 6, lot P12) : logique d'écran pure, miroir d'`Annuaire.kt`.
/// Le serveur décide de tout (droit `personnels.annuaire`, états visibles, jamais de téléphone) ; ici on prépare la
/// recherche et on dit les heures en clair.
public enum Annuaire {
    public static let rechercheMax = 100
    public static let limite = 50

    /// Recherche telle que le serveur la recevra : une ligne, caractères de contrôle changés en espace, bornée.
    public static func recherche(_ saisie: String) -> String {
        var sortie = String.UnicodeScalarView()
        for u in saisie.unicodeScalars { sortie.append(u.properties.generalCategory == .control ? " " : u) }
        let net = String(sortie).trimmingCharacters(in: .whitespacesAndNewlines)
        return String(net.unicodeScalars.prefix(rechercheMax).map { Character($0) })
    }

    /// Une ligne d'annuaire : le nom, la fonction ; un agent qui n'est pas en poste est dit.
    public static func ligne(_ a: AgentResume) -> String {
        var p = [a.nomAffiche]
        if let f = a.fonctionLibelle, !f.trimmingCharacters(in: .whitespaces).isEmpty { p.append(f) }
        switch a.etat {
        case "prevu": p.append("arrivée prévue")
        case "suspendu": p.append("accès suspendu")
        case "parti": p.append("parti")
        default: break
        }
        return p.joined(separator: " · ")
    }

    /// Heures en clair : `3 h`, `1,5 h`.
    public static func heures(_ h: Double) -> String {
        if h.truncatingRemainder(dividingBy: 1) == 0 { return "\(Int(h)) h" }
        var t = String(format: "%.2f", h).replacingOccurrences(of: ".", with: ",")
        while t.hasSuffix("0") { t.removeLast() }
        return "\(t) h"
    }

    private static func jour(_ iso: String?) -> String? {
        guard let iso, iso.count >= 10 else { return nil }
        let p = iso.prefix(10).split(separator: "-")
        return p.count == 3 ? "\(p[2])/\(p[1])/\(p[0])" : nil
    }

    /// Une ligne de service : `Mathématiques · 3 h par semaine · du 01/09/2026 au 04/07/2027`.
    public static func ligneService(_ s: ServiceAgent) -> String {
        var p = [s.matiereLibelle.isEmpty ? "Service" : s.matiereLibelle]
        if let h = s.heuresHebdo { p.append("\(heures(h)) par semaine") } else if let h = s.heuresAnnuelles { p.append("\(heures(h)) par an") }
        switch (jour(s.du), jour(s.au)) {
        case let (d?, a?): p.append("du \(d) au \(a)")
        case let (d?, nil): p.append("depuis le \(d)")
        case let (nil, a?): p.append("jusqu'au \(a)")
        default: break
        }
        if s.vacant { p.append("sans intervenant") }
        return p.joined(separator: " · ")
    }

    /// Heures attribuées et dues : `18 h attribuées sur 18 h dues`, ou sans la part due si elle n'est pas renseignée.
    public static func bilanHeures(_ m: MesServices) -> String {
        if let d = m.heuresDues { return "\(heures(m.heuresAttribuees)) attribuées sur \(heures(d)) dues" }
        return "\(heures(m.heuresAttribuees)) attribuées"
    }

    public static func libelleAlerte(_ code: String) -> String {
        switch code {
        case "hors_engagement": return "Un service dépasse votre engagement."
        case "heures_depassees": return "Vous avez plus d'heures attribuées que d'heures dues."
        case "doublon_probable": return "Deux services se ressemblent : à vérifier avec la direction."
        case "vacant": return "Un service n'a pas d'intervenant."
        default: return "Point à vérifier avec la direction."
        }
    }
}
