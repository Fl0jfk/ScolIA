import Foundation

// Internat côté famille et élève (socle 41, lots I2 à I5 ; mobile), miroir de `Internat.kt`. Sources :
// `ent-types/src/internat_rentree.rs` et `internat_vie.rs`. Le serveur décide de tout. Une famille ou un élève ne voit que
// SON enfant. Hors périmètre mobile (restent sur le web) : vœux de cohabitation, séparations, liaison de nuit, accord
// reçu hors ligne, fiche de nuit. Aucune lecture n'est gardée hors ligne (`/internat/`).

public struct CreneauInstallation: Decodable, Equatable, Sendable {
    public let jour: String
    public let debut: String
    public let fin: String
    public let places: Int
    public let restantes: Int

    enum CodingKeys: String, CodingKey { case jour, debut, fin, places, restantes }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        jour = try c.decode(String.self, forKey: .jour)
        debut = try c.decode(String.self, forKey: .debut)
        fin = try c.decode(String.self, forKey: .fin)
        places = try c.decodeIfPresent(Int.self, forKey: .places) ?? 0
        restantes = try c.decodeIfPresent(Int.self, forKey: .restantes) ?? 0
    }

    public init(jour: String, debut: String, fin: String, places: Int = 0, restantes: Int = 0) {
        self.jour = jour; self.debut = debut; self.fin = fin; self.places = places; self.restantes = restantes
    }
}

public struct CreneauxInstallation: Decodable, Equatable, Sendable {
    public let campagneId: String
    public let titre: String
    public let lieu: String?
    public let ouverte: Bool
    public let ouverteDu: String
    public let ouverteAu: String
    public let creneaux: [CreneauInstallation]

    enum CodingKeys: String, CodingKey { case campagneId, titre, lieu, ouverte, ouverteDu, ouverteAu, creneaux }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        campagneId = try c.decode(String.self, forKey: .campagneId)
        titre = try c.decodeIfPresent(String.self, forKey: .titre) ?? ""
        lieu = try c.decodeIfPresent(String.self, forKey: .lieu)
        ouverte = try c.decodeIfPresent(Bool.self, forKey: .ouverte) ?? false
        ouverteDu = try c.decodeIfPresent(String.self, forKey: .ouverteDu) ?? ""
        ouverteAu = try c.decodeIfPresent(String.self, forKey: .ouverteAu) ?? ""
        creneaux = try c.decodeIfPresent([CreneauInstallation].self, forKey: .creneaux) ?? []
    }

    public init(campagneId: String, titre: String = "", lieu: String? = nil, ouverte: Bool = false, ouverteDu: String = "",
                ouverteAu: String = "", creneaux: [CreneauInstallation] = []) {
        self.campagneId = campagneId; self.titre = titre; self.lieu = lieu; self.ouverte = ouverte
        self.ouverteDu = ouverteDu; self.ouverteAu = ouverteAu; self.creneaux = creneaux
    }
}

public struct ReservationInstallation: Decodable, Equatable, Identifiable, Sendable {
    public let id: String
    public let campagneId: String
    public let eleveId: String
    public let jour: String
    public let debut: String
    public let fin: String
    /// `confirmee` ou `annulee` (autres valeurs rendues telles quelles).
    public let statut: String
    public let parLInternat: Bool
    public let remplaceId: String?

    enum CodingKeys: String, CodingKey { case id, campagneId, eleveId, jour, debut, fin, statut, parLInternat, remplaceId }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        campagneId = try c.decode(String.self, forKey: .campagneId)
        eleveId = try c.decode(String.self, forKey: .eleveId)
        jour = try c.decode(String.self, forKey: .jour)
        debut = try c.decode(String.self, forKey: .debut)
        fin = try c.decode(String.self, forKey: .fin)
        statut = try c.decodeIfPresent(String.self, forKey: .statut) ?? ""
        parLInternat = try c.decodeIfPresent(Bool.self, forKey: .parLInternat) ?? false
        remplaceId = try c.decodeIfPresent(String.self, forKey: .remplaceId)
    }

    public init(id: String, campagneId: String, eleveId: String, jour: String, debut: String, fin: String, statut: String = "confirmee",
                parLInternat: Bool = false, remplaceId: String? = nil) {
        self.id = id; self.campagneId = campagneId; self.eleveId = eleveId; self.jour = jour; self.debut = debut; self.fin = fin
        self.statut = statut; self.parLInternat = parLInternat; self.remplaceId = remplaceId
    }
}

/// `GET /internat/installation/famille` : un élément par enfant interne.
public struct InstallationFamille: Decodable, Equatable, Identifiable, Sendable {
    public var id: String { eleveId }
    public let eleveId: String
    public let prenom: String
    public let creneaux: CreneauxInstallation
    public let reservation: ReservationInstallation?

    public init(eleveId: String, prenom: String, creneaux: CreneauxInstallation, reservation: ReservationInstallation? = nil) {
        self.eleveId = eleveId; self.prenom = prenom; self.creneaux = creneaux; self.reservation = reservation
    }
}

/// `POST /internat/installation/reservations` : le POST vaut confirmation ; un nouvel appel déplace la réservation.
public struct ReserverBody: Encodable, Equatable, Sendable {
    public let campagneId: String
    public let eleveId: String
    public let jour: String
    public let debut: String
    public init(campagneId: String, eleveId: String, jour: String, debut: String) {
        self.campagneId = campagneId; self.eleveId = eleveId; self.jour = jour; self.debut = debut
    }
}

public struct TempsPlanning: Decodable, Equatable, Identifiable, Sendable {
    public var id: String { tempsId }
    public let tempsId: String
    /// `etude` ou `activite`.
    public let nature: String
    public let libelle: String
    public let lieu: String?
    public let debut: String
    public let fin: String
}

public struct SortieDeGroupe: Decodable, Equatable, Identifiable, Sendable {
    public var id: String { "\(sortieId)-\(eleveId)" }
    public let sortieId: String
    public let eleveId: String
    public let titre: String
    public let lieu: String
    public let debut: String
    public let fin: String
    public let statut: String
    /// `en_attente`, `autorise`, `refuse`, `non_autorise`, `parti`, `rentre`.
    public let etat: String
    public let peutRepondre: Bool

    enum CodingKeys: String, CodingKey { case sortieId, eleveId, titre, lieu, debut, fin, statut, etat, peutRepondre }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        sortieId = try c.decode(String.self, forKey: .sortieId)
        eleveId = try c.decode(String.self, forKey: .eleveId)
        titre = try c.decode(String.self, forKey: .titre)
        lieu = try c.decodeIfPresent(String.self, forKey: .lieu) ?? ""
        debut = try c.decode(String.self, forKey: .debut)
        fin = try c.decode(String.self, forKey: .fin)
        statut = try c.decodeIfPresent(String.self, forKey: .statut) ?? ""
        etat = try c.decode(String.self, forKey: .etat)
        peutRepondre = try c.decodeIfPresent(Bool.self, forKey: .peutRepondre) ?? false
    }
}

/// `GET /internat/eleves/{id}/planning`.
public struct PlanningInternat: Decodable, Equatable, Sendable {
    public let eleveId: String
    public let etudesEtActivites: [TempsPlanning]
    public let sortiesGroupe: [SortieDeGroupe]

    enum CodingKeys: String, CodingKey { case eleveId, etudesEtActivites, sortiesGroupe }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        eleveId = try c.decode(String.self, forKey: .eleveId)
        etudesEtActivites = try c.decodeIfPresent([TempsPlanning].self, forKey: .etudesEtActivites) ?? []
        sortiesGroupe = try c.decodeIfPresent([SortieDeGroupe].self, forKey: .sortiesGroupe) ?? []
    }
}

struct ReponseSortieBody: Encodable { let accord: Bool }

public extension ApiClient {
    func installationFamille() async throws -> [InstallationFamille] { try await get("/internat/installation/famille") }

    func reserverInstallation(_ corps: ReserverBody, cle: String? = nil) async throws -> ReservationInstallation {
        try decoder(try await envoyer("POST", "/internat/installation/reservations", corps: try Self.encodeur.encode(corps), cle: cle))
    }

    func annulerReservationInstallation(_ reservationId: String, cle: String? = nil) async throws -> ReservationInstallation {
        try decoder(try await envoyer("POST", "/internat/installation/reservations/\(seg(reservationId))/annuler", corps: Data("{}".utf8), cle: cle))
    }

    func planningInternat(_ eleveId: String) async throws -> PlanningInternat { try await get("/internat/eleves/\(seg(eleveId))/planning") }

    func repondreSortieGroupe(_ sortieId: String, eleveId: String, accord: Bool, cle: String? = nil) async throws -> SortieDeGroupe {
        try decoder(try await envoyer("POST", "/internat/sorties-groupe/\(seg(sortieId))/eleves/\(seg(eleveId))/reponse",
                                      corps: try Self.encodeur.encode(ReponseSortieBody(accord: accord)), cle: cle))
    }
}

/// Logique d'écran pure (testée hors iOS). Aucune règle métier : le serveur valide.
public enum Internat {
    public static let prefixeChemins = "/internat/"

    public static func libelleNature(_ n: String) -> String {
        switch n {
        case "etude": return "Étude"
        case "activite": return "Activité"
        default: return n
        }
    }

    public static func libelleEtatSortie(_ e: String) -> String {
        switch e {
        case "en_attente": return "Réponse attendue"
        case "autorise": return "Autorisée"
        case "refuse": return "Refusée"
        case "non_autorise": return "Non autorisée"
        case "parti": return "Parti"
        case "rentre": return "Rentré"
        default: return e
        }
    }

    public static func libelleStatutReservation(_ s: String) -> String {
        switch s {
        case "confirmee": return "Confirmée"
        case "annulee": return "Annulée"
        default: return s
        }
    }

    /// `08:00:00` devient `8 h`, `08:30:00` devient `8 h 30` ; un format inattendu est rendu tel quel.
    public static func heure(_ h: String) -> String {
        let p = h.split(separator: ":")
        guard p.count >= 2, let hh = Int(p[0]), let mm = Int(p[1]) else { return h }
        return mm == 0 ? "\(hh) h" : "\(hh) h \(mm < 10 ? "0" : "")\(mm)"
    }

    /// `2026-12-05T18:30:00Z` devient `05/12 à 18 h 30` (heure du serveur, en UTC).
    public static func jourHeure(_ iso: String) -> String {
        guard iso.count >= 16 else { return iso }
        let c = Array(iso)
        return "\(String(c[8..<10]))/\(String(c[5..<7])) à \(heure(String(c[11..<16])))"
    }

    public static func libelleCreneau(_ c: CreneauInstallation) -> String {
        let j = Array(c.jour)
        let jour = j.count >= 10 ? "\(String(j[8..<10]))/\(String(j[5..<7]))" : c.jour
        return "\(jour) · \(heure(c.debut)) à \(heure(c.fin))"
    }

    /// Créneaux encore libres, dans l'ordre du serveur.
    public static func creneauxLibres(_ c: CreneauxInstallation) -> [CreneauInstallation] { c.creneaux.filter { $0.restantes > 0 } }

    /// La réservation en vigueur ; une annulée ne compte pas.
    public static func reservationEnVigueur(_ i: InstallationFamille) -> ReservationInstallation? {
        i.reservation.flatMap { $0.statut == "confirmee" ? $0 : nil }
    }

    /// Réservation ou déplacement permis : fenêtre ouverte (le serveur juge de nouveau).
    public static func peutReserver(_ i: InstallationFamille) -> Bool { i.creneaux.ouverte }

    public static func corpsReservation(_ i: InstallationFamille, _ c: CreneauInstallation) -> ReserverBody {
        ReserverBody(campagneId: i.creneaux.campagneId, eleveId: i.eleveId, jour: c.jour, debut: c.debut)
    }

    public static func intentionReservation(_ c: ReserverBody) -> String { "internat-reserve:\(c.campagneId)\u{1F}\(c.eleveId)\u{1F}\(c.jour)\u{1F}\(c.debut)" }

    public static func intentionAnnulation(_ reservationId: String) -> String { "internat-annule:\(reservationId)" }

    public static func intentionReponse(_ sortieId: String, _ eleveId: String, _ accord: Bool) -> String { "internat-sortie:\(sortieId)\u{1F}\(eleveId)\u{1F}\(accord)" }

    /// Sorties dont une réponse est attendue de ce compte.
    public static func aRepondre(_ p: PlanningInternat) -> [SortieDeGroupe] { p.sortiesGroupe.filter { $0.etat == "en_attente" && $0.peutRepondre } }

    public static func vide(_ p: PlanningInternat) -> Bool { p.etudesEtActivites.isEmpty && p.sortiesGroupe.isEmpty }
}
