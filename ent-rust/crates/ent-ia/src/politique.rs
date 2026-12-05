//! Politique : qui peut lancer quelle tâche, et pourquoi pas (IA_COEUR §3, §5.5 ; `30_ASSISTANT_IA.md` §17).
//!
//! Une tâche est autorisée si et seulement si **tout** est vrai : l'assistant est actif dans
//! l'établissement (coupe-circuit levé), la tâche existe et n'est pas fermée par ScolIA, elle est ouverte
//! pour le profil par l'établissement, la personne a `ia.utiliser` (ou le droit de son profil), et elle a
//! **tous** les droits de **chaque** capacité de la tâche. Le droit d'usage est nécessaire, jamais suffisant.
//! La décision ne dépend d'aucun texte saisi par un tiers.

use std::collections::HashSet;

use ent_auth::Action;

use crate::registre::capacite;
use crate::taches::tache;
use crate::types::{ClasseTraitement, Profil, Sensibilite};

/// Réglages d'un établissement qui entrent dans la décision (table `ent_ia_reglage` et `ent_ia_tache_ouverte`).
#[derive(Debug, Clone, Default)]
pub struct Reglage {
    /// Assistant activé (défaut : non). `false` = coupe-circuit : tout est refusé, rien n'est effacé.
    pub actif: bool,
    /// Couples (tâche, profil) ouverts par l'établissement.
    pub taches_ouvertes: HashSet<(String, Profil)>,
    /// Une classe de traitement « sensible » est-elle contractualisée ? (Fermée tant que non.)
    pub classe_sensible_disponible: bool,
}

impl Reglage {
    pub fn ouvrir(&mut self, tache: &str, profil: Profil) {
        self.taches_ouvertes.insert((tache.to_string(), profil));
    }
}

/// Raison d'un refus. Les messages affichés sont neutres ; ce code sert au journal et aux tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Motif {
    /// Coupe-circuit ou assistant non activé.
    AssistantInactif,
    TacheInconnue,
    /// Fermée par ScolIA : aucun réglage ne l'ouvre.
    TacheFermee,
    /// L'établissement n'a pas ouvert cette tâche pour ce profil.
    TacheNonOuverte,
    /// ScolIA ne permet pas cette tâche à ce profil.
    ProfilNonAdmis,
    /// Il manque `ia.utiliser` (ou le droit d'usage du profil).
    DroitUsageManquant,
    /// Il manque un droit d'une capacité : code de l'action.
    DroitManquant(&'static str),
    /// Une capacité cite un identifiant absent du registre (faute de code).
    CapaciteInconnue,
    /// Une vue plus sensible que la classe de traitement ne l'admet.
    SensibiliteExcessive,
    /// Classe « sensible » non contractualisée.
    ClasseIndisponible,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Autorisee,
    Refusee(Motif),
}

impl Decision {
    pub fn est_autorisee(&self) -> bool {
        matches!(self, Decision::Autorisee)
    }
}

/// Droit d'usage selon le profil.
fn droit_usage(profil: Profil) -> Action {
    match profil {
        Profil::Personnel => Action::IaUtiliser,
        Profil::Responsable => Action::IaFamillesUtiliser,
        Profil::EleveMajeur | Profil::EleveMineur => Action::IaElevesUtiliser,
    }
}

/// Décide si la personne peut lancer `tache_code`. `a_le_droit` répond pour la personne **au moment de
/// l'appel** (moteur D-017, rôles attribués et délégations compris) : la politique n'a aucune mémoire de droits.
pub fn decider(
    reglage: &Reglage,
    tache_code: &str,
    profil: Profil,
    a_le_droit: impl Fn(Action) -> bool,
) -> Decision {
    use Decision::Refusee;
    if !reglage.actif {
        return Refusee(Motif::AssistantInactif);
    }
    let Some(t) = tache(tache_code) else {
        return Refusee(Motif::TacheInconnue);
    };
    if t.fermee_par_scolia {
        return Refusee(Motif::TacheFermee);
    }
    if !t.profils.contains(&profil) {
        return Refusee(Motif::ProfilNonAdmis);
    }
    if !reglage
        .taches_ouvertes
        .contains(&(t.code.to_string(), profil))
    {
        return Refusee(Motif::TacheNonOuverte);
    }
    if t.classe == ClasseTraitement::Sensible && !reglage.classe_sensible_disponible {
        return Refusee(Motif::ClasseIndisponible);
    }
    if !a_le_droit(droit_usage(profil)) {
        return Refusee(Motif::DroitUsageManquant);
    }
    for id in t.capacites {
        let Some(c) = capacite(id) else {
            return Refusee(Motif::CapaciteInconnue);
        };
        if c.sensibilite > t.classe.sensibilite_max() {
            return Refusee(Motif::SensibiliteExcessive);
        }
        // C3 et C4 : jamais sans le droit dédié, même si la classe de traitement les admet.
        if c.sensibilite >= Sensibilite::C3 && !a_le_droit(Action::IaDonneesSensibles) {
            return Refusee(Motif::DroitManquant(Action::IaDonneesSensibles.code()));
        }
        for d in c.droits {
            if !a_le_droit(*d) {
                return Refusee(Motif::DroitManquant(d.code()));
            }
        }
    }
    Decision::Autorisee
}
