//! Publications de l'établissement (socle 17, AN1b) : composer, **aperçu des destinataires**, confirmation humaine,
//! retrait avec motif ; et le fil « Informations » de qui les reçoit.
//!
//! Données : routes `/publications/*` d'`ent-api`. Le droit et la portée de l'auteur, l'audience et l'empreinte de
//! l'aperçu sont décidés par le serveur ; l'écran ne propose la publication qu'après un aperçu et une confirmation.

pub mod modele;

use ent_types::publications::{ApercuPublicationDto, PublicationDto, PublicationFilDto};
use ent_web_ui::{
    Badge, Bouton, Case, ChampTexte, Confirmation, EnTetePage, EtatVide, Selection, Squelette,
    Taille, Variante, ZoneTexte,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::aujourdhui;
use modele::{
    a_publier, commentaire_valide, composer, corps_publication, libelle_action_apercu,
    libelle_nature, libelle_public, libelle_statut, lignes_apercu, message_confirmation,
    message_validation, motif_valide, natures_ouvertes, obstacle, peut_confirmer, publics_ouverts,
    retirable, ton_statut, SaisiePublication,
};

/// Page de l'auteur : composer, prévisualiser, publier, retirer.
#[component]
pub fn PagePublications() -> impl IntoView {
    let publications = LocalResource::new(|| async { session::client().publications().await });
    let classes = LocalResource::new(|| async { session::client().classes(aujourdhui()).await });
    let apercu = RwSignal::new(None::<(Uuid, ApercuPublicationDto)>);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| publications.refetch()));
    view! {
        <Title text="Publications"/>
        <EnTetePage
            surtitre="Communication".to_string()
            titre="Publications de l'établissement".to_string()
            sous_titre="Une information aux familles ou aux élèves, lisible dans l'ENT. Rien n'est publié avant votre confirmation.".to_string()
        />
        <RetourEcriture ecriture=ecriture/>
        {move || match apercu.get() {
            Some((id, a)) => view! { <PanneauApercu id=id apercu=a signal=apercu ecriture=ecriture/> }.into_any(),
            None => view! { <FormulairePublication classes=classes apercu=apercu ecriture=ecriture/> }.into_any(),
        }}
        <section class="ra-section" aria-labelledby="pub-liste">
            <h2 id="pub-liste" class="vs-section-titre">"Mes publications"</h2>
            {move || match publications.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des publications…"/> }.into_any(),
                Some(Err(e)) => view! {
                    <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| publications.refetch())/>
                }
                .into_any(),
                Some(Ok(l)) if l.is_empty() => view! {
                    <EtatVide titre="Aucune publication" message="Préparez votre première publication ci-dessus."/>
                }
                .into_any(),
                Some(Ok(l)) => view! { <ListePublications publications=l apercu=apercu ecriture=ecriture/> }.into_any(),
            }}
        </section>
        <AValider ecriture=ecriture/>
    }
}

/// File du valideur : publications soumises par d'autres. Invisible pour qui ne valide pas (le serveur refuse).
#[component]
fn AValider(ecriture: Ecriture) -> impl IntoView {
    let file = LocalResource::new(|| async { session::client().publications_a_valider().await });
    let examen = RwSignal::new(None::<(Uuid, ApercuPublicationDto)>);
    view! {
        {move || match file.get() {
            Some(Ok(l)) if !l.is_empty() => view! {
                <section class="ra-section" aria-labelledby="pub-a-valider">
                    <h2 id="pub-a-valider" class="vs-section-titre">"À valider"</h2>
                    <ul class="jvs-liste">
                        {l.into_iter().map(|p| {
                            let id = p.id;
                            view! {
                                <li class="jvs-ligne">
                                    <div>
                                        <strong>{p.titre.clone()}</strong>
                                        <span class="texte-attenue">{format!(" — {}", libelle_nature(&p.nature))}</span>
                                    </div>
                                    <Bouton
                                        variante=Variante::Secondaire
                                        taille=Taille::Compacte
                                        en_cours=ecriture.en_cours
                                        libelle_accessible=format!("Relire {}", p.titre)
                                        on_click=Callback::new(move |_| {
                                            ecriture.lancer(async move {
                                                let a = session::client().apercu_validation_publication(id).await?;
                                                examen.set(Some((id, a)));
                                                Ok("Aperçu chargé : relisez-le avant de valider.".to_string())
                                            });
                                        })
                                    >
                                        "Relire"
                                    </Bouton>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                    {move || examen.get().map(|(id, a)| view! { <PanneauValidation id=id apercu=a signal=examen file=file ecriture=ecriture/> })}
                </section>
            }.into_any(),
            _ => ().into_any(),
        }}
    }
}

#[component]
fn PanneauValidation(
    id: Uuid,
    apercu: ApercuPublicationDto,
    signal: RwSignal<Option<(Uuid, ApercuPublicationDto)>>,
    file: LocalResource<Result<Vec<PublicationDto>, ent_web_api::ApiError>>,
    ecriture: Ecriture,
) -> impl IntoView {
    let commentaire = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    let a = StoredValue::new(apercu.clone());
    let valider = Callback::new(move |_| {
        let body = a.with_value(corps_publication);
        ecriture.lancer(async move {
            session::client().valider_publication(id, &body).await?;
            signal.set(None);
            file.refetch();
            Ok("Validée : l'auteur peut maintenant publier.".to_string())
        });
    });
    let renvoyer = Callback::new(
        move |_| match commentaire_valide(&commentaire.get_untracked()) {
            Err(m) => erreur.set(Some(m)),
            Ok(c) => {
                erreur.set(None);
                ecriture.lancer(async move {
                    session::client().renvoyer_publication(id, &c).await?;
                    signal.set(None);
                    file.refetch();
                    Ok("Renvoyée à l'auteur avec votre commentaire.".to_string())
                });
            }
        },
    );
    view! {
        <div class="ra-section">
            <ul>
                {lignes_apercu(&apercu).into_iter().map(|l| view! { <li>{l}</li> }).collect_view()}
            </ul>
            {(!apercu.avertissements.is_empty()).then(|| view! {
                <ul role="status">
                    {apercu.avertissements.iter().map(|m| view! { <li>{m.clone()}</li> }).collect_view()}
                </ul>
            })}
            <ChampTexte id="pub-renvoi" libelle="Commentaire (obligatoire pour renvoyer)" valeur=commentaire/>
            {move || erreur.get().map(|m| view! { <p class="ui-champ__erreur" role="alert">{m}</p> })}
            <div class="ra-actions">
                <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=renvoyer>
                    "Renvoyer à l'auteur"
                </Bouton>
                <Bouton variante=Variante::Primaire en_cours=ecriture.en_cours on_click=valider>
                    "Valider"
                </Bouton>
            </div>
        </div>
    }
}

#[component]
fn FormulairePublication(
    classes: LocalResource<Result<Vec<ent_web_api::ClasseApi>, ent_web_api::ApiError>>,
    apercu: RwSignal<Option<(Uuid, ApercuPublicationDto)>>,
    ecriture: Ecriture,
) -> impl IntoView {
    let nature = RwSignal::new("annonce".to_string());
    let titre = RwSignal::new(String::new());
    let chapeau = RwSignal::new(String::new());
    let corps = RwSignal::new(String::new());
    let public_vise = RwSignal::new("responsables".to_string());
    let importante = RwSignal::new(false);
    let justification = RwSignal::new(String::new());
    let cible = RwSignal::new("classe".to_string());
    let classe = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    let preparer = Callback::new(move |_| {
        let saisie = SaisiePublication {
            nature: nature.get_untracked(),
            titre: titre.get_untracked(),
            chapeau: chapeau.get_untracked(),
            corps: corps.get_untracked(),
            public_vise: public_vise.get_untracked(),
            importante: importante.get_untracked(),
            justification: justification.get_untracked(),
            cible: cible.get_untracked(),
            classe_id: classe.get_untracked(),
        };
        match composer(&saisie) {
            Err(m) => erreur.set(Some(m)),
            Ok(body) => {
                erreur.set(None);
                ecriture.lancer(async move {
                    let p = session::client().creer_publication(&body).await?;
                    let a = session::client().apercu_publication(p.id).await?;
                    apercu.set(Some((p.id, a)));
                    Ok("Aperçu des destinataires prêt : vérifiez-le avant de publier.".to_string())
                });
            }
        }
    });
    view! {
        <form
            class="ra-section"
            on:submit=move |ev| {
                ev.prevent_default();
                preparer.run(());
            }
        >
            <h2 class="vs-section-titre">"Nouvelle publication"</h2>
            <Selection id="pub-nature" libelle="Nature" valeur=nature options=natures_ouvertes()/>
            <ChampTexte id="pub-titre" libelle="Titre" valeur=titre requis=true/>
            <ChampTexte id="pub-chapeau" libelle="Chapeau (facultatif)" valeur=chapeau/>
            <ZoneTexte id="pub-corps" libelle="Texte" valeur=corps requis=true/>
            <Selection id="pub-public" libelle="Qui est informé" valeur=public_vise options=publics_ouverts()/>
            <Selection
                id="pub-cible"
                libelle="Destinataires"
                valeur=cible
                options=vec![
                    ("classe".to_string(), "Une classe".to_string()),
                    ("etablissement".to_string(), "Tout l'établissement".to_string()),
                ]
            />
            {move || (cible.get() == "classe").then(|| match classes.get() {
                Some(Ok(l)) => {
                    let mut options = vec![(String::new(), "— Choisir une classe —".to_string())];
                    options.extend(l.into_iter().map(|c| (c.id.to_string(), c.libelle)));
                    view! { <Selection id="pub-classe" libelle="Classe" valeur=classe options=options/> }.into_any()
                }
                _ => view! { <Squelette lignes=1 libelle="Chargement des classes…"/> }.into_any(),
            })}
            <Case id="pub-importante" libelle="Information importante (affichée en premier)" coche=importante/>
            {move || importante.get().then(|| view! {
                <ChampTexte id="pub-justification" libelle="Pourquoi est-elle importante ?" valeur=justification requis=true/>
            })}
            {move || erreur.get().map(|m| view! { <p class="ui-champ__erreur" role="alert">{m}</p> })}
            <Bouton variante=Variante::Primaire soumettre=true en_cours=ecriture.en_cours>
                "Voir les destinataires"
            </Bouton>
        </form>
    }
}

#[component]
fn PanneauApercu(
    id: Uuid,
    apercu: ApercuPublicationDto,
    signal: RwSignal<Option<(Uuid, ApercuPublicationDto)>>,
    ecriture: Ecriture,
) -> impl IntoView {
    let ouvert = RwSignal::new(false);
    let a = StoredValue::new(apercu.clone());
    let validation = apercu.validation_requise;
    let publier = Callback::new(move |_| {
        let body = a.with_value(corps_publication);
        ecriture.lancer(async move {
            if validation {
                session::client().soumettre_publication(id).await?;
                signal.set(None);
                Ok(
                    "Demande de validation envoyée : rien n'est diffusé avant la validation."
                        .to_string(),
                )
            } else {
                session::client().publier_publication(id, &body).await?;
                signal.set(None);
                Ok("Publication envoyée.".to_string())
            }
        });
    });
    let abandonner = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client()
                .retirer_publication(id, "Abandonnée avant publication")
                .await?;
            signal.set(None);
            Ok("Brouillon abandonné : rien n'a été publié.".to_string())
        });
    });
    let message = if validation {
        message_validation(&apercu)
    } else {
        message_confirmation(&apercu)
    };
    let libelle_action = libelle_action_apercu(&apercu);
    let libelle_confirmer = if validation {
        "Demander la validation"
    } else {
        "Publier"
    };
    view! {
        <section class="ra-section" aria-labelledby="pub-apercu">
            <h2 id="pub-apercu" class="vs-section-titre">"Aperçu des destinataires"</h2>
            <ul>
                {lignes_apercu(&apercu).into_iter().map(|l| view! { <li>{l}</li> }).collect_view()}
            </ul>
            {(!apercu.avertissements.is_empty()).then(|| view! {
                <div role="status">
                    <p><strong>"À relire avant de publier"</strong></p>
                    <ul>
                        {apercu.avertissements.iter().map(|m| view! { <li>{m.clone()}</li> }).collect_view()}
                    </ul>
                </div>
            })}
            {obstacle(&apercu).map(|m| view! { <p class="texte-attenue" role="status">{m}</p> })}
            <div class="ra-actions">
                <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=abandonner>
                    "Abandonner"
                </Bouton>
                <Bouton
                    variante=Variante::Primaire
                    desactive=Signal::derive(move || !a.with_value(peut_confirmer))
                    en_cours=ecriture.en_cours
                    on_click=Callback::new(move |_| ouvert.set(true))
                >
                    {libelle_action}
                </Bouton>
            </div>
            <Confirmation
                ouvert=ouvert
                id="pub-confirmation"
                titre=if validation { "Demander la validation ?" } else { "Publier maintenant ?" }
                message=message
                libelle_confirmer=libelle_confirmer
                on_confirmer=publier
            />
        </section>
    }
}

#[component]
fn ListePublications(
    publications: Vec<PublicationDto>,
    apercu: RwSignal<Option<(Uuid, ApercuPublicationDto)>>,
    ecriture: Ecriture,
) -> impl IntoView {
    view! {
        <ul class="jvs-liste">
            {publications.into_iter().map(|p| {
                let id = p.id;
                let detail = format!(
                    "{} · {}{}",
                    libelle_nature(&p.nature),
                    libelle_public(&p.public_vise),
                    if p.statut == "publiee" {
                        format!(" · {} destinataire(s), {} lue(s)", p.nb_destinataires, p.nb_lues)
                    } else {
                        String::new()
                    }
                );
                view! {
                    <li class="jvs-ligne">
                        <div>
                            <strong>{p.titre.clone()}</strong>
                            <span class="texte-attenue">{format!(" — {detail}")}</span>
                            {p.renvoi_commentaire.clone().filter(|_| p.statut == "renvoyee").map(|c| view! {
                                <p role="status">{format!("Renvoyée par le valideur : {c}")}</p>
                            })}
                        </div>
                        <Badge libelle=libelle_statut(&p.statut) ton=ton_statut(&p.statut)/>
                        {a_publier(&p.statut).then(|| view! {
                            <Bouton
                                variante=Variante::Secondaire
                                taille=Taille::Compacte
                                en_cours=ecriture.en_cours
                                libelle_accessible=format!("Revoir les destinataires de {}", p.titre)
                                on_click=Callback::new(move |_| {
                                    ecriture.lancer(async move {
                                        let a = session::client().apercu_publication(id).await?;
                                        apercu.set(Some((id, a)));
                                        Ok("Aperçu recalculé.".to_string())
                                    });
                                })
                            >
                                "Revoir l'aperçu"
                            </Bouton>
                        })}
                        {retirable(&p.statut).then(|| view! { <RetraitPublication id=id titre=p.titre.clone() ecriture=ecriture/> })}
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

/// Retrait d'une publication diffusée : le motif est obligatoire et reste au journal.
#[component]
fn RetraitPublication(id: Uuid, titre: String, ecriture: Ecriture) -> impl IntoView {
    let motif = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    let retirer = Callback::new(move |_| match motif_valide(&motif.get_untracked()) {
        Err(m) => erreur.set(Some(m)),
        Ok(m) => {
            erreur.set(None);
            ecriture.lancer(async move {
                session::client().retirer_publication(id, &m).await?;
                Ok("Publication retirée : ce qui n'était pas encore parti est annulé.".to_string())
            });
        }
    });
    let id_motif = format!("pub-motif-{id}");
    view! {
        <details>
            <summary>{format!("Retirer « {titre} »")}</summary>
            <ChampTexte id=id_motif libelle="Motif du retrait (obligatoire, gardé au journal)" valeur=motif requis=true/>
            {move || erreur.get().map(|m| view! { <p class="ui-champ__erreur" role="alert">{m}</p> })}
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte en_cours=ecriture.en_cours on_click=retirer>
                "Retirer la publication"
            </Bouton>
        </details>
    }
}

/// Fil « Informations » : ce que l'établissement m'a adressé, l'important d'abord.
#[component]
pub fn PageInformations() -> impl IntoView {
    let fil = LocalResource::new(|| async { session::client().fil_publications().await });
    let ecriture = Ecriture::nouveau(Callback::new(move |_| fil.refetch()));
    view! {
        <Title text="Informations"/>
        <EnTetePage
            surtitre="Communication".to_string()
            titre="Informations de l'établissement".to_string()
            sous_titre="Ce que l'établissement vous a adressé.".to_string()
        />
        <RetourEcriture ecriture=ecriture/>
        {move || match fil.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement des informations…"/> }.into_any(),
            Some(Err(e)) => view! {
                <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| fil.refetch())/>
            }
            .into_any(),
            Some(Ok(l)) if l.is_empty() => view! {
                <EtatVide titre="Aucune information" message="Rien de nouveau pour le moment."/>
            }
            .into_any(),
            Some(Ok(l)) => view! { <ListeFil lignes=l ecriture=ecriture/> }.into_any(),
        }}
    }
}

#[component]
fn ListeFil(lignes: Vec<PublicationFilDto>, ecriture: Ecriture) -> impl IntoView {
    view! {
        <ul class="jvs-liste">
            {lignes.into_iter().map(|p| {
                let id = p.id;
                let importante = p.importance == "importante";
                let lue = p.lue;
                view! {
                    <li class="jvs-ligne">
                        <article>
                            <h2 class="vs-section-titre">{p.titre.clone()}</h2>
                            <p class="texte-attenue">{libelle_nature(&p.nature)}</p>
                            {p.chapeau.clone().map(|c| view! { <p><strong>{c}</strong></p> })}
                            <p class="texte-multiligne">{p.corps.clone()}</p>
                        </article>
                        {importante.then(|| view! { <Badge libelle="Important" ton=ent_web_ui::TonEtat::Avertissement/> })}
                        {(!lue).then(|| view! {
                            <Bouton
                                variante=Variante::Secondaire
                                taille=Taille::Compacte
                                en_cours=ecriture.en_cours
                                libelle_accessible=format!("Marquer « {} » comme lu", p.titre)
                                on_click=Callback::new(move |_| {
                                    ecriture.lancer(async move {
                                        session::client().marquer_publication_lue(id).await?;
                                        Ok("Marquée comme lue.".to_string())
                                    });
                                })
                            >
                                "Marquer comme lu"
                            </Bouton>
                        })}
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}
