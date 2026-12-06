import Foundation

// Factures et solde de la famille (socle 24, lecture seule), miroir de `Finances.kt`. Source :
// `ent-types/src/finances.rs` (`EspaceFamilleFinancesDto`, `CompteFoyerDto`, `FactureResumeDto`, `EcheanceFoyerDto`,
// `EcheanceDto`, `MandatResumeDto`). Le serveur ne rend que les foyers dont l'appelant est payeur ; l'IBAN arrive déjà
// masqué. Aucun paiement, aucun mandat, aucune demande de répartition depuis le mobile (D-003). Données financières :
// jamais en cache hors ligne.

public struct FactureResume: Decodable, Equatable, Sendable {
    public let id: String
    public let numero: String
    public let typePiece: String
    public let statut: String
    public let libelle: String
    public let anneeScolaire: String?
    public let totalCentimes: Int64
    public let regleCentimes: Int64
    public let resteCentimes: Int64
    public let emiseAt: String?

    public init(id: String, numero: String = "", typePiece: String = "facture", statut: String = "", libelle: String = "",
                anneeScolaire: String? = nil, totalCentimes: Int64 = 0, regleCentimes: Int64 = 0, resteCentimes: Int64 = 0,
                emiseAt: String? = nil) {
        self.id = id; self.numero = numero; self.typePiece = typePiece; self.statut = statut; self.libelle = libelle
        self.anneeScolaire = anneeScolaire; self.totalCentimes = totalCentimes; self.regleCentimes = regleCentimes
        self.resteCentimes = resteCentimes; self.emiseAt = emiseAt
    }
}

public struct EcheanceFinances: Decodable, Equatable, Sendable {
    public let rang: Int
    public let libelle: String
    public let dateEcheance: String
    public let montantCentimes: Int64
    public let couvertCentimes: Int64
    /// `payee`, `en_retard` ou `a_venir`.
    public let etat: String
    public let prelevement: String?

    public init(rang: Int = 0, libelle: String = "", dateEcheance: String, montantCentimes: Int64 = 0, couvertCentimes: Int64 = 0,
                etat: String = "a_venir", prelevement: String? = nil) {
        self.rang = rang; self.libelle = libelle; self.dateEcheance = dateEcheance; self.montantCentimes = montantCentimes
        self.couvertCentimes = couvertCentimes; self.etat = etat; self.prelevement = prelevement
    }
}

public struct EcheanceFoyer: Decodable, Equatable, Sendable {
    public let factureNumero: String
    public let echeance: EcheanceFinances
    public init(factureNumero: String = "", echeance: EcheanceFinances) { self.factureNumero = factureNumero; self.echeance = echeance }
}

public struct MandatResume: Decodable, Equatable, Sendable {
    public let ibanMasque: String
    public let titulaire: String
    public let statut: String
    public init(ibanMasque: String = "", titulaire: String = "", statut: String = "") {
        self.ibanMasque = ibanMasque; self.titulaire = titulaire; self.statut = statut
    }
}

public struct CompteFoyer: Decodable, Equatable, Sendable {
    public let foyerId: String
    public let foyer: String
    /// `prelevement` ou `manuel`.
    public let modePaiement: String
    /// Positif : la famille doit ce montant ; négatif ou nul : rien à payer.
    public let soldeCentimes: Int64
    public let creditCentimes: Int64
    public let factures: [FactureResume]
    public let echeances: [EcheanceFoyer]
    public let mandats: [MandatResume]

    public init(foyerId: String, foyer: String = "", modePaiement: String = "manuel", soldeCentimes: Int64 = 0, creditCentimes: Int64 = 0,
                factures: [FactureResume] = [], echeances: [EcheanceFoyer] = [], mandats: [MandatResume] = []) {
        self.foyerId = foyerId; self.foyer = foyer; self.modePaiement = modePaiement; self.soldeCentimes = soldeCentimes
        self.creditCentimes = creditCentimes; self.factures = factures; self.echeances = echeances; self.mandats = mandats
    }
}

public struct EspaceFinancesFamille: Decodable, Equatable, Sendable {
    public let comptes: [CompteFoyer]
    public init(comptes: [CompteFoyer] = []) { self.comptes = comptes }
}

public extension ApiClient {
    func financesFamille() async throws -> EspaceFinancesFamille { try await get("/finances/famille") }
}

/// Logique d'écran pure. Aucune règle métier : le serveur calcule soldes et échéances.
public enum FinancesFamille {
    /// « 1 234,56 € » (espace insécable avant le symbole et entre les milliers), sans dépendre de la locale.
    public static func euros(_ centimes: Int64) -> String {
        let signe = centimes < 0 ? "-" : ""
        let abs = centimes < 0 ? -centimes : centimes
        let chiffres = Array(String(abs / 100))
        var groupes: [String] = []
        var fin = chiffres.count
        while fin > 0 {
            let debut = max(0, fin - 3)
            groupes.insert(String(chiffres[debut..<fin]), at: 0)
            fin = debut
        }
        let cents = abs % 100
        return "\(signe)\(groupes.joined(separator: "\u{00A0}")),\(cents < 10 ? "0" : "")\(cents)\u{00A0}€"
    }

    public static func libelleSolde(_ c: CompteFoyer) -> String {
        if c.soldeCentimes > 0 { return "Reste à payer : \(euros(c.soldeCentimes))" }
        if c.creditCentimes > 0 { return "Rien à payer · crédit de \(euros(c.creditCentimes))" }
        return "Rien à payer"
    }

    public static func libelleMode(_ m: String) -> String {
        switch m {
        case "prelevement": return "Prélèvement"
        case "manuel": return "Paiement manuel"
        default: return "Mode de paiement inconnu"
        }
    }

    public static func libelleStatut(_ f: FactureResume) -> String {
        if f.typePiece == "avoir" { return "Avoir" }
        let etat: String
        switch f.statut {
        case "emise": etat = "à régler"
        case "soldee": etat = "réglée"
        case "annulee": etat = "annulée"
        default: etat = f.statut.replacingOccurrences(of: "_", with: " ")
        }
        return etat.isEmpty ? "Facture" : "Facture \(etat)"
    }

    public static func libelleEtatEcheance(_ etat: String) -> String {
        switch etat {
        case "payee": return "Payée"
        case "en_retard": return "En retard"
        case "a_venir": return "À venir"
        default: return "État inconnu"
        }
    }

    /// Brouillons : pièces non émises, jamais montrées à la famille même si le serveur en rendait une.
    public static func facturesVisibles(_ c: CompteFoyer) -> [FactureResume] {
        c.factures.filter { $0.statut != "brouillon" }.sorted { ($0.emiseAt ?? "") > ($1.emiseAt ?? "") }
    }

    /// Échéances à régler (non payées), les plus anciennes d'abord : les retards se lisent en premier.
    public static func echeancesARegler(_ c: CompteFoyer) -> [EcheanceFoyer] {
        c.echeances.filter { $0.echeance.etat != "payee" }.sorted { $0.echeance.dateEcheance < $1.echeance.dateEcheance }
    }

    public static func enRetard(_ c: CompteFoyer) -> Bool { c.echeances.contains { $0.echeance.etat == "en_retard" } }
}
