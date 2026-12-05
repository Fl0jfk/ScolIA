//! Catalogue fermé des tâches (IA_COEUR §4.5, `30_ASSISTANT_IA.md` §9.2).
//!
//! Lot CH1 : la tâche déterministe qui rebranche le copilote, et les tâches que ScolIA ferme d'avance.
//! Les tâches à modèle (résumés, rédaction) arrivent avec CH6 et CH7 ; elles ne peuvent appeler que des
//! capacités du registre.

use crate::types::{ClasseTraitement, Profil, Tache};

pub const TACHES: &[Tache] = &[
    Tache {
        code: "question.frequente",
        capacites: &[
            "etablissement.effectif.lire",
            "absences.non_justifiees.lire",
            "facturation.impayes.compter",
            "eleves.sans_compte.compter",
            "discipline.alertes.compter",
        ],
        classe: ClasseTraitement::Local,
        avec_modele: false,
        profils: &[Profil::Personnel],
        fermee_par_scolia: false,
    },
    // Appréciations : tâche préparée, fermée jusqu'à l'avis juridique (D30-11, AI Act annexe III 3 b).
    Tache {
        code: "appreciation.rediger",
        capacites: &[],
        classe: ClasseTraitement::Standard,
        avec_modele: true,
        profils: &[Profil::Personnel],
        fermee_par_scolia: true,
    },
];

/// Tâche par code.
pub fn tache(code: &str) -> Option<&'static Tache> {
    TACHES.iter().find(|t| t.code == code)
}
