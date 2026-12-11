//! Présentation des bourses : textes et tons, sans accès réseau (testés ci-dessous).

use ent_web_ui::TonEtat;

pub fn euros(centimes: i64) -> String {
    crate::modules::finances::modele::euros(centimes)
}

pub fn ton_statut(statut: &str) -> TonEtat {
    match statut {
        "accordee" => TonEtat::Ok,
        "instruction" | "demande" => TonEtat::Info,
        "refusee" => TonEtat::Mal,
        _ => TonEtat::Neutre,
    }
}

pub fn libelle_mode(mode: &str) -> &'static str {
    match mode {
        "deduction" => "Déduite de la facture de l'établissement",
        "famille" => "Versée à la famille",
        _ => "Mode de versement à préciser",
    }
}

pub const NOMS_TRIMESTRES: [&str; 3] = ["1er trimestre", "2e trimestre", "3e trimestre"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_ton_suit_le_statut() {
        assert_eq!(ton_statut("accordee"), TonEtat::Ok);
        assert_eq!(ton_statut("refusee"), TonEtat::Mal);
        assert_eq!(ton_statut("autre"), TonEtat::Neutre);
    }

    #[test]
    fn le_mode_de_versement_est_en_toutes_lettres() {
        assert!(libelle_mode("deduction").contains("facture"));
        assert!(libelle_mode("famille").contains("famille"));
        assert!(libelle_mode("?").contains("préciser"));
    }
}
