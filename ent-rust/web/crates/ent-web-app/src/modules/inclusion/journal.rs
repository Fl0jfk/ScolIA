//! Journal des accès et invités de l'inclusion (socle 35, W3c) : `/web/inclusion/journal` et
//! `/web/inclusion/invites`, pour la gestion. Le journal montre les 200 derniers accès (rôle, geste, objet, date) :
//! **jamais un nom d'élève** ; lire le journal est lui-même tracé, donc une seule lecture, sans rafraîchissement.
//! Les invités se listent et se révoquent ici ; l'invitation d'un nouvel intervenant arrive avec l'annuaire des
//! personnes (tranche suivante).

use ent_web_ui::{
    AccesRefuse, Alerte, Bouton, ChampTexte, EnTetePage, EtatVide, Niveau, Selection, Squelette,
    Taille, Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::journal_modele::{
    actions, filtrer, libelle_etat_invite, nom_invite, phrase, revocable, roles,
    verifier_invitation,
};
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::composants_metier::recherche_eleve::RechercheEleve;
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
        <FormulaireInvitation liste=liste/>
        {move || match liste.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement des invités…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun invité" message="Aucun intervenant extérieur n'est invité."/> }.into_any(),
            Some(Ok(l)) => view! { <Invites invites=l liste=liste/> }.into_any(),
        }}
    }
}

#[component]
fn FormulaireInvitation(
    liste: LocalResource<Result<Vec<ent_types::inclusion::InviteDto>, ent_web_api::ApiError>>,
) -> impl IntoView {
    let recherche = RwSignal::new(String::new());
    let err_recherche = RwSignal::new(None::<String>);
    let candidats = RwSignal::new(None::<Vec<ent_types::inclusion::PersonneInvitableDto>>);
    let choisie = RwSignal::new(None::<(Uuid, String)>);
    let qualite = RwSignal::new(String::new());
    let au = RwSignal::new(String::new());
    let eleves = RwSignal::new(Vec::<(Uuid, String)>::new());
    let erreur = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let a_envoyer = RwSignal::new(None::<ent_types::inclusion::NouvelleInvitationDto>);
    let incertain = RwSignal::new(false);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| {
        choisie.set(None);
        eleves.set(Vec::new());
        au.set(String::new());
        candidats.set(None);
        liste.refetch();
    }));
    let chercher = Callback::new(move |_| {
        let q = recherche.get_untracked();
        if !(2..=60).contains(&q.trim().chars().count()) {
            err_recherche.set(Some("Saisissez de 2 à 60 caractères.".into()));
            return;
        }
        err_recherche.set(None);
        leptos::task::spawn_local(async move {
            match session::client().inclusion_personnes_invitables(&q).await {
                Ok(l) => candidats.set(Some(l)),
                Err(e) => err_recherche.set(Some(crate::noyau::ecriture::message_echec(e))),
            }
        });
    });
    let verifier = Callback::new(move |_| {
        let ids: Vec<Uuid> = eleves.get_untracked().iter().map(|(i, _)| *i).collect();
        match verifier_invitation(
            choisie.get_untracked().map(|(i, _)| i),
            &qualite.get_untracked(),
            &au.get_untracked(),
            &ids,
            crate::noyau::temps::aujourdhui(),
        ) {
            Ok(n) => {
                erreur.set(None);
                a_envoyer.set(Some(n));
                confirmer.set(true);
            }
            Err(m) => erreur.set(Some(m)),
        }
    });
    let envoyer = Callback::new(move |_| {
        let Some(n) = a_envoyer.get_untracked() else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client().inclusion_inviter(&n).await {
                Ok(_) => Ok("Invitation créée.".to_string()),
                Err(e) => {
                    if crate::modules::inclusion::modeles_modele::resultat_incertain(&e) {
                        incertain.set(true);
                        liste.refetch();
                    }
                    Err(e)
                }
            }
        });
    });
    let options_qualite = vec![
        (String::new(), "Choisir…".to_string()),
        (
            "enseignant_referent".to_string(),
            "Enseignant référent".to_string(),
        ),
        ("autre".to_string(), "Autre intervenant".to_string()),
    ];
    view! {
        <section aria-labelledby="inc-i-inviter">
            <h2 id="inc-i-inviter" class="vs-section-titre">"Inviter un intervenant"</h2>
            <p class="texte-attenue">"L'invité ne voit que les élèves désignés, jusqu'à la date de fin (un an au plus). Il doit avoir un compte. Vous pouvez révoquer à tout moment."</p>
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="L'invitation a peut-être été créée malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            <ChampTexte id="inc-i-recherche" libelle="Chercher la personne" valeur=recherche aide="Nom ou prénom, 2 caractères au moins." erreur=err_recherche/>
            <Bouton variante=Variante::Secondaire on_click=chercher>"Chercher"</Bouton>
            {move || candidats.get().map(|l| if l.is_empty() {
                view! { <p class="texte-attenue">"Aucune personne avec un compte ne correspond."</p> }.into_any()
            } else {
                view! { <ul class="inc-liste">{l.into_iter().map(|p| {
                    let nom = match p.prenom.as_deref().filter(|x| !x.trim().is_empty()) { Some(pr) => format!("{pr} {}", p.nom), None => p.nom.clone() };
                    let (id, pour) = (p.personne_id, nom.clone());
                    view! { <li class="inc-ligne"><span>{nom}</span>
                        <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Choisir {pour}") on_click=Callback::new(move |_| choisie.set(Some((id, pour.clone()))))>"Choisir"</Bouton></li> }
                }).collect_view()}</ul> }.into_any()
            })}
            {move || choisie.get().map(|(_, n)| view! { <p aria-live="polite"><strong>{format!("Personne choisie : {n}")}</strong></p> })}
            <Selection id="inc-i-qualite" libelle="Qualité" valeur=qualite options=options_qualite requis=true/>
            <ChampTexte id="inc-i-fin" libelle="Dernier jour de l'invitation" valeur=au aide="Au format 2027-03-31." requis=true/>
            <h3>"Élèves que l'invité pourra voir"</h3>
            <RechercheEleve id="inc-i-eleve" libelle="Ajouter un élève" action="Ajouter l'élève"
                on_choisir=Callback::new(move |(id, nom): (Uuid, String)| eleves.update(|v| if !v.iter().any(|(i, _)| *i == id) { v.push((id, nom)) }))/>
            {move || {
                let l = eleves.get();
                (!l.is_empty()).then(|| view! { <ul class="inc-liste">{l.into_iter().map(|(id, nom)| { let pour = nom.clone(); view! {
                    <li class="inc-ligne"><span>{nom}</span>
                    <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Retirer {pour} de la liste") on_click=Callback::new(move |_| eleves.update(|v| v.retain(|(i, _)| *i != id)))>"Retirer"</Bouton></li> } }).collect_view()}</ul> })
            }}
            {move || erreur.get().map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
            <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=verifier>"Inviter"</Bouton>
            <ConfirmationDetaillee ouvert=confirmer id="inc-i-confirmer" titre="Créer cette invitation ?"
                message=Signal::derive(move || match (choisie.get(), a_envoyer.get()) {
                    (Some((_, n)), Some(i)) => format!("{n} pourra voir {} élève(s) jusqu'au {}.", i.eleves.len(), date_complete(i.au)),
                    _ => String::new(),
                })
                libelle_confirmer="Inviter" on_confirmer=envoyer/>
        </section>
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
