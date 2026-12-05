//! Journal des accès et invités de l'inclusion (socle 35, W3c) : `/web/inclusion/journal` et
//! `/web/inclusion/invites`, pour la gestion. Le journal montre les 200 derniers accès (rôle, geste, objet, date) :
//! **jamais un nom d'élève** ; lire le journal est lui-même tracé, donc une seule lecture, sans rafraîchissement.
//! Les invités se listent et se révoquent ici ; l'invitation d'un nouvel intervenant arrive avec l'annuaire des
//! personnes (tranche suivante).

use ent_web_ui::{
    AccesRefuse, Alerte, Bouton, EnTetePage, EtatVide, Niveau, Selection, Squelette, Taille,
    Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::journal_modele::{
    actions, filtrer, libelle_etat_invite, nom_invite, phrase, revocable, roles,
};
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::{date_complete, date_heure_paris};

fn porte(
    titre: &'static str,
    sous: &'static str,
    refus: &'static str,
    contenu: fn() -> AnyView,
) -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text=titre/>
        <EnTetePage surtitre="Inclusion".to_string() titre=titre.to_string() sous_titre=sous.to_string()/>
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => if AccesInclusion::new(dto).gere() { contenu() } else { view! { <AccesRefuse message=refus/> }.into_any() },
        }}
    }
}

#[component]
pub fn PageJournal() -> impl IntoView {
    porte(
        "Journal des accès",
        "Qui a consulté ou modifié l'inclusion, et quand.",
        "Le journal des accès est réservé à la direction et aux référents de l'inclusion.",
        || view! { <ContenuJournal/> }.into_any(),
    )
}

#[component]
pub fn PageInvites() -> impl IntoView {
    porte(
        "Intervenants invités",
        "Les intervenants extérieurs autorisés à voir certains élèves.",
        "Les invités sont réservés à la direction et aux référents de l'inclusion.",
        || view! { <ContenuInvites/> }.into_any(),
    )
}

#[component]
fn ContenuJournal() -> impl IntoView {
    let liste = LocalResource::new(|| async { session::client().inclusion_journal().await });
    view! {
        <Alerte niveau=Niveau::Info titre="La lecture du journal est elle-même enregistrée. Seuls les 200 derniers accès sont affichés."/>
        {move || match liste.get() {
            None => view! { <Squelette lignes=5 libelle="Chargement du journal…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Journal vide" message="Aucun accès n'est enregistré."/> }.into_any(),
            Some(Ok(l)) => view! { <Journal lignes=l/> }.into_any(),
        }}
    }
}

#[component]
fn Journal(lignes: Vec<ent_types::inclusion::LigneJournalDto>) -> impl IntoView {
    let role = RwSignal::new(String::new());
    let action = RwSignal::new(String::new());
    let mut o_role = vec![(String::new(), "Tous les rôles".to_string())];
    o_role.extend(roles(&lignes).into_iter().map(|r| (r.clone(), r)));
    let mut o_action = vec![(String::new(), "Toutes les actions".to_string())];
    o_action.extend(actions(&lignes).into_iter().map(|a| (a.clone(), a)));
    let lignes = StoredValue::new(lignes);
    view! {
        <div class="inc-filtres">
            <Selection id="inc-j-role" libelle="Rôle" valeur=role options=o_role/>
            <Selection id="inc-j-action" libelle="Action" valeur=action options=o_action/>
        </div>
        {move || {
            let gardees: Vec<_> = lignes.with_value(|l| filtrer(l, &role.get(), &action.get()).into_iter().cloned().collect());
            if gardees.is_empty() {
                view! { <EtatVide titre="Aucun accès" message="Aucun accès ne correspond aux filtres."/> }.into_any()
            } else {
                view! {
                    <table class="inc-tableau">
                        <caption class="ui-sr">"Derniers accès à l'inclusion"</caption>
                        <thead><tr><th scope="col">"Date"</th><th scope="col">"Accès"</th></tr></thead>
                        <tbody>
                            {gardees.into_iter().map(|l| view! { <tr><th scope="row">{date_heure_paris(l.le)}</th><td>{phrase(&l)}</td></tr> }).collect_view()}
                        </tbody>
                    </table>
                }.into_any()
            }
        }}
    }
}

#[component]
fn ContenuInvites() -> impl IntoView {
    let liste = LocalResource::new(|| async { session::client().inclusion_invites().await });
    view! {
        {move || match liste.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement des invités…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun invité" message="Aucun intervenant extérieur n'est invité."/> }.into_any(),
            Some(Ok(l)) => view! { <Invites invites=l liste=liste/> }.into_any(),
        }}
    }
}

#[component]
fn Invites(
    invites: Vec<ent_types::inclusion::InviteDto>,
    liste: LocalResource<Result<Vec<ent_types::inclusion::InviteDto>, ent_web_api::ApiError>>,
) -> impl IntoView {
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let choix = RwSignal::new(None::<(Uuid, String)>);
    let confirmer = RwSignal::new(false);
    let revoquer = Callback::new(move |_| {
        let Some((id, _)) = choix.get_untracked() else {
            return;
        };
        ecriture.lancer(async move {
            session::client()
                .inclusion_revoquer_invite(id)
                .await
                .map(|()| "Invitation révoquée.".to_string())
        });
    });
    view! {
        <RetourEcriture ecriture=ecriture/>
        <ul class="inc-liste">
            {invites.into_iter().map(|i| {
                let nom = nom_invite(&i);
                let id = i.id;
                let rev = revocable(&i);
                let pour = nom.clone();
                view! {
                    <li class="inc-ligne">
                        <span>
                            <strong>{nom.clone()}</strong>{format!(" — {}", i.qualite)}<br/>
                            <span class="texte-attenue">{format!("Du {} au {}, {} élève(s) — {}", date_complete(i.du), date_complete(i.au), i.nb_eleves, libelle_etat_invite(&i.etat))}</span>
                        </span>
                        {rev.then(|| view! {
                            <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                                libelle_accessible=format!("Révoquer l'invitation de {pour}")
                                on_click=Callback::new(move |_| { choix.set(Some((id, nom.clone()))); confirmer.set(true); })>"Révoquer"</Bouton>
                        })}
                    </li>
                }
            }).collect_view()}
        </ul>
        <ConfirmationDetaillee ouvert=confirmer id="inc-i-confirmer-revoquer" titre="Révoquer cette invitation ?"
            message=Signal::derive(move || choix.get().map(|(_, n)| format!("{n} ne pourra plus voir les élèves de l'invitation, dès maintenant.")).unwrap_or_default())
            libelle_confirmer="Révoquer" danger=true on_confirmer=revoquer/>
    }
}
