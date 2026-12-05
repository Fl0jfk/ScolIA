//! Application des mesures, côté gestion (socle 35, W7) : `/web/inclusion/application`. Signalements de non-application
//! à traiter (jamais de nom de professeur), versions de mesures sans aucune lecture à relancer, synthèse des notes
//! d'application. Listes chargées une fois (lectures tracées) ; la réponse à un signalement est confirmée.

use ent_types::inclusion::{SignalementDto, TraiterSignalementDto};
use ent_web_ui::{
    AccesRefuse, Alerte, Badge, Bouton, EnTetePage, EtatVide, Niveau, Selection, Squelette, Taille,
    TonEtat, Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;

use super::application_modele::{
    libelle_origine, libelle_reponse, phrase_non_lue, phrase_synthese, reponses, trier_non_lues,
    trier_signalements, trier_synthese,
};
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::date_heure_paris;

#[component]
pub fn PageApplication() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="Application des mesures"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Application des mesures".to_string()
            sous_titre="Signalements, lectures manquantes et suivi de l'application.".to_string()
        />
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => {
                if AccesInclusion::new(dto).gere() { view! { <Contenu/> }.into_any() }
                else { view! { <AccesRefuse message="Cet écran est réservé à la direction et aux référents de l'inclusion."/> }.into_any() }
            }
        }}
    }
}

#[component]
fn Contenu() -> impl IntoView {
    view! {
        <Alerte niveau=Niveau::Info titre="Ces lectures sont enregistrées, élève par élève."/>
        <Signalements/>
        <NonLues/>
        <Synthese/>
    }
}

#[component]
fn Signalements() -> impl IntoView {
    let liste = LocalResource::new(|| async { session::client().inclusion_signalements().await });
    view! {
        <section aria-labelledby="inc-a-sig">
            <h2 id="inc-a-sig" class="vs-section-titre">"Signalements à traiter"</h2>
            {move || match liste.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des signalements…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun signalement" message="Aucune famille ni aucun élève n'attend de réponse."/> }.into_any(),
                Some(Ok(l)) => {
                    let triees: Vec<SignalementDto> = trier_signalements(&l).into_iter().cloned().collect();
                    view! { <ul class="inc-liste inc-cartes">{triees.into_iter().map(|s| view! { <li class="inc-carte"><Signalement s=s liste=liste/></li> }).collect_view()}</ul> }.into_any()
                }
            }}
        </section>
    }
}

#[component]
fn Signalement(
    s: SignalementDto,
    liste: LocalResource<Result<Vec<SignalementDto>, ent_web_api::ApiError>>,
) -> impl IntoView {
    let id = s.id;
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let reponse = RwSignal::new(String::new());
    let err = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let mut opts = vec![(String::new(), "Choisir…".to_string())];
    opts.extend(reponses());
    let envoyer = Callback::new(move |_| {
        let r = reponse.get_untracked();
        ecriture.lancer(async move {
            session::client()
                .inclusion_traiter_signalement(id, &TraiterSignalementDto { reponse: r })
                .await
                .map(|()| "Réponse enregistrée.".to_string())
        });
    });
    let nom = format!("{} {}", s.prenom.trim(), s.nom.trim());
    view! {
        <RetourEcriture ecriture=ecriture/>
        <h3 class="vs-section-titre">{nom}</h3>
        <p>{s.libelle.clone()}" "<Badge libelle=libelle_origine(&s.origine) ton=TonEtat::Info/></p>
        <p class="texte-attenue">{format!("Signalé le {}", date_heure_paris(s.signale_le))}</p>
        <Selection id=format!("inc-a-rep-{id}") libelle="Réponse" valeur=reponse options=opts erreur=err aide="La famille ou l'élève lit cette réponse codée, jamais un nom de professeur."/>
        <Bouton variante=Variante::Primaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
            on_click=Callback::new(move |_| { if reponse.get_untracked().is_empty() { err.set(Some("Choisissez une réponse.".into())); } else { err.set(None); confirmer.set(true); } })>"Répondre"</Bouton>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-a-rep-conf-{id}") titre="Répondre à ce signalement ?"
            message=Signal::derive(move || format!("Réponse : {}. Elle est visible de la famille ou de l'élève qui a signalé.", libelle_reponse(&reponse.get())))
            libelle_confirmer="Répondre" on_confirmer=envoyer/>
    }
}

#[component]
fn NonLues() -> impl IntoView {
    let liste =
        LocalResource::new(|| async { session::client().inclusion_mesures_non_lues().await });
    view! {
        <section aria-labelledby="inc-a-nl">
            <h2 id="inc-a-nl" class="vs-section-titre">"Mesures sans aucune lecture"</h2>
            {move || match liste.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Tout est lu" message="Chaque version de mesures en vigueur a été lue au moins une fois."/> }.into_any(),
                Some(Ok(l)) => view! { <ul class="inc-liste">{trier_non_lues(&l).into_iter().map(|v| view! { <li class="inc-ligne">{phrase_non_lue(v)}</li> }).collect_view()}</ul> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn Synthese() -> impl IntoView {
    let voir = RwSignal::new(false);
    let liste = LocalResource::new(move || {
        let voulu = voir.get();
        async move {
            if voulu {
                Some(session::client().inclusion_synthese_application().await)
            } else {
                None
            }
        }
    });
    view! {
        <section aria-labelledby="inc-a-syn">
            <h2 id="inc-a-syn" class="vs-section-titre">"Synthèse de l'application"</h2>
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte
                on_click=Callback::new(move |_| { if voir.get_untracked() { liste.refetch(); } else { voir.set(true); } })>
                {move || if voir.get() { "Recharger la synthèse" } else { "Afficher la synthèse" }}</Bouton>
            {move || voir.get().then(|| match liste.get().flatten() {
                None => view! { <Squelette lignes=2 libelle="Chargement de la synthèse…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucune note d'application pour l'instant."</p> }.into_any(),
                Some(Ok(l)) => view! { <ul class="inc-liste">{trier_synthese(&l).into_iter().map(|s| view! { <li class="inc-ligne">
                    <span>{format!("{} {} — {}", s.prenom.trim(), s.nom.trim(), s.libelle)}</span>
                    <span class="texte-attenue">{phrase_synthese(s)}</span>
                </li> }).collect_view()}</ul> }.into_any(),
            })}
        </section>
    }
}
