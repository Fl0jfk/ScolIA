//! Signalement d'un besoin (socle 35, W3e) : `/web/inclusion/signaler-un-besoin`. Un professeur, la vie scolaire,
//! l'infirmerie, le psychologue, l'AESH ou la gestion décrit ce qu'il observe en classe pour un élève ; la gestion le
//! traite ensuite (écran « Besoins signalés »). L'élève se cherche avec la recherche du personnel (le serveur ne rend
//! que les élèves visibles) et le serveur revérifie à l'envoi que la personne peut signaler pour cet élève.

use ent_types::inclusion::BESOIN_TEXTE_MAX;
use ent_web_ui::{AccesRefuse, Alerte, Bouton, EnTetePage, Niveau, Squelette, Variante, ZoneTexte};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::dossiers_modele::verifier_besoin;
use super::modeles_modele::resultat_incertain;
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::composants_metier::recherche_eleve::RechercheEleve;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;

#[component]
pub fn PageSignalerBesoin() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="Signaler un besoin"/>
        <EnTetePage surtitre="Inclusion".to_string() titre="Signaler un besoin".to_string() sous_titre="Une difficulté observée en classe, à transmettre aux référents.".to_string()/>
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => {
                let a = AccesInclusion::new(dto);
                if a.peut_signaler() { view! { <Formulaire/> }.into_any() } else {
                    view! { <AccesRefuse message="Le signalement est réservé aux équipes qui suivent les élèves."/> }.into_any()
                }
            }
        }}
    }
}

#[component]
fn Formulaire() -> impl IntoView {
    let eleve = RwSignal::new(None::<(Uuid, String)>);
    let texte = RwSignal::new(String::new());
    let err_eleve = RwSignal::new(None::<String>);
    let err_texte = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let a_envoyer = RwSignal::new(String::new());
    let incertain = RwSignal::new(false);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| {
        texte.set(String::new());
        eleve.set(None);
    }));
    let verifier = Callback::new(move |_| {
        err_eleve.set(
            eleve
                .get_untracked()
                .is_none()
                .then(|| "Choisissez un élève.".to_string()),
        );
        match verifier_besoin(&texte.get_untracked()) {
            Ok(t) if eleve.get_untracked().is_some() => {
                err_texte.set(None);
                a_envoyer.set(t);
                confirmer.set(true);
            }
            Ok(_) => err_texte.set(None),
            Err(m) => err_texte.set(Some(m)),
        }
    });
    let envoyer = Callback::new(move |_| {
        let Some((id, _)) = eleve.get_untracked() else {
            return;
        };
        let t = a_envoyer.get_untracked();
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client().inclusion_signaler_besoin(id, &t).await {
                Ok(()) => Ok("Besoin signalé aux référents.".to_string()),
                Err(e) => {
                    incertain.set(resultat_incertain(&e));
                    Err(e)
                }
            }
        });
    });
    view! {
        <RetourEcriture ecriture=ecriture/>
        {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="Le besoin a peut-être été signalé malgré l'erreur : demandez aux référents avant de le renvoyer."/> })}
        <RechercheEleve id="inc-s-eleve" libelle="Chercher l'élève" action="Choisir l'élève" on_choisir=Callback::new(move |(id, nom): (Uuid, String)| { err_eleve.set(None); eleve.set(Some((id, nom))); })/>
        {move || eleve.get().map(|(_, n)| view! { <p aria-live="polite"><strong>{format!("Élève choisi : {n}")}</strong></p> })}
        {move || err_eleve.get().map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
        <ZoneTexte id="inc-s-texte" libelle="Ce que vous observez" valeur=texte requis=true erreur=err_texte
            aide=format!("Décrivez ce que vous observez en classe, en {BESOIN_TEXTE_MAX} caractères au plus. Ne nommez ni trouble ni diagnostic.")/>
        <p class="texte-attenue" aria-live="polite">{move || format!("{} / {BESOIN_TEXTE_MAX} caractères", texte.get().trim().chars().count())}</p>
        <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=verifier>"Signaler"</Bouton>
        <ConfirmationDetaillee ouvert=confirmer id="inc-s-confirmer" titre="Signaler ce besoin ?"
            message=Signal::derive(move || eleve.get().map(|(_, n)| format!("Les référents de l'inclusion verront votre texte pour {n}. Il ne peut plus être modifié.")).unwrap_or_default())
            libelle_confirmer="Signaler" on_confirmer=envoyer/>
    }
}
