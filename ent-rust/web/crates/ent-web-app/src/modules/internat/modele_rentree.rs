//! Logique d'écran de la rentrée de l'internat (socle 41, palier I8) : libellés des raisons de
//! placement, lignes à traiter, composition de l'acceptation d'une chambre et de la reconduction.
//! Pure : ni Leptos ni réseau. Les contraintes (public, contacts interdits, accessibilité) et la
//! reconduction restent côté serveur ; l'écran ne propose que ce que le serveur a proposé.

use ent_types::internat_rentree::{
    AcceptationChambreDto, ChambreProposeeDto, PlaceAccepteeDto, ReconductionSaisieDto,
    RepartitionDto, TableauRentreeDto, TableauRentreeLigneDto,
};
use uuid::Uuid;

pub fn libelle_raison(code: &str) -> String {
    match code {
        "voeu_mutuel" => "Vœu mutuel".to_string(),
        "meme_niveau" => "Même niveau".to_string(),
        "accessibilite" => "Chambre accessible".to_string(),
        "public" => "Public de la chambre".to_string(),
        autre => autre.replace('_', " "),
    }
}

pub fn libelle_non_place(code: &str) -> String {
    match code {
        "sexe_inconnu" => "Public de chambre non renseigné".to_string(),
        "aucune_chambre_compatible" => "Aucune chambre compatible".to_string(),
        "capacite_epuisee" => "Plus de lit disponible".to_string(),
        autre => autre.replace('_', " "),
    }
}

/// « 3 sur 5 vœux mutuels satisfaits » ; pas de pourcentage trompeur quand il n'y en a aucun.
pub fn texte_voeux(r: &RepartitionDto) -> String {
    if r.voeux_mutuels == 0 {
        "Aucun vœu mutuel à satisfaire.".to_string()
    } else {
        format!(
            "{} vœu(x) mutuel(s) satisfait(s) sur {}.",
            r.voeux_mutuels_satisfaits, r.voeux_mutuels
        )
    }
}

/// Lignes à traiter en premier : à reconduire, puis sans chambre.
pub fn lignes_a_traiter(t: &TableauRentreeDto) -> Vec<TableauRentreeLigneDto> {
    let mut v: Vec<TableauRentreeLigneDto> = t
        .lignes
        .iter()
        .filter(|l| l.a_reconduire || l.chambre_code.is_none())
        .cloned()
        .collect();
    v.sort_by_key(|l| (!l.a_reconduire, l.nom.clone(), l.prenom.clone()));
    v
}

pub fn nom_complet(prenom: &Option<String>, nom: &Option<String>) -> String {
    match (prenom, nom) {
        (Some(p), Some(n)) => format!("{p} {n}"),
        (None, Some(n)) => n.clone(),
        (Some(p), None) => p.clone(),
        (None, None) => "Élève".to_string(),
    }
}

/// Acceptation d'une chambre proposée : toutes ses places, sans rien changer à la proposition.
pub fn composer_acceptation(annee: Uuid, c: &ChambreProposeeDto) -> AcceptationChambreDto {
    AcceptationChambreDto {
        annee_id: annee,
        places: c
            .places
            .iter()
            .map(|p| PlaceAccepteeDto {
                eleve_id: p.eleve_id,
                lit_id: p.lit_id,
                besoin_accessibilite: c.accessible_pmr,
            })
            .collect(),
    }
}

/// Aucune reconduction tacite (S-4116) : l'envoi n'a lieu que sur confirmation explicite.
pub fn composer_reconduction(annee: Uuid, eleve: Uuid) -> ReconductionSaisieDto {
    ReconductionSaisieDto {
        annee_id: annee,
        eleve_id: eleve,
        confirmer: true,
        besoin_accessibilite: false,
    }
}

/// Une reconduction n'est proposée que si l'ancien lit est encore libre à la rentrée ; sinon la
/// répartition prend le relais.
pub fn texte_creneau(l: &TableauRentreeLigneDto) -> String {
    match &l.installation {
        Some(c) => format!(
            "Installation le {} à {}",
            c.jour.format("%d/%m"),
            c.debut.format("%H:%M")
        ),
        None => "Installation non réservée".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveTime};
    use ent_types::internat_rentree::{CreneauRefDto, PlaceProposeeDto};

    fn ligne(nom: &str, chambre: Option<&str>, a_reconduire: bool) -> TableauRentreeLigneDto {
        TableauRentreeLigneDto {
            eleve_id: Uuid::from_u128(1),
            nom: Some(nom.into()),
            prenom: Some("Léa".into()),
            chambre_code: chambre.map(str::to_string),
            lit_numero: None,
            installation: None,
            voeux: 0,
            reinscrit: true,
            a_reconduire,
        }
    }

    fn tableau(lignes: Vec<TableauRentreeLigneDto>) -> TableauRentreeDto {
        TableauRentreeDto {
            annee_id: Uuid::from_u128(2),
            rentree: NaiveDate::from_ymd_opt(2027, 9, 1).unwrap(),
            internes: 10,
            loges: 5,
            a_reconduire: 1,
            installations_reservees: 3,
            lignes,
        }
    }

    #[test]
    fn lignes_a_traiter_ordonnees() {
        let t = tableau(vec![
            ligne("Zola", Some("A1"), false),
            ligne("Petit", None, false),
            ligne("Dupont", Some("A2"), true),
        ]);
        let v = lignes_a_traiter(&t);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].nom.as_deref(), Some("Dupont"));
        assert_eq!(v[1].nom.as_deref(), Some("Petit"));
    }

    #[test]
    fn libelles_de_raisons() {
        assert_eq!(libelle_raison("voeu_mutuel"), "Vœu mutuel");
        assert_eq!(libelle_raison("autre_code"), "autre code");
        assert_eq!(
            libelle_non_place("capacite_epuisee"),
            "Plus de lit disponible"
        );
    }

    #[test]
    fn voeux_sans_pourcentage_trompeur() {
        let mut r = RepartitionDto {
            annee_id: Uuid::from_u128(2),
            rentree: NaiveDate::from_ymd_opt(2027, 9, 1).unwrap(),
            chambres: vec![],
            non_places: vec![],
            voeux_mutuels_satisfaits: 0,
            voeux_mutuels: 0,
        };
        assert_eq!(texte_voeux(&r), "Aucun vœu mutuel à satisfaire.");
        r.voeux_mutuels = 5;
        r.voeux_mutuels_satisfaits = 3;
        assert_eq!(texte_voeux(&r), "3 vœu(x) mutuel(s) satisfait(s) sur 5.");
    }

    #[test]
    fn acceptation_reprend_la_proposition_a_l_identique() {
        let c = ChambreProposeeDto {
            chambre_id: Uuid::from_u128(5),
            chambre_code: "12".into(),
            public: "filles".into(),
            accessible_pmr: true,
            deja_occupes: 0,
            places: vec![
                PlaceProposeeDto {
                    eleve_id: Uuid::from_u128(6),
                    nom: None,
                    prenom: None,
                    niveau: None,
                    lit_id: Uuid::from_u128(7),
                    lit_numero: 1,
                    raisons: vec![],
                },
                PlaceProposeeDto {
                    eleve_id: Uuid::from_u128(8),
                    nom: None,
                    prenom: None,
                    niveau: None,
                    lit_id: Uuid::from_u128(9),
                    lit_numero: 2,
                    raisons: vec![],
                },
            ],
        };
        let a = composer_acceptation(Uuid::from_u128(2), &c);
        assert_eq!(a.places.len(), 2);
        assert_eq!(a.places[1].lit_id, Uuid::from_u128(9));
        assert!(a.places.iter().all(|p| p.besoin_accessibilite));
    }

    #[test]
    fn reconduction_toujours_confirmee_par_un_geste() {
        let r = composer_reconduction(Uuid::from_u128(2), Uuid::from_u128(3));
        assert!(r.confirmer && !r.besoin_accessibilite);
    }

    #[test]
    fn creneau_et_noms() {
        let mut l = ligne("Petit", None, false);
        assert_eq!(texte_creneau(&l), "Installation non réservée");
        l.installation = Some(CreneauRefDto {
            jour: NaiveDate::from_ymd_opt(2027, 8, 31).unwrap(),
            debut: NaiveTime::from_hms_opt(14, 30, 0).unwrap(),
        });
        assert_eq!(texte_creneau(&l), "Installation le 31/08 à 14:30");
        assert_eq!(nom_complet(&None, &None), "Élève");
    }
}
