//! Matériel (socle 44, lot M2) : inventaire, prêts en cours, demandes d'intervention et signalement d'un problème.
//! L'écran n'ajoute aucune règle (droits, états, unicité du prêt, doublons : serveur). Rien n'est envoyé : les retards
//! sont listés, le rappel reste un geste humain. Le prêt lui-même (choix de l'emprunteur) viendra avec le lot M2b.

mod modele;

use ent_web_ui::{Bouton, ChampTexte, EnTetePage, Selection, Squelette, Variante, ZoneTexte};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use crate::noyau::coquille::use_droits_moteur;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use modele::{
    a_suivre, composer_bien, composer_pret, composer_signalement, ligne_bien, ligne_demande,
    ligne_emprunteur, ligne_pret, CATEGORIES, NATURES, URGENCES,
};

#[component]
pub fn PageMateriel() -> impl IntoView {
    let moteur = use_droits_moteur();
    let biens = LocalResource::new(|| async { session::client().materiel_biens().await });
    let prets = LocalResource::new(|| async { session::client().materiel_prets_ouverts().await });
    let demandes =
        LocalResource::new(|| async { session::client().materiel_interventions(false).await });
    let ecriture = Ecriture::nouveau(Callback::new(move |_| {
        biens.refetch();
        prets.refetch();
        demandes.refetch();
    }));
    view! {
        <Title text="Matériel"/>
        <EnTetePage
            surtitre="Vie de l'établissement".to_string()
            titre="Matériel".to_string()
            sous_titre="Inventaire, prêts et demandes d'intervention.".to_string()
        />
        <RetourEcriture ecriture=ecriture/>
        <Signaler ecriture=ecriture/>
        <section aria-labelledby="mat-demandes">
            <h2 id="mat-demandes" class="vs-section-titre">"Demandes d'intervention"</h2>
            {move || match demandes.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des demandes…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| demandes.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucune demande."</p> }.into_any(),
                Some(Ok(l)) => {
                    let gerer = moteur.get().a("agenda.lieux.gerer");
                    view! {
                        <ul class="voy-liste voy-liste--simple">
                            {l.into_iter().map(|i| {
                                let (id, version, suivre) = (i.id, i.version, a_suivre(&i));
                                let texte = ligne_demande(&i);
                                view! {
                                    <li class="voy-ligne">
                                        <span>{texte}</span>
                                        {(gerer && suivre).then(|| view! { <Suivi id=id version=version ecriture=ecriture/> })}
                                    </li>
                                }
                            }).collect_view()}
                        </ul>
                    }.into_any()
                }
            }}
        </section>
        {move || moteur.get().a("agenda.lieux.gerer").then(|| view! {
            <Inventaire biens=biens ecriture=ecriture/>
            <Preter biens=biens ecriture=ecriture/>
            <section aria-labelledby="mat-prets">
                <h2 id="mat-prets" class="vs-section-titre">"Prêts en cours"</h2>
                {move || match prets.get() {
                    None => view! { <Squelette lignes=2 libelle="Chargement des prêts…"/> }.into_any(),
                    Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| prets.refetch())/> }.into_any(),
                    Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucun prêt en cours."</p> }.into_any(),
                    Some(Ok(l)) => view! {
                        <ul class="voy-liste voy-liste--simple">
                            {l.into_iter().map(|p| {
                                let (id, texte) = (p.id, ligne_pret(&p));
                                view! {
                                    <li class="voy-ligne">
                                        <span>{texte}</span>
                                        <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                                            ecriture.lancer(async move {
                                                session::client().materiel_retour(id, None).await?;
                                                Ok("Retour enregistré.".to_string())
                                            })
                                        })>"Marquer comme rendu"</Bouton>
                                    </li>
                                }
                            }).collect_view()}
                        </ul>
                    }.into_any(),
                }}
            </section>
        })}
    }
}

#[component]
fn Signaler(ecriture: Ecriture) -> impl IntoView {
    let nature = RwSignal::new("panne".to_string());
    let urgence = RwSignal::new("normale".to_string());
    let lieu = RwSignal::new(String::new());
    let description = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    let natures: Vec<(String, String)> = NATURES
        .iter()
        .map(|(c, l)| ((*c).to_string(), (*l).to_string()))
        .collect();
    let urgences: Vec<(String, String)> = URGENCES
        .iter()
        .map(|(c, l)| ((*c).to_string(), (*l).to_string()))
        .collect();
    view! {
        <section aria-labelledby="mat-signaler">
            <h2 id="mat-signaler" class="vs-section-titre">"Signaler un problème"</h2>
            <Selection id="mat-nature" libelle="De quoi s'agit-il ?" valeur=nature options=natures/>
            <Selection id="mat-urgence" libelle="Urgence" valeur=urgence options=urgences/>
            <ChampTexte id="mat-lieu" libelle="Où ? (salle, couloir, équipement)" valeur=lieu/>
            <ZoneTexte id="mat-description" libelle="Ce qui se passe" valeur=description/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_signalement(&nature.get_untracked(), &urgence.get_untracked(), &lieu.get_untracked(), &description.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(s) => {
                        erreur.set(None);
                        ecriture.lancer(async move {
                            session::client().materiel_intervention_ouvrir(&s).await?;
                            Ok("Demande transmise au gestionnaire.".to_string())
                        })
                    }
                }
            })>"Envoyer la demande"</Bouton>
        </section>
    }
}

#[component]
fn Suivi(id: Uuid, version: i32, ecriture: Ecriture) -> impl IntoView {
    let note = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    let envoyer = move |etat: &'static str, message: &'static str| {
        Callback::new(move |_| {
            let n = note.get_untracked();
            if etat == "refusee" && n.trim().is_empty() {
                erreur.set(Some("Un refus se motive.".into()));
                return;
            }
            erreur.set(None);
            ecriture.lancer(async move {
                session::client()
                    .materiel_intervention_suivre(
                        id,
                        etat,
                        version,
                        Some(n.trim()).filter(|t| !t.is_empty()),
                    )
                    .await?;
                Ok(message.to_string())
            })
        })
    };
    view! {
        <details>
            <summary>"Suivre"</summary>
            <ChampTexte id=format!("mat-note-{id}") libelle="Note (obligatoire pour un refus)" valeur=note/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=envoyer("en_cours", "Demande prise en charge.")>"Prendre en charge"</Bouton>
            <Bouton en_cours=ecriture.en_cours on_click=envoyer("resolue", "Demande résolue.")>"Résolue"</Bouton>
            <Bouton variante=Variante::Discret en_cours=ecriture.en_cours on_click=envoyer("refusee", "Demande refusée.")>"Refuser"</Bouton>
        </details>
    }
}

#[component]
fn Inventaire(
    biens: LocalResource<Result<Vec<ent_types::materiel::BienDto>, ent_web_api::ApiError>>,
    ecriture: Ecriture,
) -> impl IntoView {
    let etiquette = RwSignal::new(String::new());
    let categorie = RwSignal::new("informatique".to_string());
    let libelle = RwSignal::new(String::new());
    let serie = RwSignal::new(String::new());
    let lieu = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    let options: Vec<(String, String)> = CATEGORIES
        .iter()
        .map(|(c, l)| ((*c).to_string(), (*l).to_string()))
        .collect();
    view! {
        <section aria-labelledby="mat-inventaire">
            <h2 id="mat-inventaire" class="vs-section-titre">"Inventaire"</h2>
            <ChampTexte id="mat-etiquette" libelle="Étiquette (unique)" valeur=etiquette/>
            <Selection id="mat-categorie" libelle="Catégorie" valeur=categorie options=options/>
            <ChampTexte id="mat-libelle" libelle="Désignation" valeur=libelle/>
            <ChampTexte id="mat-serie" libelle="Numéro de série" valeur=serie/>
            <ChampTexte id="mat-lieu-bien" libelle="Lieu de rangement" valeur=lieu/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_bien(&etiquette.get_untracked(), &categorie.get_untracked(), &libelle.get_untracked(), &serie.get_untracked(), &lieu.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(s) => {
                        erreur.set(None);
                        ecriture.lancer(async move {
                            session::client().materiel_bien_creer(&s).await?;
                            Ok("Bien ajouté à l'inventaire.".to_string())
                        })
                    }
                }
            })>"Ajouter à l'inventaire"</Bouton>
            {move || match biens.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement de l'inventaire…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| biens.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"L'inventaire est vide."</p> }.into_any(),
                Some(Ok(l)) => view! {
                    <ul class="voy-liste voy-liste--simple">
                        {l.into_iter().map(|b| {
                            let (id, version, etat, texte) = (b.id, b.version, b.etat.clone(), ligne_bien(&b));
                            view! {
                                <li class="voy-ligne">
                                    <span>{texte}</span>
                                    {(etat == "en_service" && !b.prete).then(|| view! {
                                        <Bouton variante=Variante::Discret en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                                            ecriture.lancer(async move {
                                                session::client().materiel_bien_etat(id, "en_reparation", version).await?;
                                                Ok("Bien mis en réparation.".to_string())
                                            })
                                        })>"Mettre en réparation"</Bouton>
                                    })}
                                    {(etat == "en_reparation").then(|| view! {
                                        <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                                            ecriture.lancer(async move {
                                                session::client().materiel_bien_etat(id, "en_service", version).await?;
                                                Ok("Bien remis en service.".to_string())
                                            })
                                        })>"Remettre en service"</Bouton>
                                    })}
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any(),
            }}
        </section>
    }
}

#[component]
fn Preter(
    biens: LocalResource<Result<Vec<ent_types::materiel::BienDto>, ent_web_api::ApiError>>,
    ecriture: Ecriture,
) -> impl IntoView {
    let bien = RwSignal::new(String::new());
    let q = RwSignal::new(String::new());
    let retour = RwSignal::new(String::new());
    let choisi = RwSignal::new(None::<(String, Uuid, String)>);
    let erreur = RwSignal::new(None::<String>);
    let trouves = LocalResource::new(move || {
        let t = q.get();
        async move {
            if t.trim().chars().count() < 2 {
                Ok(Vec::new())
            } else {
                session::client().materiel_emprunteurs(&t).await
            }
        }
    });
    view! {
        <section aria-labelledby="mat-preter">
            <h2 id="mat-preter" class="vs-section-titre">"Prêter un bien"</h2>
            {move || {
                let options: Vec<(String, String)> = biens
                    .get()
                    .and_then(|b| b.ok())
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|b| b.etat == "en_service" && !b.prete)
                    .map(|b| (b.id.to_string(), format!("{} · {}", b.etiquette, b.libelle)))
                    .collect();
                view! { <Selection id="mat-pret-bien" libelle="Bien à prêter" valeur=bien options=options/> }
            }}
            <ChampTexte id="mat-pret-q" libelle="Emprunteur (nom, 2 lettres au moins)" valeur=q/>
            {move || choisi.get().map(|(_, _, t)| view! { <p role="status">{format!("Emprunteur choisi : {t}")}</p> })}
            {move || match trouves.get() {
                Some(Ok(l)) if !l.is_empty() => view! {
                    <ul class="voy-liste voy-liste--simple">
                        {l.into_iter().map(|e| {
                            let (genre, id, texte) = (e.genre.clone(), e.id, ligne_emprunteur(&e));
                            let t2 = texte.clone();
                            view! {
                                <li class="voy-ligne">
                                    <span>{texte}</span>
                                    <Bouton variante=Variante::Discret on_click=Callback::new(move |_| choisi.set(Some((genre.clone(), id, t2.clone()))))>"Choisir"</Bouton>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any(),
                _ => ().into_any(),
            }}
            <ChampTexte id="mat-pret-retour" libelle="Retour prévu le" valeur=retour genre="date"/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_pret(&bien.get_untracked(), choisi.get_untracked().map(|(g, i, _)| (g, i)), &retour.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok((b, g, i, r)) => {
                        erreur.set(None);
                        ecriture.lancer(async move {
                            session::client().materiel_preter(b, &g, i, &r).await?;
                            choisi.set(None);
                            Ok("Prêt enregistré.".to_string())
                        })
                    }
                }
            })>"Enregistrer le prêt"</Bouton>
        </section>
    }
}
