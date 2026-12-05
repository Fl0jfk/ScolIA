import Foundation

/// « Noter un fait » (discipline, socle 13, lot D1) : logique d'écran pure, miroir d'`NoterFait.kt`. Le serveur décide de
/// tout (droit `discipline.observer`, portée sur l'élève, contenu visible de la famille) ; ici on borne la saisie et on
/// dit les choses en clair. La visibilité n'est envoyée que si le professeur a choisi : sinon le réglage de
/// l'établissement s'applique.
public enum NoterFait {
    public static let texteMax = 300
    public static let messageCoupure = "Le fait n'est peut-être pas parti. Réessaie : il ne sera pas noté deux fois."

    public enum Sens: String, CaseIterable, Sendable {
        case positive, negative
        public var libelle: String { self == .positive ? "Positive" : "À signaler" }
    }

    public static func texte(_ saisie: String) -> String { saisie.trimmingCharacters(in: .whitespacesAndNewlines) }

    public static func erreurTexte(_ saisie: String) -> String? {
        let t = texte(saisie)
        if t.isEmpty { return "Écris ce que tu as constaté." }
        if t.unicodeScalars.count > texteMax { return "\(texteMax) caractères au plus." }
        return nil
    }

    /// Catégories proposées : les actives seulement, dans l'ordre de l'établissement.
    public static func categories(_ liste: [CategorieFait]) -> [CategorieFait] {
        liste.filter(\.actif).sorted { ($0.ordre, $0.libelle) < ($1.ordre, $1.libelle) }
    }

    /// Corps à envoyer ; `nil` si la saisie est invalide.
    public static func corps(eleveId: String, sens: Sens, categorieId: String?, texte saisie: String, visibleFamille: Bool?) -> ObservationBody? {
        guard erreurTexte(saisie) == nil else { return nil }
        return ObservationBody(eleves: [eleveId], sens: sens.rawValue, categorieId: categorieId, texte: texte(saisie), visibleFamille: visibleFamille)
    }

    public static func confirmation(sens: Sens, visibleFamille: Bool?, nom: String) -> String {
        let famille: String
        switch visibleFamille {
        case true?: famille = "La famille le verra."
        case false?: famille = "La famille ne le verra pas."
        case nil: famille = sens == .positive ? "La famille le verra, sauf réglage contraire de l'établissement." : "La famille ne le verra pas, sauf réglage contraire de l'établissement."
        }
        return "Noter ce fait pour \(nom) ? \(famille)"
    }
}
