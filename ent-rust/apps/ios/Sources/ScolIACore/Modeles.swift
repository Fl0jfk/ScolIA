import Foundation

// Modèles JSON de l'API ScolIA (`ent-rust/crates/ent-api`), copiés des DTO serveur.
// Décodage avec `.convertFromSnakeCase` (voir `ApiClient.decodeur`), sauf les types
// passkey qui transportent du JSON WebAuthn en camelCase (décodeur sans stratégie).
// Dates : chaînes ISO 8601 ; états : chaînes, comme dans `ent-types`.

public let clientMobile = "mobile"

// MARK: - JSON libre (options WebAuthn)

/// Valeur JSON quelconque, pour transporter les options WebAuthn sans les altérer.
public enum JSONValue: Codable, Equatable, Sendable {
    case objet([String: JSONValue])
    case tableau([JSONValue])
    case texte(String)
    case nombre(Double)
    case booleen(Bool)
    case nul

    public init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if c.decodeNil() { self = .nul }
        else if let b = try? c.decode(Bool.self) { self = .booleen(b) }
        else if let n = try? c.decode(Double.self) { self = .nombre(n) }
        else if let s = try? c.decode(String.self) { self = .texte(s) }
        else if let a = try? c.decode([JSONValue].self) { self = .tableau(a) }
        else { self = .objet(try c.decode([String: JSONValue].self)) }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .objet(let o): try c.encode(o)
        case .tableau(let a): try c.encode(a)
        case .texte(let s): try c.encode(s)
        case .nombre(let n): try c.encode(n)
        case .booleen(let b): try c.encode(b)
        case .nul: try c.encodeNil()
        }
    }

    public subscript(cle: String) -> JSONValue? {
        if case .objet(let o) = self { return o[cle] }
        return nil
    }

    public var texte: String? {
        if case .texte(let s) = self { return s }
        return nil
    }

    public var tableau: [JSONValue]? {
        if case .tableau(let a) = self { return a }
        return nil
    }
}

// MARK: - Session et identité

/// Défi passkey : options WebAuthn (`webauthn-rs`) + jeton opaque.
public struct PasskeyChallenge: Codable, Equatable, Sendable {
    public let token: String
    public let options: JSONValue
    public let expiresAt: String?

    enum CodingKeys: String, CodingKey {
        case token, options
        case expiresAt = "expires_at"
    }

    public init(token: String, options: JSONValue, expiresAt: String? = nil) {
        self.token = token
        self.options = options
        self.expiresAt = expiresAt
    }
}

/// Session ouverte. Le jeton n'apparaît jamais dans `description`.
public struct AuthSession: Codable, Sendable, CustomStringConvertible {
    public let token: String
    public let userId: String
    public let email: String
    public let etablissementId: String
    public let role: String
    public let expiresAt: String

    enum CodingKeys: String, CodingKey {
        case token, email, role
        case userId = "user_id"
        case etablissementId = "etablissement_id"
        case expiresAt = "expires_at"
    }

    public var description: String { "AuthSession(token: <masqué>, role: \(role))" }
}

/// Réponse de `POST /auth/login` : session à plat, ou second facteur passkey.
public struct LoginResponse: Codable, Sendable, CustomStringConvertible {
    public var description: String { "LoginResponse(mfaRequired: \(mfaRequired), role: \(role ?? "-"))" }
    public let mfaRequired: Bool
    public let token: String?
    public let userId: String?
    public let email: String?
    public let etablissementId: String?
    public let role: String?
    public let expiresAt: String?
    public let passkey: PasskeyChallenge?

    enum CodingKeys: String, CodingKey {
        case token, email, role, passkey
        case mfaRequired = "mfa_required"
        case userId = "user_id"
        case etablissementId = "etablissement_id"
        case expiresAt = "expires_at"
    }

    public var session: AuthSession? {
        guard !mfaRequired, let token, let userId, let email, let etablissementId, let role, let expiresAt else { return nil }
        return AuthSession(token: token, userId: userId, email: email, etablissementId: etablissementId, role: role, expiresAt: expiresAt)
    }
}

/// `GET /auth/me`.
public struct Me: Codable, Equatable, Sendable {
    public let userId: String
    public let email: String
    public let etablissementId: String
    public let role: String
    public let eleveId: String?
    public let passkeyCount: Int
    /// `complete` ou `enrolement` (passkey à enrôler avant tout, D-009).
    public let portee: String
    public let assurance: String
    public let client: String
    public let passkeyObligatoire: Bool

    public init(userId: String, email: String, etablissementId: String, role: String, eleveId: String? = nil,
                passkeyCount: Int = 0, portee: String = "complete", assurance: String = "", client: String = "",
                passkeyObligatoire: Bool = false) {
        self.userId = userId; self.email = email; self.etablissementId = etablissementId; self.role = role
        self.eleveId = eleveId; self.passkeyCount = passkeyCount; self.portee = portee
        self.assurance = assurance; self.client = client; self.passkeyObligatoire = passkeyObligatoire
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        userId = try c.decode(String.self, forKey: .userId)
        email = try c.decode(String.self, forKey: .email)
        etablissementId = try c.decode(String.self, forKey: .etablissementId)
        role = try c.decode(String.self, forKey: .role)
        eleveId = try c.decodeIfPresent(String.self, forKey: .eleveId)
        passkeyCount = try c.decodeIfPresent(Int.self, forKey: .passkeyCount) ?? 0
        portee = try c.decodeIfPresent(String.self, forKey: .portee) ?? "complete"
        assurance = try c.decodeIfPresent(String.self, forKey: .assurance) ?? ""
        client = try c.decodeIfPresent(String.self, forKey: .client) ?? ""
        passkeyObligatoire = try c.decodeIfPresent(Bool.self, forKey: .passkeyObligatoire) ?? false
    }
}

/// Droit effectif (`GET /roles/mes-droits`, D-017).
public struct Droit: Codable, Equatable, Sendable {
    public let action: String
    public let portee: String
    public let cibles: [String]?
    public init(action: String, portee: String, cibles: [String]? = nil) {
        self.action = action; self.portee = portee; self.cibles = cibles
    }
}

/// Réponse de `POST /devices/push` (MB0, DS3 : jamais le jeton, seulement l'identifiant de l'inscription).
public struct PushDevice: Codable, Equatable, Sendable {
    public let id: String
    public let platform: String?
}

public struct EtablissementPublic: Codable, Sendable {
    public let id: String
    public let slug: String
    public let nom: String
}

public struct SessionAppareil: Codable, Identifiable, Sendable {
    public let id: String
    public let client: String
    public let assurance: String
    public let appareil: String?
    public let createdAt: String
    public let lastSeenAt: String
    public let expiresAt: String
    public let courante: Bool
}

// MARK: - EDT et appel

public struct EdtCreneau: Codable, Identifiable, Sendable {
    public let id: String
    public let classe: String
    public let matiereLibelle: String
    public let profUserId: String
    public let profLabel: String?
    /// 1 = lundi … 7 = dimanche (ISO).
    public let jourSemaine: Int
    public let heureDebut: String
    public let heureFin: String
    public let salle: String?
}

public enum EtatAppel: String, CaseIterable, Codable, Sendable {
    case present, absent, retard
    public var libelle: String {
        switch self {
        case .present: return "Présent"
        case .absent: return "Absent"
        case .retard: return "En retard"
        }
    }
}

public struct AppelLigne: Codable, Identifiable, Equatable, Sendable {
    public let eleveId: String
    public let eleveLabel: String?
    public var etat: String
    public var id: String { eleveId }
}

public struct Appel: Codable, Identifiable, Equatable, Sendable {
    public let id: String
    public let classe: String
    public let jour: String
    public let statut: String
    public let creneauId: String?
    public let matiereLibelle: String?
    public var lignes: [AppelLigne]
    public var estClos: Bool { statut == "clos" }
}

// MARK: - Famille et absences

public struct EnfantFamille: Codable, Identifiable, Hashable, Sendable {
    public let id: String
    public let nom: String
    public let prenom: String
    public let classe: String?
    public let peutVoirNotes: Bool
    public let peutVoirVs: Bool
    public let peutJustifierAbsence: Bool
}

public struct Absence: Codable, Identifiable, Sendable {
    public let id: String
    public let eleveId: String
    public let eleveLabel: String?
    public let debut: String
    public let fin: String
    public let motif: String
    public let statut: String
    public let motifJustif: String?
}

public struct CarnetEntree: Codable, Identifiable, Sendable {
    public let id: String
    public let dateEntree: String
    public let titre: String
}

public struct FamilleResume: Codable, Sendable {
    public let eleveId: String
    public let absencesAJustifier: [Absence]
    public let carnetASigner: [CarnetEntree]
    public let notes: [Note]
}

// MARK: - Notes, devoirs, cahier de textes

public struct Note: Codable, Identifiable, Sendable {
    public let id: String
    public let eleveId: String
    public let matiereId: String
    public let matiereLibelle: String?
    public let valeur: Double
    public let sur: Double
    public let dateNote: String
    public let libelle: String?
}

public struct NotePeriode: Codable, Identifiable, Sendable {
    public let id: String
    public let code: String
    public let libelle: String
    public let statut: String
}

public struct Devoir: Codable, Identifiable, Sendable {
    public let id: String
    public let periodeId: String
    public let matiereId: String
    public let matiereLibelle: String?
    public let classe: String
    public let titre: String
    public let dateDevoir: String
    public let sur: Double
}

public struct MoyenneMatiere: Codable, Sendable {
    public let matiereId: String
    public let matiereLibelle: String?
    public let periodeId: String
    public let moyenneSur20: Double
}

public struct EleveEffectif: Codable, Identifiable, Sendable {
    public let id: String
    public let nom: String
    public let prenom: String
}

public struct Effectif: Codable, Sendable {
    public let classe: String
    public let jour: String
    public let eleves: [EleveEffectif]
}

public struct CahierTexte: Codable, Identifiable, Sendable {
    public let id: String
    public let classe: String
    public let matiereLibelle: String
    public let titre: String
    public let consigne: String
    public let pourLe: String
}

// MARK: - Messagerie, annonces

public struct MsgFil: Codable, Identifiable, Sendable {
    public let id: String
    public let eleveId: String
    public let eleveLabel: String?
    public let sujet: String
    public let lastMessageAt: String
    public let nbNonLus: Int
}

public struct MsgPiece: Codable, Identifiable, Sendable {
    public let id: String
    public let nom: String
}

public struct Message: Codable, Identifiable, Sendable {
    public let id: String
    public let filId: String
    public let auteurLabel: String?
    public let corps: String
    public let createdAt: String
    public let pieces: [MsgPiece]
}

public struct FilDetail: Codable, Sendable {
    public let fil: MsgFil
    public let messages: [Message]
}

public struct Annonce: Codable, Identifiable, Sendable {
    public let id: String
    public let titre: String
    public let corps: String
    public let createdAt: String
}

/// Notification de l'ENT (`GET /notifications`) ; nommée ainsi pour ne pas masquer `Foundation.Notification`.
public struct NotificationEnt: Codable, Identifiable, Sendable {
    public let id: String
    public let eleveId: String?
    public let kind: String
    public let titre: String
    public let corps: String
    public let lu: Bool
    public let createdAt: String
}

// MARK: Signaler un incident (registre des violations, socle 27, complément G5)
// Source : `ent-types/src/rgpd_violations.rs` (`DeclarationBody`, `MaDeclarationDto`).

/// Corps de `POST /rgpd/violations/declarations` : une phrase obligatoire, des précisions facultatives.
public struct DeclarationIncidentBody: Codable, Equatable, Sendable {
    public let intitule: String
    public let description: String?
    /// Avis du déclarant : aucune donnée personnelle touchée. La direction requalifie ; l'horloge ne s'éteint pas.
    public let incidentSecurite: Bool

    public init(intitule: String, description: String? = nil, incidentSecurite: Bool = false) {
        self.intitule = intitule
        self.description = description
        self.incidentSecurite = incidentSecurite
    }
}

/// Ce que voit le déclarant (R-RG32) : la référence et l'avancement, rien d'autre.
public struct MaDeclaration: Codable, Identifiable, Sendable {
    public let id: String
    public let reference: String
    public let intitule: String
    public let connueLe: String
    /// `recue`, `en_cours` ou `close`.
    public let avancement: String
    public let message: String
}

// MARK: Mes absences (absences du personnel, socle 15)
// Source : `ent-types/src/absences_personnels.rs` (`DeclarerAbsenceBody`, `AbsenceDto`, `NatureDto`, `DeclarationDto`).

/// Une nature d'absence proposée à l'agent pour son engagement (liste courte, dans ses mots).
public struct NatureAbsence: Codable, Identifiable, Equatable, Sendable {
    public let code: String
    public let libelle: String
    public let famille: String
    /// Le texte libre est permis pour cette nature (jamais pour une nature sensible).
    public let texteLibrePermis: Bool
    public let pieceAttendue: String
    public var id: String { code }

    public init(code: String, libelle: String, famille: String = "", texteLibrePermis: Bool = false, pieceAttendue: String = "") {
        self.code = code
        self.libelle = libelle
        self.famille = famille
        self.texteLibrePermis = texteLibrePermis
        self.pieceAttendue = pieceAttendue
    }
}

/// Corps de `POST /personnels/absences` : l'agent connecté déclare sa propre absence (dates inclusives).
public struct DeclarerAbsenceBody: Codable, Equatable, Sendable {
    public let natureCode: String?
    /// `AAAA-MM-JJ`, jour de l'établissement.
    public let debut: String
    public let fin: String
    /// `HH:MM:SS` ; sans heures : journée entière.
    public let heureDebut: String?
    public let heureFin: String?
    public let texteLibre: String?
    /// « Je prolongerai » : la fin est une estimation.
    public let finProvisoire: Bool

    public init(natureCode: String? = nil, debut: String, fin: String, heureDebut: String? = nil, heureFin: String? = nil,
                texteLibre: String? = nil, finProvisoire: Bool = false) {
        self.natureCode = natureCode
        self.debut = debut
        self.fin = fin
        self.heureDebut = heureDebut
        self.heureFin = heureFin
        self.texteLibre = texteLibre
        self.finProvisoire = finProvisoire
    }
}

/// Une absence vue par l'agent lui-même (cercle RH).
public struct AbsencePersonnel: Codable, Identifiable, Equatable, Sendable {
    public let id: String
    public let agentId: String?
    /// Nom de l'agent (lu par la direction et les valideurs ; l'agent se reconnaît).
    public let agentLabel: String?
    /// `signalee`, `declaree`, `en_instruction`, `validee`, `refusee`, `annulee`…
    public let etat: String
    public let debut: String
    public let fin: String
    public let finProvisoire: Bool
    public let natureCode: String?
    public let natureLibelle: String?
    public let texteLibre: String?
    /// `interne` : la direction décide ; `externe` : l'employeur décide.
    public let decision: String
    public let confirmeePar: String?

    public init(id: String, agentId: String? = nil, agentLabel: String? = nil, etat: String, debut: String, fin: String, finProvisoire: Bool = false,
                natureCode: String? = nil, natureLibelle: String? = nil, texteLibre: String? = nil,
                decision: String = "interne", confirmeePar: String? = nil) {
        self.id = id
        self.agentId = agentId
        self.agentLabel = agentLabel
        self.etat = etat
        self.debut = debut
        self.fin = fin
        self.finProvisoire = finProvisoire
        self.natureCode = natureCode
        self.natureLibelle = natureLibelle
        self.texteLibre = texteLibre
        self.decision = decision
        self.confirmeePar = confirmeePar
    }

    // Décodage tolérant : seuls `id`, `etat`, `debut` et `fin` sont indispensables.
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        agentId = try c.decodeIfPresent(String.self, forKey: .agentId)
        agentLabel = try c.decodeIfPresent(String.self, forKey: .agentLabel)
        etat = try c.decode(String.self, forKey: .etat)
        debut = try c.decode(String.self, forKey: .debut)
        fin = try c.decode(String.self, forKey: .fin)
        finProvisoire = try c.decodeIfPresent(Bool.self, forKey: .finProvisoire) ?? false
        natureCode = try c.decodeIfPresent(String.self, forKey: .natureCode)
        natureLibelle = try c.decodeIfPresent(String.self, forKey: .natureLibelle)
        texteLibre = try c.decodeIfPresent(String.self, forKey: .texteLibre)
        decision = try c.decodeIfPresent(String.self, forKey: .decision) ?? "interne"
        confirmeePar = try c.decodeIfPresent(String.self, forKey: .confirmeePar)
    }
}

/// Réponse d'une déclaration : une absence par engagement touché, et les chevauchements à confirmer.
public struct DeclarationAbsence: Codable, Equatable, Sendable {
    public let absences: [AbsencePersonnel]
    public let chevauchements: [String]

    public init(absences: [AbsencePersonnel] = [], chevauchements: [String] = []) {
        self.absences = absences
        self.chevauchements = chevauchements
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        absences = try c.decodeIfPresent([AbsencePersonnel].self, forKey: .absences) ?? []
        chevauchements = try c.decodeIfPresent([String].self, forKey: .chevauchements) ?? []
    }
}

/// Corps de `POST /personnels/absences/{id}/prolonger` ou `/ecourter` : nouvelle dernière journée (inclusive).
public struct ChangerFinAbsenceBody: Codable, Equatable, Sendable {
    public let fin: String
    public let heureFin: String?
    public init(fin: String, heureFin: String? = nil) {
        self.fin = fin
        self.heureFin = heureFin
    }
}

/// Corps de `POST /personnels/absences/{id}/confirmer` : l'agent confirme une absence signalée et précise la nature.
public struct ConfirmerAbsenceBody: Codable, Equatable, Sendable {
    public let natureCode: String?
    public init(natureCode: String? = nil) { self.natureCode = natureCode }
}

/// Corps des décisions (`valider`, `refuser`) : tous les champs sont facultatifs.
public struct DecisionAbsenceBody: Codable, Equatable, Sendable {
    public let raisonCode: String?
    /// Note de 1 000 caractères, visible des seuls instructeurs.
    public let note: String?
    public init(raisonCode: String? = nil, note: String? = nil) {
        self.raisonCode = raisonCode
        self.note = note
    }
}

/// Une absence vue par ceux qui organisent la journée (R-AP3) : **aucune nature**, aucun motif, aucun traitement.
public struct AbsenceOrganisation: Codable, Identifiable, Equatable, Sendable {
    public let id: String
    public let agentId: String?
    public let agentLabel: String?
    public let debut: String
    public let fin: String
    /// `false` : signalée seulement, à ne pas annoncer à l'extérieur (R-AP46).
    public let confirmee: Bool

    public init(id: String, agentId: String? = nil, agentLabel: String? = nil, debut: String, fin: String, confirmee: Bool = true) {
        self.id = id
        self.agentId = agentId
        self.agentLabel = agentLabel
        self.debut = debut
        self.fin = fin
        self.confirmee = confirmee
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        agentId = try c.decodeIfPresent(String.self, forKey: .agentId)
        agentLabel = try c.decodeIfPresent(String.self, forKey: .agentLabel)
        debut = try c.decode(String.self, forKey: .debut)
        fin = try c.decode(String.self, forKey: .fin)
        confirmee = try c.decodeIfPresent(Bool.self, forKey: .confirmee) ?? true
    }
}

// MARK: Annuaire et mon service (personnels, socle 6, lot P12)
// Source : `ent-types/src/personnels.rs` (`AgentResumeDto`) et `personnels_services.rs` (`MesServicesDto`, `ServiceDto`).

/// Une ligne de l'annuaire interne : jamais de téléphone ; l'e-mail est réservé à l'annuaire interne.
public struct AgentResume: Codable, Identifiable, Equatable, Sendable {
    public let agentId: String
    public let nomAffiche: String
    public let fonctionLibelle: String?
    /// `prevu`, `actif`, `suspendu`, `parti`.
    public let etat: String
    public let email: String?
    public let identiteRestreinte: Bool
    public var id: String { agentId }

    public init(agentId: String, nomAffiche: String, fonctionLibelle: String? = nil, etat: String = "actif", email: String? = nil, identiteRestreinte: Bool = false) {
        self.agentId = agentId
        self.nomAffiche = nomAffiche
        self.fonctionLibelle = fonctionLibelle
        self.etat = etat
        self.email = email
        self.identiteRestreinte = identiteRestreinte
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        agentId = try c.decode(String.self, forKey: .agentId)
        nomAffiche = try c.decode(String.self, forKey: .nomAffiche)
        fonctionLibelle = try c.decodeIfPresent(String.self, forKey: .fonctionLibelle)
        etat = try c.decodeIfPresent(String.self, forKey: .etat) ?? "actif"
        email = try c.decodeIfPresent(String.self, forKey: .email)
        identiteRestreinte = try c.decodeIfPresent(Bool.self, forKey: .identiteRestreinte) ?? false
    }
}

/// Un service de l'agent connecté (matière, modalité, volume horaire).
public struct ServiceAgent: Codable, Identifiable, Equatable, Sendable {
    public let id: String
    public let matiereLibelle: String
    public let modalite: String
    public let code: String?
    public let heuresHebdo: Double?
    public let heuresAnnuelles: Double?
    public let du: String?
    public let au: String?
    public let etat: String
    public let vacant: Bool

    public init(id: String, matiereLibelle: String = "", modalite: String = "", code: String? = nil, heuresHebdo: Double? = nil,
                heuresAnnuelles: Double? = nil, du: String? = nil, au: String? = nil, etat: String = "", vacant: Bool = false) {
        self.id = id
        self.matiereLibelle = matiereLibelle
        self.modalite = modalite
        self.code = code
        self.heuresHebdo = heuresHebdo
        self.heuresAnnuelles = heuresAnnuelles
        self.du = du
        self.au = au
        self.etat = etat
        self.vacant = vacant
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        matiereLibelle = try c.decodeIfPresent(String.self, forKey: .matiereLibelle) ?? ""
        modalite = try c.decodeIfPresent(String.self, forKey: .modalite) ?? ""
        code = try c.decodeIfPresent(String.self, forKey: .code)
        heuresHebdo = try c.decodeIfPresent(Double.self, forKey: .heuresHebdo)
        heuresAnnuelles = try c.decodeIfPresent(Double.self, forKey: .heuresAnnuelles)
        du = try c.decodeIfPresent(String.self, forKey: .du)
        au = try c.decodeIfPresent(String.self, forKey: .au)
        etat = try c.decodeIfPresent(String.self, forKey: .etat) ?? ""
        vacant = try c.decodeIfPresent(Bool.self, forKey: .vacant) ?? false
    }
}

/// Alerte de cohérence : jamais bloquante.
public struct AlerteService: Codable, Equatable, Sendable {
    public let code: String
    public init(code: String) { self.code = code }
}

/// `GET /personnels/moi/services` : mes services, mes heures attribuées et dues.
public struct MesServices: Codable, Equatable, Sendable {
    public let le: String
    public let services: [ServiceAgent]
    public let heuresAttribuees: Double
    public let heuresDues: Double?
    public let alertes: [AlerteService]

    public init(le: String, services: [ServiceAgent] = [], heuresAttribuees: Double = 0, heuresDues: Double? = nil, alertes: [AlerteService] = []) {
        self.le = le
        self.services = services
        self.heuresAttribuees = heuresAttribuees
        self.heuresDues = heuresDues
        self.alertes = alertes
    }

    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        le = try c.decode(String.self, forKey: .le)
        services = try c.decodeIfPresent([ServiceAgent].self, forKey: .services) ?? []
        heuresAttribuees = try c.decodeIfPresent(Double.self, forKey: .heuresAttribuees) ?? 0
        heuresDues = try c.decodeIfPresent(Double.self, forKey: .heuresDues)
        alertes = try c.decodeIfPresent([AlerteService].self, forKey: .alertes) ?? []
    }
}

// MARK: - Discipline : noter un fait (socle 13, lot D1)

/// Une catégorie de fait de l'établissement. Les drapeaux légaux (engagement, conseil) restent au serveur.
public struct CategorieFait: Codable, Identifiable, Equatable, Sendable {
    public let id: String
    public let codeScolia: String
    public let libelle: String
    public let actif: Bool
    public let ordre: Int

    public init(id: String, codeScolia: String, libelle: String, actif: Bool = true, ordre: Int = 0) {
        self.id = id
        self.codeScolia = codeScolia
        self.libelle = libelle
        self.actif = actif
        self.ordre = ordre
    }
}

/// Corps de `POST /discipline/observations` : `sens` = `positive` ou `negative` ; `visibleFamille` absent = réglage de l'établissement.
public struct ObservationBody: Codable, Equatable, Sendable {
    public let eleves: [String]
    public let sens: String
    public let categorieId: String?
    public let texte: String
    public let visibleFamille: Bool?

    public init(eleves: [String], sens: String, categorieId: String? = nil, texte: String, visibleFamille: Bool? = nil) {
        self.eleves = eleves
        self.sens = sens
        self.categorieId = categorieId
        self.texte = texte
        self.visibleFamille = visibleFamille
    }
}

/// L'observation enregistrée pour un élève.
public struct ObservationFait: Codable, Identifiable, Equatable, Sendable {
    public let id: String
    public let eleveId: String
    public let sens: String
    public let categorieId: String?
    public let texte: String
    public let visibleFamille: Bool
    public let etat: String

    public init(id: String, eleveId: String, sens: String, categorieId: String? = nil, texte: String, visibleFamille: Bool = false, etat: String = "") {
        self.id = id
        self.eleveId = eleveId
        self.sens = sens
        self.categorieId = categorieId
        self.texte = texte
        self.visibleFamille = visibleFamille
        self.etat = etat
    }
}
