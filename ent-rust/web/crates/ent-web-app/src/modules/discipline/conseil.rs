//! Discipline, lots D5 et D6 : le conseil de discipline (socle 13).
//!
//! | Écran | Adresse |
//! |---|---|
//! | Tâches du conseil, décisions après avis, membres, planifier une séance | `/web/discipline/conseil` |
//! | Une séance (composition, convocations, ouverture, auditions, votes, décisions, procès-verbal) | `/web/discipline/conseil/seances/:id` |
//! | Recours contre une sanction | `/web/discipline/recours/:sanction` |
//!
//! Règles d'écran : le quorum, la composition, les incompatibilités, les délais de convocation, la voix
//! prépondérante et les refus sont ceux du serveur, que l'écran montre tels quels ; les votes sont des **comptes**,
//! jamais nominatifs.

use ent_types::discipline_d3::ProcedureEnCoursDto;
use ent_types::discipline_d5::{AvisDto, MembreDto, SeanceConseilDto};
use ent_web_ui::{
    Alerte, Badge, Bouton, Case, ChampTexte, Dialogue, EnTetePage, EtatVide, LienBouton, Niveau,
    Selection, Squelette, TonEtat, Variante, ZoneTexte,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::modele_d3::options;
use super::modele_d5::{
    corps_apres_avis, corps_fin_membre, corps_membre, corps_seance, libelle_etat_seance,
    libelle_formation, libelle_instance_conseil, libelle_qualite_membre, sanction_saisie,
    ton_etat_seance, FORMATIONS, INSTANCES, QUALITES_MEMBRE,
};
use super::saisie_sanction::{ChampsSanction, SignauxSanction};
use crate::composants_metier::nom_eleve::NomEleve;
use crate::composants_metier::recherche_personnel::RecherchePersonnel;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::{aujourdhui, date_heure_paris, date_longue};

pub const RACINE: &str = "/web/discipline/conseil";

pub fn lien_seance(id: Uuid) -> String {
    format!("{RACINE}/seances/{id}")
}

pub fn lien_recours(sanction: Uuid) -> String {
    format!("/web/discipline/recours/{sanction}")
}

pub(super) fn ton(code: &str) -> TonEtat {
    match ton_etat_seance(code) {
        "ok" => TonEtat::Ok,
        "info" => TonEtat::Info,
        "avertissement" => TonEtat::Avertissement,
        _ => TonEtat::Neutre,
    }
}

fn a_choisir(liste: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut o = vec![(String::new(), "Choisir…".to_string())];
    o.extend(options(liste));
    o
}

#[component]
pub fn PageConseil() -> impl IntoView {
    let version = RwSignal::new(0u32);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| version.update(|v| *v += 1)));
    view! {
        <Title text="Conseil de discipline"/>
        <EnTetePage
            surtitre="Discipline".to_string()
            titre="Conseil de discipline".to_string()
            sous_titre="Séances, membres, décisions après avis et recours à trancher.".to_string()
        />
        <RetourEcriture ecriture=ecriture/>
        <Taches version=version/>
        <DecisionsApresAvis version=version ecriture=ecriture/>
        <Membres version=version ecriture=ecriture/>
        <PlanifierSeance ecriture=ecriture/>
    }
}

// ═══════════════════════════ Tâches ═══════════════════════════

#[component]
fn Taches(version: RwSignal<u32>) -> impl IntoView {
    let taches = LocalResource::new(move || {
        let _ = version.get();
        async move { session::client().discipline_taches_conseil().await }
    });
    view! {
        <section class="ra-section" aria-labelledby="con-taches">
            <h2 id="con-taches" class="vs-section-titre">"À faire"</h2>
            {move || match taches.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des tâches du conseil…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| taches.refetch())/> }.into_any(),
                Some(Ok(t)) => {
                    let vide = t.seances_a_venir.is_empty() && t.copies_recteur_dues.is_empty() && t.recours_a_trancher.is_empty();
                    view! {
                        {vide.then(|| view! { <EtatVide titre="Rien à faire".to_string()>"Aucune séance à venir, aucune copie au recteur due, aucun recours en attente."</EtatVide> })}
                        {(!t.seances_a_venir.is_empty()).then(|| view! {
                            <h3>"Séances à venir"</h3>
                            <ul class="dis-personnes">{t.seances_a_venir.iter().map(|s| view! { <LigneSeance s=s.clone()/> }).collect_view()}</ul>
                        })}
                        {(!t.copies_recteur_dues.is_empty()).then(|| view! {
                            <h3>"Copies du procès-verbal à envoyer au recteur"</h3>
                            <ul class="dis-personnes">{t.copies_recteur_dues.iter().map(|s| view! { <LigneSeance s=s.clone()/> }).collect_view()}</ul>
                        })}
                        {(!t.recours_a_trancher.is_empty()).then(|| view! {
                            <h3>"Recours à trancher"</h3>
                            <ul class="dis-personnes">
                                {t.recours_a_trancher.iter().map(|r| view! {
                                    <li class="dis-personne">
                                        <p><strong><NomEleve eleve=r.eleve_id/></strong>" · "{super::modele_d5::libelle_nature_recours(&r.nature)}</p>
                                        {r.decision_due_le.map(|d| view! { <p class="texte-attenue">{format!("Décision due le {}", date_longue(d))}</p> })}
                                        <LienBouton href=lien_recours(r.sanction_id) variante=Variante::Secondaire>"Ouvrir le recours"</LienBouton>
                                    </li>
                                }).collect_view()}
                            </ul>
                        })}
                    }.into_any()
                }
            }}
        </section>
    }
}

#[component]
fn LigneSeance(s: SeanceConseilDto) -> impl IntoView {
    view! {
        <li class="dis-personne">
            <p>
                <strong>{s.numero.clone()}</strong>" "
                <Badge libelle=libelle_etat_seance(&s.etat) ton=ton(&s.etat)/>
                " · "{libelle_instance_conseil(&s.instance)}" · "{libelle_formation(&s.formation)}
            </p>
            <p class="texte-attenue">{format!("{} · {}", date_heure_paris(s.debut), s.lieu)}</p>
            <LienBouton href=lien_seance(s.id) variante=Variante::Secondaire>"Ouvrir la séance"</LienBouton>
        </li>
    }
}

// ═══════════════════════════ Décisions après avis (privé) ═══════════════════════════

#[component]
fn DecisionsApresAvis(version: RwSignal<u32>, ecriture: Ecriture) -> impl IntoView {
    let liste = LocalResource::new(move || {
        let _ = version.get();
        async move { session::client().discipline_decisions_apres_avis().await }
    });
    view! {
        {move || match liste.get() {
            Some(Ok(l)) if !l.is_empty() => view! {
                <section class="ra-section" aria-labelledby="con-avis">
                    <h2 id="con-avis" class="vs-section-titre">"Décisions du chef après avis du conseil"</h2>
                    <p class="texte-attenue">"Le conseil a rendu son avis ; la décision appartient au chef d'établissement."</p>
                    <ul class="dis-personnes">
                        {l.into_iter().map(|a| view! { <LigneAvis a=a ecriture=ecriture/> }).collect_view()}
                    </ul>
                </section>
            }.into_any(),
            _ => ().into_any(),
        }}
    }
}

#[component]
fn LigneAvis(a: AvisDto, ecriture: Ecriture) -> impl IntoView {
    let procedure = a.procedure_id;
    let ouvert = RwSignal::new(false);
    let sanction = SignauxSanction::nouveau();
    let sans = RwSignal::new(String::new());
    let ecart = RwSignal::new(String::new());
    let main_propre = RwSignal::new(false);
    let confirmer = move |_| {
        let corps = sanction_saisie(&sanction.lire()).and_then(|s| {
            corps_apres_avis(
                s,
                &sans.get_untracked(),
                &ecart.get_untracked(),
                main_propre.get_untracked(),
            )
        });
        match corps {
            Ok(corps) => {
                ouvert.set(false);
                ecriture.lancer(async move {
                    session::client()
                        .discipline_decider_apres_avis(procedure, &corps)
                        .await
                        .map(|r| {
                            if r.ecart_avis {
                                "Décision enregistrée (elle s'écarte de l'avis).".to_string()
                            } else {
                                "Décision enregistrée.".to_string()
                            }
                        })
                });
            }
            Err(m) => ecriture.erreur.set(Some(m)),
        }
    };
    let resume_vote = a.vote.as_ref().map(|v| {
        format!(
            "Avis : {} ({})",
            super::modele_d3::CATEGORIES_SANCTION
                .iter()
                .find(|(c, _)| *c == v.categorie)
                .map_or_else(|| v.categorie.clone(), |(_, l)| (*l).to_string()),
            super::modele_d5::resume_vote(v.pour, v.contre, v.blancs_nuls)
        )
    });
    view! {
        <li class="dis-personne">
            <p>{format!("Séance {} · avis rendu le {}", a.seance_numero, date_longue(a.rendu_le))}</p>
            {resume_vote.map(|r| view! { <p>{r}</p> })}
            {a.motif_sans_sanction.clone().map(|m| view! { <p>{format!("Avis sans sanction : {m}")}</p> })}
            <div class="dis-actions">
                <Bouton variante=Variante::Primaire on_click=Callback::new(move |_| ouvert.set(true))>"Décider"</Bouton>
                <LienBouton href=format!("/web/discipline/procedures/{procedure}") variante=Variante::Secondaire>"Dossier de la procédure"</LienBouton>
            </div>
            <Dialogue ouvert=ouvert titre="Décision après avis".to_string() id=format!("con-apres-avis-{procedure}")>
                <Alerte niveau=Niveau::Info titre="Le chef peut s'écarter de l'avis, en motivant l'écart. Le serveur vérifie la cohérence de la sanction.".to_string()/>
                <ChampsSanction s=sanction prefixe=format!("con-aa-{procedure}") facultative=true/>
                <ZoneTexte id=format!("con-aa-sans-{procedure}") libelle="Motif de l'absence de sanction".to_string() valeur=sans/>
                <ZoneTexte id=format!("con-aa-ecart-{procedure}") libelle="Motif de l'écart avec l'avis (si la décision s'en écarte)".to_string() valeur=ecart/>
                <Case id=format!("con-aa-main-{procedure}") libelle="Décision remise en main propre".to_string() coche=main_propre/>
                <div class="ui-dialogue__actions">
                    <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.set(false))>"Retour"</Bouton>
                    <Bouton variante=Variante::Danger on_click=Callback::new(confirmer)>"Enregistrer la décision"</Bouton>
                </div>
            </Dialogue>
        </li>
    }
}

// ═══════════════════════════ Membres ═══════════════════════════

#[component]
fn Membres(version: RwSignal<u32>, ecriture: Ecriture) -> impl IntoView {
    let liste = LocalResource::new(move || {
        let _ = version.get();
        async move { session::client().discipline_membres_conseil(None).await }
    });
    let choisi = RwSignal::new(None::<(Uuid, String)>);
    let qualite = RwSignal::new(String::new());
    let debut = RwSignal::new(String::new());
    let fin = RwSignal::new(String::new());
    let ajouter = move |_| {
        let user = choisi.get_untracked().map(|(u, _)| u);
        match corps_membre(
            user,
            &qualite.get_untracked(),
            "",
            &debut.get_untracked(),
            &fin.get_untracked(),
        ) {
            Ok(corps) => {
                choisi.set(None);
                ecriture.lancer(async move {
                    session::client()
                        .discipline_ajouter_membre(&corps)
                        .await
                        .map(|_| "Membre ajouté.".to_string())
                });
            }
            Err(m) => ecriture.erreur.set(Some(m)),
        }
    };
    view! {
        <section class="ra-section" aria-labelledby="con-membres">
            <h2 id="con-membres" class="vs-section-titre">"Membres du conseil"</h2>
            <p class="texte-attenue">"Le vivier dans lequel chaque séance compose sa formation."</p>
            {move || match liste.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des membres…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucun membre enregistré."</p> }.into_any(),
                Some(Ok(l)) => view! {
                    <ul class="dis-personnes">
                        {l.into_iter().map(|m| view! { <LigneMembre m=m ecriture=ecriture/> }).collect_view()}
                    </ul>
                }.into_any(),
            }}
            <h3>"Ajouter un membre"</h3>
            <RecherchePersonnel
                id="con-m-recherche"
                libelle="Rechercher dans l'annuaire du personnel"
                action="Choisir"
                on_choisir=Callback::new(move |(u, n)| choisi.set(Some((u, n))))
            />
            {move || choisi.get().map(|(_, n)| view! { <p>{format!("Personne choisie : {n}")}</p> })}
            <Selection id="con-m-qualite" libelle="Qualité" valeur=qualite options=a_choisir(QUALITES_MEMBRE) requis=true/>
            <ChampTexte id="con-m-debut" libelle="Début du mandat (facultatif)" valeur=debut genre="date"/>
            <ChampTexte id="con-m-fin" libelle="Fin du mandat (facultatif)" valeur=fin genre="date"/>
            <div class="dis-actions">
                <Bouton variante=Variante::Primaire on_click=Callback::new(ajouter)>"Ajouter le membre"</Bouton>
            </div>
        </section>
    }
}

#[component]
fn LigneMembre(m: MembreDto, ecriture: Ecriture) -> impl IntoView {
    let id = m.id;
    let ouvert = RwSignal::new(false);
    let fin = RwSignal::new(String::new());
    let motif = RwSignal::new(String::new());
    Effect::new(move |_| {
        if fin.get_untracked().is_empty() {
            fin.set(aujourdhui().format("%Y-%m-%d").to_string());
        }
    });
    let confirmer = move |_| match corps_fin_membre(&fin.get_untracked(), &motif.get_untracked()) {
        Ok(corps) => {
            ouvert.set(false);
            ecriture.lancer(async move {
                session::client()
                    .discipline_terminer_membre(id, &corps)
                    .await
                    .map(|_| "Mandat terminé.".to_string())
            });
        }
        Err(msg) => ecriture.erreur.set(Some(msg)),
    };
    let en_cours = m.fin.is_none();
    view! {
        <li class="dis-personne">
            <p>
                <strong>{m.nom.clone().unwrap_or_else(|| "Membre".to_string())}</strong>" · "
                {libelle_qualite_membre(&m.qualite)}
                {(!m.titulaire).then(|| view! { " "<Badge libelle="Suppléant" ton=TonEtat::Neutre/> })}
            </p>
            <p class="texte-attenue">
                {match m.fin {
                    Some(f) => format!("Du {} au {}", date_longue(m.debut), date_longue(f)),
                    None => format!("Depuis le {}", date_longue(m.debut)),
                }}
            </p>
            {en_cours.then(|| view! {
                <div class="dis-actions">
                    <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.set(true))>"Mettre fin au mandat"</Bouton>
                </div>
                <Dialogue ouvert=ouvert titre="Mettre fin au mandat".to_string() id=format!("con-fin-{id}")>
                    <ChampTexte id=format!("con-fin-date-{id}") libelle="Dernier jour".to_string() valeur=fin genre="date" requis=true/>
                    <ZoneTexte id=format!("con-fin-motif-{id}") libelle="Motif".to_string() valeur=motif requis=true/>
                    <div class="ui-dialogue__actions">
                        <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.set(false))>"Retour"</Bouton>
                        <Bouton variante=Variante::Primaire on_click=Callback::new(confirmer)>"Terminer le mandat"</Bouton>
                    </div>
                </Dialogue>
            })}
        </li>
    }
}

// ═══════════════════════════ Planifier une séance ═══════════════════════════

#[component]
fn PlanifierSeance(ecriture: Ecriture) -> impl IntoView {
    let procedures =
        LocalResource::new(|| async { session::client().discipline_procedures_en_cours().await });
    view! {
        <section class="ra-section" aria-labelledby="con-planifier">
            <h2 id="con-planifier" class="vs-section-titre">"Planifier une séance"</h2>
            <p class="texte-attenue">"Le serveur vérifie que les procédures sont prêtes pour le conseil et motive tout refus."</p>
            {move || match procedures.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des procédures…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| procedures.refetch())/> }.into_any(),
                Some(Ok(l)) => view! { <FormulaireSeance procedures=l ecriture=ecriture/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn FormulaireSeance(procedures: Vec<ProcedureEnCoursDto>, ecriture: Ecriture) -> impl IntoView {
    let instance = RwSignal::new("conseil".to_string());
    let formation = RwSignal::new(String::new());
    let jour = RwSignal::new(String::new());
    let heure = RwSignal::new("17:30".to_string());
    let lieu = RwSignal::new(String::new());
    let deloc = RwSignal::new(String::new());
    let cases: Vec<(Uuid, String, Uuid, RwSignal<bool>)> = procedures
        .iter()
        .map(|p| (p.id, p.numero.clone(), p.eleve_id, RwSignal::new(false)))
        .collect();
    let lues = cases.clone();
    let planifier = move |_| {
        let choisies: Vec<Uuid> = lues
            .iter()
            .filter(|(_, _, _, c)| c.get_untracked())
            .map(|(id, _, _, _)| *id)
            .collect();
        match corps_seance(
            &instance.get_untracked(),
            &formation.get_untracked(),
            &jour.get_untracked(),
            &heure.get_untracked(),
            &lieu.get_untracked(),
            &deloc.get_untracked(),
            choisies,
        ) {
            Ok(corps) => ecriture.lancer(async move {
                session::client()
                    .discipline_planifier_seance_conseil(&corps)
                    .await
                    .map(|s| format!("Séance {} planifiée.", s.numero))
            }),
            Err(m) => ecriture.erreur.set(Some(m)),
        }
    };
    view! {
        <Selection id="con-s-instance" libelle="Instance" valeur=instance options=options(INSTANCES) requis=true/>
        <Selection id="con-s-formation" libelle="Formation" valeur=formation options=a_choisir(FORMATIONS) requis=true/>
        <ChampTexte id="con-s-jour" libelle="Jour" valeur=jour genre="date" requis=true/>
        <ChampTexte id="con-s-heure" libelle="Heure (Paris)" valeur=heure genre="time" requis=true/>
        <ChampTexte id="con-s-lieu" libelle="Lieu" valeur=lieu requis=true/>
        <ChampTexte id="con-s-deloc" libelle="Motif de délocalisation (si la séance a lieu hors de l'établissement)" valeur=deloc/>
        <h3>"Procédures examinées"</h3>
        {if cases.is_empty() {
            view! { <p class="texte-attenue">"Aucune procédure en cours."</p> }.into_any()
        } else {
            view! {
                <ul class="dis-personnes">
                    {cases.into_iter().map(|(id, numero, eleve, coche)| view! {
                        <li class="dis-personne">
                            <Case id=format!("con-s-p-{id}") libelle=numero coche=coche/>
                            " "<NomEleve eleve=eleve/>
                        </li>
                    }).collect_view()}
                </ul>
            }.into_any()
        }}
        <div class="dis-actions">
            <Bouton variante=Variante::Primaire on_click=Callback::new(planifier)>"Planifier la séance"</Bouton>
        </div>
    }
}
