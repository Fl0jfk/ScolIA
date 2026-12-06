//! Discipline, lot D7 : droit d'accès, journal des accès, archive des textes effacés d'un élève, et contestation des
//! faits d'une procédure. Voir `effacement.rs`.
//!
//! L'extraction ne contient que l'élève, jamais les tiers ; l'archive est une consultation tracée (motif obligatoire) ;
//! le serveur décide des droits et motive ses refus.

use ent_types::discipline_d7::ExtraitDossierDto;
use ent_web_ui::{
    Alerte, Badge, Bouton, EnTetePage, EtatVide, Niveau, Selection, Squelette, TonEtat, Variante,
    ZoneTexte,
};
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_params_map;
use uuid::Uuid;

use super::effacement::RACINE;
use super::modele_d3::options;
use super::modele_d7::{
    corps_archive, corps_contestation, libelle_motif_consultation, libelle_motif_gel,
    MOTIFS_CONSULTATION,
};
use crate::composants_metier::nom_eleve::NomEleve;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::{date_heure_paris, date_longue};

#[component]
pub fn PageDossierDroits() -> impl IntoView {
    let params = use_params_map();
    let id = Memo::new(move |_| {
        params
            .with(|p| p.get("eleve"))
            .and_then(|i| i.parse::<Uuid>().ok())
    });
    view! {
        <Title text="Droit d'accès au dossier disciplinaire"/>
        <EnTetePage
            surtitre="Discipline".to_string()
            titre="Droit d'accès, journal et archive".to_string()
            sous_titre="L'extraction ne contient que l'élève, jamais les tiers. Chaque consultation est tracée.".to_string()
        />
        <nav class="fil-ariane" aria-label="Fil d'Ariane">
            <a href=RACINE>"Effacement et archives"</a>
            <span aria-hidden="true">" › "</span>
            <span>"Dossier d'un élève"</span>
        </nav>
        {move || match id.get() {
            None => view! { <Alerte niveau=Niveau::Erreur titre="Élève introuvable".to_string()>"Le lien ne désigne pas un élève."</Alerte> }.into_any(),
            Some(i) => view! { <Dossier eleve=i/> }.into_any(),
        }}
    }
}

#[component]
fn Dossier(eleve: Uuid) -> impl IntoView {
    view! {
        <p><strong><NomEleve eleve=eleve/></strong></p>
        <Extraction eleve=eleve/>
        <Journal eleve=eleve/>
        <Archive eleve=eleve/>
    }
}

#[component]
fn Extraction(eleve: Uuid) -> impl IntoView {
    let ouvert = RwSignal::new(false);
    let extrait = LocalResource::new(move || {
        let veut = ouvert.get();
        async move {
            if veut {
                session::client()
                    .discipline_extraction_dossier(eleve)
                    .await
                    .map(Some)
            } else {
                Ok(None)
            }
        }
    });
    view! {
        <section class="ra-section" aria-labelledby="dd-extrait">
            <h2 id="dd-extrait" class="vs-section-titre">"Extraction du dossier"</h2>
            <p class="texte-attenue">"Observations, incidents où l'élève est concerné, punitions, sanctions, contestations, gels et demandes d'effacement."</p>
            <div class="dis-actions">
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.update(|o| *o = !*o))>"Afficher ou masquer l'extraction"</Bouton>
            </div>
            {move || match extrait.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement de l'extraction…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| extrait.refetch())/> }.into_any(),
                Some(Ok(None)) => ().into_any(),
                Some(Ok(Some(x))) => view! { <ContenuExtrait x=x/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn ContenuExtrait(x: ExtraitDossierDto) -> impl IntoView {
    view! {
        <p class="texte-attenue">{format!("Extrait le {}.", date_heure_paris(x.extrait_le))}</p>
        <h3>{format!("Sanctions ({})", x.sanctions.len())}</h3>
        <ul class="dis-personnes">
            {x.sanctions.iter().map(|s| view! {
                <li class="dis-personne">
                    <p>
                        {format!("{} · décidée le {}", s.categorie, date_longue(s.decision_le))}" "
                        <Badge libelle=s.etat.clone() ton=TonEtat::Neutre/>
                    </p>
                    <p>{s.faits_reproches.clone()}</p>
                    {s.motivation.clone().map(|m| view! { <p class="texte-attenue">{m}</p> })}
                    {s.efface_le.map(|d| view! { <p class="texte-attenue">{format!("Effacée le {}.", date_heure_paris(d))}</p> })}
                </li>
            }).collect_view()}
        </ul>
        <h3>{format!("Incidents ({})", x.incidents.len())}</h3>
        <ul class="dis-personnes">
            {x.incidents.iter().map(|i| view! {
                <li class="dis-personne">
                    {format!("{} · {}", i.numero, date_heure_paris(i.survenu_le))}
                    {i.texte_famille.clone().map(|t| view! { <p>{t}</p> })}
                </li>
            }).collect_view()}
        </ul>
        <h3>{format!("Punitions ({})", x.punitions.len())}</h3>
        <ul class="dis-personnes">
            {x.punitions.iter().map(|p| view! {
                <li class="dis-personne">{format!("{} · {} : {}", p.numero, p.nature, p.motif_famille)}</li>
            }).collect_view()}
        </ul>
        <h3>{format!("Observations ({})", x.observations.len())}</h3>
        <ul class="dis-personnes">
            {x.observations.iter().map(|o| view! {
                <li class="dis-personne">{format!("{} : {}", date_heure_paris(o.cree_le), o.texte)}</li>
            }).collect_view()}
        </ul>
        {(!x.contestations.is_empty()).then(|| view! {
            <h3>"Contestations des faits"</h3>
            <ul class="dis-personnes">
                {x.contestations.iter().map(|c| view! {
                    <li class="dis-personne">{format!("{} : {}", date_heure_paris(c.deposee_le), c.texte)}</li>
                }).collect_view()}
            </ul>
        })}
        {(!x.gels.is_empty()).then(|| view! {
            <h3>"Gels"</h3>
            <ul class="dis-personnes">
                {x.gels.iter().map(|(m, d, leve)| view! {
                    <li class="dis-personne">
                        {format!("{} depuis le {}", libelle_motif_gel(m), date_longue(*d))}
                        {(*leve).then_some(" (levé)")}
                    </li>
                }).collect_view()}
            </ul>
        })}
        {(!x.demandes_effacement.is_empty()).then(|| view! {
            <h3>"Demandes d'effacement"</h3>
            <ul class="dis-personnes">
                {x.demandes_effacement.iter().map(|d| view! {
                    <li class="dis-personne">{format!("Demandée le {}, réponse due le {}", date_longue(d.demandee_le), date_longue(d.reponse_due_le))}</li>
                }).collect_view()}
            </ul>
        })}
    }
}

#[component]
fn Journal(eleve: Uuid) -> impl IntoView {
    let ouvert = RwSignal::new(false);
    let journal = LocalResource::new(move || {
        let veut = ouvert.get();
        async move {
            if veut {
                session::client()
                    .discipline_journal_acces(eleve)
                    .await
                    .map(Some)
            } else {
                Ok(None)
            }
        }
    });
    view! {
        <section class="ra-section" aria-labelledby="dd-journal">
            <h2 id="dd-journal" class="vs-section-titre">"Journal des accès"</h2>
            <p class="texte-attenue">"Qui a consulté ce dossier, quand et pourquoi."</p>
            <div class="dis-actions">
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.update(|o| *o = !*o))>"Afficher ou masquer le journal"</Bouton>
            </div>
            {move || match journal.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement du journal…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| journal.refetch())/> }.into_any(),
                Some(Ok(None)) => ().into_any(),
                Some(Ok(Some(l))) if l.is_empty() => view! { <p class="texte-attenue">"Aucun accès enregistré."</p> }.into_any(),
                Some(Ok(Some(l))) => view! {
                    <ul class="dis-personnes">
                        {l.into_iter().map(|a| view! {
                            <li class="dis-personne">
                                {format!("{} · {} · {} ({})", date_heure_paris(a.cree_le), a.action, a.objet_type, a.origine)}
                                {a.motif_code.clone().map(|m| format!(" · {}", libelle_motif_consultation(&m)))}
                            </li>
                        }).collect_view()}
                    </ul>
                }.into_any(),
            }}
        </section>
    }
}

#[component]
fn Archive(eleve: Uuid) -> impl IntoView {
    let motif = RwSignal::new(String::new());
    let resultat = RwSignal::new(None::<Vec<ent_types::discipline_d7::TexteArchiveDto>>);
    let version = RwSignal::new(0u32);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| version.update(|v| *v += 1)));
    let mut choix = vec![(String::new(), "Choisir…".to_string())];
    choix.extend(options(MOTIFS_CONSULTATION));
    let consulter = move |_| match corps_archive(&motif.get_untracked()) {
        Ok(corps) => {
            ecriture.lancer(async move {
                match session::client()
                    .discipline_consulter_archive(eleve, &corps)
                    .await
                {
                    Ok(l) => {
                        let n = l.len();
                        resultat.set(Some(l));
                        Ok(format!(
                            "Archive consultée ({n} texte(s)). La consultation est tracée."
                        ))
                    }
                    Err(e) => Err(e),
                }
            });
        }
        Err(m) => ecriture.erreur.set(Some(m)),
    };
    view! {
        <section class="ra-section" aria-labelledby="dd-archive">
            <h2 id="dd-archive" class="vs-section-titre">"Archive des textes effacés"</h2>
            <RetourEcriture ecriture=ecriture/>
            <p class="texte-attenue">"Réservée à la direction et au délégué à la protection des données. Le motif est tracé ; les textes sont éliminés à leur sort final."</p>
            <Selection id="dd-a-motif" libelle="Motif de la consultation" valeur=motif options=choix requis=true/>
            <div class="dis-actions">
                <Bouton variante=Variante::Primaire on_click=Callback::new(consulter)>"Consulter l'archive"</Bouton>
            </div>
            {move || resultat.get().map(|l| {
                if l.is_empty() {
                    view! { <EtatVide titre="Archive vide".to_string()>"Aucun texte archivé pour cet élève."</EtatVide> }.into_any()
                } else {
                    view! {
                        <ul class="dis-personnes">
                            {l.into_iter().map(|t| view! {
                                <li class="dis-personne">
                                    <p>{format!("{} · {}", t.objet_type, t.colonne)}</p>
                                    {match t.texte {
                                        Some(x) => view! { <p>{x}</p> }.into_any(),
                                        None => view! { <p class="texte-attenue">"Texte éliminé."</p> }.into_any(),
                                    }}
                                    <p class="texte-attenue">{format!("Archivé le {} · sort final le {}", date_heure_paris(t.archive_le), date_longue(t.sort_final_le))}</p>
                                </li>
                            }).collect_view()}
                        </ul>
                    }.into_any()
                }
            })}
        </section>
    }
}

// ═══════════════════════════ Contestation des faits ═══════════════════════════

#[component]
pub fn PageContestations() -> impl IntoView {
    let params = use_params_map();
    let id = Memo::new(move |_| {
        params
            .with(|p| p.get("id"))
            .and_then(|i| i.parse::<Uuid>().ok())
    });
    view! {
        <Title text="Contestation des faits"/>
        <EnTetePage
            surtitre="Discipline".to_string()
            titre="Contestation des faits".to_string()
            sous_titre="Dire ce qui est contesté dans les faits reprochés ; la contestation reste au dossier.".to_string()
        />
        {move || match id.get() {
            None => view! { <Alerte niveau=Niveau::Erreur titre="Procédure introuvable".to_string()>"Le lien ne désigne pas une procédure."</Alerte> }.into_any(),
            Some(i) => view! { <Contestations procedure=i/> }.into_any(),
        }}
    }
}

#[component]
fn Contestations(procedure: Uuid) -> impl IntoView {
    let version = RwSignal::new(0u32);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| version.update(|v| *v += 1)));
    let liste = LocalResource::new(move || {
        let _ = version.get();
        async move { session::client().discipline_contestations(procedure).await }
    });
    let texte = RwSignal::new(String::new());
    let deposer = move |_| match corps_contestation(&texte.get_untracked()) {
        Ok(corps) => {
            texte.set(String::new());
            ecriture.lancer(async move {
                session::client()
                    .discipline_contester_faits(procedure, &corps)
                    .await
                    .map(|_| "Contestation enregistrée au dossier.".to_string())
            });
        }
        Err(m) => ecriture.erreur.set(Some(m)),
    };
    view! {
        <RetourEcriture ecriture=ecriture/>
        <section class="ra-section" aria-labelledby="ct-liste">
            <h2 id="ct-liste" class="vs-section-titre">"Contestations déposées"</h2>
            {move || match liste.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des contestations…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucune contestation déposée."</p> }.into_any(),
                Some(Ok(l)) => view! {
                    <ul class="dis-personnes">
                        {l.into_iter().map(|c| view! {
                            <li class="dis-personne">
                                <p class="texte-attenue">{date_heure_paris(c.deposee_le)}</p>
                                <p>{c.texte}</p>
                            </li>
                        }).collect_view()}
                    </ul>
                }.into_any(),
            }}
        </section>
        <section class="ra-section" aria-labelledby="ct-nouvelle">
            <h2 id="ct-nouvelle" class="vs-section-titre">"Contester les faits"</h2>
            <ZoneTexte id="ct-texte" libelle="Ce que vous contestez" valeur=texte requis=true/>
            <div class="dis-actions">
                <Bouton variante=Variante::Primaire on_click=Callback::new(deposer)>"Déposer la contestation"</Bouton>
            </div>
        </section>
    }
}
