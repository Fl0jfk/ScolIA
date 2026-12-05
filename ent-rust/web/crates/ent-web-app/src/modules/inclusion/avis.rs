//! Avis du médecin sur un dossier PAP (socle 35, W3d) : `/web/inclusion/avis-a-rendre`. Le médecin voit l'élève et la
//! date de la demande, **rien d'autre** (ni piste, ni besoin). Un avis est définitif : confirmation avec le nom de
//! l'élève et le sens choisi ; la liste est chargée une fois et rechargée après l'écriture.

use ent_types::inclusion::AvisARendreDto;
use ent_web_ui::{
    AccesRefuse, Alerte, Bouton, EnTetePage, EtatVide, Niveau, Squelette, Taille, Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::dossiers_modele::nom_eleve;
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::date_heure_paris;

/// Sens de l'avis → (code envoyé, phrase de confirmation).
pub fn sens_libelle(sens: &str) -> &'static str {
    match sens {
        "favorable" => "favorable",
        "defavorable" => "défavorable",
        _ => "inconnu",
    }
}

#[component]
pub fn PageAvisARendre() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="Avis à rendre"/>
        <EnTetePage surtitre="Inclusion".to_string() titre="Avis à rendre".to_string() sous_titre="Les demandes d'avis du médecin sur un plan d'accompagnement personnalisé.".to_string()/>
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => if AccesInclusion::new(dto).medecin() { view! { <Contenu/> }.into_any() } else {
                view! { <AccesRefuse message="Cet écran est réservé au médecin du cercle de soin."/> }.into_any()
            },
        }}
    }
}

#[component]
fn Contenu() -> impl IntoView {
    let liste = LocalResource::new(|| async { session::client().inclusion_avis_a_rendre().await });
    view! {
        <Alerte niveau=Niveau::Info titre="La consultation de cette liste est enregistrée. Un avis rendu ne peut plus être modifié."/>
        {move || match liste.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement des demandes…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucune demande" message="Aucun avis n'est attendu de vous."/> }.into_any(),
            Some(Ok(l)) => view! { <Demandes demandes=l liste=liste/> }.into_any(),
        }}
    }
}

#[component]
fn Demandes(
    demandes: Vec<AvisARendreDto>,
    liste: LocalResource<Result<Vec<AvisARendreDto>, ent_web_api::ApiError>>,
) -> impl IntoView {
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let choix = RwSignal::new(None::<(Uuid, String, &'static str)>);
    let confirmer = RwSignal::new(false);
    let rendre = Callback::new(move |_| {
        let Some((dossier, _, sens)) = choix.get_untracked() else {
            return;
        };
        ecriture.lancer(async move {
            session::client()
                .inclusion_rendre_avis(dossier, sens)
                .await
                .map(|()| "Avis enregistré.".to_string())
        });
    });
    view! {
        <RetourEcriture ecriture=ecriture/>
        <ul class="inc-liste">
            {demandes.into_iter().map(|d| {
                let nom = nom_eleve(&d.prenom, &d.nom);
                let id = d.dossier_id;
                let bouton = move |sens: &'static str, texte: &'static str, nom: String| view! {
                    <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                        libelle_accessible=format!("Rendre un avis {} pour {nom}", sens_libelle(sens))
                        on_click=Callback::new(move |_| { choix.set(Some((id, nom.clone(), sens))); confirmer.set(true); })>{texte}</Bouton>
                };
                view! {
                    <li class="inc-ligne">
                        <span><strong>{nom.clone()}</strong><br/><span class="texte-attenue">{format!("Demandé le {}", date_heure_paris(d.demande_le))}</span></span>
                        <span class="inc-filtres">{bouton("favorable", "Avis favorable", nom.clone())}{bouton("defavorable", "Avis défavorable", nom)}</span>
                    </li>
                }
            }).collect_view()}
        </ul>
        <ConfirmationDetaillee ouvert=confirmer id="inc-a-confirmer" titre="Rendre cet avis ?"
            message=Signal::derive(move || choix.get().map(|(_, n, s)| format!("Avis {} pour {n}. Cet avis est définitif.", sens_libelle(s))).unwrap_or_default())
            libelle_confirmer="Rendre l'avis" on_confirmer=rendre/>
    }
}

#[cfg(test)]
mod tests {
    use super::sens_libelle;

    #[test]
    fn sens_en_toutes_lettres() {
        assert_eq!(sens_libelle("favorable"), "favorable");
        assert_eq!(sens_libelle("defavorable"), "défavorable");
        assert_eq!(sens_libelle("x"), "inconnu");
    }
}
