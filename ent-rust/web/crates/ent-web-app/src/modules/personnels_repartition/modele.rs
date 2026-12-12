//! Logique d'écran pure de la préparation de la répartition N+1 (socle 6, lot P11d, PRS-50 et PRS-52) : libellés,
//! tons, tuiles. Aucune règle métier : le serveur décide (reconductibilité, titulaires, année courante).

use ent_types::personnels_repartition::{
    ComparaisonRepartitionDto, LigneReconductionDto, ReconductionDto,
};
use ent_web_ui::TonEtat;

/// Les deux années doivent être choisies et différentes avant tout appel.
pub fn annees_valides(source: &str, cible: &str) -> bool {
    !source.is_empty() && !cible.is_empty() && source != cible
}

pub fn libelle_decision(code: &str) -> &'static str {
    match code {
        "reconductible" => "Sera reconduit",
        "reconduit" => "Reconduit",
        "deja_present" => "Déjà prévu l'an prochain",
        "sans_cible" => "Pas de classe ou groupe équivalent",
        "laisse_de_cote" => "Laissé de côté",
        _ => "Décision inconnue",
    }
}

pub fn ton_decision(code: &str) -> TonEtat {
    match code {
        "reconduit" => TonEtat::Ok,
        "reconductible" => TonEtat::Info,
        "sans_cible" => TonEtat::Avertissement,
        _ => TonEtat::Neutre,
    }
}

pub fn libelle_titulaire(code: &str) -> &'static str {
    match code {
        "aucun" => "Sans titulaire",
        "reconductible" => "Titulaire reconduit",
        "reconduit" => "Titulaire reconduit",
        "indisponible" => "Titulaire sans engagement à la rentrée",
        "non_demande" => "Titulaire non reconduit",
        _ => "Titulaire inconnu",
    }
}

/// Intitulé d'un service : classe ou groupe, matière, modalité.
pub fn intitule(l: &LigneReconductionDto) -> String {
    let cible = l
        .classe_code
        .as_deref()
        .or(l.groupe_code.as_deref())
        .unwrap_or("sans classe");
    format!("{cible} — {}", l.matiere)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tuile {
    pub libelle: &'static str,
    pub valeur: i64,
    pub ton: TonEtat,
}

pub fn tuiles_reconduction(r: &ReconductionDto) -> Vec<Tuile> {
    let t = |libelle, valeur: i64, ton| Tuile {
        libelle,
        valeur,
        ton: if valeur > 0 { ton } else { TonEtat::Neutre },
    };
    vec![
        t("Services reconduits", r.reconduits, TonEtat::Ok),
        t("Déjà prévus", r.deja_presents, TonEtat::Neutre),
        t(
            "Sans équivalent l'an prochain",
            r.sans_cible,
            TonEtat::Avertissement,
        ),
        t(
            "Titulaires reconduits",
            r.titulaires_reconduits,
            TonEtat::Ok,
        ),
        t(
            "Titulaires sans engagement à la rentrée",
            r.titulaires_indisponibles,
            TonEtat::Avertissement,
        ),
    ]
}

pub fn tuiles_comparaison(c: &ComparaisonRepartitionDto) -> Vec<Tuile> {
    let t = |libelle, valeur: i64, ton| Tuile {
        libelle,
        valeur,
        ton: if valeur > 0 { ton } else { TonEtat::Neutre },
    };
    vec![
        t(
            "Services l'année source",
            c.services_source,
            TonEtat::Neutre,
        ),
        t("Services l'année cible", c.services_cible, TonEtat::Neutre),
        t(
            "Vacants l'année cible",
            c.vacants_cible,
            TonEtat::Avertissement,
        ),
        t("Non reconduits", c.non_reconduits, TonEtat::Avertissement),
        t("Nouveaux", c.nouveaux, TonEtat::Info),
    ]
}

/// Ce que l'écran annonce après l'application de la reconduction.
pub fn phrase_reconduction(r: &ReconductionDto) -> String {
    format!(
        "{} service{} reconduit{} ; {} déjà prévu{}, {} sans équivalent.",
        r.reconduits,
        if r.reconduits > 1 { "s" } else { "" },
        if r.reconduits > 1 { "s" } else { "" },
        r.deja_presents,
        if r.deja_presents > 1 { "s" } else { "" },
        r.sans_cible
    )
}

pub fn phrase_ouverture(ouverts: i64, vacants: i64) -> String {
    format!(
        "Répartition ouverte : {ouverts} service{} visible{}, dont {vacants} vacant{}.",
        if ouverts > 1 { "s" } else { "" },
        if ouverts > 1 { "s" } else { "" },
        if vacants > 1 { "s" } else { "" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn ligne(classe: Option<&str>, groupe: Option<&str>) -> LigneReconductionDto {
        LigneReconductionDto {
            service_id: Uuid::nil(),
            classe_code: classe.map(str::to_string),
            groupe_code: groupe.map(str::to_string),
            matiere: "Mathématiques".into(),
            modalite: "cours".into(),
            code: None,
            heures_hebdo: Some(4.0),
            titulaire_agent_id: None,
            decision: "reconductible".into(),
            titulaire: "aucun".into(),
            nouveau_service_id: None,
        }
    }

    fn reconduction() -> ReconductionDto {
        ReconductionDto {
            source_annee_id: Uuid::nil(),
            cible_annee_id: Uuid::nil(),
            appliquee: false,
            lignes: vec![],
            reconduits: 12,
            deja_presents: 1,
            sans_cible: 2,
            titulaires_reconduits: 10,
            titulaires_indisponibles: 0,
        }
    }

    #[test]
    fn deux_annees_distinctes_sont_requises() {
        assert!(annees_valides("a", "b"));
        assert!(!annees_valides("a", "a"));
        assert!(!annees_valides("", "b"));
        assert!(!annees_valides("a", ""));
    }

    #[test]
    fn chaque_decision_et_titulaire_a_un_libelle() {
        for c in [
            "reconductible",
            "reconduit",
            "deja_present",
            "sans_cible",
            "laisse_de_cote",
        ] {
            assert_ne!(libelle_decision(c), "Décision inconnue", "{c}");
        }
        for c in [
            "aucun",
            "reconductible",
            "reconduit",
            "indisponible",
            "non_demande",
        ] {
            assert_ne!(libelle_titulaire(c), "Titulaire inconnu", "{c}");
        }
        assert_eq!(ton_decision("sans_cible"), TonEtat::Avertissement);
        assert_eq!(ton_decision("reconduit"), TonEtat::Ok);
    }

    #[test]
    fn l_intitule_prefere_la_classe_puis_le_groupe() {
        assert_eq!(
            intitule(&ligne(Some("6A"), Some("G1"))),
            "6A — Mathématiques"
        );
        assert_eq!(intitule(&ligne(None, Some("G1"))), "G1 — Mathématiques");
        assert_eq!(intitule(&ligne(None, None)), "sans classe — Mathématiques");
    }

    #[test]
    fn les_tuiles_ne_colorent_que_les_valeurs_non_nulles() {
        let t = tuiles_reconduction(&reconduction());
        assert_eq!(t.len(), 5);
        assert_eq!(t[0].ton, TonEtat::Ok);
        assert_eq!(t[4].valeur, 0);
        assert_eq!(t[4].ton, TonEtat::Neutre);
    }

    #[test]
    fn les_phrases_accordent_le_pluriel() {
        assert_eq!(
            phrase_reconduction(&reconduction()),
            "12 services reconduits ; 1 déjà prévu, 2 sans équivalent."
        );
        assert_eq!(
            phrase_ouverture(1, 0),
            "Répartition ouverte : 1 service visible, dont 0 vacant."
        );
        assert!(phrase_ouverture(3, 2).contains("3 services visibles, dont 2 vacants"));
    }
}
