//! Discipline, lots D5 et D6 : une séance du conseil (composition, convocations, ouverture et quorum, report,
//! auditions, votes, décisions ou avis, clôture, procès-verbal, copie au recteur). Voir `conseil.rs`.

use ent_types::discipline_d5::{InscriptionConseilDto, MembreDto, SeanceDetailDto, SiegeDto};
use ent_web_ui::{
    Alerte, Badge, Bouton, Case, ChampTexte, Dialogue, EnTetePage, LienBouton, Niveau, Selection,
    Squelette, TonEtat, Variante, ZoneTexte,
};
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_params_map;
use uuid::Uuid;

use super::conseil::{ton, RACINE};
use super::modele_d3::{options, CATEGORIES_SANCTION};
use super::modele_d5::{
    corps_audition, corps_avis, corps_composition, corps_convocation, corps_decision_conseil,
    corps_motif, corps_ouverture, corps_report, corps_vote, libelle_deport, libelle_etat_seance,
    libelle_formation, libelle_instance_conseil, libelle_qualite_audition, libelle_qualite_membre,
    resume_vote, sanction_saisie, seance_modifiable, MODES_CONVOCATION, MOTIFS_DEPORT,
    MOTIFS_REPORT, QUALITES_AUDITION,
};
use super::saisie_sanction::{ChampsSanction, SignauxSanction};
use crate::composants_metier::nom_eleve::NomEleve;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::{date_heure_paris, date_longue};

type LigneSiegeSaisie = (
    MembreDto,
    RwSignal<bool>,
    RwSignal<String>,
    RwSignal<String>,
);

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
pub fn PageSeanceConseil() -> impl IntoView {
    let params = use_params_map();
    let id = Memo::new(move |_| {
        params
            .with(|p| p.get("id"))
            .and_then(|i| i.parse::<Uuid>().ok())
    });
    view! {
        <Title text="Séance du conseil de discipline"/>
        <EnTetePage
            surtitre="Discipline".to_string()
            titre="Séance du conseil".to_string()
            sous_titre="Composition, convocations, quorum, auditions, votes, décisions et procès-verbal.".to_string()
        />
        <nav class="fil-ariane" aria-label="Fil d'Ariane">
            <a href=RACINE>"Conseil de discipline"</a>
            <span aria-hidden="true">" › "</span>
            <span>"Séance"</span>
        </nav>
        {move || match id.get() {
            None => view! { <Alerte niveau=Niveau::Erreur titre="Séance introuvable".to_string()>"Le lien ne désigne pas une séance."</Alerte> }.into_any(),
            Some(i) => view! { <Seance id=i/> }.into_any(),
        }}
    }
}

#[component]
fn Seance(id: Uuid) -> impl IntoView {
    let version = RwSignal::new(0u32);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| version.update(|v| *v += 1)));
    let donnees = LocalResource::new(move || {
        let _ = version.get();
        async move {
            let detail = session::client().discipline_seance_conseil(id).await?;
            let membres = session::client().discipline_membres_conseil(None).await?;
            Ok::<_, ent_web_api::ApiError>((detail, membres))
        }
    });
    view! {
        <RetourEcriture ecriture=ecriture/>
        {move || match donnees.get() {
            None => view! { <Squelette lignes=8 libelle="Chargement de la séance…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| donnees.refetch())/> }.into_any(),
            Some(Ok((d, m))) => view! { <ContenuSeance id=id d=d membres=m ecriture=ecriture/> }.into_any(),
        }}
    }
}

#[component]
fn ContenuSeance(
    id: Uuid,
    d: SeanceDetailDto,
    membres: Vec<MembreDto>,
    ecriture: Ecriture,
) -> impl IntoView {
    let s = d.seance.clone();
    let etat = s.etat.clone();
    let modifiable = seance_modifiable(&etat);
    let planifiee = etat == "planifiee";
    let ouverte = etat == "ouverte";
    let tenue = etat == "tenue";
    let consultatif = d.consultatif;
    let sieges = d.sieges.clone();
    let inscriptions = d.procedures.clone();
    let pv_signe = s.pv_president_le.is_some() && s.pv_secretaire_le.is_some();
    let cloturer = move |_| {
        ecriture.lancer(async move {
            session::client()
                .discipline_clore_seance_conseil(id)
                .await
                .map(|_| "Séance close.".to_string())
        });
    };
    let signer = move |_| {
        ecriture.lancer(async move {
            session::client()
                .discipline_signer_pv(id)
                .await
                .map(|_| "Procès-verbal signé.".to_string())
        });
    };
    let copie = move |_| {
        ecriture.lancer(async move {
            session::client()
                .discipline_copie_recteur(id)
                .await
                .map(|_| "Copie au recteur enregistrée.".to_string())
        });
    };
    view! {
        <section class="ra-section" aria-labelledby="seance-entete">
            <h2 id="seance-entete" class="vs-section-titre">{format!("Séance {}", s.numero)}</h2>
            <p>
                <Badge libelle=libelle_etat_seance(&s.etat) ton=ton(&s.etat)/>
                " "{libelle_instance_conseil(&s.instance)}" · "{libelle_formation(&s.formation)}
                {s.seconde_reunion.then(|| view! { " "<Badge libelle="Seconde réunion" ton=TonEtat::Info/> })}
                {consultatif.then(|| view! { " "<Badge libelle="Consultatif : avis" ton=TonEtat::Neutre/> })}
            </p>
            <p>{format!("{} · {}", date_heure_paris(s.debut), s.lieu)}</p>
            {s.delocalisation_motif.clone().map(|m| view! { <p class="texte-attenue">{format!("Séance délocalisée : {m}")}</p> })}
            {s.etat_motif.clone().map(|m| view! { <p class="texte-attenue">{format!("Motif : {m}")}</p> })}
            {s.urgence_motif.clone().map(|m| view! { <p class="texte-attenue">{format!("Délai réduit pour urgence : {m}")}</p> })}
            <p class="texte-attenue">{format!("Quorum : {} membres présents.", d.quorum)}</p>
            {s.presents.map(|p| view! {
                <p>{format!("{p} présent(s) · quorum {}", if s.quorum_atteint == Some(true) { "atteint" } else { "non atteint" })}</p>
            })}
        </section>
        <Procedures inscriptions=inscriptions.clone()/>
        {modifiable.then(|| view! { <Composition id=id d=d.clone() membres=membres ecriture=ecriture/> })}
        {(!d.sieges.is_empty() || !d.sieges_vacants.is_empty()).then(|| view! { <Sieges d=d.clone()/> })}
        {modifiable.then(|| view! { <Convocations id=id d=d.clone() ecriture=ecriture/> })}
        {planifiee.then(|| view! { <Ouverture id=id sieges=sieges.clone() ecriture=ecriture/> })}
        {modifiable.then(|| view! { <Annulation id=id ecriture=ecriture/> })}
        {ouverte.then(|| view! {
            {inscriptions.iter().map(|i| view! {
                <PanneauProcedure id=id i=i.clone() d=d.clone() ecriture=ecriture/>
            }).collect_view()}
            <section class="ra-section" aria-labelledby="seance-cloture">
                <h2 id="seance-cloture" class="vs-section-titre">"Clôturer la séance"</h2>
                <p class="texte-attenue">"Le serveur vérifie que chaque procédure a une issue et rédige le procès-verbal."</p>
                <div class="dis-actions">
                    <Bouton variante=Variante::Primaire on_click=Callback::new(cloturer)>"Clore la séance"</Bouton>
                </div>
            </section>
        })}
        {tenue.then(|| view! {
            <section class="ra-section" aria-labelledby="seance-pv">
                <h2 id="seance-pv" class="vs-section-titre">"Procès-verbal"</h2>
                {s.pv_texte.clone().map(|t| view! { <pre class="dis-pv">{t}</pre> })}
                <p class="texte-attenue">
                    {s.pv_president_le.map(|d| format!("Signé par le président le {}. ", date_heure_paris(d)))}
                    {s.pv_secretaire_le.map(|d| format!("Signé par le secrétaire le {}.", date_heure_paris(d)))}
                </p>
                {(!pv_signe).then(|| view! {
                    <div class="dis-actions">
                        <Bouton variante=Variante::Primaire on_click=Callback::new(signer)>"Signer le procès-verbal"</Bouton>
                    </div>
                })}
                {s.copie_recteur_due_le.map(|d| view! {
                    <p>
                        {format!("Copie au recteur due le {}.", date_longue(d))}
                        {s.copie_recteur_le.map(|e| format!(" Envoyée le {}.", date_heure_paris(e)))}
                    </p>
                })}
                {(s.copie_recteur_due_le.is_some() && s.copie_recteur_le.is_none()).then(|| view! {
                    <div class="dis-actions">
                        <Bouton variante=Variante::Secondaire on_click=Callback::new(copie)>"Enregistrer l'envoi au recteur"</Bouton>
                    </div>
                })}
            </section>
        })}
    }
}

#[component]
fn Procedures(inscriptions: Vec<InscriptionConseilDto>) -> impl IntoView {
    view! {
        <section class="ra-section" aria-labelledby="seance-procs">
            <h2 id="seance-procs" class="vs-section-titre">"Procédures examinées"</h2>
            <ul class="dis-personnes">
                {inscriptions.into_iter().map(|i| view! {
                    <li class="dis-personne">
                        <p>
                            {format!("{}. ", i.ordre)}<strong><NomEleve eleve=i.eleve_id/></strong>" · "{i.numero.clone()}
                            {i.issue.clone().map(|x| view! { " "<Badge libelle=x ton=TonEtat::Ok/> })}
                        </p>
                        <LienBouton href=format!("/web/discipline/procedures/{}", i.procedure_id) variante=Variante::Secondaire>"Dossier de la procédure"</LienBouton>
                    </li>
                }).collect_view()}
            </ul>
        </section>
    }
}

// ═══════════════════════════ Composition ═══════════════════════════

#[component]
fn Composition(
    id: Uuid,
    d: SeanceDetailDto,
    membres: Vec<MembreDto>,
    ecriture: Ecriture,
) -> impl IntoView {
    let actifs: Vec<MembreDto> = membres.into_iter().filter(|m| m.fin.is_none()).collect();
    let lignes: Vec<LigneSiegeSaisie> = actifs
        .into_iter()
        .map(|m| {
            let deja = d.sieges.iter().find(|s| s.membre_id == m.id);
            (
                m.clone(),
                RwSignal::new(deja.is_some()),
                RwSignal::new(
                    deja.and_then(|s| s.deport_motif.clone())
                        .unwrap_or_default(),
                ),
                RwSignal::new(
                    deja.and_then(|s| s.deport_detail.clone())
                        .unwrap_or_default(),
                ),
            )
        })
        .collect();
    let lues = lignes.clone();
    let enregistrer = move |_| {
        let sieges = lues
            .iter()
            .filter(|(_, c, _, _)| c.get_untracked())
            .map(|(m, _, dep, det)| (m.id, dep.get_untracked(), det.get_untracked()))
            .collect();
        match corps_composition(sieges) {
            Ok(corps) => ecriture.lancer(async move {
                session::client()
                    .discipline_composition_conseil(id, &corps)
                    .await
                    .map(|_| "Composition enregistrée.".to_string())
            }),
            Err(m) => ecriture.erreur.set(Some(m)),
        }
    };
    view! {
        <section class="ra-section" aria-labelledby="seance-compo">
            <h2 id="seance-compo" class="vs-section-titre">"Composition"</h2>
            <p class="texte-attenue">"Cochez les membres appelés à siéger. Un déport (lien avec l'élève, parent concerné…) écarte le membre ; le serveur propose lui-même les incompatibilités qu'il détecte."</p>
            {if lignes.is_empty() {
                view! { <EtatVideMembres/> }.into_any()
            } else {
                view! {
                    <ul class="dis-personnes">
                        {lignes.into_iter().map(|(m, coche, dep, det)| {
                            let mid = m.id;
                            view! {
                                <li class="dis-personne">
                                    <Case id=format!("seance-m-{mid}") libelle=format!("{} · {}", m.nom.clone().unwrap_or_else(|| "Membre".to_string()), libelle_qualite_membre(&m.qualite)) coche=coche/>
                                    <Selection id=format!("seance-dep-{mid}") libelle="Déport".to_string() valeur=dep options=deports()/>
                                    <ChampTexte id=format!("seance-dep-d-{mid}") libelle="Précision du déport".to_string() valeur=det/>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any()
            }}
            <div class="dis-actions">
                <Bouton variante=Variante::Primaire on_click=Callback::new(enregistrer)>"Enregistrer la composition"</Bouton>
            </div>
        </section>
    }
}

fn deports() -> Vec<(String, String)> {
    let mut o = vec![(String::new(), "Aucun déport".to_string())];
    o.extend(options(MOTIFS_DEPORT));
    o
}

#[component]
fn EtatVideMembres() -> impl IntoView {
    view! {
        <p class="texte-attenue">
            "Aucun membre actif : ajoutez-les d'abord dans "<a href=RACINE>"la page du conseil"</a>"."
        </p>
    }
}

#[component]
fn Sieges(d: SeanceDetailDto) -> impl IntoView {
    view! {
        <section class="ra-section" aria-labelledby="seance-sieges">
            <h2 id="seance-sieges" class="vs-section-titre">"Sièges"</h2>
            {(!d.composition_complete).then(|| view! {
                <Alerte niveau=Niveau::Avertissement titre="Composition incomplète".to_string()>
                    "Des sièges restent à pourvoir avant l'ouverture."
                </Alerte>
            })}
            <ul class="dis-personnes">
                {d.sieges.iter().map(|s| view! { <LigneSiege s=s.clone()/> }).collect_view()}
            </ul>
            {(!d.sieges_vacants.is_empty()).then(|| view! {
                <h3>"Sièges à pourvoir"</h3>
                <ul class="dis-personnes">
                    {d.sieges_vacants.iter().map(|v| view! {
                        <li class="dis-personne">{format!("{} : {} sur {}", libelle_qualite_membre(&v.qualite), v.pourvus, v.attendus)}</li>
                    }).collect_view()}
                </ul>
            })}
        </section>
    }
}

#[component]
fn LigneSiege(s: SiegeDto) -> impl IntoView {
    view! {
        <li class="dis-personne">
            <p>
                <strong>{s.nom.clone().unwrap_or_else(|| "Membre".to_string())}</strong>" · "{libelle_qualite_membre(&s.qualite)}
                {s.deport_motif.clone().map(|m| view! { " "<Badge libelle=format!("Déport : {}", libelle_deport(&m)) ton=TonEtat::Avertissement/> })}
                {s.deport_propose.then(|| view! { " "<Badge libelle="Déport proposé par le serveur" ton=TonEtat::Info/> })}
                {s.present.map(|p| view! { " "<Badge libelle=if p { "Présent" } else { "Absent" } ton=TonEtat::Neutre/> })}
            </p>
            {s.deport_detail.clone().map(|t| view! { <p class="texte-attenue">{t}</p> })}
        </li>
    }
}

// ═══════════════════════════ Convocations ═══════════════════════════

#[component]
fn Convocations(id: Uuid, d: SeanceDetailDto, ecriture: Ecriture) -> impl IntoView {
    let manquantes = d.convocations_a_temps_manquantes.clone();
    view! {
        <section class="ra-section" aria-labelledby="seance-convoc">
            <h2 id="seance-convoc" class="vs-section-titre">"Convocations"</h2>
            <p class="texte-attenue">{format!("{} convocation(s) émise(s).", d.convocations.len())}</p>
            {(!manquantes.is_empty()).then(|| view! {
                <Alerte niveau=Niveau::Avertissement titre="Convocations à temps manquantes".to_string()>
                    {format!("{} procédure(s) n'ont pas encore de convocation dans le délai.", manquantes.len())}
                </Alerte>
            })}
            <ul class="dis-personnes">
                {d.procedures.iter().map(|i| view! { <LigneConvocation id=id i=i.clone() ecriture=ecriture/> }).collect_view()}
            </ul>
        </section>
    }
}

#[component]
fn LigneConvocation(id: Uuid, i: InscriptionConseilDto, ecriture: Ecriture) -> impl IntoView {
    let procedure = i.procedure_id;
    let parties = RwSignal::new(String::new());
    let membres = RwSignal::new(String::new());
    let convoquer = move |_| match corps_convocation(
        Some(procedure),
        &parties.get_untracked(),
        &membres.get_untracked(),
    ) {
        Ok(corps) => ecriture.lancer(async move {
            session::client()
                .discipline_convoquer_conseil(id, &corps)
                .await
                .map(|_| "Convocations émises.".to_string())
        }),
        Err(m) => ecriture.erreur.set(Some(m)),
    };
    view! {
        <li class="dis-personne">
            <p><strong><NomEleve eleve=i.eleve_id/></strong>" · "{i.numero.clone()}</p>
            <Selection id=format!("seance-cv-p-{procedure}") libelle="Mode pour l'élève et sa famille".to_string() valeur=parties options=a_choisir(MODES_CONVOCATION) requis=true/>
            <Selection id=format!("seance-cv-m-{procedure}") libelle="Mode pour les membres".to_string() valeur=membres options=a_choisir(MODES_CONVOCATION) requis=true/>
            <div class="dis-actions">
                <Bouton variante=Variante::Secondaire on_click=Callback::new(convoquer)>"Émettre les convocations"</Bouton>
            </div>
        </li>
    }
}

// ═══════════════════════════ Ouverture, report, annulation ═══════════════════════════

#[component]
fn Ouverture(id: Uuid, sieges: Vec<SiegeDto>, ecriture: Ecriture) -> impl IntoView {
    let siegeant: Vec<SiegeDto> = sieges
        .into_iter()
        .filter(|s| s.deport_motif.is_none())
        .collect();
    let secretaire = RwSignal::new(String::new());
    let cases: Vec<(Uuid, RwSignal<bool>)> = siegeant
        .iter()
        .map(|s| (s.id, RwSignal::new(true)))
        .collect();
    let choix_secretaire: Vec<(String, String)> =
        std::iter::once((String::new(), "Choisir…".to_string()))
            .chain(siegeant.iter().map(|s| {
                (
                    s.user_id.to_string(),
                    s.nom.clone().unwrap_or_else(|| "Membre".to_string()),
                )
            }))
            .collect();
    let lues = cases.clone();
    let lues_report = cases.clone();
    let ouvrir = move |_| {
        let presents: Vec<Uuid> = lues
            .iter()
            .filter(|(_, c)| c.get_untracked())
            .map(|(s, _)| *s)
            .collect();
        let sec = secretaire.get_untracked().parse::<Uuid>().ok();
        match corps_ouverture(sec, presents) {
            Ok(corps) => ecriture.lancer(async move {
                session::client()
                    .discipline_ouvrir_seance(id, &corps)
                    .await
                    .map(|s| {
                        if s.quorum_atteint == Some(true) {
                            "Séance ouverte : le quorum est atteint.".to_string()
                        } else {
                            "Séance enregistrée : le quorum n'est pas atteint, un report est à prévoir.".to_string()
                        }
                    })
            }),
            Err(m) => ecriture.erreur.set(Some(m)),
        }
    };
    let ouvert_report = RwSignal::new(false);
    let motif = RwSignal::new(String::new());
    let detail = RwSignal::new(String::new());
    let jour = RwSignal::new(String::new());
    let heure = RwSignal::new("17:30".to_string());
    let lieu = RwSignal::new(String::new());
    let urgence = RwSignal::new(String::new());
    let reporter = move |_| {
        let presents: Vec<Uuid> = lues_report
            .iter()
            .filter(|(_, c)| c.get_untracked())
            .map(|(s, _)| *s)
            .collect();
        match corps_report(
            &motif.get_untracked(),
            &detail.get_untracked(),
            &jour.get_untracked(),
            &heure.get_untracked(),
            &lieu.get_untracked(),
            &urgence.get_untracked(),
            presents,
        ) {
            Ok(corps) => {
                ouvert_report.set(false);
                ecriture.lancer(async move {
                    session::client()
                        .discipline_reporter_seance(id, &corps)
                        .await
                        .map(|s| format!("Séance reportée : nouvelle séance {}.", s.numero))
                });
            }
            Err(m) => ecriture.erreur.set(Some(m)),
        }
    };
    view! {
        <section class="ra-section" aria-labelledby="seance-ouv">
            <h2 id="seance-ouv" class="vs-section-titre">"Ouverture de la séance"</h2>
            <p class="texte-attenue">"Le serveur compte les présents et dit si le quorum est atteint. À défaut, la séance est reportée : la seconde réunion délibère sans quorum."</p>
            <h3>"Membres présents"</h3>
            <ul class="dis-personnes">
                {siegeant.iter().zip(cases.iter()).map(|(s, (sid, coche))| view! {
                    <li class="dis-personne">
                        <Case id=format!("seance-pres-{sid}") libelle=format!("{} · {}", s.nom.clone().unwrap_or_else(|| "Membre".to_string()), libelle_qualite_membre(&s.qualite)) coche=*coche/>
                    </li>
                }).collect_view()}
            </ul>
            <Selection id="seance-secretaire" libelle="Secrétaire de séance (parmi les présents)" valeur=secretaire options=choix_secretaire requis=true/>
            <div class="dis-actions">
                <Bouton variante=Variante::Primaire on_click=Callback::new(ouvrir)>"Ouvrir la séance"</Bouton>
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert_report.set(true))>"Reporter la séance"</Bouton>
            </div>
            <Dialogue ouvert=ouvert_report titre="Reporter la séance".to_string() id="seance-report">
                <Selection id="seance-r-motif" libelle="Motif".to_string() valeur=motif options=a_choisir(MOTIFS_REPORT) requis=true/>
                <ZoneTexte id="seance-r-detail" libelle="Précisions".to_string() valeur=detail requis=true/>
                <ChampTexte id="seance-r-jour" libelle="Nouveau jour".to_string() valeur=jour genre="date" requis=true/>
                <ChampTexte id="seance-r-heure" libelle="Heure (Paris)".to_string() valeur=heure genre="time" requis=true/>
                <ChampTexte id="seance-r-lieu" libelle="Lieu (si différent)".to_string() valeur=lieu/>
                <ChampTexte id="seance-r-urgence" libelle="Motif d'urgence (si le délai de convocation est réduit)".to_string() valeur=urgence/>
                <div class="ui-dialogue__actions">
                    <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert_report.set(false))>"Retour"</Bouton>
                    <Bouton variante=Variante::Primaire on_click=Callback::new(reporter)>"Reporter"</Bouton>
                </div>
            </Dialogue>
        </section>
    }
}

#[component]
fn Annulation(id: Uuid, ecriture: Ecriture) -> impl IntoView {
    let ouvert = RwSignal::new(false);
    let motif = RwSignal::new(String::new());
    let confirmer = move |_| match corps_motif(&motif.get_untracked()) {
        Ok(corps) => {
            ouvert.set(false);
            ecriture.lancer(async move {
                session::client()
                    .discipline_annuler_seance_conseil(id, &corps)
                    .await
                    .map(|_| "Séance annulée.".to_string())
            });
        }
        Err(m) => ecriture.erreur.set(Some(m)),
    };
    view! {
        <div class="dis-actions">
            <Bouton variante=Variante::Danger on_click=Callback::new(move |_| ouvert.set(true))>"Annuler la séance"</Bouton>
        </div>
        <Dialogue ouvert=ouvert titre="Annuler la séance".to_string() id="seance-annuler">
            <ZoneTexte id="seance-a-motif" libelle="Motif".to_string() valeur=motif requis=true/>
            <div class="ui-dialogue__actions">
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.set(false))>"Retour"</Bouton>
                <Bouton variante=Variante::Danger on_click=Callback::new(confirmer)>"Annuler la séance"</Bouton>
            </div>
        </Dialogue>
    }
}

// ═══════════════════════════ Une procédure en séance ═══════════════════════════

#[component]
fn PanneauProcedure(
    id: Uuid,
    i: InscriptionConseilDto,
    d: SeanceDetailDto,
    ecriture: Ecriture,
) -> impl IntoView {
    let procedure = i.procedure_id;
    let votes: Vec<_> = d
        .votes
        .iter()
        .filter(|v| v.procedure_id == procedure)
        .cloned()
        .collect();
    let auditions: Vec<_> = d
        .auditions
        .iter()
        .filter(|a| a.procedure_id == procedure)
        .cloned()
        .collect();
    let tranchee = i.issue.is_some();
    let consultatif = d.consultatif;
    let dossier = RwSignal::new(false);
    view! {
        <section class="ra-section" aria-labelledby=format!("seance-p-{procedure}")>
            <h2 id=format!("seance-p-{procedure}") class="vs-section-titre">
                <NomEleve eleve=i.eleve_id/>{format!(" · {}", i.numero)}
            </h2>
            {i.issue.clone().map(|x| view! { <p><Badge libelle=x ton=TonEtat::Ok/></p> })}
            <div class="dis-actions">
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| dossier.update(|d| *d = !*d))>"Dossier lu par les membres"</Bouton>
            </div>
            {move || dossier.get().then(|| view! { <DossierMembre seance=id procedure=procedure/> })}
            <h3>"Auditions"</h3>
            {if auditions.is_empty() {
                view! { <p class="texte-attenue">"Aucune audition enregistrée."</p> }.into_any()
            } else {
                view! {
                    <ul class="dis-personnes">
                        {auditions.iter().map(|a| view! {
                            <li class="dis-personne">
                                <p>
                                    <strong>{a.nom.clone().unwrap_or_else(|| libelle_qualite_audition(&a.qualite))}</strong>
                                    " · "{libelle_qualite_audition(&a.qualite)}
                                    {a.silence.then(|| view! { " "<Badge libelle="N'a rien dit" ton=TonEtat::Neutre/> })}
                                </p>
                                {a.resume.clone().map(|r| view! { <p>{r}</p> })}
                            </li>
                        }).collect_view()}
                    </ul>
                }.into_any()
            }}
            {(!tranchee).then(|| view! { <Audition id=id procedure=procedure ecriture=ecriture/> })}
            <h3>"Votes"</h3>
            {if votes.is_empty() {
                view! { <p class="texte-attenue">"Aucun vote enregistré."</p> }.into_any()
            } else {
                view! {
                    <ul class="dis-personnes">
                        {votes.iter().map(|v| view! {
                            <li class="dis-personne">
                                <p>
                                    {format!("Tour {} · {}", v.tour, libelle_sanction(&v.categorie))}
                                    {v.duree_jours.map(|j| format!(" ({j} j)"))}
                                    {v.avec_sursis.then_some(" avec sursis")}
                                    " "<Badge libelle=if v.adoptee { "Adoptée" } else { "Rejetée" } ton=if v.adoptee { TonEtat::Ok } else { TonEtat::Neutre }/>
                                </p>
                                <p>{resume_vote(v.pour, v.contre, v.blancs_nuls)}</p>
                                {v.preponderante.then(|| view! { <p class="texte-attenue">"Voix prépondérante du président."</p> })}
                            </li>
                        }).collect_view()}
                    </ul>
                }.into_any()
            }}
            {(!tranchee).then(|| view! {
                <Vote id=id procedure=procedure ecriture=ecriture/>
                {if consultatif {
                    view! { <Avis id=id procedure=procedure votes=votes.clone() ecriture=ecriture/> }.into_any()
                } else {
                    view! { <Decision id=id procedure=procedure votes=votes.clone() ecriture=ecriture/> }.into_any()
                }}
            })}
        </section>
    }
}

#[component]
fn DossierMembre(seance: Uuid, procedure: Uuid) -> impl IntoView {
    let dossier = LocalResource::new(move || async move {
        session::client()
            .discipline_dossier_membre(seance, procedure)
            .await
    });
    view! {
        {move || match dossier.get() {
            None => view! { <Squelette lignes=4 libelle="Chargement du dossier…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| dossier.refetch())/> }.into_any(),
            Some(Ok(d)) => view! {
                <div class="dis-dossier">
                    <p class="texte-attenue">{format!("Accessible jusqu'au {}.", date_longue(d.accessible_jusqu_au))}</p>
                    <h4>"Faits reprochés"</h4>
                    <p>{d.faits_reproches.clone()}</p>
                    {(!d.defenses_ecrites.is_empty()).then(|| view! {
                        <h4>"Défense écrite"</h4>
                        {d.defenses_ecrites.iter().map(|t| view! { <p>{t.clone()}</p> }).collect_view()}
                    })}
                    {(!d.pieces.is_empty()).then(|| view! {
                        <h4>"Pièces"</h4>
                        <ul>{d.pieces.iter().map(|p| view! { <li>{format!("{} : {}", p.nature, p.contenu)}</li> }).collect_view()}</ul>
                    })}
                    {(!d.antecedents.is_empty()).then(|| view! {
                        <h4>"Antécédents"</h4>
                        <ul>{d.antecedents.iter().map(|a| view! {
                            <li>{format!("{} le {} (sursis : {})", libelle_sanction(&a.categorie), date_longue(a.decision_le), a.sursis)}</li>
                        }).collect_view()}</ul>
                    })}
                </div>
            }.into_any(),
        }}
    }
}

#[component]
fn Audition(id: Uuid, procedure: Uuid, ecriture: Ecriture) -> impl IntoView {
    let ouvert = RwSignal::new(false);
    let qualite = RwSignal::new(String::new());
    let libelle = RwSignal::new(String::new());
    let resume = RwSignal::new(String::new());
    let silence = RwSignal::new(false);
    let confirmer = move |_| match corps_audition(
        Some(procedure),
        &qualite.get_untracked(),
        None,
        &libelle.get_untracked(),
        &resume.get_untracked(),
        silence.get_untracked(),
    ) {
        Ok(corps) => {
            ouvert.set(false);
            resume.set(String::new());
            libelle.set(String::new());
            ecriture.lancer(async move {
                session::client()
                    .discipline_auditionner(id, &corps)
                    .await
                    .map(|_| "Audition enregistrée.".to_string())
            });
        }
        Err(m) => ecriture.erreur.set(Some(m)),
    };
    view! {
        <div class="dis-actions">
            <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.set(true))>"Enregistrer une audition"</Bouton>
        </div>
        <Dialogue ouvert=ouvert titre="Audition".to_string() id=format!("seance-aud-{procedure}")>
            <Selection id=format!("seance-aud-q-{procedure}") libelle="Qui est entendu".to_string() valeur=qualite options=a_choisir(QUALITES_AUDITION) requis=true/>
            <ChampTexte id=format!("seance-aud-n-{procedure}") libelle="Nom (si la personne n'est pas dans le dossier)".to_string() valeur=libelle/>
            <ZoneTexte id=format!("seance-aud-r-{procedure}") libelle="Résumé de ce qui a été dit".to_string() valeur=resume/>
            <Case id=format!("seance-aud-s-{procedure}") libelle="La personne n'a rien dit".to_string() coche=silence/>
            <div class="ui-dialogue__actions">
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.set(false))>"Retour"</Bouton>
                <Bouton variante=Variante::Primaire on_click=Callback::new(confirmer)>"Enregistrer"</Bouton>
            </div>
        </Dialogue>
    }
}

#[component]
fn Vote(id: Uuid, procedure: Uuid, ecriture: Ecriture) -> impl IntoView {
    let ouvert = RwSignal::new(false);
    let categorie = RwSignal::new(String::new());
    let duree = RwSignal::new(String::new());
    let sursis = RwSignal::new(false);
    let pour = RwSignal::new(String::new());
    let contre = RwSignal::new(String::new());
    let blancs = RwSignal::new(String::new());
    let prepond = RwSignal::new(String::new());
    let confirmer = move |_| match corps_vote(
        Some(procedure),
        &categorie.get_untracked(),
        &duree.get_untracked(),
        sursis.get_untracked(),
        &pour.get_untracked(),
        &contre.get_untracked(),
        &blancs.get_untracked(),
        &prepond.get_untracked(),
    ) {
        Ok(corps) => {
            ouvert.set(false);
            ecriture.lancer(async move {
                session::client()
                    .discipline_voter(id, &corps)
                    .await
                    .map(|v| {
                        if v.adoptee {
                            "Vote enregistré : proposition adoptée.".to_string()
                        } else {
                            "Vote enregistré : proposition rejetée.".to_string()
                        }
                    })
            });
        }
        Err(m) => ecriture.erreur.set(Some(m)),
    };
    let mut categories = vec![(String::new(), "Choisir…".to_string())];
    categories.extend(options(CATEGORIES_SANCTION));
    let preponderante = vec![
        (String::new(), "Pas de partage des voix".to_string()),
        ("pour".to_string(), "Voix du président : pour".to_string()),
        (
            "contre".to_string(),
            "Voix du président : contre".to_string(),
        ),
    ];
    view! {
        <div class="dis-actions">
            <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.set(true))>"Enregistrer un vote"</Bouton>
        </div>
        <Dialogue ouvert=ouvert titre="Vote à bulletin secret".to_string() id=format!("seance-vote-{procedure}")>
            <Alerte niveau=Niveau::Info titre="Le vote est secret : on ne saisit que des comptes, jamais qui a voté quoi.".to_string()/>
            <Selection id=format!("seance-v-cat-{procedure}") libelle="Proposition soumise au vote".to_string() valeur=categorie options=categories requis=true/>
            <ChampTexte id=format!("seance-v-duree-{procedure}") libelle="Durée (jours)".to_string() valeur=duree genre="number" inputmode="numeric"/>
            <Case id=format!("seance-v-sursis-{procedure}") libelle="Avec sursis".to_string() coche=sursis/>
            <ChampTexte id=format!("seance-v-pour-{procedure}") libelle="Pour".to_string() valeur=pour genre="number" inputmode="numeric" requis=true/>
            <ChampTexte id=format!("seance-v-contre-{procedure}") libelle="Contre".to_string() valeur=contre genre="number" inputmode="numeric" requis=true/>
            <ChampTexte id=format!("seance-v-blancs-{procedure}") libelle="Blancs ou nuls".to_string() valeur=blancs genre="number" inputmode="numeric"/>
            <Selection id=format!("seance-v-prep-{procedure}") libelle="En cas de partage égal".to_string() valeur=prepond options=preponderante/>
            <div class="ui-dialogue__actions">
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.set(false))>"Retour"</Bouton>
                <Bouton variante=Variante::Primaire on_click=Callback::new(confirmer)>"Enregistrer le vote"</Bouton>
            </div>
        </Dialogue>
    }
}

fn choix_votes(votes: &[ent_types::discipline_d5::VoteDto]) -> Vec<(String, String)> {
    let mut o = vec![(String::new(), "Aucun vote retenu".to_string())];
    o.extend(votes.iter().map(|v| {
        (
            v.id.to_string(),
            format!(
                "Tour {} · {} ({})",
                v.tour,
                libelle_sanction(&v.categorie),
                resume_vote(v.pour, v.contre, v.blancs_nuls)
            ),
        )
    }));
    o
}

#[component]
fn Decision(
    id: Uuid,
    procedure: Uuid,
    votes: Vec<ent_types::discipline_d5::VoteDto>,
    ecriture: Ecriture,
) -> impl IntoView {
    let ouvert = RwSignal::new(false);
    let vote = RwSignal::new(String::new());
    let sanction = SignauxSanction::nouveau();
    let sans = RwSignal::new(String::new());
    let remise = RwSignal::new(false);
    let confirmer = move |_| {
        let corps = sanction_saisie(&sanction.lire()).and_then(|s| {
            corps_decision_conseil(
                Some(procedure),
                &vote.get_untracked(),
                s,
                &sans.get_untracked(),
                remise.get_untracked(),
            )
        });
        match corps {
            Ok(corps) => {
                ouvert.set(false);
                ecriture.lancer(async move {
                    session::client()
                        .discipline_decider_conseil(id, &corps)
                        .await
                        .map(|r| {
                            let a = r.alertes.len();
                            if a == 0 {
                                "Décision enregistrée.".to_string()
                            } else {
                                format!(
                                    "Décision enregistrée ({a} alerte(s) à lire dans le dossier)."
                                )
                            }
                        })
                });
            }
            Err(m) => ecriture.erreur.set(Some(m)),
        }
    };
    view! {
        <div class="dis-actions">
            <Bouton variante=Variante::Primaire on_click=Callback::new(move |_| ouvert.set(true))>"Prononcer la décision du conseil"</Bouton>
        </div>
        <Dialogue ouvert=ouvert titre="Décision du conseil".to_string() id=format!("seance-dec-{procedure}")>
            <Alerte niveau=Niveau::Info titre="Le serveur vérifie que la sanction correspond au vote retenu et motive tout refus.".to_string()/>
            <Selection id=format!("seance-d-vote-{procedure}") libelle="Vote retenu".to_string() valeur=vote options=choix_votes(&votes)/>
            <ChampsSanction s=sanction prefixe=format!("seance-d-{procedure}") facultative=true/>
            <ZoneTexte id=format!("seance-d-sans-{procedure}") libelle="Motif de l'absence de sanction".to_string() valeur=sans/>
            <Case id=format!("seance-d-remise-{procedure}") libelle="Décision remise en séance".to_string() coche=remise/>
            <div class="ui-dialogue__actions">
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.set(false))>"Retour"</Bouton>
                <Bouton variante=Variante::Danger on_click=Callback::new(confirmer)>"Prononcer"</Bouton>
            </div>
        </Dialogue>
    }
}

#[component]
fn Avis(
    id: Uuid,
    procedure: Uuid,
    votes: Vec<ent_types::discipline_d5::VoteDto>,
    ecriture: Ecriture,
) -> impl IntoView {
    let ouvert = RwSignal::new(false);
    let vote = RwSignal::new(String::new());
    let sans = RwSignal::new(String::new());
    let confirmer = move |_| match corps_avis(
        Some(procedure),
        &vote.get_untracked(),
        &sans.get_untracked(),
    ) {
        Ok(corps) => {
            ouvert.set(false);
            ecriture.lancer(async move {
                session::client()
                    .discipline_rendre_avis(id, &corps)
                    .await
                    .map(|_| {
                        "Avis du conseil enregistré : la décision revient au chef d'établissement."
                            .to_string()
                    })
            });
        }
        Err(m) => ecriture.erreur.set(Some(m)),
    };
    view! {
        <div class="dis-actions">
            <Bouton variante=Variante::Primaire on_click=Callback::new(move |_| ouvert.set(true))>"Rendre l'avis du conseil"</Bouton>
        </div>
        <Dialogue ouvert=ouvert titre="Avis du conseil".to_string() id=format!("seance-avis-{procedure}")>
            <Alerte niveau=Niveau::Info titre="Dans le privé, le conseil rend un avis ; le chef d'établissement décide ensuite.".to_string()/>
            <Selection id=format!("seance-av-vote-{procedure}") libelle="Vote retenu".to_string() valeur=vote options=choix_votes(&votes)/>
            <ZoneTexte id=format!("seance-av-sans-{procedure}") libelle="Motif d'un avis sans sanction".to_string() valeur=sans/>
            <div class="ui-dialogue__actions">
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| ouvert.set(false))>"Retour"</Bouton>
                <Bouton variante=Variante::Primaire on_click=Callback::new(confirmer)>"Rendre l'avis"</Bouton>
            </div>
        </Dialogue>
    }
}
