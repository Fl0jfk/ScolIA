//! Discipline, lot D7 : effacement des sanctions, gel d'un dossier, demandes au changement d'établissement, terme de
//! la scolarité (socle 13).
//!
//! | Écran | Adresse |
//! |---|---|
//! | Tableau des effacements, demandes, gels, terme de la scolarité | `/web/discipline/effacement` |
//! | Mes demandes d'effacement (famille, élève majeur) | `/web/discipline/effacement/mes-demandes` |
//! | Droit d'accès, journal des accès, archive d'un élève | `/web/discipline/dossier/:eleve` |
//! | Contestation des faits d'une procédure | `/web/discipline/contestations/:id` |
//!
//! Règles d'écran : les échéances d'effacement, le délai de réponse (deux mois), le gel et les refus sont ceux du
//! serveur, que l'écran montre tels quels. L'effacement ne laisse qu'une preuve sans contenu (attestation).

use ent_types::discipline_d7::{DemandeEffacementDto, EffacementFaitDto, GelDto};
use ent_web_ui::{
    Alerte, Badge, Bouton, ChampTexte, Dialogue, EnTetePage, EtatVide, LienBouton, Niveau,
    Selection, Squelette, TonEtat, Variante, ZoneTexte,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::modele_d3::options;
use super::modele_d3::CATEGORIES_SANCTION;
use super::modele_d7::{
    corps_decision_demande, corps_demande, corps_fin_scolarite, corps_gel, corps_geste_gel,
    demande_ouverte, libelle_decision_demande, libelle_motif_effacement, libelle_motif_gel,
    libelle_qualite_demandeur, MOTIFS_GEL, QUALITES_DEMANDEUR,
};
use crate::composants_metier::nom_eleve::NomEleve;
use crate::composants_metier::recherche_eleve::RechercheEleve;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::{date_heure_paris, date_longue};

pub const RACINE: &str = "/web/discipline/effacement";

pub fn lien_dossier_droits(eleve: Uuid) -> String {
    format!("/web/discipline/dossier/{eleve}")
}

fn a_choisir(liste: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut o = vec![(String::new(), "Choisir…".to_string())];
    o.extend(options(liste));
    o
}

fn libelle_sanction(code: &str) -> String {
    CATEGORIES_SANCTION
        .iter()
        .find(|(c, _)| *c == code)
        .map_or_else(|| code.to_string(), |(_, l)| (*l).to_string())
}

#[component]
pub fn PageEffacement() -> impl IntoView {
    let version = RwSignal::new(0u32);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| version.update(|v| *v += 1)));
    let tableau = LocalResource::new(move || {
        let _ = version.get();
        async move { session::client().discipline_tableau_effacements(None).await }
    });
    view! {
        <Title text="Effacement des sanctions"/>
        <EnTetePage
            surtitre="Discipline".to_string()
            titre="Effacement, gel et archives".to_string()
            sous_titre="Les sanctions s'effacent à l'échéance ; un gel suspend l'effacement le temps d'un recours ou d'un contentieux.".to_string()
        />
        <RetourEcriture ecriture=ecriture/>
        {move || match tableau.get() {
            None => view! { <Squelette lignes=6 libelle="Chargement du tableau des effacements…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| tableau.refetch())/> }.into_any(),
            Some(Ok(t)) => view! {
                {(t.gels_a_revoir > 0).then(|| view! {
                    <Alerte niveau=Niveau::Avertissement titre="Gels à revoir".to_string()>
                        {format!("{} gel(s) ont une date de revue dépassée : confirmez-les ou levez-les.", t.gels_a_revoir)}
                    </Alerte>
                })}
                <section class="ra-section" aria-labelledby="eff-venir">
                    <h2 id="eff-venir" class="vs-section-titre">"Effacements à venir"</h2>
                    {if t.a_venir.is_empty() {
                        view! { <p class="texte-attenue">"Aucun effacement à venir."</p> }.into_any()
                    } else {
                        view! {
                            <ul class="dis-personnes">
                                {t.a_venir.iter().map(|a| view! {
                                    <li class="dis-personne">
                                        <p>
                                            <strong><NomEleve eleve=a.eleve_id/></strong>" · "{libelle_sanction(&a.categorie)}
                                            {a.gele.then(|| view! { " "<Badge libelle="Gelée" ton=TonEtat::Info/> })}
                                        </p>
                                        <p class="texte-attenue">
                                            {format!("Décidée le {}.", date_longue(a.decision_le))}
                                            {a.efface_prevu_le.map(|d| format!(" Effacement prévu le {}.", date_longue(d)))}
                                        </p>
                                    </li>
                                }).collect_view()}
                            </ul>
                        }.into_any()
                    }}
                </section>
                <section class="ra-section" aria-labelledby="eff-demandes">
                    <h2 id="eff-demandes" class="vs-section-titre">"Demandes d'effacement ouvertes"</h2>
                    <p class="texte-attenue">"Au changement d'établissement, l'élève majeur ou le titulaire de l'autorité parentale peut demander l'effacement. Sans réponse sous deux mois, la demande est acceptée."</p>
                    {if t.demandes_ouvertes.is_empty() {
                        view! { <p class="texte-attenue">"Aucune demande en attente."</p> }.into_any()
                    } else {
                        view! {
                            <ul class="dis-personnes">
                                {t.demandes_ouvertes.iter().map(|d| view! { <LigneDemande d=d.clone() ecriture=ecriture/> }).collect_view()}
                            </ul>
                        }.into_any()
                    }}
                </section>
                <section class="ra-section" aria-labelledby="eff-gels">
                    <h2 id="eff-gels" class="vs-section-titre">"Dossiers gelés"</h2>
                    {if t.gels_actifs.is_empty() {
                        view! { <p class="texte-attenue">"Aucun dossier gelé."</p> }.into_any()
                    } else {
                        view! {
                            <ul class="dis-personnes">
                                {t.gels_actifs.iter().map(|g| view! { <LigneGel g=g.clone() ecriture=ecriture/> }).collect_view()}
                            </ul>
                        }.into_any()
                    }}
                </section>
                <section class="ra-section" aria-labelledby="eff-faits">
                    <h2 id="eff-faits" class="vs-section-titre">"Effacements réalisés"</h2>
                    <p class="texte-attenue">"Seule une preuve sans contenu subsiste. Le texte est archivé chiffré, consultable sur motif tracé."</p>
                    {if t.faits.is_empty() {
                        view! { <p class="texte-attenue">"Aucun effacement réalisé."</p> }.into_any()
                    } else {
                        view! {
                            <ul class="dis-personnes">
                                {t.faits.iter().map(|f| view! { <LigneFait f=f.clone()/> }).collect_view()}
                            </ul>
                        }.into_any()
                    }}
                </section>
            }.into_any(),
        }}
        <GelerDossier ecriture=ecriture/>
        <DemandeAuNom ecriture=ecriture/>
        <FinScolarite ecriture=ecriture/>
        <DroitAcces/>
    }
}

#[component]
fn LigneDemande(d: DemandeEffacementDto, ecriture: Ecriture) -> impl IntoView {
    let id = d.id;
    let ouvert = RwSignal::new(false);
    let motif = RwSignal::new(String::new());
    let accepter = RwSignal::new(true);
    let confirmer =
        move |_| match corps_decision_demande(accepter.get_untracked(), &motif.get_untracked()) {
            Ok(corps) => {
                ouvert.set(false);
                ecriture.lancer(async move {
                    session::client()
                        .discipline_decider_demande_effacement(id, &corps)
                        .await
                        .map(|_| "Décision enregistrée.".to_string())
                });
            }
            Err(m) => ecriture.erreur.set(Some(m)),
        };
    let ouverte = demande_ouverte(&d.decision);
    view! {
        <li class="dis-personne">
            <p>
                <strong><NomEleve eleve=d.eleve_id/></strong>" · demandée par "{libelle_qualite_demandeur(&d.qualite)}
            </p>
            <p class="texte-attenue">
                {format!("Le {}. Réponse due le {}.", date_longue(d.demandee_le), date_longue(d.reponse_due_le))}
                {d.nouvel_etablissement.clone().map(|e| format!(" Nouvel établissement : {e}."))}
            </p>
            {d.decision.clone().map(|x| view! { <p><Badge libelle=libelle_decision_demande(&x) ton=TonEtat::Ok/></p> })}
            {ouverte.then(|| view! {
                <div class="dis-actions">
                    <Bouton variante=Variante::Primaire on_click=Callback::new(move |_| { accepter.set(true); ouvert.set(true) })>"Accepter"</Bouton>
                    <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| { accepter.set(false); ouvert.set(true) })>"Refuser"</Bouton>
                </div>
                <Dialogue ouvert=ouvert titre="Décision sur la demande".to_string() id=format!("eff-dec-{id}")>
                    <Alerte niveau=Niveau::Info titre="Un refus doit être motivé. L'effacement accepté est exécuté par le serveur, qui archive les textes chiffrés.".to_string()/>
                    <ZoneTexte id=format!("eff-dec-motif-{id}") libelle="Motif".to_string() valeur=motif/>
                    <div class="ui-dialogue__actions">
                        <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.set(false))>"Retour"</Bouton>
                        <Bouton variante=Variante::Primaire on_click=Callback::new(confirmer)>"Enregistrer la décision"</Bouton>
                    </div>
                </Dialogue>
            })}
        </li>
    }
}

#[component]
fn LigneGel(g: GelDto, ecriture: Ecriture) -> impl IntoView {
    let id = g.id;
    let ouvert = RwSignal::new(false);
    let geste = RwSignal::new("revoir".to_string());
    let revue = RwSignal::new(String::new());
    let motif = RwSignal::new(String::new());
    let confirmer = move |_| match corps_geste_gel(
        &geste.get_untracked(),
        &revue.get_untracked(),
        &motif.get_untracked(),
    ) {
        Ok(corps) => {
            ouvert.set(false);
            ecriture.lancer(async move {
                session::client()
                    .discipline_geste_gel(id, &corps)
                    .await
                    .map(|_| "Gel mis à jour.".to_string())
            });
        }
        Err(m) => ecriture.erreur.set(Some(m)),
    };
    view! {
        <li class="dis-personne">
            <p>
                <strong><NomEleve eleve=g.eleve_id/></strong>" "
                <Badge libelle=libelle_motif_gel(&g.motif_code) ton=TonEtat::Info/>
            </p>
            <p>{g.motivation.clone()}</p>
            <p class="texte-attenue">
                {format!("Depuis le {}. Revue le {}.", date_longue(g.debut), date_longue(g.revue_le))}
                {g.reference.clone().map(|r| format!(" Référence : {r}."))}
            </p>
            <div class="dis-actions">
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| { geste.set("revoir".into()); ouvert.set(true) })>"Revoir"</Bouton>
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| { geste.set("lever".into()); ouvert.set(true) })>"Lever le gel"</Bouton>
            </div>
            <Dialogue ouvert=ouvert titre="Gel du dossier".to_string() id=format!("eff-gel-{id}")>
                {move || (geste.get() == "revoir").then(|| view! {
                    <ChampTexte id=format!("eff-gel-revue-{id}") libelle="Prochaine revue".to_string() valeur=revue genre="date" requis=true/>
                })}
                {move || (geste.get() == "lever").then(|| view! {
                    <ZoneTexte id=format!("eff-gel-motif-{id}") libelle="Motif de la levée".to_string() valeur=motif requis=true/>
                })}
                <div class="ui-dialogue__actions">
                    <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.set(false))>"Retour"</Bouton>
                    <Bouton variante=Variante::Primaire on_click=Callback::new(confirmer)>"Valider"</Bouton>
                </div>
            </Dialogue>
        </li>
    }
}

#[component]
fn LigneFait(f: EffacementFaitDto) -> impl IntoView {
    let sanction = f.sanction_id;
    let voir = RwSignal::new(false);
    let attestation = LocalResource::new(move || {
        let veut = voir.get();
        async move {
            if veut {
                session::client()
                    .discipline_attestation_effacement(sanction)
                    .await
                    .map(Some)
            } else {
                Ok(None)
            }
        }
    });
    view! {
        <li class="dis-personne">
            <p>
                {format!("Échéance du {}", date_longue(f.echeance))}" · "{libelle_motif_effacement(&f.motif)}
            </p>
            <p class="texte-attenue">{format!("Effacée le {}.", date_heure_paris(f.efface_le))}</p>
            <div class="dis-actions">
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| voir.update(|v| *v = !*v))>"Attestation d'effacement"</Bouton>
            </div>
            {move || match attestation.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement de l'attestation…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| attestation.refetch())/> }.into_any(),
                Some(Ok(None)) => ().into_any(),
                Some(Ok(Some(a))) => view! {
                    <div class="dis-dossier">
                        <p><strong>{a.libelle.clone()}</strong>{format!(" décidée le {}", date_longue(a.decision_le))}</p>
                        <p>{a.texte.clone()}</p>
                        <p class="texte-attenue">{format!("{} · {}", a.motif_libelle, date_heure_paris(a.efface_le))}</p>
                    </div>
                }.into_any(),
            }}
        </li>
    }
}

#[component]
fn GelerDossier(ecriture: Ecriture) -> impl IntoView {
    let eleve = RwSignal::new(None::<(Uuid, String)>);
    let motif = RwSignal::new(String::new());
    let reference = RwSignal::new(String::new());
    let motivation = RwSignal::new(String::new());
    let debut = RwSignal::new(String::new());
    let revue = RwSignal::new(String::new());
    let geler = move |_| match corps_gel(
        eleve.get_untracked().map(|(i, _)| i),
        &motif.get_untracked(),
        &reference.get_untracked(),
        &motivation.get_untracked(),
        &debut.get_untracked(),
        &revue.get_untracked(),
    ) {
        Ok(corps) => {
            eleve.set(None);
            motivation.set(String::new());
            ecriture.lancer(async move {
                session::client()
                    .discipline_geler_dossier(&corps)
                    .await
                    .map(|_| "Dossier gelé : l'effacement est reporté.".to_string())
            });
        }
        Err(m) => ecriture.erreur.set(Some(m)),
    };
    view! {
        <section class="ra-section" aria-labelledby="eff-geler">
            <h2 id="eff-geler" class="vs-section-titre">"Geler un dossier"</h2>
            <p class="texte-attenue">"Un recours, un contentieux ou une réquisition suspend l'effacement des sanctions de l'élève. Le gel est motivé et revu."</p>
            <RechercheEleve id="eff-g-q" libelle="Rechercher l'élève (nom, prénom ou classe)" action="Geler le dossier de" on_choisir=Callback::new(move |(i, n)| eleve.set(Some((i, n))))/>
            {move || eleve.get().map(|(_, n)| view! { <p>{format!("Élève choisi : {n}")}</p> })}
            <Selection id="eff-g-motif" libelle="Motif" valeur=motif options=a_choisir(MOTIFS_GEL) requis=true/>
            <ChampTexte id="eff-g-ref" libelle="Référence (recours, dossier de contentieux…)" valeur=reference/>
            <ZoneTexte id="eff-g-motivation" libelle="Motivation" valeur=motivation requis=true/>
            <ChampTexte id="eff-g-debut" libelle="Début (aujourd'hui par défaut)" valeur=debut genre="date"/>
            <ChampTexte id="eff-g-revue" libelle="Prochaine revue (le serveur propose une date par défaut)" valeur=revue genre="date"/>
            <div class="dis-actions">
                <Bouton variante=Variante::Primaire on_click=Callback::new(geler)>"Geler le dossier"</Bouton>
            </div>
        </section>
    }
}

#[component]
fn DemandeAuNom(ecriture: Ecriture) -> impl IntoView {
    let eleve = RwSignal::new(None::<(Uuid, String)>);
    let qualite = RwSignal::new(String::new());
    let date = RwSignal::new(String::new());
    let etablissement = RwSignal::new(String::new());
    let enregistrer = move |_| {
        if eleve.get_untracked().is_none() {
            ecriture.erreur.set(Some("Choisissez l'élève.".into()));
            return;
        }
        match corps_demande(
            eleve.get_untracked().map(|(i, _)| i),
            &qualite.get_untracked(),
            &date.get_untracked(),
            &etablissement.get_untracked(),
        ) {
            Ok(corps) => {
                eleve.set(None);
                ecriture.lancer(async move {
                    session::client()
                        .discipline_demander_effacement(&corps)
                        .await
                        .map(|d| {
                            format!(
                                "Demande enregistrée : réponse due le {}.",
                                date_longue(d.reponse_due_le)
                            )
                        })
                });
            }
            Err(m) => ecriture.erreur.set(Some(m)),
        }
    };
    view! {
        <section class="ra-section" aria-labelledby="eff-demande">
            <h2 id="eff-demande" class="vs-section-titre">"Enregistrer une demande reçue"</h2>
            <p class="texte-attenue">"Demande d'effacement reçue au changement d'établissement (courrier, guichet). Le délai de réponse de deux mois court à la date de la demande."</p>
            <RechercheEleve id="eff-d-q" libelle="Rechercher l'élève (nom, prénom ou classe)" action="Enregistrer la demande pour" on_choisir=Callback::new(move |(i, n)| eleve.set(Some((i, n))))/>
            {move || eleve.get().map(|(_, n)| view! { <p>{format!("Élève choisi : {n}")}</p> })}
            <Selection id="eff-d-qualite" libelle="Qui demande" valeur=qualite options=a_choisir(QUALITES_DEMANDEUR) requis=true/>
            <ChampTexte id="eff-d-date" libelle="Date de la demande (aujourd'hui par défaut)" valeur=date genre="date"/>
            <ChampTexte id="eff-d-etab" libelle="Nouvel établissement (facultatif)" valeur=etablissement/>
            <div class="dis-actions">
                <Bouton variante=Variante::Primaire on_click=Callback::new(enregistrer)>"Enregistrer la demande"</Bouton>
            </div>
        </section>
    }
}

#[component]
fn FinScolarite(ecriture: Ecriture) -> impl IntoView {
    let eleve = RwSignal::new(None::<(Uuid, String)>);
    let terme = RwSignal::new(String::new());
    let constater = move |_| {
        let Some((id, _)) = eleve.get_untracked() else {
            ecriture.erreur.set(Some("Choisissez l'élève.".into()));
            return;
        };
        match corps_fin_scolarite(&terme.get_untracked()) {
            Ok(corps) => {
                eleve.set(None);
                ecriture.lancer(async move {
                    session::client()
                        .discipline_fin_scolarite(id, &corps)
                        .await
                        .map(|_| {
                            "Terme de la scolarité constaté : l'effacement suivra.".to_string()
                        })
                });
            }
            Err(m) => ecriture.erreur.set(Some(m)),
        }
    };
    view! {
        <section class="ra-section" aria-labelledby="eff-fin">
            <h2 id="eff-fin" class="vs-section-titre">"Terme de la scolarité"</h2>
            <p class="texte-attenue">"À la fin de la scolarité dans le second degré, les sanctions de l'élève sont effacées."</p>
            <RechercheEleve id="eff-f-q" libelle="Rechercher l'élève (nom, prénom ou classe)" action="Constater le terme pour" on_choisir=Callback::new(move |(i, n)| eleve.set(Some((i, n))))/>
            {move || eleve.get().map(|(_, n)| view! { <p>{format!("Élève choisi : {n}")}</p> })}
            <ChampTexte id="eff-f-terme" libelle="Terme de la scolarité" valeur=terme genre="date" requis=true/>
            <div class="dis-actions">
                <Bouton variante=Variante::Primaire on_click=Callback::new(constater)>"Constater le terme"</Bouton>
            </div>
        </section>
    }
}

#[component]
fn DroitAcces() -> impl IntoView {
    let eleve = RwSignal::new(None::<(Uuid, String)>);
    view! {
        <section class="ra-section" aria-labelledby="eff-acces">
            <h2 id="eff-acces" class="vs-section-titre">"Droit d'accès, journal et archive"</h2>
            <p class="texte-attenue">"Extraction du dossier disciplinaire d'un élève (jamais les tiers), journal de ses accès, archive des textes effacés (motif tracé)."</p>
            <RechercheEleve id="eff-a-q" libelle="Rechercher l'élève (nom, prénom ou classe)" action="Ouvrir le dossier de" on_choisir=Callback::new(move |(i, n)| eleve.set(Some((i, n))))/>
            {move || eleve.get().map(|(i, n)| view! {
                <LienBouton href=lien_dossier_droits(i) variante=Variante::Secondaire>{format!("Ouvrir le dossier de {n}")}</LienBouton>
            })}
        </section>
    }
}

// ═══════════════════════════ Mes demandes (famille, élève majeur) ═══════════════════════════

#[component]
pub fn PageMesDemandesEffacement() -> impl IntoView {
    let version = RwSignal::new(0u32);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| version.update(|v| *v += 1)));
    let liste = LocalResource::new(move || {
        let _ = version.get();
        async move { session::client().discipline_mes_demandes_effacement().await }
    });
    let etablissement = RwSignal::new(String::new());
    let demander = move |_| match corps_demande(None, "", "", &etablissement.get_untracked()) {
        Ok(corps) => {
            etablissement.set(String::new());
            ecriture.lancer(async move {
                session::client()
                    .discipline_demander_effacement(&corps)
                    .await
                    .map(|d| {
                        format!(
                            "Demande enregistrée : réponse due le {}.",
                            date_longue(d.reponse_due_le)
                        )
                    })
            });
        }
        Err(m) => ecriture.erreur.set(Some(m)),
    };
    view! {
        <Title text="Mes demandes d'effacement"/>
        <EnTetePage
            surtitre="Discipline".to_string()
            titre="Mes demandes d'effacement".to_string()
            sous_titre="Au changement d'établissement, vous pouvez demander l'effacement des sanctions du dossier.".to_string()
        />
        <RetourEcriture ecriture=ecriture/>
        <section class="ra-section" aria-labelledby="dem-liste">
            <h2 id="dem-liste" class="vs-section-titre">"Demandes en cours et passées"</h2>
            {move || match liste.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement de vos demandes…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucune demande".to_string()>"Vous n'avez pas encore demandé d'effacement."</EtatVide> }.into_any(),
                Some(Ok(l)) => view! {
                    <ul class="dis-personnes">
                        {l.into_iter().map(|d| view! {
                            <li class="dis-personne">
                                <p><NomEleve eleve=d.eleve_id/>{format!(" · demandée le {}", date_longue(d.demandee_le))}</p>
                                <p class="texte-attenue">{format!("Réponse due le {}.", date_longue(d.reponse_due_le))}</p>
                                {d.decision.clone().map_or_else(
                                    || view! { <Badge libelle="En attente" ton=TonEtat::Avertissement/> }.into_any(),
                                    |x| view! { <Badge libelle=libelle_decision_demande(&x) ton=TonEtat::Ok/> }.into_any(),
                                )}
                                {d.decision_motif.clone().map(|m| view! { <p>{m}</p> })}
                                {d.sanctions_effacees.map(|n| view! { <p class="texte-attenue">{format!("{n} sanction(s) effacée(s).")}</p> })}
                            </li>
                        }).collect_view()}
                    </ul>
                }.into_any(),
            }}
        </section>
        <section class="ra-section" aria-labelledby="dem-nouvelle">
            <h2 id="dem-nouvelle" class="vs-section-titre">"Faire une demande"</h2>
            <p class="texte-attenue">"L'établissement répond sous deux mois ; sans réponse, la demande est acceptée."</p>
            <ChampTexte id="dem-etab" libelle="Nouvel établissement (facultatif)" valeur=etablissement/>
            <div class="dis-actions">
                <Bouton variante=Variante::Primaire on_click=Callback::new(demander)>"Demander l'effacement"</Bouton>
            </div>
        </section>
    }
}
