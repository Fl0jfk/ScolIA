//! « Mes élèves à aménagement » (socle 35, W2a) : `/web/inclusion/mes-eleves`. Les élèves que la personne peut lire
//! (portée décidée par le serveur) et qui ont une mesure en vigueur ; ceux dont elle n'a pas accusé lecture d'abord.
//! La lecture est tracée par élève côté serveur : liste chargée **une fois**, filtres locaux, aucun rafraîchissement
//! automatique, aucun identifiant d'élève dans l'adresse. Le détail des mesures et l'accusé de lecture viennent après.

use ent_types::inclusion::EleveAmenageDto;
use ent_web_ui::{
    AccesRefuse, Alerte, Badge, Case, ChampTexte, EnTetePage, EtatVide, Niveau, Selection,
    Squelette, TonEtat,
};
use leptos::prelude::*;
use leptos_meta::Title;

use super::eleves_amenages_modele::{
    classes, etat, filtrer, nom_eleve, nombre_a_lire, phrase_ligne,
};
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;

#[component]
pub fn PageElevesAmenages() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="Mes élèves à aménagement"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Mes élèves à aménagement".to_string()
            sous_titre="Les élèves de vos classes qui ont des mesures en vigueur.".to_string()
        />
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => {
                if AccesInclusion::new(dto).lecture_mesures() {
                    view! { <Contenu/> }.into_any()
                } else {
                    view! { <AccesRefuse message="Cette liste est réservée aux personnes qui peuvent consulter les aménagements des élèves."/> }.into_any()
                }
            }
        }}
    }
}

#[component]
fn Contenu() -> impl IntoView {
    let liste =
        LocalResource::new(|| async { session::client().inclusion_mes_eleves_amenages().await });
    view! {
        <Alerte niveau=Niveau::Info titre="La consultation de cette liste est enregistrée, élève par élève."/>
        {move || match liste.get() {
            None => view! { <Squelette lignes=4 libelle="Chargement des élèves…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! {
                <EtatVide titre="Aucun élève à aménagement" message="Aucun élève de votre périmètre n'a de mesure en vigueur."/>
            }.into_any(),
            Some(Ok(l)) => view! { <Liste eleves=l/> }.into_any(),
        }}
    }
}

#[component]
fn Liste(eleves: Vec<EleveAmenageDto>) -> impl IntoView {
    let recherche = RwSignal::new(String::new());
    let classe = RwSignal::new(String::new());
    let a_lire = RwSignal::new(false);
    let a_lire_total = nombre_a_lire(&eleves);
    let mut opts = vec![(String::new(), "Toutes les classes".to_string())];
    opts.extend(classes(&eleves).into_iter().map(|c| (c.clone(), c)));
    let eleves = StoredValue::new(eleves);
    view! {
        <p aria-live="polite">{format!("{a_lire_total} élève(s) à lire sur {}.", eleves.with_value(Vec::len))}</p>
        <div class="inc-filtres">
            <ChampTexte id="inc-e-recherche" libelle="Chercher un élève" valeur=recherche/>
            <Selection id="inc-e-classe" libelle="Classe" valeur=classe options=opts/>
            <Case id="inc-e-alire" libelle="À lire seulement" coche=a_lire/>
        </div>
        {move || {
            let gardes: Vec<EleveAmenageDto> = eleves.with_value(|l| {
                filtrer(l, &recherche.get(), &classe.get(), a_lire.get()).into_iter().cloned().collect()
            });
            if gardes.is_empty() {
                view! { <EtatVide titre="Aucun élève" message="Aucun élève ne correspond aux filtres."/> }.into_any()
            } else {
                view! {
                    <ul class="inc-liste">
                        {gardes.into_iter().map(|e| {
                            let phrase = phrase_ligne(&e);
                            let ton = if e.lu { TonEtat::Ok } else { TonEtat::Avertissement };
                            let mesures = e.mesures.iter().map(|m| m.libelle.clone()).collect::<Vec<_>>().join(", ");
                            view! {
                                <li class="inc-ligne">
                                    <span class="ui-sr">{phrase}</span>
                                    <span aria-hidden="true">
                                        <strong>{nom_eleve(&e)}</strong>
                                        {e.classe.clone().map(|c| format!(" — {c}"))}
                                        <br/>
                                        <span class="texte-attenue">{mesures}</span>
                                    </span>
                                    <span aria-hidden="true"><Badge libelle=etat(&e) ton=ton/></span>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any()
            }
        }}
    }
}
