import Foundation

// Discipline : vue famille (socle 13, lot D3c), miroir de `FamilleDiscipline.kt`. Sources : `ent-types/src/discipline_d3.rs`
// (`ProcedureFamilleDto`), routes de `ent-api/src/discipline_d3.rs`. Données sensibles : lues à chaque ouverture auprès du
// serveur (jamais via le cache hors ligne), jamais dans les journaux. Le serveur décide de tout : ce qui est visible, la
// date de remise des pièces, la recevabilité des observations. La remise des pièces est confirmée par la passkey de la
// session (le serveur le sait).

public struct PieceFamille: Decodable, Equatable, Identifiable, Sendable {
    public var id: String { exemplaireId }
    public let exemplaireId: String
    public let nature: String
    public let titre: String
    public let contenu: String
    public let vosDroits: String
    public let emiseLe: String
    public let mode: String
    public let etat: String
    public init(exemplaireId: String, nature: String, titre: String, contenu: String = "", vosDroits: String = "",
                emiseLe: String, mode: String = "", etat: String) {
        self.exemplaireId = exemplaireId; self.nature = nature; self.titre = titre; self.contenu = contenu
        self.vosDroits = vosDroits; self.emiseLe = emiseLe; self.mode = mode; self.etat = etat
    }
}

public struct SanctionFamille: Decodable, Equatable, Sendable {
    public let categorie: String
    public let libelle: String
    public let dureeJours: Int?
    public let debut: String?
    public let fin: String?
    public let sursis: String
    public let decisionLe: String
    public let recoursJusquAu: String?
    public let effacePrevuLe: String?
}

/// Ce que la famille a déjà déposé (le serveur ne rend ici que ses propres dépôts).
public struct DefenseFamille: Decodable, Equatable, Identifiable, Sendable {
    public let id: String
    public let nature: String
    public let parLaFamille: Bool?
    public let texte: String?
    public let creeLe: String
}

/// `GET /eleves/{id}/discipline/procedures-famille`.
public struct ProcedureFamille: Decodable, Equatable, Identifiable, Sendable {
    public let id: String
    public let numero: String
    public let etat: String
    public let qualite: String?
    public let faitsReproches: String?
    public let notificationEffectiveLe: String?
    public let finDelaiDefense: String?
    public let decisionPossibleLe: String?
    public let peutDeposer: Bool
    public let pieces: [PieceFamille]
    public let mesObservations: [DefenseFamille]
    public let sanction: SanctionFamille?
}

/// `POST /discipline/procedures/{id}/observations`.
public struct ObservationsBody: Codable, Equatable, Sendable {
    public let nature: String
    public let texte: String
    public init(nature: String, texte: String) { self.nature = nature; self.texte = texte }
}

public extension ApiClient {
    func proceduresFamille(_ eleveId: String) async throws -> [ProcedureFamille] {
        try await get("/eleves/\(seg(eleveId))/discipline/procedures-famille")
    }

    /// Confirmée par la passkey de la session ; une clé neuve à chaque ouverture.
    func ouvrirPieces(_ procedureId: String) async throws -> ProcedureFamille {
        try decoder(try await envoyer("POST", "/discipline/procedures/\(seg(procedureId))/famille/ouvrir", corps: Data("{}".utf8)))
    }

    func deposerObservations(_ procedureId: String, _ corps: ObservationsBody, cle: String? = nil) async throws -> DefenseFamille {
        try decoder(try await envoyer("POST", "/discipline/procedures/\(seg(procedureId))/observations",
                                      corps: try Self.encodeur.encode(corps), cle: cle))
    }
}

/// Logique d'écran pure. Aucune règle métier : le serveur valide.
public enum FamilleDiscipline {
    public static let texteMax = 4000
    /// Chemins de ce lot : aucune lecture ne doit passer par le cache hors ligne.
    public static let prefixeChemins = "/discipline/"

    /// Ce que la famille peut déposer, dans l'ordre d'affichage (code, libellé).
    public static let depots: [(code: String, libelle: String)] = [
        ("ecrite", "Mes observations écrites"),
        ("rendez_vous_demande", "Je demande à être reçu(e)"),
    ]

    /// Après une erreur de transport l'issue est incertaine ; un rejeu de la même clé est sans danger.
    public static let messageCoupure = "La connexion a échoué : votre message n'est peut-être pas parti. Rouvrez la procédure pour le vérifier avant de le renvoyer."

    public static func net(_ s: String) -> String { s.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// `nil` : recevable. Le serveur reste juge (délai de défense, droit de déposer).
    public static func erreurObservations(nature: String, texte: String) -> String? {
        let n = net(texte).unicodeScalars.count
        if nature.isEmpty { return "Choisissez ce que vous déposez." }
        if n == 0 { return "Écrivez votre message." }
        if n > texteMax { return "Un message de \(texteMax) caractères au plus." }
        return nil
    }

    public static func corpsObservations(nature: String, texte: String) -> ObservationsBody {
        ObservationsBody(nature: nature, texte: net(texte))
    }

    public static func intention(_ procedureId: String, _ corps: ObservationsBody) -> String {
        "observations:\(procedureId)\u{1F}\(corps.nature)\u{1F}\(corps.texte)"
    }

    /// Lecture de la procédure par la famille, en mots simples. Une valeur inconnue est rendue telle quelle.
    public static func libelleEtat(_ code: String) -> String {
        switch code {
        case "engagee", "information_emise": return "En cours : vous pouvez présenter votre défense"
        case "conseil_saisi": return "Le conseil de discipline est saisi"
        case "decidee", "notifiee": return "Décision prise"
        case "classee": return "Classée : aucune sanction"
        case "abandonnee": return "Abandonnée"
        case "suspendue": return "Suspendue"
        default: return code
        }
    }

    public static func libelleRemise(_ code: String) -> String {
        switch code {
        case "emise": return "À remettre"
        case "presentee": return "Présentée"
        case "avisee": return "Avisée"
        case "distribuee": return "Distribuée"
        case "non_reclamee": return "Non réclamée"
        case "retournee": return "Retournée"
        case "refusee": return "Refusée"
        default: return code
        }
    }

    public static func libelleDepot(_ nature: String) -> String {
        depots.first { $0.code == nature }?.libelle ?? nature
    }

    /// Des pièces à ouvrir : la remise est datée par l'ouverture, pas par l'émission.
    public static func piecesAOuvrir(_ p: ProcedureFamille) -> Bool { p.pieces.contains { $0.etat == "emise" } }

    /// Une procédure close n'appelle plus d'action de la famille.
    public static func close(_ etat: String) -> Bool { ["notifiee", "classee", "abandonnee"].contains(etat) }
}
