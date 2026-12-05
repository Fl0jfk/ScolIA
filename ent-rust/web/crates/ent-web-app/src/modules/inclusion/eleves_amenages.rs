//! « Mes élèves à aménagement » (socle 35, W2a) : `/web/inclusion/mes-eleves`. Les élèves que la personne peut lire
//! (portée décidée par le serveur) et qui ont une mesure en vigueur ; ceux dont elle n'a pas accusé lecture d'abord.
//! La lecture est tracée par élève côté serveur : liste chargée **une fois**, filtres locaux, aucun rafraîchissement
//! automatique, aucun identifiant d'élève dans l'adresse. L'accusé de lecture et la note d'application (appliquée ou impossible, une par mesure et par jour) se font ici ; l'état « lu » est mis à jour sans relire la liste.

use ent_types::inclusion::{EleveAmenageDto, NoterApplicationDto};
use ent_web_ui::{
    AccesRefuse, Alerte, Badge, Bouton, Case, ChampTexte, EnTetePage, EtatVide, Niveau, Selection,
    Squelette, Taille, TonEtat, Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::application_modele::{marquer_lu, motifs, verifier_note};
use super::eleves_amenages_modele::{
    classes, etat, filtrer, nom_eleve, nombre_a_lire, phrase_ligne,
};
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;

#[component]
pub fn PageElevesAmenages() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="Mes élèves à aménagement"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Mes élèves à aménagement".to_string()
            sous_titre="Les élèves de vos classes qui ont des mesures en vigueur.".to_string()
        />
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => {
                if AccesInclusion::new(dto).lecture_mesures() {
                    view! { <Contenu/> }.into_any()
                } else {
                    view! { <AccesRefuse message="Cette liste est réservée aux personnes qui peuvent consulter les aménagements des élèves."/> }.into_any()
                }
            }
        }}
    }
}

#[component]
fn Contenu() -> impl IntoView {
    let liste =
        LocalResource::new(|| async { session::client().inclusion_mes_eleves_amenages().await });
    view! {
        <Alerte niveau=Niveau::Info titre="La consultation de cette liste est enregistrée, élève par élève."/>
        {move || match liste.get() {
            None => view! { <Squelette lignes=4 libelle="Chargement des élèves…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! {
                <EtatVide titre="Aucun élève à aménagement" message="Aucun élève de votre périmètre n'a de mesure en vigueur."/>
            }.into_any(),
            Some(Ok(l)) => view! { <Liste eleves=l/> }.into_any(),
        }}
    }
}

#[component]
fn Liste(eleves: Vec<EleveAmenageDto>) -> impl IntoView {
    let recherche = RwSignal::new(String::new());
    let classe = RwSignal::new(String::new());
    let a_lire = RwSignal::new(false);
    let mut opts = vec![(String::new(), "Toutes les classes".to_string())];
    opts.extend(classes(&eleves).into_iter().map(|c| (c.clone(), c)));
    let eleves = RwSignal::new(eleves);
    view! {
        <p aria-live="polite">{move || format!("{} élève(s) à lire sur {}.", eleves.with(|l| nombre_a_lire(l)), eleves.with(Vec::len))}</p>
        <div class="inc-filtres">
            <ChampTexte id="inc-e-recherche" libelle="Chercher un élève" valeur=recherche/>
            <Selection id="inc-e-classe" libelle="Classe" valeur=classe options=opts/>
            <Case id="inc-e-alire" libelle="À lire seulement" coche=a_lire/>
        </div>
        {move || {
            let gardes: Vec<EleveAmenageDto> = eleves.with(|l| {
                filtrer(l, &recherche.get(), &classe.get(), a_lire.get()).into_iter().cloned().collect()
            });
            if gardes.is_empty() {
                view! { <EtatVide titre="Aucun élève" message="Aucun élève ne correspond aux filtres."/> }.into_any()
            } else {
                view! {
                    <ul class="inc-liste">
                        {gardes.into_iter().map(|e| view! { <li class="inc-carte"><LigneEleve eleve=e eleves=eleves/></li> }).collect_view()}
                    </ul>
                }.into_any()
            }
        }}
    }
}

#[component]
fn LigneEleve(eleve: EleveAmenageDto, eleves: RwSignal<Vec<EleveAmenageDto>>) -> impl IntoView {
    let id = eleve.eleve_id;
    let phrase = phrase_ligne(&eleve);
    let ton = if eleve.lu {
        TonEtat::Ok
    } else {
        TonEtat::Avertissement
    };
    let mesures = eleve
        .mesures
        .iter()
        .map(|m| m.libelle.clone())
        .collect::<Vec<_>>()
        .join(", ");
    let nom = nom_eleve(&eleve);
    let ecriture = Ecriture::nouveau(Callback::new(|_| ()));
    let notes = RwSignal::new(false);
    let lu = eleve.lu;
    let pour = nom.clone();
    let accuser = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client().inclusion_accuser_lecture(id).await?;
            eleves.update(|l| marquer_lu(l, id));
            Ok("Lecture enregistrée.".to_string())
        });
    });
    view! {
        <span class="ui-sr">{phrase}</span>
        <span aria-hidden="true">
            <strong>{nom}</strong>
            {eleve.classe.clone().map(|c| format!(" — {c}"))}
            <br/>
            <span class="texte-attenue">{mesures}</span>
        </span>
        <span aria-hidden="true"><Badge libelle=etat(&eleve) ton=ton/></span>
        <RetourEcriture ecriture=ecriture/>
        <div class="inc-filtres">
            {(!lu).then(|| view! { <Bouton variante=Variante::Primaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                libelle_accessible=format!("J'ai lu les mesures de {pour}") on_click=accuser>"J'ai lu"</Bouton> })}
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte on_click=Callback::new(move |_| notes.update(|n| *n = !*n))>
                {move || if notes.get() { "Masquer l'application" } else { "Noter l'application" }}</Bouton>
        </div>
        {move || notes.get().then(|| view! {
            <ul class="inc-liste">{eleve.mesures.iter().map(|m| view! { <li class="inc-ligne"><NoteMesure eleve=id code=m.code.clone() libelle=m.libelle.clone()/></li> }).collect_view()}</ul>
        })}
    }
}

#[component]
fn NoteMesure(eleve: Uuid, code: String, libelle: String) -> impl IntoView {
    let ecriture = Ecriture::nouveau(Callback::new(|_| ()));
    let motif = RwSignal::new(String::new());
    let err = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let statut = RwSignal::new("appliquee".to_string());
    let mut opts = vec![(String::new(), "Motif si impossible…".to_string())];
    opts.extend(motifs());
    let (c1, c2) = (code.clone(), code.clone());
    let envoyer = Callback::new(move |_| {
        let Ok((s, m)) = verifier_note(&statut.get_untracked(), &motif.get_untracked()) else {
            return;
        };
        let c = c1.clone();
        ecriture.lancer(async move {
            session::client()
                .inclusion_noter_application(&NoterApplicationDto {
                    eleve_id: eleve,
                    code: c,
                    statut: s,
                    motif: m,
                })
                .await
                .map(|()| "Application notée pour aujourd'hui.".to_string())
        });
    });
    let (pour1, pour2) = (libelle.clone(), libelle.clone());
    view! {
        <span>{libelle}</span>
        <RetourEcriture ecriture=ecriture/>
        <Selection id=format!("inc-e-motif-{eleve}-{c2}") libelle="Motif" valeur=motif options=opts erreur=err/>
        <div class="inc-filtres">
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                libelle_accessible=format!("Mesure appliquée : {pour1}")
                on_click=Callback::new(move |_| { statut.set("appliquee".into()); err.set(None); confirmer.set(true); })>"Appliquée"</Bouton>
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                libelle_accessible=format!("Mesure impossible à appliquer : {pour2}")
                on_click=Callback::new(move |_| {
                    statut.set("impossible".into());
                    match verifier_note("impossible", &motif.get_untracked()) { Ok(_) => { err.set(None); confirmer.set(true); } Err(m) => err.set(Some(m)) }
                })>"Impossible"</Bouton>
        </div>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-e-note-{eleve}-{code}") titre="Noter l'application ?"
            message=Signal::derive(move || if statut.get() == "appliquee" { "La mesure est notée comme appliquée aujourd'hui. Une seule note par mesure et par jour.".to_string() } else { "La mesure est notée comme impossible à appliquer aujourd'hui, avec le motif choisi. Une seule note par mesure et par jour.".to_string() })
            libelle_confirmer="Noter" on_confirmer=envoyer/>
    }
}
