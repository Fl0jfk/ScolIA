//! Référents de l'inclusion (socle 35, W1b) : `/web/inclusion/referents`. Lecture : direction et référents ;
//! désignation et retrait : direction seule (le serveur revérifie, refuse qu'on se désigne soi-même et les agents
//! fusionnés). Les listes sont chargées **une fois** (la lecture est tracée) ; le choix d'un agent se fait dans
//! l'annuaire du personnel, filtré localement. Aucune donnée d'élève sur cet écran.

use ent_types::inclusion::ReferentInclusionDto;
use ent_types::personnels::AgentResumeDto;
use ent_web_ui::{
    AccesRefuse, Alerte, Bouton, ChampTexte, EnTetePage, EtatVide, Niveau, Squelette, Taille,
    Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::referents_modele::{candidats, nom_referent, separer};
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::date_longue;

const CANDIDATS_AFFICHES: usize = 20;

#[component]
pub fn PageReferentsInclusion() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="Référents de l'inclusion"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Référents de l'inclusion".to_string()
            sous_titre="Les personnes qui pilotent l'inclusion dans l'établissement.".to_string()
        />
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => {
                let a = AccesInclusion::new(dto);
                if a.gere() {
                    view! { <Contenu direction=a.direction()/> }.into_any()
                } else {
                    view! { <AccesRefuse message="Les référents de l'inclusion ne sont visibles que de la direction et des référents."/> }.into_any()
                }
            }
        }}
    }
}

#[component]
fn Contenu(direction: bool) -> impl IntoView {
    let liste = LocalResource::new(|| async { session::client().inclusion_referents().await });
    view! {
        {move || match liste.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement des référents…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) => view! { <Referents referents=l direction=direction liste=liste/> }.into_any(),
        }}
    }
}

#[component]
fn Referents(
    referents: Vec<ReferentInclusionDto>,
    direction: bool,
    liste: LocalResource<Result<Vec<ReferentInclusionDto>, ent_web_api::ApiError>>,
) -> impl IntoView {
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let retrait = RwSignal::new(None::<(Uuid, String)>);
    let confirmer_retrait = RwSignal::new(false);
    let retirer = Callback::new(move |_| {
        let Some((id, _)) = retrait.get_untracked() else {
            return;
        };
        ecriture.lancer(async move {
            session::client()
                .inclusion_retirer_referent(id)
                .await
                .map(|()| "Référent retiré.".to_string())
        });
    });
    let referents = StoredValue::new(referents);
    let (en_fonction, anciens) = referents.with_value(|l| {
        let (e, a) = separer(l);
        (
            e.into_iter().cloned().collect::<Vec<_>>(),
            a.into_iter().cloned().collect::<Vec<_>>(),
        )
    });
    view! {
        <RetourEcriture ecriture=ecriture/>
        <section aria-labelledby="inc-r-actifs">
            <h2 id="inc-r-actifs" class="vs-section-titre">"En fonction"</h2>
            {if en_fonction.is_empty() {
                view! { <EtatVide titre="Aucun référent" message="Aucun référent n'est désigné : l'inclusion est pilotée par la direction."/> }.into_any()
            } else {
                view! {
                    <ul class="inc-liste">
                        {en_fonction.into_iter().map(|r| {
                            let nom = nom_referent(&r);
                            let nom_retrait = nom.clone();
                            let id = r.id;
                            view! {
                                <li class="inc-ligne">
                                    <span>{nom}" — depuis le "{date_longue(r.du)}</span>
                                    {direction.then(|| view! {
                                        <Bouton
                                            variante=Variante::Secondaire
                                            taille=Taille::Compacte
                                            desactive=Signal::derive(move || ecriture.en_cours.get())
                                            libelle_accessible=format!("Retirer {nom_retrait}")
                                            on_click=Callback::new(move |_| {
                                                retrait.set(Some((id, nom_retrait.clone())));
                                                confirmer_retrait.set(true);
                                            })
                                        >
                                            "Retirer"
                                        </Bouton>
                                    })}
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any()
            }}
        </section>
        {direction.then(|| view! { <Designation referents=referents liste=liste ecriture=ecriture/> })}
        {(!anciens.is_empty()).then(|| view! {
            <section aria-labelledby="inc-r-anciens">
                <h2 id="inc-r-anciens" class="vs-section-titre">"Anciens référents"</h2>
                <ul class="inc-liste">
                    {anciens.into_iter().map(|r| view! {
                        <li class="inc-ligne">
                            <span>
                                {nom_referent(&r)}" — du "{date_longue(r.du)}
                                {r.au.map(|a| format!(" au {}", date_longue(a)))}
                            </span>
                        </li>
                    }).collect_view()}
                </ul>
            </section>
        })}
        <ConfirmationDetaillee
            ouvert=confirmer_retrait
            id="inc-r-confirmer-retrait"
            titre="Retirer ce référent ?"
            message=Signal::derive(move || {
                retrait.get().map(|(_, n)| format!("{n} ne sera plus référent de l'inclusion à partir d'aujourd'hui. Son historique est conservé.")).unwrap_or_default()
            })
            libelle_confirmer="Retirer"
            danger=true
            on_confirmer=retirer
        />
    }
}

#[component]
fn Designation(
    referents: StoredValue<Vec<ReferentInclusionDto>>,
    liste: LocalResource<Result<Vec<ReferentInclusionDto>, ent_web_api::ApiError>>,
    ecriture: Ecriture,
) -> impl IntoView {
    let annuaire =
        LocalResource::new(|| async { session::client().annuaire_personnel("", "actif").await });
    let recherche = RwSignal::new(String::new());
    let choix = RwSignal::new(None::<(Uuid, String)>);
    let confirmer = RwSignal::new(false);
    let incertain = RwSignal::new(false);
    let designer = Callback::new(move |_| {
        let Some((agent, _)) = choix.get_untracked() else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client().inclusion_designer_referent(agent).await {
                Ok(r) => Ok(format!(
                    "{} est désigné référent de l'inclusion.",
                    nom_referent(&r)
                )),
                Err(e) => {
                    // Désignation peut-être faite malgré l'erreur : on recharge avant de proposer de réessayer.
                    if matches!(
                        e,
                        ent_web_api::ApiError::Reseau(_) | ent_web_api::ApiError::Serveur(..)
                    ) {
                        incertain.set(true);
                        liste.refetch();
                    }
                    Err(e)
                }
            }
        });
    });
    view! {
        <section aria-labelledby="inc-r-designer">
            <h2 id="inc-r-designer" class="vs-section-titre">"Désigner un référent"</h2>
            <p class="texte-attenue">"Seules les personnes du personnel ayant un compte peuvent être désignées. On ne se désigne pas soi-même."</p>
            {move || incertain.get().then(|| view! {
                <Alerte niveau=Niveau::Avertissement titre="La désignation a peut-être été faite malgré l'erreur : vérifiez la liste avant de réessayer."/>
            })}
            <ChampTexte id="inc-r-recherche" libelle="Chercher dans le personnel" valeur=recherche aide="Nom ou prénom."/>
            {move || match annuaire.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement du personnel…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| annuaire.refetch())/> }.into_any(),
                Some(Ok(agents)) => {
                    let trouves: Vec<AgentResumeDto> = referents.with_value(|r| {
                        candidats(&agents, r, &recherche.get(), CANDIDATS_AFFICHES).into_iter().cloned().collect()
                    });
                    if trouves.is_empty() {
                        view! { <EtatVide titre="Personne à proposer" message="Aucune personne du personnel ne correspond."/> }.into_any()
                    } else {
                        view! {
                            <ul class="inc-liste">
                                {trouves.into_iter().map(|a| {
                                    let nom = a.nom_affiche.clone();
                                    let agent = a.agent_id;
                                    let pour = nom.clone();
                                    view! {
                                        <li class="inc-ligne">
                                            <span>{nom}{a.fonction_libelle.clone().map(|f| format!(" — {f}"))}</span>
                                            <Bouton
                                                variante=Variante::Secondaire
                                                taille=Taille::Compacte
                                                desactive=Signal::derive(move || ecriture.en_cours.get())
                                                libelle_accessible=format!("Désigner {pour} référent")
                                                on_click=Callback::new(move |_| {
                                                    choix.set(Some((agent, pour.clone())));
                                                    confirmer.set(true);
                                                })
                                            >
                                                "Désigner"
                                            </Bouton>
                                        </li>
                                    }
                                }).collect_view()}
                            </ul>
                        }.into_any()
                    }
                }
            }}
        </section>
        <ConfirmationDetaillee
            ouvert=confirmer
            id="inc-r-confirmer-designer"
            titre="Désigner ce référent ?"
            message=Signal::derive(move || {
                choix.get().map(|(_, n)| format!("{n} pourra gérer l'inclusion de l'établissement (aménagements, accompagnements, réunions) et inviter des intervenants extérieurs.")).unwrap_or_default()
            })
            libelle_confirmer="Désigner"
            on_confirmer=designer
        />
    }
}
