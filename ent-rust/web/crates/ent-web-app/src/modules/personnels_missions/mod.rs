//! Missions du personnel (socle 6, lot P11e, PRS-60 à PRS-65) : `/web/personnels/missions`. Chaque membre du
//! personnel voit ses propres missions et celles de l'établissement ; terminer ou annuler une mission exige
//! `missions.gerer`. Le serveur reste l'autorité (éligibilité, rôle appliqué au périmètre, historique).

pub mod modele;

use ent_types::personnels_missions::MissionDto;
use ent_web_ui::{
    AccesRefuse, Alerte, Badge, Bouton, Case, EnTetePage, EtatVide, Niveau, Squelette, TonEtat,
    Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;

use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::noyau::coquille::{use_droits, use_droits_moteur};
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::aujourdhui;
use modele::{
    libelle_avertissement, libelle_statut, periode, peut_annuler, peut_terminer, phrase_annuler,
    phrase_terminer, resume_perimetre, statut, ton_statut,
};

#[component]
pub fn PageMissions() -> impl IntoView {
    let droits = use_droits();
    let ctx = session::use_session();
    view! {
        <Title text="Missions du personnel"/>
        <EnTetePage
            surtitre="Personnels".to_string()
            titre="Missions du personnel".to_string()
            sous_titre="Professeurs principaux, référents, coordinateurs, tuteurs…".to_string()
        />
        {move || match ctx.moi.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| ctx.moi.refetch())/> }.into_any(),
            Some(Ok(_)) if !droits.get().personnel => {
                view! { <AccesRefuse message="Cette page est réservée au personnel de l'établissement."/> }.into_any()
            }
            Some(Ok(_)) => view! { <Missions/> }.into_any(),
        }}
    }
}

#[component]
fn Missions() -> impl IntoView {
    let moteur = use_droits_moteur();
    let version = RwSignal::new(0u32);
    let historique = RwSignal::new(false);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| version.update(|v| *v += 1)));
    let mes = LocalResource::new(move || {
        let _ = version.get();
        async { session::client().mes_missions_personnel().await }
    });
    let toutes = LocalResource::new(move || {
        let _ = version.get();
        let h = historique.get();
        async move { session::client().missions_personnel(h).await }
    });
    let a_terminer = RwSignal::new(None::<MissionDto>);
    let a_annuler = RwSignal::new(None::<MissionDto>);
    let ouvert_terminer = RwSignal::new(false);
    let ouvert_annuler = RwSignal::new(false);
    let demander_terminer = Callback::new(move |m: MissionDto| {
        a_terminer.set(Some(m));
        ouvert_terminer.set(true);
    });
    let demander_annuler = Callback::new(move |m: MissionDto| {
        a_annuler.set(Some(m));
        ouvert_annuler.set(true);
    });
    let terminer = Callback::new(move |_| {
        if let Some(m) = a_terminer.get_untracked() {
            let id = m.id;
            ecriture.lancer(async move {
                session::client().terminer_mission(id, aujourdhui()).await?;
                Ok("Mission terminée.".to_string())
            });
        }
    });
    let annuler = Callback::new(move |_| {
        if let Some(m) = a_annuler.get_untracked() {
            let id = m.id;
            ecriture.lancer(async move {
                session::client().annuler_mission(id).await?;
                Ok("Mission annulée.".to_string())
            });
        }
    });
    let msg_terminer = Signal::derive(move || {
        a_terminer
            .get()
            .map(|m| phrase_terminer(&m))
            .unwrap_or_default()
    });
    let msg_annuler = Signal::derive(move || {
        a_annuler
            .get()
            .map(|m| phrase_annuler(&m))
            .unwrap_or_default()
    });
    view! {
        <RetourEcriture ecriture=ecriture/>
        <section class="mis-section" aria-labelledby="mis-mes">
            <h2 id="mis-mes" class="vs-section-titre">"Mes missions"</h2>
            {move || match mes.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement de vos missions…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| mes.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => {
                    view! { <EtatVide titre="Aucune mission" message="Aucune mission ne vous est confiée pour le moment."/> }.into_any()
                }
                Some(Ok(l)) => view! { <ListeMissions missions=l gerer=false terminer=demander_terminer annuler=demander_annuler/> }.into_any(),
            }}
        </section>
        <section class="mis-section" aria-labelledby="mis-etab">
            <h2 id="mis-etab" class="vs-section-titre">"Missions de l'établissement"</h2>
            <Case id="mis-historique" libelle="Afficher aussi les missions terminées et annulées" coche=historique/>
            {move || match toutes.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement des missions…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| toutes.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => {
                    view! { <EtatVide titre="Aucune mission" message="Aucune mission ne correspond."/> }.into_any()
                }
                Some(Ok(l)) => {
                    let gerer = moteur.get().peut_gerer_missions();
                    view! { <ListeMissions missions=l gerer=gerer terminer=demander_terminer annuler=demander_annuler/> }.into_any()
                }
            }}
        </section>
        <ConfirmationDetaillee
            ouvert=ouvert_terminer
            id="mis-terminer"
            titre="Terminer la mission"
            message=msg_terminer
            libelle_confirmer="Terminer la mission"
            danger=true
            on_confirmer=terminer
        />
        <ConfirmationDetaillee
            ouvert=ouvert_annuler
            id="mis-annuler"
            titre="Annuler la mission"
            message=msg_annuler
            libelle_confirmer="Annuler la mission"
            danger=true
            on_confirmer=annuler
        />
    }
}

#[component]
fn ListeMissions(
    missions: Vec<MissionDto>,
    gerer: bool,
    terminer: Callback<MissionDto>,
    annuler: Callback<MissionDto>,
) -> impl IntoView {
    let jour = aujourdhui();
    view! {
        <ul class="mis-liste">
            {missions.into_iter().map(|m| {
                let s = statut(&m, jour);
                let m_terminer = m.clone();
                let m_annuler = m.clone();
                let proposer_terminer = gerer && peut_terminer(&m);
                let proposer_annuler = gerer && peut_annuler(&m);
                view! {
                    <li class="mis-ligne">
                        <div class="mis-ligne__tete">
                            <strong>{m.type_libelle.clone()}</strong>
                            <span>{m.agent.clone()}</span>
                            <Badge libelle=libelle_statut(s) ton=ton_statut(s)/>
                            {(!m.droits_appliques).then(|| view! { <Badge libelle="Sans droits appliqués" ton=TonEtat::Neutre/> })}
                        </div>
                        <p class="texte-attenue">{format!("{} — {}", resume_perimetre(&m.perimetres), periode(m.du, m.au))}</p>
                        {(!m.avertissements.is_empty()).then(|| view! {
                            <Alerte niveau=Niveau::Avertissement titre="Éligibilité à vérifier">
                                <ul class="mis-avertissements">
                                    {m.avertissements.iter().map(|a| view! { <li>{libelle_avertissement(a)}</li> }).collect_view()}
                                </ul>
                            </Alerte>
                        })}
                        {(proposer_terminer || proposer_annuler).then(|| view! {
                            <div class="mis-actions">
                                {proposer_terminer.then(|| view! {
                                    <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| terminer.run(m_terminer.clone()))>"Terminer"</Bouton>
                                })}
                                {proposer_annuler.then(|| view! {
                                    <Bouton variante=Variante::Discret on_click=Callback::new(move |_| annuler.run(m_annuler.clone()))>"Annuler"</Bouton>
                                })}
                            </div>
                        })}
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}
