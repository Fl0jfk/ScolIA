//! Discipline, lot D5 : recours contre une sanction (formation, issue, dossier d'appel). Voir `conseil.rs`.
//!
//! Le délai de recours, le gel de la sanction pendant le recours et la date due de la décision sont calculés par le
//! serveur ; l'écran les montre tels quels.

use ent_types::discipline_d5::RecoursDto;
use ent_web_ui::{
    Alerte, Badge, Bouton, ChampTexte, Dialogue, EnTetePage, EtatVide, Niveau, Selection,
    Squelette, TonEtat, Variante, ZoneTexte,
};
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_params_map;
use uuid::Uuid;

use super::conseil::{lien_seance, RACINE};
use super::modele_d3::options;
use super::modele_d5::{
    corps_issue_recours, corps_recours, libelle_auteur_recours, libelle_issue_recours,
    libelle_nature_recours, resume_vote, sanction_saisie, AUTEURS_RECOURS, ISSUES_RECOURS,
    NATURES_RECOURS,
};
use super::saisie_sanction::{ChampsSanction, SignauxSanction};
use crate::composants_metier::nom_eleve::NomEleve;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::{aujourdhui, date_longue};

fn a_choisir(liste: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut o = vec![(String::new(), "Choisir…".to_string())];
    o.extend(options(liste));
    o
}

#[component]
pub fn PageRecours() -> impl IntoView {
    let params = use_params_map();
    let id = Memo::new(move |_| {
        params
            .with(|p| p.get("sanction"))
            .and_then(|i| i.parse::<Uuid>().ok())
    });
    view! {
        <Title text="Recours contre une sanction"/>
        <EnTetePage
            surtitre="Discipline".to_string()
            titre="Recours contre une sanction".to_string()
            sous_titre="Former un recours, le trancher, constituer le dossier d'appel.".to_string()
        />
        <nav class="fil-ariane" aria-label="Fil d'Ariane">
            <a href=RACINE>"Conseil de discipline"</a>
            <span aria-hidden="true">" › "</span>
            <span>"Recours"</span>
        </nav>
        {move || match id.get() {
            None => view! { <Alerte niveau=Niveau::Erreur titre="Sanction introuvable".to_string()>"Le lien ne désigne pas une sanction."</Alerte> }.into_any(),
            Some(i) => view! { <Recours sanction=i/> }.into_any(),
        }}
    }
}

#[component]
fn Recours(sanction: Uuid) -> impl IntoView {
    let version = RwSignal::new(0u32);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| version.update(|v| *v += 1)));
    let liste = LocalResource::new(move || {
        let _ = version.get();
        async move {
            session::client()
                .discipline_recours_sanction(sanction)
                .await
        }
    });
    view! {
        <RetourEcriture ecriture=ecriture/>
        <section class="ra-section" aria-labelledby="rec-liste">
            <h2 id="rec-liste" class="vs-section-titre">"Recours formés"</h2>
            {move || match liste.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des recours…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun recours".to_string()>"Aucun recours n'a été formé contre cette sanction."</EtatVide> }.into_any(),
                Some(Ok(l)) => view! {
                    <ul class="dis-personnes">
                        {l.into_iter().map(|r| view! { <LigneRecours r=r ecriture=ecriture/> }).collect_view()}
                    </ul>
                }.into_any(),
            }}
        </section>
        <Former sanction=sanction ecriture=ecriture/>
        <DossierAppel sanction=sanction version=version/>
    }
}

#[component]
fn LigneRecours(r: RecoursDto, ecriture: Ecriture) -> impl IntoView {
    let id = r.id;
    let ouvert = RwSignal::new(false);
    let issue = RwSignal::new(String::new());
    let issue_le = RwSignal::new(String::new());
    let motif = RwSignal::new(String::new());
    let nouvelle = SignauxSanction::nouveau();
    Effect::new(move |_| {
        if issue_le.get_untracked().is_empty() {
            issue_le.set(aujourdhui().format("%Y-%m-%d").to_string());
        }
    });
    let confirmer = move |_| {
        let reforme = if issue.get_untracked() == "reformee" {
            sanction_saisie(&nouvelle.lire())
        } else {
            Ok(None)
        };
        let corps = reforme.and_then(|r| {
            corps_issue_recours(
                &issue.get_untracked(),
                &issue_le.get_untracked(),
                &motif.get_untracked(),
                r,
            )
        });
        match corps {
            Ok(corps) => {
                ouvert.set(false);
                ecriture.lancer(async move {
                    session::client()
                        .discipline_trancher_recours(id, &corps)
                        .await
                        .map(|_| "Issue du recours enregistrée.".to_string())
                });
            }
            Err(m) => ecriture.erreur.set(Some(m)),
        }
    };
    let tranche = r.issue.is_some();
    view! {
        <li class="dis-personne">
            <p>
                <strong>{libelle_nature_recours(&r.nature)}</strong>" · par "{libelle_auteur_recours(&r.auteur)}
                " · "<NomEleve eleve=r.eleve_id/>
            </p>
            <p class="texte-attenue">
                {format!("Formé le {}.", date_longue(r.forme_le))}
                {r.au_plus_tard.map(|d| format!(" Au plus tard le {}.", date_longue(d)))}
                {r.decision_due_le.map(|d| format!(" Décision due le {}.", date_longue(d)))}
            </p>
            {(!r.dans_le_delai).then(|| view! { <p><Badge libelle="Hors délai" ton=TonEtat::Avertissement/></p> })}
            {r.gel_id.map(|_| view! { <p><Badge libelle="Sanction gelée pendant le recours" ton=TonEtat::Info/></p> })}
            {r.issue.clone().map(|x| view! {
                <p>
                    <Badge libelle=libelle_issue_recours(&x) ton=TonEtat::Ok/>
                    {r.issue_le.map(|d| format!(" le {}", date_longue(d)))}
                </p>
                {r.issue_motif.clone().map(|m| view! { <p>{m}</p> })}
            })}
            {(!tranche).then(|| view! {
                <div class="dis-actions">
                    <Bouton variante=Variante::Primaire on_click=Callback::new(move |_| ouvert.set(true))>"Trancher le recours"</Bouton>
                </div>
                <Dialogue ouvert=ouvert titre="Issue du recours".to_string() id=format!("rec-issue-{id}")>
                    <Selection id=format!("rec-i-issue-{id}") libelle="Issue".to_string() valeur=issue options=a_choisir(ISSUES_RECOURS) requis=true/>
                    <ChampTexte id=format!("rec-i-date-{id}") libelle="Date de l'issue".to_string() valeur=issue_le genre="date" requis=true/>
                    <ZoneTexte id=format!("rec-i-motif-{id}") libelle="Motif".to_string() valeur=motif requis=true/>
                    {move || (issue.get() == "reformee").then(|| view! {
                        <h3>"Nouvelle sanction"</h3>
                        <ChampsSanction s=nouvelle prefixe=format!("rec-n-{id}")/>
                    })}
                    <div class="ui-dialogue__actions">
                        <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.set(false))>"Retour"</Bouton>
                        <Bouton variante=Variante::Primaire on_click=Callback::new(confirmer)>"Enregistrer l'issue"</Bouton>
                    </div>
                </Dialogue>
            })}
        </li>
    }
}

#[component]
fn Former(sanction: Uuid, ecriture: Ecriture) -> impl IntoView {
    let nature = RwSignal::new(String::new());
    let auteur = RwSignal::new(String::new());
    let forme_le = RwSignal::new(String::new());
    Effect::new(move |_| {
        if forme_le.get_untracked().is_empty() {
            forme_le.set(aujourdhui().format("%Y-%m-%d").to_string());
        }
    });
    let former = move |_| match corps_recours(
        &nature.get_untracked(),
        &auteur.get_untracked(),
        &forme_le.get_untracked(),
    ) {
        Ok(corps) => ecriture.lancer(async move {
            session::client()
                .discipline_former_recours(sanction, &corps)
                .await
                .map(|r| {
                    if r.dans_le_delai {
                        "Recours enregistré : la sanction est gelée pendant son examen.".to_string()
                    } else {
                        "Recours enregistré, hors délai.".to_string()
                    }
                })
        }),
        Err(m) => ecriture.erreur.set(Some(m)),
    };
    view! {
        <section class="ra-section" aria-labelledby="rec-former">
            <h2 id="rec-former" class="vs-section-titre">"Enregistrer un recours"</h2>
            <p class="texte-attenue">"Le serveur calcule le délai, gèle la sanction et fixe la date de la décision."</p>
            <Selection id="rec-nature" libelle="Nature du recours" valeur=nature options=a_choisir(NATURES_RECOURS) requis=true/>
            <Selection id="rec-auteur" libelle="Auteur" valeur=auteur options=a_choisir(AUTEURS_RECOURS) requis=true/>
            <ChampTexte id="rec-date" libelle="Date du recours" valeur=forme_le genre="date" requis=true/>
            <div class="dis-actions">
                <Bouton variante=Variante::Primaire on_click=Callback::new(former)>"Enregistrer le recours"</Bouton>
            </div>
        </section>
    }
}

#[component]
fn DossierAppel(sanction: Uuid, version: RwSignal<u32>) -> impl IntoView {
    let ouvert = RwSignal::new(false);
    let dossier = LocalResource::new(move || {
        let _ = version.get();
        let veut = ouvert.get();
        async move {
            if veut {
                session::client()
                    .discipline_dossier_appel(sanction)
                    .await
                    .map(Some)
            } else {
                Ok(None)
            }
        }
    });
    view! {
        <section class="ra-section" aria-labelledby="rec-dossier">
            <h2 id="rec-dossier" class="vs-section-titre">"Dossier d'appel"</h2>
            <p class="texte-attenue">"La sanction, la procédure, les séances, les votes (en comptes) et les auditions, réunis pour l'instance d'appel."</p>
            <div class="dis-actions">
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.update(|o| *o = !*o))>"Afficher ou masquer le dossier"</Bouton>
            </div>
            {move || match dossier.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement du dossier d'appel…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| dossier.refetch())/> }.into_any(),
                Some(Ok(None)) => ().into_any(),
                Some(Ok(Some(d))) => view! {
                    <p>
                        <strong>{format!("Sanction {}", d.sanction.numero)}</strong>" · "<NomEleve eleve=d.sanction.eleve_id/>
                        {format!(" · décidée le {}", date_longue(d.sanction.decision_le))}
                    </p>
                    {d.sanction.motivation.clone().map(|m| view! { <p>{m}</p> })}
                    <p>{format!("Procédure {}", d.procedure.numero)}</p>
                    <p>{d.procedure.faits_reproches.clone()}</p>
                    <h3>"Séances"</h3>
                    <ul class="dis-personnes">
                        {d.seances.iter().map(|s| view! {
                            <li class="dis-personne">
                                {format!("Séance {}", s.numero)}" "
                                <a href=lien_seance(s.id)>"Ouvrir"</a>
                            </li>
                        }).collect_view()}
                    </ul>
                    <h3>"Votes"</h3>
                    <ul class="dis-personnes">
                        {d.votes.iter().map(|v| view! {
                            <li class="dis-personne">{format!("Tour {} : {}", v.tour, resume_vote(v.pour, v.contre, v.blancs_nuls))}</li>
                        }).collect_view()}
                    </ul>
                    <p class="texte-attenue">{format!("{} audition(s), {} recours.", d.auditions.len(), d.recours.len())}</p>
                }.into_any(),
            }}
        </section>
    }
}
