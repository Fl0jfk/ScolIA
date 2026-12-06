//! Champs de saisie d'une sanction, partagés par les décisions du conseil, après avis et après recours.
//! La cohérence (durée, sursis, services, plafonds) est jugée par le serveur, qui motive son refus.

use ent_web_ui::{Case, ChampTexte, Selection, ZoneTexte};
use leptos::prelude::*;

use super::modele_d3::{options, SaisieDecision, CATEGORIES_SANCTION, SERVICES_ANNEXES, SURSIS};

#[derive(Clone, Copy)]
pub struct SignauxSanction {
    pub categorie: RwSignal<String>,
    pub service: RwSignal<String>,
    pub duree: RwSignal<String>,
    pub debut: RwSignal<String>,
    pub heures: RwSignal<String>,
    pub sursis: RwSignal<String>,
    pub sursis_jours: RwSignal<String>,
    pub revocable: RwSignal<String>,
    pub alternative: RwSignal<bool>,
    pub motivation: RwSignal<String>,
}

impl SignauxSanction {
    pub fn nouveau() -> Self {
        Self {
            categorie: RwSignal::new(String::new()),
            service: RwSignal::new(String::new()),
            duree: RwSignal::new(String::new()),
            debut: RwSignal::new(String::new()),
            heures: RwSignal::new(String::new()),
            sursis: RwSignal::new("aucun".to_string()),
            sursis_jours: RwSignal::new(String::new()),
            revocable: RwSignal::new(String::new()),
            alternative: RwSignal::new(false),
            motivation: RwSignal::new(String::new()),
        }
    }

    pub fn lire(&self) -> SaisieDecision {
        SaisieDecision {
            categorie: self.categorie.get_untracked(),
            service: self.service.get_untracked(),
            duree_jours: self.duree.get_untracked(),
            debut: self.debut.get_untracked(),
            heures: self.heures.get_untracked(),
            sursis: self.sursis.get_untracked(),
            sursis_jours: self.sursis_jours.get_untracked(),
            revocable_jusqu_au: self.revocable.get_untracked(),
            alternative_proposee: self.alternative.get_untracked(),
            motivation: self.motivation.get_untracked(),
        }
    }
}

/// `facultative` : une catégorie vide signifie « pas de sanction » (la décision est alors motivée à part).
#[component]
pub fn ChampsSanction(
    s: SignauxSanction,
    #[prop(into)] prefixe: String,
    #[prop(default = false)] facultative: bool,
) -> impl IntoView {
    let mut categories = vec![(
        String::new(),
        if facultative {
            "Aucune sanction"
        } else {
            "Choisir…"
        }
        .to_string(),
    )];
    categories.extend(options(CATEGORIES_SANCTION));
    let p = prefixe;
    view! {
        <Selection id=format!("{p}-cat") libelle="Sanction".to_string() valeur=s.categorie options=categories requis=!facultative/>
        <Selection id=format!("{p}-service") libelle="Service annexe (exclusion de service)".to_string() valeur=s.service options=options(SERVICES_ANNEXES)/>
        <ChampTexte id=format!("{p}-duree") libelle="Durée (jours)".to_string() valeur=s.duree genre="number" inputmode="numeric"/>
        <ChampTexte id=format!("{p}-debut") libelle="Début".to_string() valeur=s.debut genre="date"/>
        <ChampTexte id=format!("{p}-heures") libelle="Heures (responsabilisation)".to_string() valeur=s.heures genre="number" inputmode="numeric"/>
        <Selection id=format!("{p}-sursis") libelle="Sursis".to_string() valeur=s.sursis options=options(SURSIS)/>
        <ChampTexte id=format!("{p}-sursis-j") libelle="Jours avec sursis".to_string() valeur=s.sursis_jours genre="number" inputmode="numeric"/>
        <ChampTexte id=format!("{p}-revoc") libelle="Sursis révocable jusqu'au".to_string() valeur=s.revocable genre="date"/>
        <Case id=format!("{p}-alt") libelle="Une mesure alternative a été proposée".to_string() coche=s.alternative/>
        <ZoneTexte id=format!("{p}-motiv") libelle="Motivation (lue par l'élève et sa famille)".to_string() valeur=s.motivation/>
    }
}
