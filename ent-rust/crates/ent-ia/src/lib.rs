//! Cœur IA de ScolIA — socle 30, lot CH1 (`docs/socles/30_ASSISTANT_IA.md` §28, `docs/socles/IA_COEUR.md` §4 et §5).
//!
//! L'IA n'est pas un module qui voit tout : c'est un **client des services métier**, par des *capacités*
//! déclarées par les socles et compilées dans ce registre. Ce crate ne contient que le **contrat** et la
//! **politique** : aucun réseau, aucune base, aucun modèle de langage. Il répond à une seule question :
//! « cette personne, avec ces droits, dans cet établissement, peut-elle lancer cette tâche ? »
//!
//! - [`types`] : `Capacite`, `Genre`, `Sensibilite`, `NiveauConfirmation`, `ClasseTraitement`, `Profil`.
//! - [`registre`] : le registre statique des capacités (jamais étendu à l'exécution).
//! - [`taches`] : le catalogue fermé des tâches et ce qu'elles ont le droit d'appeler.
//! - [`politique`] : réglages de l'établissement, décision d'autorisation, coupe-circuit.
//! - [`brouillon`] : empreinte canonique et valeurs typées des brouillons d'action.
//! - [`fournisseur`] : fournisseur nul et simulé (CH4) ; [`sortie`] : validation des sorties, pseudonymes.
//! - [`garde`] : contrôles du registre (droit obligatoire, commande sans simulation refusée, sensibilité).

pub mod brouillon;
pub mod fournisseur;
pub mod garde;
pub mod politique;
pub mod registre;
pub mod sortie;
pub mod taches;
pub mod types;

pub use politique::{decider, Decision, Motif, Reglage};
pub use registre::{capacite, REGISTRE};
pub use taches::{tache, TACHES};
pub use types::{
    Capacite, ClasseTraitement, Genre, NiveauConfirmation, PorteeCible, Profil, Sensibilite, Tache,
};
