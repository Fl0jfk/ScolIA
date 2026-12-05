//! « Mes accompagnés » (socle 35, W2b) : `/web/inclusion/mes-accompagnes`. Les élèves de mes accompagnements en cours
//! (AESH), leurs plages et les libellés de leurs mesures ; des notes courtes sur ce qui aide l'élève en classe.
//! La liste est chargée une fois ; les notes sont chargées **à la demande, élève par élève** (chaque lecture est
//! tracée côté serveur : aucun rafraîchissement automatique) ; une note est inaltérable et sans diagnostic.
//! Aucun identifiant d'élève dans l'adresse.

use ent_types::inclusion::MonAccompagneDto;
use ent_web_ui::{
    AccesRefuse, Alerte, Bouton, EnTetePage, EtatVide, Niveau, Squelette, Taille, Variante,
    ZoneTexte,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::accompagnes_modele::{
    compteur_note, libelle_type, nom_accompagne, phrase_plage, plages_triees, trier, verifier_note,
};
use super::modeles_modele::resultat_incertain;
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::date_heure_paris;

#[component]
pub fn PageMesAccompagnes() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="Mes accompagnés"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Mes accompagnés".to_string()
            sous_titre="Les élèves que vous accompagnez, leurs horaires et vos notes.".to_string()
        />
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => {
                if AccesInclusion::new(dto).accompagnant() {
                    view! { <Contenu/> }.into_any()
                } else {
                    view! { <AccesRefuse message="Cette liste est réservée aux personnes qui accompagnent des élèves (affectation en cours)."/> }.into_any()
                }
            }
        }}
    }
}

#[component]
fn Contenu() -> impl IntoView {
    let liste =
        LocalResource::new(|| async { session::client().inclusion_mes_accompagnes().await });
    view! {
        <Alerte niveau=Niveau::Info titre="La consultation de ces informations et des notes est enregistrée."/>
        {move || match liste.get() {
            None => view! { <Squelette lignes=4 libelle="Chargement de vos accompagnés…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! {
                <EtatVide titre="Aucun accompagnement en cours" message="Aucun élève ne vous est affecté pour le moment."/>
            }.into_any(),
            Some(Ok(l)) => view! {
                <ul class="inc-liste inc-cartes">
                    {trier(&l).into_iter().cloned().map(|a| view! { <li class="inc-carte"><Carte eleve=a/></li> }).collect_view()}
                </ul>
            }.into_any(),
        }}
    }
}

#[component]
fn Carte(eleve: MonAccompagneDto) -> impl IntoView {
    let nom = nom_accompagne(&eleve);
    let titre_id = format!("inc-a-{}", eleve.accompagnement_id);
    let titre_aria = titre_id.clone();
    let plages: Vec<String> = plages_triees(&eleve)
        .into_iter()
        .map(phrase_plage)
        .collect();
    let mesures: Vec<String> = eleve.mesures.iter().map(|m| m.libelle.clone()).collect();
    view! {
        <section aria-labelledby=titre_aria>
            <h2 id=titre_id class="vs-section-titre">{nom.clone()}</h2>
            <p class="texte-attenue">{libelle_type(&eleve.type_accompagnement)}</p>
            <h3>"Horaires d'accompagnement"</h3>
            {if plages.is_empty() {
                view! { <p class="texte-attenue">"Aucune plage définie pour l'instant."</p> }.into_any()
            } else {
                view! { <ul>{plages.into_iter().map(|p| view! { <li>{p}</li> }).collect_view()}</ul> }.into_any()
            }}
            <h3>"Mesures en vigueur"</h3>
            {if mesures.is_empty() {
                view! { <p class="texte-attenue">"Aucune mesure en vigueur."</p> }.into_any()
            } else {
                view! { <ul>{mesures.into_iter().map(|m| view! { <li>{m}</li> }).collect_view()}</ul> }.into_any()
            }}
            <Notes accompagnement=eleve.accompagnement_id nom=nom/>
        </section>
    }
}

#[component]
fn Notes(accompagnement: Uuid, nom: String) -> impl IntoView {
    // `None` tant que la personne n'a pas demandé les notes : aucune lecture tracée sans besoin.
    let demande = RwSignal::new(false);
    let notes = LocalResource::new(move || async move {
        if demande.get() {
            Some(
                session::client()
                    .inclusion_notes_accompagnement(accompagnement)
                    .await,
            )
        } else {
            None
        }
    });
    let texte = RwSignal::new(String::new());
    let err_texte = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let a_envoyer = RwSignal::new(String::new());
    let incertain = RwSignal::new(false);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| {
        texte.set(String::new());
        if demande.get_untracked() {
            notes.refetch();
        }
    }));
    let verifier = move |_| match verifier_note(&texte.get_untracked()) {
        Ok(t) => {
            err_texte.set(None);
            a_envoyer.set(t);
            confirmer.set(true);
        }
        Err(e) => err_texte.set(Some(e)),
    };
    let envoyer = Callback::new(move |_| {
        let t = a_envoyer.get_untracked();
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_noter_accompagnement(accompagnement, &t)
                .await
            {
                Ok(()) => Ok("Note enregistrée.".to_string()),
                Err(e) => {
                    // La note a pu être enregistrée malgré l'erreur : on recharge avant de proposer de réessayer.
                    if resultat_incertain(&e) {
                        incertain.set(true);
                        demande.set(true);
                        notes.refetch();
                    }
                    Err(e)
                }
            }
        });
    });
    let id_texte = format!("inc-a-note-{accompagnement}");
    let id_confirmer = format!("inc-a-confirmer-{accompagnement}");
    let nom_aff = nom.clone();
    view! {
        <h3>"Notes"</h3>
        <RetourEcriture ecriture=ecriture/>
        {move || incertain.get().then(|| view! {
            <Alerte niveau=Niveau::Avertissement titre="La note a peut-être été enregistrée malgré l'erreur : vérifiez la liste avant de réessayer."/>
        })}
        {move || if demande.get() {
            match notes.get().flatten() {
                None => view! { <Squelette lignes=2 libelle="Chargement des notes…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| notes.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucune note pour l'instant."</p> }.into_any(),
                Some(Ok(l)) => view! {
                    <ul class="inc-liste">
                        {l.into_iter().map(|n| view! {
                            <li class="inc-ligne">
                                <span class="inc-texte">{n.texte}</span>
                                <span class="texte-attenue">{date_heure_paris(n.cree_le)}</span>
                            </li>
                        }).collect_view()}
                    </ul>
                }.into_any(),
            }
        } else {
            view! {
                <Bouton
                    variante=Variante::Secondaire
                    taille=Taille::Compacte
                    libelle_accessible=format!("Afficher les notes de {nom_aff}")
                    on_click=Callback::new(move |_| demande.set(true))
                >
                    "Afficher les notes"
                </Bouton>
            }.into_any()
        }}
        <ZoneTexte
            id=id_texte
            libelle="Nouvelle note"
            valeur=texte
            aide="Ce qui aide l'élève en classe, en 600 caractères au plus. Ne nommez ni trouble ni diagnostic. Une note ne peut plus être modifiée."
            erreur=err_texte
        />
        <p class="texte-attenue" aria-live="polite">{move || compteur_note(&texte.get())}</p>
        <Bouton
            variante=Variante::Primaire
            desactive=Signal::derive(move || ecriture.en_cours.get())
            libelle_accessible=format!("Enregistrer la note de {nom}")
            on_click=Callback::new(verifier)
        >
            "Enregistrer la note"
        </Bouton>
        <ConfirmationDetaillee
            ouvert=confirmer
            id=id_confirmer
            titre="Enregistrer cette note ?"
            message=Signal::derive(|| "La note sera enregistrée et ne pourra plus être modifiée.".to_string())
            libelle_confirmer="Enregistrer"
            on_confirmer=envoyer
        />
    }
}
