import Foundation

// Inclusion (socle 35, lot IN10a), miroir de `Inclusion.kt`. Sources : `ent-db/src/inclusion_in3b.rs`,
// `inclusion_in4a.rs`, `inclusion_in11b.rs`. Aménagements et notes d'accompagnement = santé indirecte : jamais en
// cache hors ligne, jamais dans les journaux (`docs/socles/35_INCLUSION_IN10A_CONCEPTION.md`).

/// Plage d'accompagnement : `jourSemaine` de 1 (lundi) à 7 ; `debut` et `fin` au format `HH:MM:SS`.
public struct PlageAccompagnement: Codable, Equatable, Sendable {
    public let nature: String
    public let jourSemaine: Int
    public let debut: String
    public let fin: String
    public init(nature: String, jourSemaine: Int, debut: String, fin: String) {
        self.nature = nature; self.jourSemaine = jourSemaine; self.debut = debut; self.fin = fin
    }
}

public struct MesureServie: Codable, Equatable, Sendable {
    public let code: String
    public let libelle: String
    public init(code: String, libelle: String) { self.code = code; self.libelle = libelle }
}

/// `GET /inclusion/mes-accompagnes` : un élève accompagné par l'AESH connecté.
public struct MonAccompagne: Decodable, Equatable, Identifiable, Sendable {
    public var id: String { accompagnementId }
    public let accompagnementId: String
    public let eleveId: String
    public let nom: String
    public let prenom: String
    public let typeAccompagnement: String
    public let plages: [PlageAccompagnement]
    public let mesures: [MesureServie]

    enum CodingKeys: String, CodingKey { case accompagnementId, eleveId, nom, prenom, typeAccompagnement, plages, mesures }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        accompagnementId = try c.decode(String.self, forKey: .accompagnementId)
        eleveId = try c.decode(String.self, forKey: .eleveId)
        nom = try c.decode(String.self, forKey: .nom)
        prenom = try c.decode(String.self, forKey: .prenom)
        typeAccompagnement = try c.decode(String.self, forKey: .typeAccompagnement)
        plages = try c.decodeIfPresent([PlageAccompagnement].self, forKey: .plages) ?? []
        mesures = try c.decodeIfPresent([MesureServie].self, forKey: .mesures) ?? []
    }

    public init(accompagnementId: String, eleveId: String, nom: String, prenom: String, typeAccompagnement: String,
                plages: [PlageAccompagnement] = [], mesures: [MesureServie] = []) {
        self.accompagnementId = accompagnementId; self.eleveId = eleveId; self.nom = nom; self.prenom = prenom
        self.typeAccompagnement = typeAccompagnement; self.plages = plages; self.mesures = mesures
    }
}

/// `GET /inclusion/accompagnements/{id}/notes`.
public struct NoteAccompagnement: Decodable, Equatable, Identifiable, Sendable {
    public let id: String
    public let creeLe: String
    public let texte: String
    public init(id: String, creeLe: String, texte: String) { self.id = id; self.creeLe = creeLe; self.texte = texte }
}

public struct NouvelleNoteBody: Codable, Equatable, Sendable {
    public let texte: String
    public init(texte: String) { self.texte = texte }
}

public struct CreeBody: Decodable, Equatable, Sendable {
    public let id: String
}

struct AccuserLectureBody: Encodable { let eleveId: String }

/// `POST /inclusion/mesures/retour` : l'avis de l'élève sur une mesure (`aide`, `gene` ou `ne_sait_pas`).
public struct DonnerRetourBody: Encodable, Equatable, Sendable {
    public let eleveId: String
    public let code: String
    public let avis: String
    public init(eleveId: String, code: String, avis: String) { self.eleveId = eleveId; self.code = code; self.avis = avis }
}

/// `GET /inclusion/mes-mesures?eleve=` : `avis` reste vide pour la famille (confidentialité de l'élève).
public struct MaMesure: Decodable, Equatable, Sendable {
    public let code: String
    public let libelle: String
    public let explication: String
    public let avis: String?

    enum CodingKeys: String, CodingKey { case code, libelle, explication, avis }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        code = try c.decode(String.self, forKey: .code)
        libelle = try c.decode(String.self, forKey: .libelle)
        explication = try c.decodeIfPresent(String.self, forKey: .explication) ?? ""
        avis = try c.decodeIfPresent(String.self, forKey: .avis)
    }

    public init(code: String, libelle: String, explication: String = "", avis: String? = nil) {
        self.code = code; self.libelle = libelle; self.explication = explication; self.avis = avis
    }
}

public extension ApiClient {
    func mesAccompagnes() async throws -> [MonAccompagne] { try await get("/inclusion/mes-accompagnes") }

    func notesAccompagnement(_ accompagnementId: String) async throws -> [NoteAccompagnement] {
        try await get("/inclusion/accompagnements/\(seg(accompagnementId))/notes")
    }

    func noterAccompagnement(_ accompagnementId: String, _ corps: NouvelleNoteBody, cle: String? = nil) async throws -> CreeBody {
        try decoder(try await envoyer("POST", "/inclusion/accompagnements/\(seg(accompagnementId))/notes",
                                      corps: try Self.encodeur.encode(corps), cle: cle))
    }

    /// Professeur : ouvre les mesures de l'élève et accuse lecture. Une clé neuve à chaque ouverture (jamais rejouée).
    func lireMesures(_ eleveId: String) async throws -> [MesureServie] {
        try decoder(try await envoyer("POST", "/inclusion/mesures/lecture", corps: try Self.encodeur.encode(AccuserLectureBody(eleveId: eleveId))))
    }

    /// Élève seulement (le serveur refuse la famille). Un avis peut légitimement se répéter : une clé neuve à chaque envoi.
    func donnerRetour(_ corps: DonnerRetourBody) async throws -> CreeBody {
        try decoder(try await envoyer("POST", "/inclusion/mesures/retour", corps: try Self.encodeur.encode(corps)))
    }

    func mesMesures(_ eleveId: String) async throws -> [MaMesure] { try await get("/inclusion/mes-mesures?eleve=\(q(eleveId))") }
}

/// Logique d'écran pure. Aucune règle métier : le serveur valide.
public enum Inclusion {
    public static let noteMax = 600
    /// Après une erreur de transport l'issue est incertaine, et un rejeu de clé est refusé (409).
    public static let messageCoupureNote = "La connexion a échoué : la note n'est peut-être pas partie. Ouvrez la liste des notes pour le vérifier avant de la renvoyer."
    /// Chemins de ce lot : aucune lecture ne doit passer par le cache hors ligne.
    public static let prefixeChemins = "/inclusion/"

    /// Texte tel que le serveur le recevra : espaces de bord retirés (aucune autre contrainte de caractères).
    public static func net(_ s: String) -> String { s.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// Longueur comptée comme le serveur (scalaires Unicode).
    private static func longueur(_ s: String) -> Int { net(s).unicodeScalars.count }

    /// 1 à 600 caractères. Le refus « nomme un diagnostic » ne se vérifie que côté serveur. `nil` : recevable.
    public static func erreurNote(_ texte: String) -> String? {
        let n = longueur(texte)
        if n == 0 { return "Écrivez la note." }
        if n > noteMax { return "Une note de \(noteMax) caractères au plus." }
        return nil
    }

    public static func corpsNote(_ texte: String) -> NouvelleNoteBody { NouvelleNoteBody(texte: net(texte)) }

    public static func intentionNote(_ accompagnementId: String, _ corps: NouvelleNoteBody) -> String {
        "note-aesh:\(accompagnementId)\u{1F}\(corps.texte)"
    }

    /// Les trois avis que le serveur accepte, dans l'ordre d'affichage.
    public static let avis = ["aide", "gene", "ne_sait_pas"]

    /// Libellé d'un avis ; une valeur inconnue est rendue telle quelle (le serveur est la référence).
    public static func libelleAvis(_ avis: String) -> String {
        switch avis {
        case "aide": return "Cette mesure m'aide"
        case "gene": return "Cette mesure me gêne"
        case "ne_sait_pas": return "Je ne sais pas"
        default: return avis
        }
    }

    public static func libelleJour(_ jour: Int) -> String {
        switch jour {
        case 1: return "lundi"
        case 2: return "mardi"
        case 3: return "mercredi"
        case 4: return "jeudi"
        case 5: return "vendredi"
        case 6: return "samedi"
        case 7: return "dimanche"
        default: return "jour inconnu"
        }
    }

    /// `08:00:00` devient `8 h`, `08:30:00` devient `8 h 30`. Un format inattendu est rendu tel quel.
    public static func heure(_ h: String) -> String {
        let p = h.split(separator: ":")
        guard p.count >= 2, let hh = Int(p[0]), let mm = Int(p[1]) else { return h }
        return mm == 0 ? "\(hh) h" : "\(hh) h \(mm < 10 ? "0" : "")\(mm)"
    }

    public static func libellePlage(_ p: PlageAccompagnement) -> String {
        "\(libelleJour(p.jourSemaine)) de \(heure(p.debut)) à \(heure(p.fin))"
    }

    public static func libelleType(_ type: String) -> String {
        switch type {
        case "individuelle": return "Accompagnement individuel"
        case "mutualisee": return "Accompagnement mutualisé"
        case "collective": return "Accompagnement collectif"
        default: return "Accompagnement"
        }
    }
}
