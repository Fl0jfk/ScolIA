//! « Mes aménagements » (socle 35, W2d) : `/web/inclusion/mes-amenagements`. Les mesures d'un élève expliquées avec
//! des mots simples. L'élève voit son propre dossier et peut dire si une mesure l'aide ; la famille choisit d'abord
//! l'enfant et ne voit jamais l'avis de l'élève ni les touches d'avis. La liste est chargée une fois par enfant
//! (lecture tracée côté serveur, aucun rafraîchissement) ; l'identifiant d'élève n'est jamais dans l'adresse.

use ent_types::inclusion::MaMesureDto;
use ent_web_api::{Enfant, Moi};
use ent_web_ui::{AccesRefuse, Bouton, EnTetePage, EtatVide, Squelette, Taille, Variante};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::mes_mesures_modele::{avis_affiche, libelle_avis, phrase_avis, trier, AVIS};
use crate::composants_metier::choix_enfant::{enfant_choisi, ChoixEnfant};
use crate::noyau::coquille::use_droits;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;

#[component]
pub fn PageMesAmenagements() -> impl IntoView {
    let droits = use_droits();
    let ctx = session::use_session();
    view! {
        <Title text="Mes aménagements"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Mes aménagements".to_string()
            sous_titre="Ce qui est mis en place pour aider l'élève, en mots simples.".to_string()
        />
        {move || match ctx.moi.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| ctx.moi.refetch())/> }.into_any(),
            Some(Ok(moi)) => {
                let d = droits.get();
                if d.portail_famille {
                    view! { <VueFamille/> }.into_any()
                } else if d.mes_absences {
                    view! { <VueEleve moi=moi/> }.into_any()
                } else {
                    view! { <AccesRefuse message="Cet écran est réservé aux familles et aux élèves."/> }.into_any()
                }
            }
        }}
    }
}

#[component]
fn VueFamille() -> impl IntoView {
    let enfants = LocalResource::new(|| async { session::client().enfants_famille().await });
    view! {
        {move || match enfants.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement de vos enfants…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| enfants.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! {
                <EtatVide titre="Aucun enfant rattaché" message="Aucun enfant n'est lié à votre compte. Contactez le secrétariat de l'établissement."/>
            }.into_any(),
            Some(Ok(l)) => view! { <MesuresEnfants enfants=l/> }.into_any(),
        }}
    }
}

#[component]
fn MesuresEnfants(enfants: Vec<Enfant>) -> impl IntoView {
    let liste = StoredValue::new(enfants.clone());
    let choisi = RwSignal::new(
        enfant_choisi(&enfants, None)
            .map(|i| i.to_string())
            .unwrap_or_default(),
    );
    let eleve = Signal::derive(move || {
        let demande = choisi.get().parse::<Uuid>().ok();
        liste.with_value(|l| enfant_choisi(l, demande))
    });
    view! {
        <ChoixEnfant enfants=enfants choisi=choisi/>
        <Mesures eleve=eleve avis_possible=false/>
    }
}

#[component]
fn VueEleve(moi: Moi) -> impl IntoView {
    match moi.eleve_id {
        Some(id) => view! { <Mesures eleve=Signal::derive(move || Some(id)) avis_possible=true/> }.into_any(),
        None => view! {
            <EtatVide titre="Compte non lié à une fiche élève" message="Vos aménagements ne peuvent pas être affichés. Contactez le secrétariat."/>
        }.into_any(),
    }
}

#[component]
fn Mesures(eleve: Signal<Option<Uuid>>, avis_possible: bool) -> impl IntoView {
    // Une lecture par enfant choisi : changer d'enfant recharge, rien d'autre ne recharge.
    let liste = LocalResource::new(move || {
        let id = eleve.get();
        async move {
            match id {
                Some(id) => Some(session::client().inclusion_mes_mesures(id).await),
                None => None,
            }
        }
    });
    view! {
        {move || match liste.get().flatten() {
            None => view! { <Squelette lignes=3 libelle="Chargement des aménagements…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! {
                <EtatVide titre="Aucun aménagement" message="Aucune mesure n'est en vigueur pour le moment."/>
            }.into_any(),
            Some(Ok(l)) => view! { <Liste mesures=l eleve=eleve avis_possible=avis_possible/> }.into_any(),
        }}
    }
}

#[component]
fn Liste(
    mesures: Vec<MaMesureDto>,
    eleve: Signal<Option<Uuid>>,
    avis_possible: bool,
) -> impl IntoView {
    // Avis donnés sur cet écran : affichés sans relire (une lecture de plus serait tracée pour rien).
    let donnes = RwSignal::new(Vec::<(String, String)>::new());
    let ecriture = Ecriture::nouveau(Callback::new(|_| ()));
    let mesures = StoredValue::new(mesures);
    view! {
        <RetourEcriture ecriture=ecriture/>
        <ul class="inc-liste inc-cartes">
            {mesures.with_value(|l| trier(l).into_iter().cloned().collect::<Vec<_>>()).into_iter().map(|m| {
                let code = m.code.clone();
                let m_aff = m.clone();
                let titre_id = format!("inc-m-{}", m.code);
                let titre_aria = titre_id.clone();
                view! {
                    <li class="inc-carte">
                        <section aria-labelledby=titre_aria>
                            <h2 id=titre_id class="vs-section-titre">{m.libelle.clone()}</h2>
                            <p>{m.explication.clone()}</p>
                            {avis_possible.then(move || {
                                let libelle = m_aff.libelle.clone();
                                view! {
                                    <p aria-live="polite">{move || phrase_avis(avis_affiche(&m_aff, &donnes.get()).as_deref())}</p>
                                    <div class="inc-filtres" role="group" aria-label=format!("Votre avis sur {libelle}")>
                                        {AVIS.iter().map(|a| {
                                            let a = a.to_string();
                                            let a_envoi = a.clone();
                                            let code = code.clone();
                                            let pour = format!("{} : {}", libelle, libelle_avis(&a));
                                            view! {
                                                <Bouton
                                                    variante=Variante::Secondaire
                                                    taille=Taille::Compacte
                                                    desactive=Signal::derive(move || ecriture.en_cours.get())
                                                    libelle_accessible=pour
                                                    on_click=Callback::new(move |_| {
                                                        let Some(id) = eleve.get_untracked() else { return };
                                                        let (c, av) = (code.clone(), a_envoi.clone());
                                                        ecriture.lancer(async move {
                                                            session::client().inclusion_donner_retour(id, &c, &av).await?;
                                                            donnes.update(|d| d.push((c, av)));
                                                            Ok("Votre avis est enregistré.".to_string())
                                                        });
                                                    })
                                                >
                                                    {libelle_avis(&a)}
                                                </Bouton>
                                            }
                                        }).collect_view()}
                                    </div>
                                }
                            })}
                        </section>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}
