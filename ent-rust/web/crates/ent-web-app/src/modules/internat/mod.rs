//! Internat (socle 41, lots I1 et I2) : la nuit (attendu, appels, pointages, clôture, validation,
//! cas) et le plan des lits.
//!
//! Routes d'`ent-api/src/internat.rs` et `internat_nuit.rs`. Le serveur décide des droits
//! (`internat.lire`, `internat.appel`, `internat.appel.valider`), du périmètre (liste confiée) et
//! du masquage d'un élève protégé ; l'écran n'est proposé qu'à qui a `internat.lire` et traite les
//! refus (403). Le plan ne porte que des identifiants (jamais de nom). Aucune donnée de santé :
//! la marque « à l'infirmerie » ne dit rien du motif.

pub mod groupes;
pub mod hebergement;
pub mod modele;
pub mod modele_groupes;
pub mod modele_hebergement;
pub mod modele_rentree;
pub mod modele_securite;
pub mod modele_sorties;
pub mod modele_temps;
pub mod modele_vie;
pub mod modele_vigilances;
pub mod rentree;
pub mod securite;
pub mod sorties;
pub mod temps;
pub mod vie;
pub mod vigilances;

use chrono::NaiveDate;
use ent_types::internat::PlanChambreDto;
use ent_types::internat_nuit::{AppelDto, AppelVueDto, CasDto};
use ent_web_ui::ChampTexte;
use ent_web_ui::{
    Alerte, Badge, Bouton, EnTetePage, EtatVide, Niveau, Selection, Squelette, Statistique, Taille,
    TonEtat, Variante, ZoneTexte,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use crate::noyau::coquille::use_droits_moteur;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::navigation;
use crate::noyau::session;
use crate::noyau::temps::{aujourdhui, date_heure_paris, date_longue};
use modele::{
    composer_issue, composer_ouverture, composer_pointage, decompte, emplacement,
    libelle_etat_appel, libelle_issue_cas, libelle_lieu, libelle_marque, libelle_nature_cas,
    libelle_statut_attendu, nom_ligne, peut_cloturer, peut_valider, regrouper_par_chambre,
    texte_progression, titre_appel, ton_etat_appel, ton_marque, ISSUES_CAS, LIEUX, MARQUES,
    MOTIFS_CORRECTION, TYPES_APPEL,
};

fn options_vides(liste: &[(&str, &str)], premier: &str) -> Vec<(String, String)> {
    std::iter::once((String::new(), premier.to_string()))
        .chain(liste.iter().map(|(c, l)| (c.to_string(), l.to_string())))
        .collect()
}

// ---------------------------------------------------------------------------
// La nuit
// ---------------------------------------------------------------------------

#[component]
pub fn PageInternatNuit() -> impl IntoView {
    let nuit_texte = RwSignal::new(String::new());
    // La date est posée après l'hydratation : aucune date dans le HTML rendu côté serveur.
    Effect::new(move |_| {
        if nuit_texte.get_untracked().is_empty() {
            nuit_texte.set(aujourdhui().to_string());
        }
    });
    let nuit =
        Memo::new(move |_| NaiveDate::parse_from_str(nuit_texte.get().trim(), "%Y-%m-%d").ok());
    let attendu = LocalResource::new(move || {
        let n = nuit.get();
        async move {
            match n {
                Some(n) => session::client().attendu_internat(n).await.map(Some),
                None => Ok(None),
            }
        }
    });
    let appels = LocalResource::new(move || {
        let n = nuit.get();
        async move {
            match n {
                Some(n) => session::client().appels_internat(n).await.map(Some),
                None => Ok(None),
            }
        }
    });
    let cas = LocalResource::new(move || {
        let n = nuit.get();
        async move {
            match n {
                Some(n) => session::client().cas_internat(n).await.map(Some),
                None => Ok(None),
            }
        }
    });
    let choisi = RwSignal::new(None::<Uuid>);
    let cas_choisi = RwSignal::new(None::<Uuid>);
    let recharger = Callback::new(move |_| {
        attendu.refetch();
        appels.refetch();
        cas.refetch();
    });
    let ecriture = Ecriture::nouveau(recharger);

    view! {
        <Title text="La nuit à l'internat"/>
        <EnTetePage
            surtitre="Internat".to_string()
            titre="La nuit à l'internat".to_string()
            sous_titre="Attendu, appels, pointages et cas de la nuit. Les corrections d'un appel clos sont tracées avec leur motif.".to_string()
        />
        <RetourEcriture ecriture=ecriture/>
        <div class="jvs-barre">
            <ChampTexte id="int-nuit" libelle="Nuit (date du soir)" valeur=nuit_texte genre="date"/>
            <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| recharger.run(()))>
                "Actualiser"
            </Bouton>
            <a class="ui-bouton ui-bouton--secondaire" href=navigation::INTERNAT_PLAN>"Plan des lits"</a>
            <a class="ui-bouton ui-bouton--secondaire" href=navigation::INTERNAT_SORTIES>"Sorties et absences"</a>
            <a class="ui-bouton ui-bouton--secondaire" href=navigation::INTERNAT_SECURITE>"Sécurité de nuit"</a>
            <a class="ui-bouton ui-bouton--secondaire" href=navigation::INTERNAT_VIE>"Liaison et événements"</a>
            <a class="ui-bouton ui-bouton--secondaire" href=navigation::INTERNAT_TEMPS>"Études et activités"</a>
            <a class="ui-bouton ui-bouton--secondaire" href=navigation::INTERNAT_RENTREE>"Rentrée"</a>
            <a class="ui-bouton ui-bouton--secondaire" href=navigation::INTERNAT_HEBERGEMENT>"Chambres et réglages"</a>
            <a class="ui-bouton ui-bouton--secondaire" href=navigation::INTERNAT_VIGILANCES>"Vigilances"</a>
            <a class="ui-bouton ui-bouton--secondaire" href=navigation::INTERNAT_GROUPES>"Sorties de groupe"</a>
        </div>
        <section class="ra-section" aria-labelledby="int-attendu">
            <h2 id="int-attendu" class="vs-section-titre">
                {move || nuit.get().map(|n| format!("Attendu — {}", date_longue(n))).unwrap_or_else(|| "Attendu".into())}
            </h2>
            {move || match attendu.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement de l'attendu…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| attendu.refetch())/> }.into_any(),
                Some(Ok(None)) => view! { <EtatVide titre="Date invalide" message="Choisissez une nuit valide."/> }.into_any(),
                Some(Ok(Some(a))) => {
                    let total = a.lignes.len();
                    let attendus = a.lignes.iter().filter(|l| l.statut == "attendu" || l.statut == "ajoute").count();
                    let retires = a.lignes.iter().filter(|l| l.statut == "retire").count();
                    view! {
                        <div class="ra-stats">
                            <Statistique libelle="Attendus" valeur=Signal::derive(move || attendus.to_string())/>
                            <Statistique libelle="Retirés de l'attendu" valeur=Signal::derive(move || retires.to_string())/>
                            <Statistique libelle="Hébergés" valeur=Signal::derive(move || total.to_string())/>
                        </div>
                        <details>
                            <summary>"Voir la liste attendue"</summary>
                            <ul class="jvs-liste">
                                {a.lignes.into_iter().map(|l| {
                                    let nom = nom_ligne(&l.prenom, &l.nom, l.protege);
                                    let lieu = emplacement(&l.chambre_code, l.lit_numero);
                                    view! {
                                        <li class="jvs-ligne">
                                            <span>{nom}</span>
                                            <span class="texte-attenue">{lieu}</span>
                                            <Badge libelle=libelle_statut_attendu(&l.statut) ton=if l.statut == "retire" { TonEtat::Avertissement } else { TonEtat::Neutre }/>
                                        </li>
                                    }
                                }).collect_view()}
                            </ul>
                        </details>
                    }.into_any()
                }
            }}
        </section>
        <section class="ra-section" aria-labelledby="int-appels">
            <h2 id="int-appels" class="vs-section-titre">"Appels de la nuit"</h2>
            {move || match appels.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des appels…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| appels.refetch())/> }.into_any(),
                Some(Ok(None)) => view! { <EtatVide titre="Date invalide" message="Choisissez une nuit valide."/> }.into_any(),
                Some(Ok(Some(l))) if l.is_empty() => view! { <EtatVide titre="Aucun appel" message="Aucun appel n'a encore été ouvert pour cette nuit."/> }.into_any(),
                Some(Ok(Some(l))) => view! { <ListeAppels appels=l choisi=choisi/> }.into_any(),
            }}
            <OuvrirAppel nuit=nuit ecriture=ecriture choisi=choisi/>
        </section>
        {move || choisi.get().map(|id| view! { <VueAppel appel_id=id recharger_nuit=recharger/> })}
        <section class="ra-section" aria-labelledby="int-cas">
            <h2 id="int-cas" class="vs-section-titre">"Cas ouverts"</h2>
            {move || match cas.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des cas…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| cas.refetch())/> }.into_any(),
                Some(Ok(None)) => view! { <EtatVide titre="Date invalide" message="Choisissez une nuit valide."/> }.into_any(),
                Some(Ok(Some(l))) if l.is_empty() => view! { <EtatVide titre="Aucun cas" message="Aucun cas n'est ouvert pour cette nuit."/> }.into_any(),
                Some(Ok(Some(l))) => view! { <ListeCas cas=l choisi=cas_choisi/> }.into_any(),
            }}
        </section>
        {move || cas_choisi.get().map(|id| view! { <VueCas cas_id=id recharger_nuit=recharger/> })}
    }
}

#[component]
fn ListeAppels(appels: Vec<AppelDto>, choisi: RwSignal<Option<Uuid>>) -> impl IntoView {
    view! {
        <ul class="jvs-liste">
            {appels.into_iter().map(|a| {
                let id = a.id;
                let titre = titre_appel(&a);
                let ecarts = a.nb_ecarts.map(|n| format!(" · {n} écart(s)")).unwrap_or_default();
                let detail = format!("{} attendu(s){ecarts}", a.nb_attendus);
                let action = format!("Ouvrir l'appel : {titre}");
                view! {
                    <li class="jvs-ligne">
                        <strong>{titre}</strong>
                        <span class="texte-attenue">{detail}</span>
                        <Badge libelle=libelle_etat_appel(&a.etat) ton=ton_etat_appel(&a.etat)/>
                        <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=action
                            on_click=Callback::new(move |_| choisi.set(Some(id)))>
                            "Ouvrir"
                        </Bouton>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

#[component]
fn OuvrirAppel(
    nuit: Memo<Option<NaiveDate>>,
    ecriture: Ecriture,
    choisi: RwSignal<Option<Uuid>>,
) -> impl IntoView {
    let moteur = use_droits_moteur();
    let type_appel = RwSignal::new("soir".to_string());
    let erreur = RwSignal::new(None::<String>);
    let envoyer = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(n) = nuit.get_untracked() else {
            erreur.set(Some("Choisissez une nuit valide.".into()));
            return;
        };
        match composer_ouverture(n, &type_appel.get_untracked()) {
            Err(e) => erreur.set(e.into_iter().next().map(|(_, m)| m)),
            Ok(corps) => {
                erreur.set(None);
                ecriture.lancer(async move {
                    let v = session::client().ouvrir_appel_internat(&corps).await?;
                    choisi.set(Some(v.appel.id));
                    Ok("Appel ouvert : la liste attendue est figée.".to_string())
                });
            }
        }
    };
    view! {
        {move || moteur.get().peut_pointer_internat().then(|| view! {
            <form class="ra-formulaire" on:submit=envoyer novalidate aria-label="Ouvrir un appel">
                <Selection id="int-type" libelle="Type d'appel" valeur=type_appel
                    options=options_vides(&TYPES_APPEL, "— choisir —") requis=true
                    erreur=Signal::derive(move || erreur.get())/>
                <Bouton soumettre=true en_cours=ecriture.en_cours>"Ouvrir l'appel (tout l'internat)"</Bouton>
            </form>
        })}
    }
}

// ---------------------------------------------------------------------------
// Vue d'un appel
// ---------------------------------------------------------------------------

#[component]
fn VueAppel(appel_id: Uuid, recharger_nuit: Callback<()>) -> impl IntoView {
    let vue =
        LocalResource::new(
            move || async move { session::client().vue_appel_internat(appel_id).await },
        );
    let recharger = Callback::new(move |_| {
        vue.refetch();
        recharger_nuit.run(());
    });
    let ecriture = Ecriture::nouveau(recharger);
    view! {
        <section class="ra-section" aria-labelledby="int-appel-titre">
            <h2 id="int-appel-titre" class="vs-section-titre">"Appel en cours de saisie"</h2>
            <RetourEcriture ecriture=ecriture/>
            {move || match vue.get() {
                None => view! { <Squelette lignes=6 libelle="Chargement de l'appel…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| vue.refetch())/> }.into_any(),
                Some(Ok(v)) => view! { <CorpsAppel vue=v ecriture=ecriture/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn CorpsAppel(vue: AppelVueDto, ecriture: Ecriture) -> impl IntoView {
    let moteur = use_droits_moteur();
    let appel = vue.appel.clone();
    let motif = RwSignal::new(String::new());
    let correction = modele::est_correction(&appel);
    let (pointes, restants, conflits) = decompte(&vue.lignes);
    let progression = texte_progression(&vue.lignes);
    let id = appel.id;
    let cloturable = peut_cloturer(&appel);
    let validable = peut_valider(&appel);
    let groupes = regrouper_par_chambre(&vue.lignes);
    let ecarts = vue.ecarts_avec_attendu_actuel.len();
    let titre = titre_appel(&appel);
    let etat = appel.etat.clone();
    let pour_pointer = appel.clone();
    view! {
        <p>
            <strong>{titre}</strong>" "
            <Badge libelle=libelle_etat_appel(&etat) ton=ton_etat_appel(&etat)/>
            " "
            <span class="texte-attenue">{format!("Calculé à {}", date_heure_paris(vue.calcule_le))}</span>
        </p>
        <div class="ra-stats">
            <Statistique libelle="Pointés" valeur=Signal::derive(move || pointes.to_string())/>
            <Statistique libelle="Restants" valeur=Signal::derive(move || restants.to_string())
                ton={if restants > 0 { TonEtat::Avertissement } else { TonEtat::Ok }}/>
            <Statistique libelle="Conflits" valeur=Signal::derive(move || conflits.to_string())
                ton={if conflits > 0 { TonEtat::Mal } else { TonEtat::Neutre }}/>
        </div>
        <p role="status">{progression}</p>
        {(ecarts > 0).then(|| view! {
            <Alerte niveau=Niveau::Avertissement titre=format!("{ecarts} élève(s) ont un attendu qui a changé depuis l'ouverture de l'appel (retrait ou nuit exceptionnelle).")/>
        })}
        {correction.then(|| view! {
            <Alerte niveau=Niveau::Avertissement titre="Appel clos ou validé : chaque changement est une correction tracée, avec son motif.".to_string()/>
            <Selection id="int-motif" libelle="Motif de la correction" valeur=motif
                options=options_vides(&MOTIFS_CORRECTION, "— choisir —") requis=true/>
        })}
        {groupes.into_iter().map(|(chambre, lignes)| {
            let titre = chambre.clone().map(|c| format!("Chambre {c}")).unwrap_or_else(|| "Sans chambre".into());
            let pointer = pour_pointer.clone();
            view! {
                <h3 class="vs-section-titre">{titre}</h3>
                <ul class="jvs-liste">
                    {lignes.into_iter().map(|l| {
                        let nom = nom_ligne(&l.prenom, &l.nom, l.protege);
                        let eleve = l.eleve_id;
                        let courante = l.marque.clone();
                        let pointer = pointer.clone();
                        view! {
                            <li class="jvs-ligne">
                                <span>{nom.clone()}</span>
                                <span class="texte-attenue">{emplacement(&l.chambre_code, l.lit_numero)}</span>
                                {l.statut.ne("attendu").then(|| view! { <Badge libelle=libelle_statut_attendu(&l.statut) ton=TonEtat::Info/> })}
                                {courante.clone().map(|m| view! { <Badge libelle=libelle_marque(&m) ton=ton_marque(Some(&m))/> })}
                                {l.conflit.then(|| view! { <Badge libelle="Conflit de pointage" ton=TonEtat::Mal/> })}
                                {l.renvoi_infirmerie.then(|| view! { <span class="texte-attenue">"Voir l'infirmerie"</span> })}
                                {l.corrige.then(|| view! { <Badge libelle="Corrigé" ton=TonEtat::Info/> })}
                                {move || moteur.get().peut_pointer_internat().then(|| {
                                    let pointer = pointer.clone();
                                    view! {
                                        <div class="ra-actions">
                                            {MARQUES.iter().map(|(code, libelle)| {
                                                let (code, libelle) = (*code, *libelle);
                                                let pointer = pointer.clone();
                                                let nom = nom.clone();
                                                view! {
                                                    <Bouton
                                                        variante=Variante::Discret
                                                        taille=Taille::Compacte
                                                        en_cours=ecriture.en_cours
                                                        libelle_accessible=format!("Marquer {nom} : {libelle}")
                                                        on_click=Callback::new(move |_| {
                                                            match composer_pointage(eleve, code, &pointer, &motif.get_untracked()) {
                                                                Err(e) => ecriture.erreur.set(e.into_iter().next().map(|(_, m)| m)),
                                                                Ok(corps) => ecriture.lancer(async move {
                                                                    let r = session::client().pointer_internat(id, &corps).await?;
                                                                    Ok(if r.conflit {
                                                                        "Pointage enregistré : deux surveillants ont pointé en sens contraire, à arbitrer.".to_string()
                                                                    } else {
                                                                        "Pointage enregistré.".to_string()
                                                                    })
                                                                }),
                                                            }
                                                        })
                                                    >
                                                        {libelle}
                                                    </Bouton>
                                                }
                                            }).collect_view()}
                                        </div>
                                    }
                                })}
                            </li>
                        }
                    }).collect_view()}
                </ul>
            }
        }).collect_view()}
        {move || {
            let m = moteur.get();
            let peut_cloturer = cloturable && m.peut_pointer_internat();
            let peut_valider = validable && m.peut_valider_internat();
            (peut_cloturer || peut_valider).then(|| view! {
                <div class="ra-actions">
                    {peut_cloturer.then(|| view! {
                        <Bouton variante=Variante::Primaire en_cours=ecriture.en_cours
                            on_click=Callback::new(move |_| ecriture.lancer(async move {
                                let r = session::client().cloturer_appel_internat(id).await?;
                                Ok(format!("Appel clos ; {} cas ouvert(s).", r.cas_ouverts.len()))
                            }))>
                            "Clôturer l'appel"
                        </Bouton>
                    })}
                    {peut_valider.then(|| view! {
                        <Bouton variante=Variante::Primaire en_cours=ecriture.en_cours
                            on_click=Callback::new(move |_| ecriture.lancer(async move {
                                let r = session::client().valider_appel_internat(id).await?;
                                Ok(format!("Appel validé : {} écart(s), {} cas ouvert(s) (avis {}).", r.nb_ecarts, r.cas_ouverts, r.urgence))
                            }))>
                            "Valider l'appel"
                        </Bouton>
                    })}
                </div>
            })
        }}
    }
}

// ---------------------------------------------------------------------------
// Cas
// ---------------------------------------------------------------------------

#[component]
fn ListeCas(cas: Vec<CasDto>, choisi: RwSignal<Option<Uuid>>) -> impl IntoView {
    view! {
        <ul class="jvs-liste">
            {cas.into_iter().map(|c| {
                let id = c.id;
                let nom = nom_ligne(&c.prenom, &c.nom, c.protege);
                let clos = c.issue.is_some();
                let action = format!("Ouvrir le cas de {nom}");
                view! {
                    <li class="jvs-ligne">
                        <strong>{nom}</strong>
                        <span class="texte-attenue">{libelle_nature_cas(&c.nature)}</span>
                        {match c.issue.clone() {
                            Some(i) => view! { <Badge libelle=libelle_issue_cas(&i) ton=TonEtat::Ok/> }.into_any(),
                            None => view! { <Badge libelle="Ouvert" ton=TonEtat::Mal/> }.into_any(),
                        }}
                        <Bouton variante=if clos { Variante::Discret } else { Variante::Primaire }
                            taille=Taille::Compacte libelle_accessible=action
                            on_click=Callback::new(move |_| choisi.set(Some(id)))>
                            "Ouvrir"
                        </Bouton>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

#[component]
fn VueCas(cas_id: Uuid, recharger_nuit: Callback<()>) -> impl IntoView {
    let vue =
        LocalResource::new(move || async move { session::client().cas_vue_internat(cas_id).await });
    let recharger = Callback::new(move |_| {
        vue.refetch();
        recharger_nuit.run(());
    });
    let ecriture = Ecriture::nouveau(recharger);
    let moteur = use_droits_moteur();
    let (issue, lieu_issue, note) = (
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
    );
    let erreurs = RwSignal::new(Vec::<modele::ErreurChamp>::new());
    let erreur_de = move |champ: &'static str| {
        Signal::derive(move || {
            erreurs.with(|e| e.iter().find(|(c, _)| c == champ).map(|(_, m)| m.clone()))
        })
    };
    let clore = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        match composer_issue(
            &issue.get_untracked(),
            &lieu_issue.get_untracked(),
            &note.get_untracked(),
        ) {
            Err(e) => erreurs.set(e),
            Ok(corps) => {
                erreurs.set(Vec::new());
                ecriture.lancer(async move {
                    session::client().cas_issue_internat(cas_id, &corps).await?;
                    Ok("Cas clos.".to_string())
                });
            }
        }
    };
    view! {
        <section class="ra-section" aria-labelledby="int-cas-titre">
            <h2 id="int-cas-titre" class="vs-section-titre">"Conduite à tenir"</h2>
            <RetourEcriture ecriture=ecriture/>
            {move || match vue.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement du cas…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| vue.refetch())/> }.into_any(),
                Some(Ok(v)) => {
                    let clos = v.cas.issue.is_some();
                    view! {
                        <p><strong>{nom_ligne(&v.cas.prenom, &v.cas.nom, v.cas.protege)}</strong>" · "{libelle_nature_cas(&v.cas.nature)}</p>
                        {(!v.astreinte_branchee).then(|| view! {
                            <Alerte niveau=Niveau::Info titre="Le CPE d'astreinte n'est pas encore branché : passez par la direction.".to_string()/>
                        })}
                        {v.numeros_masques.then(|| view! {
                            <Alerte niveau=Niveau::Avertissement titre="Élève protégé : aucun numéro n'est affiché. Passez par la direction ou le CPE d'astreinte.".to_string()/>
                        })}
                        <h3 class="vs-section-titre">{format!("Procédure (version {})", v.procedure_version)}</h3>
                        <ol class="jvs-liste">
                            {v.etapes.iter().map(|e| {
                                let fait = e.faite_le.is_some();
                                view! {
                                    <li class="jvs-ligne">
                                        <span>{e.libelle.clone()}</span>
                                        <span class="texte-attenue">{format!("avant {}", date_heure_paris(e.echeance))}</span>
                                        {if fait { view! { <Badge libelle="Faite" ton=TonEtat::Ok/> }.into_any() } else {
                                            let eid = e.id;
                                            view! {
                                                {(!clos).then(|| view! {
                                                    <Bouton variante=Variante::Secondaire taille=Taille::Compacte en_cours=ecriture.en_cours
                                                        libelle_accessible=format!("Marquer faite : {}", e.libelle)
                                                        on_click=Callback::new(move |_| ecriture.lancer(async move {
                                                            session::client().cas_etape_internat(cas_id, &ent_types::internat_nuit::CasEtapeSaisieDto {
                                                                etape_id: Some(eid), lieu_code: None, note: None, fait_le: None,
                                                            }).await?;
                                                            Ok("Étape enregistrée.".to_string())
                                                        }))>
                                                        "Marquer faite"
                                                    </Bouton>
                                                })}
                                            }.into_any()
                                        }}
                                    </li>
                                }
                            }).collect_view()}
                        </ol>
                        <p>
                            "Lieux vérifiés : "
                            {if v.lieux_verifies.is_empty() { "aucun".to_string() } else {
                                v.lieux_verifies.iter().map(|l| libelle_lieu(l)).collect::<Vec<_>>().join(", ")
                            }}
                        </p>
                        {(!v.numeros_titulaires.is_empty()).then(|| view! {
                            <h3 class="vs-section-titre">"Numéros à composer"</h3>
                            <ul class="jvs-liste">
                                {v.numeros_titulaires.iter().map(|n| view! {
                                    <li class="jvs-ligne"><span>{n.libelle.clone()}</span><a href=format!("tel:{}", n.numero)>{n.numero.clone()}</a></li>
                                }).collect_view()}
                            </ul>
                        })}
                        {(!clos && moteur.get().peut_pointer_internat()).then(|| view! {
                            <form class="ra-formulaire" on:submit=clore novalidate aria-label="Clore le cas">
                                <Selection id="cas-issue" libelle="Issue" valeur=issue
                                    options=options_vides(&ISSUES_CAS, "— choisir —") requis=true erreur=erreur_de("cas-issue")/>
                                <Selection id="cas-lieu" libelle="Retrouvé où (si retrouvé)" valeur=lieu_issue
                                    options=options_vides(&LIEUX, "— choisir —") erreur=erreur_de("cas-lieu")/>
                                <ZoneTexte id="cas-note" libelle="Note" valeur=note erreur=erreur_de("cas-note")/>
                                <Bouton soumettre=true en_cours=ecriture.en_cours>"Clore le cas"</Bouton>
                            </form>
                        })}
                    }.into_any()
                }
            }}
        </section>
    }
}

// ---------------------------------------------------------------------------
// Plan des lits
// ---------------------------------------------------------------------------

#[component]
pub fn PageInternatPlan() -> impl IntoView {
    let jour_texte = RwSignal::new(String::new());
    Effect::new(move |_| {
        if jour_texte.get_untracked().is_empty() {
            jour_texte.set(aujourdhui().to_string());
        }
    });
    let jour =
        Memo::new(move |_| NaiveDate::parse_from_str(jour_texte.get().trim(), "%Y-%m-%d").ok());
    let plan = LocalResource::new(move || {
        let j = jour.get();
        async move {
            match j {
                Some(j) => session::client().plan_internat(j).await.map(Some),
                None => Ok(None),
            }
        }
    });
    view! {
        <Title text="Plan de l'internat"/>
        <EnTetePage
            surtitre="Internat".to_string()
            titre="Plan des lits".to_string()
            sous_titre="Lits libres, occupés et neutralisés par zone et par chambre. Le plan ne nomme personne.".to_string()
        />
        <div class="jvs-barre">
            <ChampTexte id="plan-jour" libelle="Jour" valeur=jour_texte genre="date"/>
            <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| plan.refetch())>"Actualiser"</Bouton>
            <a class="ui-bouton ui-bouton--secondaire" href=navigation::INTERNAT>"La nuit"</a>
        </div>
        {move || match plan.get() {
            None => view! { <Squelette lignes=6 libelle="Chargement du plan…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| plan.refetch())/> }.into_any(),
            Some(Ok(None)) => view! { <EtatVide titre="Date invalide" message="Choisissez un jour valide."/> }.into_any(),
            Some(Ok(Some(p))) => {
                let taux = modele::taux_occupation(&p);
                let (libres, occupes, neutres) = (p.lits_libres, p.lits_occupes, p.lits_neutralises);
                view! {
                    <div class="ra-stats">
                        <Statistique libelle="Lits occupés" valeur=Signal::derive(move || occupes.to_string())/>
                        <Statistique libelle="Lits libres" valeur=Signal::derive(move || libres.to_string())/>
                        <Statistique libelle="Neutralisés" valeur=Signal::derive(move || neutres.to_string())
                            ton={if neutres > 0 { TonEtat::Avertissement } else { TonEtat::Neutre }}/>
                        <Statistique libelle="Occupation" valeur=Signal::derive(move || format!("{taux} %"))/>
                    </div>
                    {p.zones.into_iter().map(|z| {
                        let titre = format!("{} · {}", z.zone.libelle, modele::libelle_public(Some(&z.zone.public)));
                        let fermee = z.zone.ferme_du.is_some();
                        let etiquette = titre.clone();
                        view! {
                            <section class="ra-section" aria-label=etiquette>
                                <h2 class="vs-section-titre">{titre}</h2>
                                {fermee.then(|| view! { <Badge libelle="Zone fermée" ton=TonEtat::Avertissement/> })}
                                <TableauChambres chambres=z.chambres/>
                            </section>
                        }
                    }).collect_view()}
                    {(!p.chambres_sans_zone.is_empty()).then(|| view! {
                        <section class="ra-section" aria-label="Chambres sans zone">
                            <h2 class="vs-section-titre">"Chambres sans zone"</h2>
                            <TableauChambres chambres=p.chambres_sans_zone/>
                        </section>
                    })}
                }.into_any()
            }
        }}
    }
}

#[component]
fn TableauChambres(chambres: Vec<PlanChambreDto>) -> impl IntoView {
    if chambres.is_empty() {
        return view! { <EtatVide titre="Aucune chambre" message="Aucune chambre dans cette zone."/> }.into_any();
    }
    view! {
        <table class="ui-tableau">
            <caption class="visuellement-cache">"Chambres et lits"</caption>
            <thead>
                <tr>
                    <th scope="col">"Chambre"</th>
                    <th scope="col">"Public"</th>
                    <th scope="col">"Lits"</th>
                    <th scope="col">"Remarques"</th>
                </tr>
            </thead>
            <tbody>
                {chambres.into_iter().map(|c| {
                    let alerte = modele::chambre_en_alerte(&c);
                    let lits = c.lits.iter().map(|l| format!("{} : {}", l.numero, modele::libelle_etat_lit(&l.etat))).collect::<Vec<_>>().join(" · ");
                    view! {
                        <tr>
                            <th scope="row">{format!("{} · étage {} · {}", c.batiment, c.etage, c.code)}</th>
                            <td>{modele::libelle_public(c.public.as_deref())}</td>
                            <td>
                                <span>{modele::resume_chambre(&c)}</span>" "
                                <span class="texte-attenue">{lits}</span>
                            </td>
                            <td>
                                {c.accessible_pmr.then(|| view! { <Badge libelle="Accessible PMR" ton=TonEtat::Info/> })}
                                {(c.etat != "active").then(|| view! { <Badge libelle="Chambre fermée" ton=TonEtat::Avertissement/> })}
                                {alerte.then(|| view! { <Badge libelle="Surcapacité ou lit à attribuer" ton=TonEtat::Mal/> })}
                            </td>
                        </tr>
                    }
                }).collect_view()}
            </tbody>
        </table>
    }.into_any()
}
