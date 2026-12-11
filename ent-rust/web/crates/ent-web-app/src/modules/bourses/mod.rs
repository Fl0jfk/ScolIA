//! Bourses (socle 26) : espace famille `/web/mes-bourses` (lot B1). Lecture seule : statut, échelon, montant annuel et trois
//! versements trimestriels, motif codé d'un refus. Atteint depuis la page « Factures » (pas d'entrée de menu propre).
//! Le serveur décide qui voit quoi ; l'écran affiche.

mod famille;
pub mod modele;

pub use famille::{PageBoursesFamille, ADRESSE_MES_BOURSES};
