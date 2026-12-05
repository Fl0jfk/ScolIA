//! Types du contrat (IA_COEUR §4.3, §5, §6.2, §7.2, §10.3).

use ent_auth::Action;

/// Genre d'une capacité : une lecture n'a pas d'effet ; une commande se *prépare* puis s'exécute sur
/// confirmation humaine, jamais depuis le modèle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Genre {
    Lecture,
    Commande,
}

/// Classe de sensibilité des données d'une vue (IA_COEUR §7.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sensibilite {
    /// Public ou structurel.
    C0,
    /// Scolaire courant.
    C1,
    /// Personnel (état civil, finances, discipline, messages).
    C2,
    /// Particulier (art. 9 RGPD) : exclu par défaut.
    C3,
    /// Secret : jamais.
    C4,
}

impl Sensibilite {
    pub fn code(self) -> &'static str {
        match self {
            Self::C0 => "C0",
            Self::C1 => "C1",
            Self::C2 => "C2",
            Self::C3 => "C3",
            Self::C4 => "C4",
        }
    }
}

/// Niveau de confirmation d'une commande (IA_COEUR §6.2). Une lecture n'en a pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NiveauConfirmation {
    /// Confirmation simple.
    N1,
    /// Confirmation détaillée, élément par élément.
    N2,
    /// Confirmation renforcée : ré-authentification récente.
    N3,
}

/// Sur quoi porte une capacité.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PorteeCible {
    Eleve,
    Classe,
    Etablissement,
    Moi,
}

/// Classe de traitement (IA_COEUR §10.3) : ce qui décide quel fournisseur peut recevoir quelles données.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClasseTraitement {
    /// Fournisseur API de l'Union européenne contractualisé : C0, C1, C2 pseudonymisé.
    Standard,
    /// Auto-hébergé ou hébergeur qualifié : ajoute C3. Fermée tant qu'aucun fournisseur n'est contractualisé.
    Sensible,
    /// Aucun modèle externe : règles et intentions déterministes.
    Local,
}

impl ClasseTraitement {
    /// Plus forte sensibilité qu'une tâche de cette classe peut recevoir.
    pub fn sensibilite_max(self) -> Sensibilite {
        match self {
            Self::Local | Self::Standard => Sensibilite::C2,
            Self::Sensible => Sensibilite::C3,
        }
    }
}

/// Profil d'usage de la personne qui parle à l'assistant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Profil {
    Personnel,
    Responsable,
    EleveMajeur,
    EleveMineur,
}

impl Profil {
    pub fn code(self) -> &'static str {
        match self {
            Self::Personnel => "personnel",
            Self::Responsable => "responsable",
            Self::EleveMajeur => "eleve_majeur",
            Self::EleveMineur => "eleve_mineur",
        }
    }

    pub fn parse(code: &str) -> Option<Self> {
        Some(match code {
            "personnel" => Self::Personnel,
            "responsable" => Self::Responsable,
            "eleve_majeur" => Self::EleveMajeur,
            "eleve_mineur" => Self::EleveMineur,
            _ => return None,
        })
    }
}

/// Une opération nommée, déclarée par un socle, que l'assistant peut appeler (IA_COEUR §4.3).
///
/// Le registre est **statique** : aucun établissement, aucune donnée, aucun modèle ne peut y ajouter une
/// capacité. Les droits sont **tous requis** (D-017) ; une liste vide est interdite (test de garde).
#[derive(Debug, Clone, Copy)]
pub struct Capacite {
    /// Identifiant stable, `domaine.objet.verbe` en minuscules.
    pub id: &'static str,
    pub genre: Genre,
    /// Socle propriétaire.
    pub socle: u8,
    /// Droits du catalogue D-017, tous requis.
    pub droits: &'static [Action],
    pub portee: PorteeCible,
    pub sensibilite: Sensibilite,
    /// La vue contient du texte saisi par des tiers (jamais une consigne).
    pub donnees_non_fiables: bool,
    /// Lignes ou entités renvoyées au plus.
    pub volume_max: u32,
    /// Commandes seulement : niveau de confirmation fixé par le socle.
    pub confirmation: Option<NiveauConfirmation>,
    /// Commandes seulement : la commande sait dire, sans rien écrire, ce qu'elle ferait.
    pub simulation: bool,
    /// Ce que le modèle lit pour choisir : français, factuel, 300 caractères au plus.
    pub description_modele: &'static str,
}

/// Une tâche typée : l'assistant n'exécute pas une « question libre sur tout » (IA_COEUR §4.5).
#[derive(Debug, Clone, Copy)]
pub struct Tache {
    pub code: &'static str,
    /// Capacités que la tâche peut appeler (sous-ensemble du registre).
    pub capacites: &'static [&'static str],
    pub classe: ClasseTraitement,
    /// Un modèle de langage intervient-il ? (`false` : tâche déterministe, servie sans fournisseur.)
    pub avec_modele: bool,
    /// Profils auxquels ScolIA permet d'ouvrir la tâche.
    pub profils: &'static [Profil],
    /// Fermée par ScolIA : aucun réglage d'établissement ne l'ouvre (ex. appréciations, AI Act annexe III).
    pub fermee_par_scolia: bool,
}
