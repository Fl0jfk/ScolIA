//! Rentrée de l'internat (socle 41, palier I8) : tableau de la rentrée, capacité du jour,
//! reconduction des internes, répartition proposée puis acceptée chambre par chambre.
//!
//! Routes d'`ent-api/src/internat_rentree.rs`. La répartition est une **proposition** : rien n'est
//! affecté tant qu'une chambre n'est pas acceptée ; aucune reconduction n'est tacite. Le serveur
//! décide des droits et des contraintes (public de la chambre, interdictions de contact,
//! accessibilité).

use ent_types::internat_rentree::{ChambreProposeeDto, RepartitionDemandeDto, RepartitionDto};
use ent_web_ui::{
    Alerte, Badge, Bouton, EnTetePage, EtatVide, Niveau, Selection, Squelette, Statistique, Taille,
    TonEtat, Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::modele_rentree::{
    composer_acceptation, composer_reconduction, libelle_non_place, libelle_raison,
    lignes_a_traiter, nom_complet, texte_creneau, texte_voeux,
};
use crate::noyau::coquille::use_droits_moteur;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::navigation;
use crate::noyau::session;
use crate::noyau::temps::aujourdhui;

#[component]
pub fn PageInternatRentree() -> impl IntoView {
    let annees = LocalResource::new(|| async { session::client().annees_statut().await });
    let annee = RwSignal::new(String::new());
    // Par défaut : l'année courante, une fois la liste arrivée.
    Effect::new(move |_| {
        if let Some(Ok(l)) = annees.get() {
            if annee.get_untracked().is_empty() {
                if let Some(a) = l.iter().find(|a| a.courante).or_else(|| l.first()) {
                    annee.set(a.id.to_string());
                }
            }
        }
    });
    let annee_id = Memo::new(move |_| annee.get().parse::<Uuid>().ok());
    let tableau = LocalResource::new(move || {
        let a = annee_id.get();
        async move {
            match a {
                Some(a) => session::client()
                    .tableau_rentree_internat(a)
                    .await
                    .map(Some),
                None => Ok(None),
            }
        }
    });
    let capacite =
        LocalResource::new(|| async { session::client().capacite_internat(aujourdhui()).await });
    let proposition = RwSignal::new(None::<RepartitionDto>);
    let recharger = Callback::new(move |_| {
        tableau.refetch();
        capacite.refetch();
    });
    let ecriture = Ecriture::nouveau(recharger);
    let moteur = use_droits_moteur();

    view! {
        <Title text="Rentrée de l'internat"/>
        <EnTetePage
            surtitre="Internat".to_string()
            titre="Rentrée de l'internat".to_string()
            sous_titre="Qui est logé, qui reste à reconduire, répartition proposée par chambre. Rien n'est affecté sans votre acceptation.".to_string()
        />
        <RetourEcriture ecriture=ecriture/>
        <p><a href=navigation::INTERNAT>"La nuit"</a>" · "<a href=navigation::INTERNAT_PLAN>"Plan des lits"</a></p>
        {move || match annees.get() {
            None => view! { <Squelette lignes=1 libelle="Chargement des années…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| annees.refetch())/> }.into_any(),
            Some(Ok(l)) => {
                let options: Vec<(String, String)> = l.iter().map(|a| (a.id.to_string(), a.libelle.clone())).collect();
                view! { <Selection id="ren-annee" libelle="Année scolaire" valeur=annee options=options/> }.into_any()
            }
        }}
        <section class="ra-section" aria-labelledby="ren-capacite">
            <h2 id="ren-capacite" class="vs-section-titre">"Capacité aujourd'hui"</h2>
            {move || match capacite.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement de la capacité…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| capacite.refetch())/> }.into_any(),
                Some(Ok(c)) if c.unites.is_empty() => view! { <EtatVide titre="Aucune unité" message="Aucun lit d'internat n'est configuré."/> }.into_any(),
                Some(Ok(c)) => view! {
                    <ul class="jvs-liste">
                        {c.unites.into_iter().map(|u| view! {
                            <li class="jvs-ligne">
                                <strong>{u.unite}</strong>
                                <span>{format!("{} lits actifs, {} occupés, {} libres", u.lits_actifs, u.lits_occupes, u.lits_libres)}</span>
                            </li>
                        }).collect_view()}
                    </ul>
                }.into_any(),
            }}
        </section>
        <section class="ra-section" aria-labelledby="ren-tableau">
            <h2 id="ren-tableau" class="vs-section-titre">"Tableau de la rentrée"</h2>
            {move || match tableau.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement du tableau…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| tableau.refetch())/> }.into_any(),
                Some(Ok(None)) => view! { <EtatVide titre="Choisissez une année" message="Sélectionnez l'année scolaire de la rentrée."/> }.into_any(),
                Some(Ok(Some(t))) => {
                    let (internes, loges, a_reconduire, installations) = (t.internes, t.loges, t.a_reconduire, t.installations_reservees);
                    let a_traiter = lignes_a_traiter(&t);
                    let annee_courante = t.annee_id;
                    view! {
                        <div class="ra-stats">
                            <Statistique libelle="Internes" valeur=Signal::derive(move || internes.to_string())/>
                            <Statistique libelle="Logés" valeur=Signal::derive(move || loges.to_string()) ton=TonEtat::Ok/>
                            <Statistique libelle="À reconduire" valeur=Signal::derive(move || a_reconduire.to_string())
                                ton={if a_reconduire > 0 { TonEtat::Avertissement } else { TonEtat::Neutre }}/>
                            <Statistique libelle="Installations réservées" valeur=Signal::derive(move || installations.to_string())/>
                        </div>
                        {if a_traiter.is_empty() {
                            view! { <EtatVide titre="Tout est réglé" message="Aucun interne à reconduire ni sans chambre."/> }.into_any()
                        } else {
                            view! {
                                <ul class="jvs-liste">
                                    {a_traiter.into_iter().map(|l| {
                                        let eleve = l.eleve_id;
                                        let nom = nom_complet(&l.prenom, &l.nom);
                                        let a_reconduire = l.a_reconduire;
                                        view! {
                                            <li class="jvs-ligne">
                                                <strong>{nom.clone()}</strong>
                                                <span class="texte-attenue">{texte_creneau(&l)}</span>
                                                {l.chambre_code.clone().map(|c| view! { <span>{format!("Chambre {c}")}</span> })}
                                                {a_reconduire.then(|| view! { <Badge libelle="À reconduire" ton=TonEtat::Avertissement/> })}
                                                {l.chambre_code.is_none().then(|| view! { <Badge libelle="Sans chambre" ton=TonEtat::Mal/> })}
                                                {move || (a_reconduire && moteur.get().peut_pointer_internat()).then(|| {
                                                    let nom = nom.clone();
                                                    view! {
                                                        <Bouton variante=Variante::Secondaire taille=Taille::Compacte en_cours=ecriture.en_cours
                                                            libelle_accessible=format!("Confirmer la reconduction de {nom}")
                                                            on_click=Callback::new(move |_| ecriture.lancer(async move {
                                                                session::client().reconduire_internat(&composer_reconduction(annee_courante, eleve)).await?;
                                                                Ok("Reconduction confirmée : l'élève garde son lit.".to_string())
                                                            }))>
                                                            "Confirmer la reconduction"
                                                        </Bouton>
                                                    }
                                                })}
                                            </li>
                                        }
                                    }).collect_view()}
                                </ul>
                            }.into_any()
                        }}
                    }.into_any()
                }
            }}
        </section>
        {move || moteur.get().peut_pointer_internat().then(|| view! {
            <section class="ra-section" aria-labelledby="ren-repartition">
                <h2 id="ren-repartition" class="vs-section-titre">"Répartition proposée"</h2>
                <p>"Le calcul tient compte du public de chaque chambre, des vœux mutuels, des interdictions de contact et de l'accessibilité. Il propose, vous acceptez chambre par chambre."</p>
                <Bouton variante=Variante::Primaire en_cours=ecriture.en_cours
                    on_click=Callback::new(move |_| {
                        let Some(a) = annee_id.get_untracked() else { return };
                        ecriture.lancer(async move {
                            let r = session::client().proposer_repartition_internat(&RepartitionDemandeDto { annee_id: a, besoin_accessibilite: vec![] }).await?;
                            let n = r.chambres.len();
                            proposition.set(Some(r));
                            Ok(format!("Proposition calculée : {n} chambre(s). Rien n'est affecté."))
                        });
                    })>
                    "Calculer une proposition"
                </Bouton>
                {move || proposition.get().map(|r| view! { <Proposition repartition=r ecriture=ecriture proposition=proposition/> })}
            </section>
        })}
    }
}

#[component]
fn Proposition(
    repartition: RepartitionDto,
    ecriture: Ecriture,
    proposition: RwSignal<Option<RepartitionDto>>,
) -> impl IntoView {
    let annee = repartition.annee_id;
    let voeux = texte_voeux(&repartition);
    let non_places = repartition.non_places.clone();
    view! {
        <p role="status">{voeux}</p>
        {(!non_places.is_empty()).then(|| view! {
            <Alerte niveau=Niveau::Avertissement titre=format!("{} interne(s) non placé(s) : voir la liste ci-dessous.", non_places.len())/>
            <ul class="jvs-liste">
                {non_places.iter().map(|n| view! {
                    <li class="jvs-ligne"><strong>{nom_complet(&n.prenom, &n.nom)}</strong><span>{libelle_non_place(&n.raison)}</span></li>
                }).collect_view()}
            </ul>
        })}
        {repartition.chambres.into_iter().map(|c| view! { <ChambreProposee chambre=c annee=annee ecriture=ecriture proposition=proposition/> }).collect_view()}
    }
}

#[component]
fn ChambreProposee(
    chambre: ChambreProposeeDto,
    annee: Uuid,
    ecriture: Ecriture,
    proposition: RwSignal<Option<RepartitionDto>>,
) -> impl IntoView {
    let id = chambre.chambre_id;
    let titre = format!("Chambre {}", chambre.chambre_code);
    let corps = composer_acceptation(annee, &chambre);
    let accepter = format!("Accepter la {}", titre.to_lowercase());
    view! {
        <section class="ra-section" aria-label=titre.clone()>
            <h3 class="vs-section-titre">{titre.clone()}</h3>
            <p class="texte-attenue">
                {super::modele::libelle_public(Some(&chambre.public))}
                {chambre.accessible_pmr.then_some(" · accessible PMR")}
                {format!(" · {} déjà installé(s)", chambre.deja_occupes)}
            </p>
            <ul class="jvs-liste">
                {chambre.places.iter().map(|p| view! {
                    <li class="jvs-ligne">
                        <strong>{nom_complet(&p.prenom, &p.nom)}</strong>
                        <span>{format!("lit {}", p.lit_numero)}</span>
                        {p.niveau.clone().map(|n| view! { <span class="texte-attenue">{n}</span> })}
                        {p.raisons.iter().map(|r| view! { <Badge libelle=libelle_raison(r) ton=TonEtat::Info/> }).collect_view()}
                    </li>
                }).collect_view()}
            </ul>
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte en_cours=ecriture.en_cours libelle_accessible=accepter
                on_click=Callback::new(move |_| {
                    let corps = corps.clone();
                    ecriture.lancer(async move {
                        let a = session::client().accepter_chambre_internat(id, &corps).await?;
                        proposition.update(|p| {
                            if let Some(p) = p {
                                p.chambres.retain(|c| c.chambre_id != id);
                            }
                        });
                        Ok(format!("Chambre acceptée : {} élève(s) affecté(s).", a.len()))
                    });
                })>
                "Accepter cette chambre"
            </Bouton>
        </section>
    }
}
