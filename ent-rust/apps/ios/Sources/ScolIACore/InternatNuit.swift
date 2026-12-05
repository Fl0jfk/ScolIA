import Foundation

// Internat, appel de nuit du surveillant (socle 41, lot I6 ; mobile), miroir d'`InternatNuit.kt`. Sources :
// `ent-types/src/internat_nuit.rs`. Le serveur décide de tout : liste figée à l'ouverture, droit `internat.appel`,
// conflits de pointage, cas ouverts à la clôture. Rien n'est gardé hors ligne (`/internat/`). Restent sur le web :
// validation, correction d'un appel clos ou validé (motif obligatoire, R-IT17), « tous présents » d'une chambre,
// nuits exceptionnelles, retraits, transmission, cas.

public struct AppelNuit: Decodable, Equatable, Identifiable, Sendable {
    public let id: String
    public let nuit: String
    public let typeAppel: String
    public let perimetre: String
    /// `ouvert`, `clos`, `valide`.
    public let etat: String
    public let aPosteriori: Bool
    public let nbAttendus: Int
    public let nbEcarts: Int?
    public let complement: Int

    enum CodingKeys: String, CodingKey { case id, nuit, typeAppel, perimetre, etat, aPosteriori, nbAttendus, nbEcarts, complement }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        nuit = try c.decode(String.self, forKey: .nuit)
        typeAppel = try c.decode(String.self, forKey: .typeAppel)
        perimetre = try c.decode(String.self, forKey: .perimetre)
        etat = try c.decode(String.self, forKey: .etat)
        aPosteriori = try c.decodeIfPresent(Bool.self, forKey: .aPosteriori) ?? false
        nbAttendus = try c.decodeIfPresent(Int.self, forKey: .nbAttendus) ?? 0
        nbEcarts = try c.decodeIfPresent(Int.self, forKey: .nbEcarts)
        complement = try c.decodeIfPresent(Int.self, forKey: .complement) ?? 0
    }

    public init(id: String, nuit: String = "", typeAppel: String = "soir", perimetre: String = "internat", etat: String,
                aPosteriori: Bool = false, nbAttendus: Int = 0, nbEcarts: Int? = nil, complement: Int = 0) {
        self.id = id; self.nuit = nuit; self.typeAppel = typeAppel; self.perimetre = perimetre; self.etat = etat
        self.aPosteriori = aPosteriori; self.nbAttendus = nbAttendus; self.nbEcarts = nbEcarts; self.complement = complement
    }
}

public struct LigneAppelNuit: Decodable, Equatable, Identifiable, Sendable {
    public var id: String { eleveId }
    public let eleveId: String
    /// Absents pour un élève protégé caché à ce lecteur.
    public let nom: String?
    public let prenom: String?
    public let protege: Bool
    public let chambreCode: String?
    public let litNumero: Int?
    /// `attendu`, `ajoute`, `retire`, `non_attendu`.
    public let statut: String
    public let marque: String?
    public let conflit: Bool
    public let marquesEnConflit: [String]
    public let renvoiInfirmerie: Bool
    public let corrige: Bool

    enum CodingKeys: String, CodingKey {
        case eleveId, nom, prenom, protege, chambreCode, litNumero, statut, marque, conflit, marquesEnConflit, renvoiInfirmerie, corrige
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        eleveId = try c.decode(String.self, forKey: .eleveId)
        nom = try c.decodeIfPresent(String.self, forKey: .nom)
        prenom = try c.decodeIfPresent(String.self, forKey: .prenom)
        protege = try c.decodeIfPresent(Bool.self, forKey: .protege) ?? false
        chambreCode = try c.decodeIfPresent(String.self, forKey: .chambreCode)
        litNumero = try c.decodeIfPresent(Int.self, forKey: .litNumero)
        statut = try c.decodeIfPresent(String.self, forKey: .statut) ?? "attendu"
        marque = try c.decodeIfPresent(String.self, forKey: .marque)
        conflit = try c.decodeIfPresent(Bool.self, forKey: .conflit) ?? false
        marquesEnConflit = try c.decodeIfPresent([String].self, forKey: .marquesEnConflit) ?? []
        renvoiInfirmerie = try c.decodeIfPresent(Bool.self, forKey: .renvoiInfirmerie) ?? false
        corrige = try c.decodeIfPresent(Bool.self, forKey: .corrige) ?? false
    }
}

public struct VueAppelNuit: Decodable, Equatable, Sendable {
    public let appel: AppelNuit
    public let lignes: [LigneAppelNuit]
    public let nbPointes: Int
    public let ecartsAvecAttenduActuel: [String]

    enum CodingKeys: String, CodingKey { case appel, lignes, nbPointes, ecartsAvecAttenduActuel }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        appel = try c.decode(AppelNuit.self, forKey: .appel)
        lignes = try c.decodeIfPresent([LigneAppelNuit].self, forKey: .lignes) ?? []
        nbPointes = try c.decodeIfPresent(Int.self, forKey: .nbPointes) ?? 0
        ecartsAvecAttenduActuel = try c.decodeIfPresent([String].self, forKey: .ecartsAvecAttenduActuel) ?? []
    }
}

public struct OuvertureAppelBody: Encodable, Equatable, Sendable {
    public let nuit: String?
    public let typeAppel: String
    public let perimetre: String
    public let complementaire: Bool
    public init(nuit: String? = nil, typeAppel: String, perimetre: String = "internat", complementaire: Bool = false) {
        self.nuit = nuit; self.typeAppel = typeAppel; self.perimetre = perimetre; self.complementaire = complementaire
    }
}

struct PointageBody: Encodable { let eleveId: String; let marque: String }

public struct ResultatPointage: Decodable, Equatable, Sendable {
    public let eleveId: String
    public let marque: String
    public let conflit: Bool
    public let renvoiInfirmerie: Bool

    enum CodingKeys: String, CodingKey { case eleveId, marque, conflit, renvoiInfirmerie }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        eleveId = try c.decode(String.self, forKey: .eleveId)
        marque = try c.decode(String.self, forKey: .marque)
        conflit = try c.decodeIfPresent(Bool.self, forKey: .conflit) ?? false
        renvoiInfirmerie = try c.decodeIfPresent(Bool.self, forKey: .renvoiInfirmerie) ?? false
    }
}

public struct ResultatCloture: Decodable, Equatable, Sendable {
    public let appel: AppelNuit
    public let casOuverts: [String]

    enum CodingKeys: String, CodingKey { case appel, casOuverts }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        appel = try c.decode(AppelNuit.self, forKey: .appel)
        casOuverts = try c.decodeIfPresent([String].self, forKey: .casOuverts) ?? []
    }

    public init(appel: AppelNuit, casOuverts: [String]) { self.appel = appel; self.casOuverts = casOuverts }
}

public extension ApiClient {
    func appelsNuit(_ nuit: String) async throws -> [AppelNuit] { try await get("/internat/appels?nuit=\(seg(nuit))") }

    func ouvrirAppelNuit(_ corps: OuvertureAppelBody, cle: String? = nil) async throws -> VueAppelNuit {
        try decoder(try await envoyer("POST", "/internat/appels", corps: try Self.encodeur.encode(corps), cle: cle))
    }

    func vueAppelNuit(_ id: String) async throws -> VueAppelNuit { try await get("/internat/appels/\(seg(id))") }

    func pointerNuit(_ appelId: String, eleveId: String, marque: String, cle: String? = nil) async throws -> ResultatPointage {
        try decoder(try await envoyer("POST", "/internat/appels/\(seg(appelId))/pointages",
                                      corps: try Self.encodeur.encode(PointageBody(eleveId: eleveId, marque: marque)), cle: cle))
    }

    func cloturerAppelNuit(_ appelId: String, cle: String? = nil) async throws -> ResultatCloture {
        try decoder(try await envoyer("POST", "/internat/appels/\(seg(appelId))/cloture", corps: Data("{}".utf8), cle: cle))
    }
}

/// Logique d'écran pure (testée hors iOS). Aucune règle métier : le serveur valide.
public enum InternatNuit {
    /// Marques du pointage rapide, dans l'ordre d'affichage. Les autres restent sur le web.
    public static let marques = ["present", "absent", "activite", "infirmerie", "parti", "retard"]
    public static let typesAppel = ["soir", "arrivee", "etude", "extinction", "ronde", "matin", "rassemblement"]

    public static func libelleMarque(_ m: String?) -> String {
        switch m {
        case nil: return "Pas encore pointé"
        case "present": return "Présent"
        case "absent": return "Absent"
        case "activite": return "En activité"
        case "infirmerie": return "À l'infirmerie"
        case "parti": return "Parti"
        case "non_attendu_present": return "Présent (non attendu)"
        case "vu": return "Vu"
        case "retard": return "En retard"
        default: return m ?? ""
        }
    }

    public static func libelleType(_ t: String) -> String {
        switch t {
        case "arrivee": return "Arrivée"
        case "etude": return "Étude"
        case "soir": return "Appel du soir"
        case "extinction": return "Extinction"
        case "ronde": return "Ronde"
        case "matin": return "Appel du matin"
        case "rassemblement": return "Rassemblement"
        default: return t
        }
    }

    public static func libelleEtat(_ e: String) -> String {
        switch e {
        case "ouvert": return "Ouvert"
        case "clos": return "Clos"
        case "valide": return "Validé"
        default: return e
        }
    }

    /// Un appel de nuit commencé avant 6 h appartient à la nuit de la veille (la nuit se date du soir).
    public static func nuitEnCours(annee: Int, mois: Int, jour: Int, heure: Int) -> String {
        let (a, m, j) = heure >= 6 ? (annee, mois, jour) : jourPrecedent(annee, mois, jour)
        return String(format: "%04d-%02d-%02d", a, m, j)
    }

    private static func jourPrecedent(_ a: Int, _ m: Int, _ j: Int) -> (Int, Int, Int) {
        if j > 1 { return (a, m, j - 1) }
        let mp = m == 1 ? 12 : m - 1
        let ap = m == 1 ? a - 1 : a
        let bissextile = (ap % 4 == 0 && ap % 100 != 0) || ap % 400 == 0
        let dernier: Int
        switch mp {
        case 2: dernier = bissextile ? 29 : 28
        case 4, 6, 9, 11: dernier = 30
        default: dernier = 31
        }
        return (ap, mp, dernier)
    }

    /// Identité affichable : jamais d'identité inventée pour un élève protégé caché.
    public static func nomAffiche(_ l: LigneAppelNuit) -> String {
        let n = [l.prenom, l.nom].compactMap { $0 }.joined(separator: " ").trimmingCharacters(in: .whitespaces)
        return n.isEmpty ? "Élève (identité masquée)" : n
    }

    public static func placeAffichee(_ l: LigneAppelNuit) -> String? {
        guard let c = l.chambreCode else { return nil }
        if let lit = l.litNumero { return "\(c) · lit \(lit)" }
        return c
    }

    /// Chambre puis lit puis nom, pour suivre la ronde ; sans chambre à la fin.
    public static func ordonner(_ lignes: [LigneAppelNuit]) -> [LigneAppelNuit] {
        lignes.sorted { a, b in
            if (a.chambreCode == nil) != (b.chambreCode == nil) { return a.chambreCode != nil }
            if (a.chambreCode ?? "") != (b.chambreCode ?? "") { return (a.chambreCode ?? "") < (b.chambreCode ?? "") }
            let la = a.litNumero ?? Int.max, lb = b.litNumero ?? Int.max
            if la != lb { return la < lb }
            return nomAffiche(a) < nomAffiche(b)
        }
    }

    public static func restants(_ v: VueAppelNuit) -> [LigneAppelNuit] { v.lignes.filter { $0.marque == nil } }

    public static func progression(_ v: VueAppelNuit) -> String { "\(v.nbPointes) / \(v.lignes.count) pointés" }

    /// Le pointage rapide ne vaut que sur un appel ouvert ; clos ou validé : correction sur le web (motif obligatoire).
    public static func peutPointer(_ a: AppelNuit) -> Bool { a.etat == "ouvert" }
    public static func peutCloturer(_ a: AppelNuit) -> Bool { a.etat == "ouvert" }

    /// Lignes à relire avant de clôturer : conflits entre surveillants, et écarts avec l'attendu du moment.
    public static func aSurveiller(_ v: VueAppelNuit) -> [LigneAppelNuit] {
        v.lignes.filter { $0.conflit || v.ecartsAvecAttenduActuel.contains($0.eleveId) }
    }

    public static func intentionOuverture(_ c: OuvertureAppelBody) -> String {
        "internat-appel-ouvre:\(c.nuit ?? "")\u{1F}\(c.typeAppel)\u{1F}\(c.perimetre)\u{1F}\(c.complementaire)"
    }
    public static func intentionPointage(_ appelId: String, _ eleveId: String, _ marque: String) -> String { "internat-pointe:\(appelId)\u{1F}\(eleveId)\u{1F}\(marque)" }
    public static func intentionCloture(_ appelId: String) -> String { "internat-cloture:\(appelId)" }

    public static func messageCloture(_ r: ResultatCloture) -> String {
        r.casOuverts.isEmpty ? "Appel clos." : "Appel clos : \(r.casOuverts.count) cas ouvert\(r.casOuverts.count > 1 ? "s" : "") à suivre sur le web."
    }
}
