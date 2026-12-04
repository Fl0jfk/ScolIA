//! Annuaire du personnel et fiche d'organisation d'un agent (socle 6, lots P1 et P11a, PRS-01 à PRS-08) :
//! `/web/personnels/annuaire` et `/web/personnels/agents/:id`. L'annuaire est ouvert à tout le personnel ; la fiche
//! exige `personnels.lire`. Le serveur reste l'autorité : pas de téléphone, contacts d'urgence et motif d'identité
//! restreinte rendus seulement aux droits concernés, l'écran affiche ce qu'il reçoit.

pub mod modele;

use ent_types::personnels::{AgentResumeDto, FicheAgentDto};
use ent_web_ui::{
    AccesRefuse, Badge, Bouton, ChampTexte, EnTetePage, EtatVide, LienBouton, Selection, Squelette,
    Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_params_map;
use uuid::Uuid;

use crate::noyau::coquille::{use_droits, use_droits_moteur};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::aujourdhui;
use modele::{
    engagement_en_cours, etats_du_filtre, libelle_alerte, libelle_etat, libelle_motif_fin,
    libelle_systeme, options_filtres, periode, phrase_engagement, phrase_qualification, sous_titre,
    ton_etat,
};

#[component]
pub fn PageAnnuaire() -> impl IntoView {
    let droits = use_droits();
    let ctx = session::use_session();
    view! {
        <Title text="Annuaire du personnel"/>
        <EnTetePage
            surtitre="Personnels".to_string()
            titre="Annuaire du personnel".to_string()
            sous_titre="Retrouver un collègue, sa fonction et son adresse.".to_string()
        />
        {move || match ctx.moi.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| ctx.moi.refetch())/> }.into_any(),
            Some(Ok(_)) if !droits.get().personnel => {
                view! { <AccesRefuse message="L'annuaire est réservé au personnel de l'établissement."/> }.into_any()
            }
            Some(Ok(_)) => view! { <Annuaire/> }.into_any(),
        }}
    }
}

#[component]
fn Annuaire() -> impl IntoView {
    let moteur = use_droits_moteur();
    let saisie = RwSignal::new(String::new());
    let filtre = RwSignal::new("actifs".to_string());
    // La recherche part au clic ou à Entrée, jamais à chaque frappe.
    let demande = RwSignal::new((String::new(), "actifs".to_string()));
    let liste = LocalResource::new(move || {
        let (q, f) = demande.get();
        async move {
            session::client()
                .annuaire_personnel(&q, etats_du_filtre(&f))
                .await
        }
    });
    let soumettre = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        demande.set((saisie.get_untracked(), filtre.get_untracked()));
    };
    view! {
        <form class="anp-recherche" role="search" on:submit=soumettre>
            <ChampTexte id="anp-q" libelle="Nom ou fonction" genre="search" valeur=saisie/>
            <Selection id="anp-etat" libelle="Afficher" valeur=filtre options=options_filtres()/>
            <Bouton variante=Variante::Primaire soumettre=true>"Rechercher"</Bouton>
        </form>
        {move || match liste.get() {
            None => view! { <Squelette lignes=5 libelle="Chargement de l'annuaire…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => {
                view! { <EtatVide titre="Aucun agent" message="Aucun agent ne correspond à la recherche."/> }.into_any()
            }
            Some(Ok(l)) => {
                let avec_fiche = moteur.get().peut_lire_personnels();
                view! {
                    <p class="texte-attenue" role="status">{format!("{} agent(s)", l.len())}</p>
                    <ul class="anp-liste">
                        {l.into_iter().map(|a| view! { <LigneAgent agent=a avec_fiche=avec_fiche/> }).collect_view()}
                    </ul>
                }.into_any()
            }
        }}
    }
}

#[component]
fn LigneAgent(agent: AgentResumeDto, avec_fiche: bool) -> impl IntoView {
    let fonction = sous_titre(&agent);
    let nom = agent.nom_affiche.clone();
    let fiche = format!("/web/personnels/agents/{}", agent.agent_id);
    view! {
        <li class="anp-ligne">
            <div class="anp-ligne__identite">
                {if avec_fiche {
                    view! { <a href=fiche class="anp-nom">{nom}</a> }.into_any()
                } else {
                    view! { <strong class="anp-nom">{nom}</strong> }.into_any()
                }}
                <span class="texte-attenue">{fonction}</span>
            </div>
            <Badge libelle=libelle_etat(&agent.etat) ton=ton_etat(&agent.etat)/>
            {agent.email.clone().map(|m| view! {
                <a class="anp-email" href=format!("mailto:{m}")>{m.clone()}</a>
            })}
            {agent.identite_restreinte.then(|| view! {
                <Badge libelle="Identité restreinte" ton=ent_web_ui::TonEtat::Info/>
            })}
        </li>
    }
}

#[component]
pub fn PageFicheAgent() -> impl IntoView {
    let droits = use_droits();
    let moteur = use_droits_moteur();
    let ctx = session::use_session();
    let params = use_params_map();
    let agent = move || {
        params
            .read()
            .get("id")
            .and_then(|s| Uuid::parse_str(&s).ok())
    };
    view! {
        <Title text="Fiche d'un agent"/>
        <EnTetePage
            surtitre="Personnels".to_string()
            titre="Fiche d'un agent".to_string()
            sous_titre="Organisation : engagements, fonctions, disciplines, qualifications.".to_string()
        />
        {move || match ctx.moi.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| ctx.moi.refetch())/> }.into_any(),
            Some(Ok(_)) if !droits.get().personnel => {
                view! { <AccesRefuse message="Cette page est réservée au personnel de l'établissement."/> }.into_any()
            }
            Some(Ok(_)) if !moteur.get().peut_lire_personnels() => {
                view! { <AccesRefuse message="La fiche d'organisation est réservée à la direction et au secrétariat."/> }.into_any()
            }
            Some(Ok(_)) => match agent() {
                Some(id) => view! { <Fiche agent=id/> }.into_any(),
                None => view! { <EtatVide titre="Agent introuvable" message="L'adresse ne désigne aucun agent."/> }.into_any(),
            },
        }}
    }
}

#[component]
fn Fiche(agent: Uuid) -> impl IntoView {
    let fiche =
        LocalResource::new(move || async move { session::client().fiche_agent(agent).await });
    view! {
        {move || match fiche.get() {
            None => view! { <Squelette lignes=6 libelle="Chargement de la fiche…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| fiche.refetch())/> }.into_any(),
            Some(Ok(f)) => view! { <CorpsFiche fiche=f/> }.into_any(),
        }}
    }
}

#[component]
fn CorpsFiche(fiche: FicheAgentDto) -> impl IntoView {
    let moteur = use_droits_moteur();
    let jour = aujourdhui();
    let nom = match &fiche.identite.prenom {
        Some(p) => format!("{p} {}", fiche.identite.nom),
        None => fiche.identite.nom.clone(),
    };
    let id = fiche.agent_id;
    let depart = format!("/web/personnels/agents/{id}/depart");
    view! {
        <section class="anp-section" aria-labelledby="anp-identite">
            <h2 id="anp-identite" class="vs-section-titre">{nom}</h2>
            <p>
                <Badge libelle=libelle_etat(&fiche.etat) ton=ton_etat(&fiche.etat)/>
                {fiche.identite_restreinte.then(|| view! { <Badge libelle="Identité restreinte" ton=ent_web_ui::TonEtat::Info/> })}
                {fiche.personnel_mineur.then(|| view! { <Badge libelle="Personnel mineur" ton=ent_web_ui::TonEtat::Avertissement/> })}
            </p>
            {fiche.identite.email.clone().map(|m| view! { <p><a href=format!("mailto:{m}")>{m.clone()}</a></p> })}
            {fiche.matricule_interne.clone().map(|m| view! { <p class="texte-attenue">{format!("Matricule interne : {m}")}</p> })}
            {fiche.identite_restreinte_motif.clone().map(|m| view! { <p class="texte-attenue">{format!("Motif de l'identité restreinte : {m}")}</p> })}
            {move || moteur.get().peut_gerer_personnels().then(|| {
                let depart = depart.clone();
                view! { <div class="anp-actions"><LienBouton href=depart variante=Variante::Secondaire>"Planifier un départ"</LienBouton></div> }
            })}
        </section>
        <section class="anp-section" aria-labelledby="anp-engagements">
            <h2 id="anp-engagements" class="vs-section-titre">"Engagements"</h2>
            {if fiche.engagements.is_empty() {
                view! { <EtatVide titre="Aucun engagement" message="Aucun engagement n'est enregistré pour cet agent."/> }.into_any()
            } else {
                view! {
                    <ul class="anp-liste">
                        {fiche.engagements.iter().map(|e| {
                            let en_cours = engagement_en_cours(e, jour);
                            view! {
                                <li class="anp-ligne">
                                    <span>{phrase_engagement(e)}</span>
                                    {en_cours.then(|| view! { <Badge libelle="En cours" ton=ent_web_ui::TonEtat::Ok/> })}
                                    {e.suspendu.then(|| view! { <Badge libelle="Suspendu" ton=ent_web_ui::TonEtat::Avertissement/> })}
                                    {e.motif_fin.clone().map(|m| view! { <span class="texte-attenue">{libelle_motif_fin(&m)}</span> })}
                                    {e.alertes.iter().map(|a| view! { <Badge libelle=libelle_alerte(a) ton=ent_web_ui::TonEtat::Avertissement/> }).collect_view()}
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any()
            }}
        </section>
        <section class="anp-section" aria-labelledby="anp-fonctions">
            <h2 id="anp-fonctions" class="vs-section-titre">"Fonctions et disciplines"</h2>
            <ul class="anp-liste">
                {fiche.fonctions.iter().map(|f| view! {
                    <li class="anp-ligne">
                        <strong>{f.libelle.clone()}</strong>
                        {f.principale.then(|| view! { <Badge libelle="Principale" ton=ent_web_ui::TonEtat::Info/> })}
                        <span class="texte-attenue">{periode(f.du, f.au)}</span>
                    </li>
                }).collect_view()}
                {fiche.disciplines.iter().map(|d| view! {
                    <li class="anp-ligne">
                        <strong>{d.code_discipline_poste.clone().unwrap_or_else(|| "Discipline".to_string())}</strong>
                        {d.principale.then(|| view! { <Badge libelle="Principale" ton=ent_web_ui::TonEtat::Info/> })}
                        <span class="texte-attenue">{periode(d.du, d.au)}</span>
                    </li>
                }).collect_view()}
            </ul>
        </section>
        <section class="anp-section" aria-labelledby="anp-qualifications">
            <h2 id="anp-qualifications" class="vs-section-titre">"Qualifications"</h2>
            {if fiche.qualifications.is_empty() {
                view! { <EtatVide titre="Aucune qualification" message="Aucune qualification n'est enregistrée."/> }.into_any()
            } else {
                view! {
                    <ul class="anp-liste">
                        {fiche.qualifications.iter().map(|q| view! {
                            <li class="anp-ligne">
                                <span>{phrase_qualification(q)}</span>
                                {q.expiree.then(|| view! { <Badge libelle="Expirée" ton=ent_web_ui::TonEtat::Avertissement/> })}
                            </li>
                        }).collect_view()}
                    </ul>
                }.into_any()
            }}
        </section>
        {(!fiche.identifiants.is_empty()).then(|| view! {
            <section class="anp-section" aria-labelledby="anp-identifiants">
                <h2 id="anp-identifiants" class="vs-section-titre">"Identifiants"</h2>
                <ul class="anp-liste">
                    {fiche.identifiants.iter().map(|i| view! {
                        <li class="anp-ligne">
                            <strong>{libelle_systeme(&i.systeme)}</strong>
                            <span>{i.valeur.clone()}</span>
                        </li>
                    }).collect_view()}
                </ul>
            </section>
        })}
        {fiche.contacts_urgence.as_ref().map(|c| view! {
            <section class="anp-section" aria-labelledby="anp-urgence">
                <h2 id="anp-urgence" class="vs-section-titre">"Contacts d'urgence"</h2>
                <p class="texte-attenue">{format!("{} contact(s) déclaré(s) par l'agent.", c.len())}</p>
            </section>
        })}
    }
}
