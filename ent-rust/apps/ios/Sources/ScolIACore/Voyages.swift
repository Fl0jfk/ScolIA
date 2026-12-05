import Foundation

// Voyages et sorties (socle 42 ; mobile famille et encadrant), miroir de `Voyages.kt`. Sources : `voyages_repo.rs`
// (`VoyageFamille`, `SortieResume`, `SortieDetail`), `voyages_argent_repo.rs` (`MaPart`), `voyages_journal_repo.rs`
// (`JournalFamille`). Le serveur décide de tout. Le mobile **lit** : l'autorisation parentale, l'argent, la validation et
// les pièces restent sur le web. Les photos du journal ne sont pas rapatriées. Rien n'est gardé hors ligne (`/voyages/`).

/// `GET /voyages/famille` : un élément par enfant participant.
public struct VoyageFamille: Decodable, Equatable, Identifiable, Sendable {
    public var id: String { "\(sortieId)-\(enfantPrenom)" }
    public let sortieId: String
    public let titre: String
    public let debut: String
    public let fin: String
    public let destination: String
    public let destinationLibelle: String?
    public let pointRendezVous: String?
    public let etat: String
    public let enfantPrenom: String
    /// `inscrit`, `pret`, `bloque`, `parti`… (autres valeurs rendues telles quelles).
    public let etatParticipant: String

    enum CodingKeys: String, CodingKey {
        case sortieId, titre, debut, fin, destination, destinationLibelle, pointRendezVous, etat, enfantPrenom, etatParticipant
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        sortieId = try c.decode(String.self, forKey: .sortieId)
        titre = try c.decode(String.self, forKey: .titre)
        debut = try c.decode(String.self, forKey: .debut)
        fin = try c.decode(String.self, forKey: .fin)
        destination = try c.decodeIfPresent(String.self, forKey: .destination) ?? ""
        destinationLibelle = try c.decodeIfPresent(String.self, forKey: .destinationLibelle)
        pointRendezVous = try c.decodeIfPresent(String.self, forKey: .pointRendezVous)
        etat = try c.decodeIfPresent(String.self, forKey: .etat) ?? ""
        enfantPrenom = try c.decode(String.self, forKey: .enfantPrenom)
        etatParticipant = try c.decodeIfPresent(String.self, forKey: .etatParticipant) ?? ""
    }
}

public struct EcheanceVoyage: Decodable, Equatable, Sendable {
    public let date: String
    public let centimes: Int64

    enum CodingKeys: String, CodingKey { case date, centimes }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        date = try c.decode(String.self, forKey: .date)
        centimes = try c.decodeIfPresent(Int64.self, forKey: .centimes) ?? 0
    }

    public init(date: String, centimes: Int64) { self.date = date; self.centimes = centimes }
}

/// `GET /voyages/{id}/argent/mes-versements` : **ma** part (jamais celle d'une autre famille).
public struct MaPartVoyage: Decodable, Equatable, Sendable {
    public let participantId: String
    public let elevePrenom: String
    public let partCentimes: Int64
    public let verseCentimes: Int64
    public let aidesCentimes: Int64
    public let resteCentimes: Int64
    public let etat: String
    public let echeances: [EcheanceVoyage]

    enum CodingKeys: String, CodingKey {
        case participantId, elevePrenom, partCentimes, verseCentimes, aidesCentimes, resteCentimes, etat, echeances
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        participantId = try c.decode(String.self, forKey: .participantId)
        elevePrenom = try c.decode(String.self, forKey: .elevePrenom)
        partCentimes = try c.decodeIfPresent(Int64.self, forKey: .partCentimes) ?? 0
        verseCentimes = try c.decodeIfPresent(Int64.self, forKey: .verseCentimes) ?? 0
        aidesCentimes = try c.decodeIfPresent(Int64.self, forKey: .aidesCentimes) ?? 0
        resteCentimes = try c.decodeIfPresent(Int64.self, forKey: .resteCentimes) ?? 0
        etat = try c.decodeIfPresent(String.self, forKey: .etat) ?? ""
        echeances = try c.decodeIfPresent([EcheanceVoyage].self, forKey: .echeances) ?? []
    }

    public init(participantId: String = "p", elevePrenom: String, partCentimes: Int64, verseCentimes: Int64 = 0, aidesCentimes: Int64 = 0,
                resteCentimes: Int64, etat: String = "", echeances: [EcheanceVoyage] = []) {
        self.participantId = participantId; self.elevePrenom = elevePrenom; self.partCentimes = partCentimes
        self.verseCentimes = verseCentimes; self.aidesCentimes = aidesCentimes; self.resteCentimes = resteCentimes
        self.etat = etat; self.echeances = echeances
    }
}

public struct PhotoJournal: Decodable, Equatable, Sendable {
    public let id: String
    public let nom: String
    public let taille: Int

    enum CodingKeys: String, CodingKey { case id, nom, taille }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        nom = try c.decodeIfPresent(String.self, forKey: .nom) ?? ""
        taille = try c.decodeIfPresent(Int.self, forKey: .taille) ?? 0
    }
}

public struct PublicationJournal: Decodable, Equatable, Identifiable, Sendable {
    public let id: String
    public let type: String
    public let naturePoint: String?
    public let texte: String
    public let publieeLe: String
    public let photos: [PhotoJournal]

    enum CodingKeys: String, CodingKey { case id, type, naturePoint, texte, publieeLe, photos }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        type = try c.decodeIfPresent(String.self, forKey: .type) ?? ""
        naturePoint = try c.decodeIfPresent(String.self, forKey: .naturePoint)
        texte = try c.decodeIfPresent(String.self, forKey: .texte) ?? ""
        publieeLe = try c.decodeIfPresent(String.self, forKey: .publieeLe) ?? ""
        photos = try c.decodeIfPresent([PhotoJournal].self, forKey: .photos) ?? []
    }
}

/// `GET /voyages/journal-famille` : le journal des voyages de mes enfants (« L'équipe du voyage », aucun nom).
public struct JournalVoyageFamille: Decodable, Equatable, Identifiable, Sendable {
    public var id: String { sortieId }
    public let sortieId: String
    public let titre: String
    public let debut: String
    public let fin: String
    public let auteur: String
    public let publications: [PublicationJournal]

    enum CodingKeys: String, CodingKey { case sortieId, titre, debut, fin, auteur, publications }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        sortieId = try c.decode(String.self, forKey: .sortieId)
        titre = try c.decode(String.self, forKey: .titre)
        debut = try c.decode(String.self, forKey: .debut)
        fin = try c.decode(String.self, forKey: .fin)
        auteur = try c.decodeIfPresent(String.self, forKey: .auteur) ?? ""
        publications = try c.decodeIfPresent([PublicationJournal].self, forKey: .publications) ?? []
    }
}

/// `GET /voyages` : la liste minimale ; le détail n'est rendu qu'à qui y a droit.
public struct VoyageResume: Decodable, Equatable, Identifiable, Sendable {
    public let id: String
    public let reference: String
    public let titre: String
    public let debut: String
    public let fin: String
    public let destination: String
    public let destinationLibelle: String?
    public let nature: String
    public let etat: String
    public let porteurNom: String?
    public let nbInscrits: Int64?
    public let accesDetail: Bool
    public let estPorteur: Bool

    enum CodingKeys: String, CodingKey {
        case id, reference, titre, debut, fin, destination, destinationLibelle, nature, etat, porteurNom, nbInscrits, accesDetail, estPorteur
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        reference = try c.decodeIfPresent(String.self, forKey: .reference) ?? ""
        titre = try c.decode(String.self, forKey: .titre)
        debut = try c.decode(String.self, forKey: .debut)
        fin = try c.decode(String.self, forKey: .fin)
        destination = try c.decodeIfPresent(String.self, forKey: .destination) ?? ""
        destinationLibelle = try c.decodeIfPresent(String.self, forKey: .destinationLibelle)
        nature = try c.decodeIfPresent(String.self, forKey: .nature) ?? ""
        etat = try c.decodeIfPresent(String.self, forKey: .etat) ?? ""
        porteurNom = try c.decodeIfPresent(String.self, forKey: .porteurNom)
        nbInscrits = try c.decodeIfPresent(Int64.self, forKey: .nbInscrits)
        accesDetail = try c.decodeIfPresent(Bool.self, forKey: .accesDetail) ?? false
        estPorteur = try c.decodeIfPresent(Bool.self, forKey: .estPorteur) ?? false
    }
}

public struct EncadrantVoyage: Decodable, Equatable, Identifiable, Sendable {
    public let id: String
    public let nom: String
    public let prenom: String?
    public let role: String

    enum CodingKeys: String, CodingKey { case id, nom, prenom, role }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        nom = try c.decode(String.self, forKey: .nom)
        prenom = try c.decodeIfPresent(String.self, forKey: .prenom)
        role = try c.decodeIfPresent(String.self, forKey: .role) ?? ""
    }
}

public struct SortieVoyage: Decodable, Equatable, Sendable {
    public let id: String
    public let titre: String
    public let objectifs: String?
    public let debut: String
    public let fin: String
    public let etat: String
    public let pointRendezVous: String?
    public let consignesTransport: String?

    enum CodingKeys: String, CodingKey { case id, titre, objectifs, debut, fin, etat, pointRendezVous, consignesTransport }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        titre = try c.decode(String.self, forKey: .titre)
        objectifs = try c.decodeIfPresent(String.self, forKey: .objectifs)
        debut = try c.decode(String.self, forKey: .debut)
        fin = try c.decode(String.self, forKey: .fin)
        etat = try c.decodeIfPresent(String.self, forKey: .etat) ?? ""
        pointRendezVous = try c.decodeIfPresent(String.self, forKey: .pointRendezVous)
        consignesTransport = try c.decodeIfPresent(String.self, forKey: .consignesTransport)
    }
}

/// `GET /voyages/{id}` (lecture : le mobile n'envoie aucune commande d'état).
public struct DetailVoyage: Decodable, Equatable, Sendable {
    public let sortie: SortieVoyage
    public let porteurNom: String
    public let encadrants: [EncadrantVoyage]
    public let nbInscrits: Int64

    enum CodingKeys: String, CodingKey { case sortie, porteurNom, encadrants, nbInscrits }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        sortie = try c.decode(SortieVoyage.self, forKey: .sortie)
        porteurNom = try c.decodeIfPresent(String.self, forKey: .porteurNom) ?? ""
        encadrants = try c.decodeIfPresent([EncadrantVoyage].self, forKey: .encadrants) ?? []
        nbInscrits = try c.decodeIfPresent(Int64.self, forKey: .nbInscrits) ?? 0
    }
}

public extension ApiClient {
    func voyagesFamille() async throws -> [VoyageFamille] { try await get("/voyages/famille") }

    func partVoyage(_ sortieId: String) async throws -> [MaPartVoyage] { try await get("/voyages/\(seg(sortieId))/argent/mes-versements") }

    func journalVoyagesFamille() async throws -> [JournalVoyageFamille] { try await get("/voyages/journal-famille") }

    func voyagesAVenir() async throws -> [VoyageResume] { try await get("/voyages?mes=true&a_venir=true") }

    func detailVoyage(_ id: String) async throws -> DetailVoyage { try await get("/voyages/\(seg(id))") }
}

/// Logique d'écran pure (testée hors iOS). Aucune règle métier : le serveur valide.
public enum Voyages {
    public static let prefixeChemins = "/voyages/"

    public static func libelleEtat(_ e: String) -> String {
        switch e {
        case "brouillon": return "Brouillon"
        case "soumise": return "Soumise"
        case "a_completer": return "À compléter"
        case "preparation": return "En préparation"
        case "a_signer": return "À signer"
        case "budget_a_valider": return "Budget à valider"
        case "vote": return "Au vote"
        case "a_autoriser": return "À autoriser"
        case "ouverte": return "Inscriptions ouvertes"
        case "prete": return "Prête"
        case "en_cours": return "En cours"
        case "rentree": return "Rentrée"
        case "close": return "Close"
        case "refusee": return "Refusée"
        case "annulee": return "Annulée"
        default: return e
        }
    }

    public static func libelleParticipant(_ e: String) -> String {
        switch e {
        case "inscrit": return "Inscrit"
        case "pret": return "Prêt à partir"
        case "bloque": return "Dossier à compléter"
        case "parti": return "Parti"
        case "rentre": return "Rentré"
        default: return e
        }
    }

    /// `150050` devient `1 500,50 €`.
    public static func euros(_ centimes: Int64) -> String {
        let signe = centimes < 0 ? "-" : ""
        let abs = centimes < 0 ? -centimes : centimes
        var entier = String(abs / 100)
        var groupes: [String] = []
        while entier.count > 3 { groupes.insert(String(entier.suffix(3)), at: 0); entier = String(entier.dropLast(3)) }
        groupes.insert(entier, at: 0)
        return "\(signe)\(groupes.joined(separator: " ")),\(String(format: "%02d", abs % 100)) €"
    }

    /// `2026-12-05T08:30:00Z` devient `05/12/2026 à 8 h 30` (heure du serveur, en UTC).
    public static func jourHeure(_ iso: String) -> String {
        let c = Array(iso)
        guard c.count >= 16, let h = Int(String(c[11..<13])) else { return iso }
        let m = String(c[14..<16])
        return "\(String(c[8..<10]))/\(String(c[5..<7]))/\(String(c[0..<4])) à \(m == "00" ? "\(h) h" : "\(h) h \(m)")"
    }

    public static func periode(_ debut: String, _ fin: String) -> String {
        func j(_ s: String) -> String {
            let c = Array(s)
            return c.count >= 10 ? "\(String(c[8..<10]))/\(String(c[5..<7]))/\(String(c[0..<4]))" : s
        }
        return debut.prefix(10) == fin.prefix(10) ? j(debut) : "du \(j(debut)) au \(j(fin))"
    }

    public static func lieu(_ destination: String, _ libelle: String?) -> String {
        if let l = libelle, !l.trimmingCharacters(in: .whitespaces).isEmpty { return l }
        return destination
    }

    /// Part restante à régler : rien à demander quand le reste est nul ou négatif.
    public static func resteAPayer(_ p: MaPartVoyage) -> Int64 { max(0, p.resteCentimes) }

    public static func libelleReste(_ p: MaPartVoyage) -> String {
        if p.partCentimes == 0 { return "Aucun montant dû" }
        if p.resteCentimes <= 0 { return "Soldé" }
        return "Reste \(euros(p.resteCentimes))"
    }

    /// Prochaine échéance, si le reste est positif.
    public static func prochaineEcheance(_ p: MaPartVoyage, aujourdhui: String) -> EcheanceVoyage? {
        if p.resteCentimes <= 0 { return nil }
        return p.echeances.sorted { $0.date < $1.date }.first { $0.date >= aujourdhui }
    }

    /// Publications lisibles : texte seulement ; les photos se comptent, elles ne se téléchargent pas ici.
    public static func libellePhotos(_ p: PublicationJournal) -> String? {
        p.photos.isEmpty ? nil : "\(p.photos.count) photo\(p.photos.count > 1 ? "s" : "") : à voir sur le web"
    }

    /// Voyages que je porte ou que j'encadre, d'abord.
    public static func mesVoyagesDabord(_ l: [VoyageResume]) -> [VoyageResume] {
        l.sorted { ($0.estPorteur ? 0 : 1, $0.debut) < ($1.estPorteur ? 0 : 1, $1.debut) }
    }

    public static func libelleRoleEncadrant(_ r: String) -> String {
        switch r {
        case "accompagnateur": return "Accompagnateur"
        case "porteur": return "Porteur"
        case "infirmier": return "Infirmier"
        case "direction": return "Direction"
        default: return r.prefix(1).uppercased() + r.dropFirst()
        }
    }
}
