//! Sorties de groupe de l'internat (socle 41, lot I4) : création, invitation des élèves, envoi à
//! la direction, décision, appel de départ, appel de retour, clôture avec bilan, annulation.
//!
//! Routes d'`ent-api/src/internat_vie.rs`. Le serveur décide des droits, de l'accord de chaque
//! titulaire, des interdictions et de l'encadrement : un élève dont l'accord manque ne part pas,
//! et l'écran dit pourquoi à chaque appel sans rien passer sous silence. Une famille ne voit jamais
//! un autre élève (R-IT32).

use chrono::Duration;
use ent_types::internat_vie::SortieGroupeDto;
use ent_web_ui::{
    Alerte, Badge, Bouton, ChampTexte, EnTetePage, EtatVide, Niveau, Selection, Squelette,
    Statistique, Taille, TonEtat, Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::modele::ErreurChamp;
use super::modele_groupes::{
    actions_possibles, appel_depart, appel_retour, composer_acceptation, composer_annulation,
    composer_cloture, composer_groupe, composer_refus, decompte_reponses, libelle_bilan,
    libelle_etat_participant, libelle_motif_ecart, libelle_motif_refus, libelle_statut_groupe,
    nom_participant, resume_appel, ton_etat_participant, ton_statut_groupe, SaisieGroupe, BILANS,
    MOTIFS_ANNULATION, MOTIFS_REFUS,
};
use crate::composants_metier::recherche_eleve::RechercheEleve;
use crate::noyau::coquille::use_droits_moteur;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::navigation;
use crate::noyau::session;
use crate::noyau::temps::{aujourdhui, date_heure_paris};

fn options(liste: &[(&str, &str)], premier: &str) -> Vec<(String, String)> {
    std::iter::once((String::new(), premier.to_string()))
        .chain(liste.iter().map(|(c, l)| (c.to_string(), l.to_string())))
        .collect()
}

fn erreur_de(erreurs: RwSignal<Vec<ErreurChamp>>, champ: &'static str) -> Signal<Option<String>> {
    Signal::derive(move || {
        erreurs.with(|e| e.iter().find(|(c, _)| c == champ).map(|(_, m)| m.clone()))
    })
}

#[component]
pub fn PageInternatGroupes() -> impl IntoView {
    let liste = LocalResource::new(|| async {
        let j = aujourdhui();
        session::client()
            .groupes_internat(j - Duration::days(30), j + Duration::days(120))
            .await
    });
    let choisi = RwSignal::new(None::<Uuid>);
    let recharger_liste = Callback::new(move |_| liste.refetch());
    let ecriture = Ecriture::nouveau(recharger_liste);

    view! {
        <Title text="Sorties de groupe"/>
        <EnTetePage
            surtitre="Internat".to_string()
            titre="Sorties de groupe".to_string()
            sous_titre="Une sortie encadrée : la direction l'accepte, chaque famille répond pour son enfant, l'appel de départ ne prend que les élèves autorisés.".to_string()
        />
        <RetourEcriture ecriture=ecriture/>
        <p><a href=navigation::INTERNAT>"La nuit"</a></p>
        <section class="ra-section" aria-labelledby="grp-liste">
            <h2 id="grp-liste" class="vs-section-titre">"Sorties des 30 derniers jours et des 4 prochains mois"</h2>
            {move || match liste.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des sorties…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucune sortie" message="Aucune sortie de groupe sur la période."/> }.into_any(),
                Some(Ok(l)) => view! {
                    <ul class="jvs-liste">
                        {l.into_iter().map(|g| {
                            let id = g.id;
                            let action = format!("Ouvrir la sortie {}", g.titre);
                            view! {
                                <li class="jvs-ligne">
                                    <strong>{g.titre.clone()}</strong>
                                    <span>{g.lieu.clone()}</span>
                                    <span class="texte-attenue">{date_heure_paris(g.debut)}</span>
                                    <Badge libelle=libelle_statut_groupe(&g.statut) ton=ton_statut_groupe(&g.statut)/>
                                    <span>{format!("{} invité(s), {} autorisé(s), {} en attente", g.nb_participants, g.nb_autorises, g.nb_en_attente)}</span>
                                    <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=action
                                        on_click=Callback::new(move |_| choisi.set(Some(id)))>
                                        "Ouvrir"
                                    </Bouton>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any(),
            }}
        </section>
        {move || choisi.get().map(|id| view! { <DetailGroupe id=id recharger_liste=recharger_liste/> })}
        <NouvelleSortie ecriture=ecriture choisi=choisi/>
    }
}

#[component]
fn NouvelleSortie(ecriture: Ecriture, choisi: RwSignal<Option<Uuid>>) -> impl IntoView {
    let moteur = use_droits_moteur();
    let (titre, lieu, debut, fin) = (
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
    );
    let erreurs = RwSignal::new(Vec::<ErreurChamp>::new());
    let creer = Callback::new(move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let s = SaisieGroupe {
            titre: titre.get_untracked(),
            lieu: lieu.get_untracked(),
            debut: debut.get_untracked(),
            fin: fin.get_untracked(),
        };
        match composer_groupe(&s) {
            Err(e) => erreurs.set(e),
            Ok(corps) => {
                erreurs.set(Vec::new());
                ecriture.lancer(async move {
                    let g = session::client().creer_groupe_internat(&corps).await?;
                    choisi.set(Some(g.id));
                    Ok(
                        "Brouillon créé : invitez les élèves, puis envoyez-le à la direction."
                            .to_string(),
                    )
                });
                titre.set(String::new());
                lieu.set(String::new());
            }
        }
    });
    view! {
        {move || moteur.get().peut_pointer_internat().then(|| view! {
            <section class="ra-section" aria-labelledby="grp-nouvelle">
                <h2 id="grp-nouvelle" class="vs-section-titre">"Préparer une sortie"</h2>
                <form class="ra-formulaire" on:submit=move |ev| creer.run(ev) novalidate aria-label="Préparer une sortie de groupe">
                    <ChampTexte id="grp-titre" libelle="Titre" valeur=titre requis=true erreur=erreur_de(erreurs, "grp-titre")/>
                    <ChampTexte id="grp-lieu" libelle="Lieu" valeur=lieu requis=true erreur=erreur_de(erreurs, "grp-lieu")/>
                    <ChampTexte id="grp-debut" libelle="Départ (heure de Paris)" valeur=debut genre="datetime-local" requis=true erreur=erreur_de(erreurs, "grp-debut")/>
                    <ChampTexte id="grp-fin" libelle="Retour prévu (heure de Paris)" valeur=fin genre="datetime-local" requis=true erreur=erreur_de(erreurs, "grp-fin")/>
                    <Bouton soumettre=true en_cours=ecriture.en_cours>"Créer le brouillon"</Bouton>
                </form>
            </section>
        })}
    }
}

#[component]
fn DetailGroupe(id: Uuid, recharger_liste: Callback<()>) -> impl IntoView {
    let vue =
        LocalResource::new(move || async move { session::client().groupe_internat(id).await });
    let recharger = Callback::new(move |_| {
        vue.refetch();
        recharger_liste.run(());
    });
    let ecriture = Ecriture::nouveau(recharger);
    view! {
        <section class="ra-section" aria-labelledby="grp-detail">
            <h2 id="grp-detail" class="vs-section-titre">"Sortie ouverte"</h2>
            <RetourEcriture ecriture=ecriture/>
            {move || match vue.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement de la sortie…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| vue.refetch())/> }.into_any(),
                Some(Ok(g)) => view! { <CorpsGroupe groupe=g ecriture=ecriture/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn CorpsGroupe(groupe: SortieGroupeDto, ecriture: Ecriture) -> impl IntoView {
    let moteur = use_droits_moteur();
    let id = groupe.id;
    let actions = actions_possibles(&groupe);
    let (autorises, attente, refuses) = decompte_reponses(&groupe);
    let depart = appel_depart(&groupe);
    let retour = appel_retour(&groupe);
    let (motif_refus, motif_annul, bilan) = (
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
    );
    let erreurs = RwSignal::new(Vec::<ErreurChamp>::new());
    let ecartes = groupe.ecartes.clone();
    view! {
        <p>
            <strong>{groupe.titre.clone()}</strong>" · "{groupe.lieu.clone()}" · "
            <span class="texte-attenue">{format!("{} → {}", date_heure_paris(groupe.debut), date_heure_paris(groupe.fin))}</span>" "
            <Badge libelle=libelle_statut_groupe(&groupe.statut) ton=ton_statut_groupe(&groupe.statut)/>
        </p>
        {groupe.decision_motif_code.clone().map(|m| view! { <p>{format!("Motif du refus : {}", libelle_motif_refus(&m))}</p> })}
        {groupe.bilan_code.clone().map(|b| view! { <p>{format!("Bilan : {}", libelle_bilan(&b))}</p> })}
        <div class="ra-stats">
            <Statistique libelle="Autorisés" valeur=Signal::derive(move || autorises.to_string()) ton=TonEtat::Ok/>
            <Statistique libelle="Réponse attendue" valeur=Signal::derive(move || attente.to_string())
                ton={if attente > 0 { TonEtat::Avertissement } else { TonEtat::Neutre }}/>
            <Statistique libelle="Refusés ou non autorisés" valeur=Signal::derive(move || refuses.to_string())
                ton={if refuses > 0 { TonEtat::Mal } else { TonEtat::Neutre }}/>
        </div>
        {(!ecartes.is_empty()).then(|| view! {
            <Alerte niveau=Niveau::Avertissement titre=format!("{} élève(s) écarté(s) de l'invitation : {}.", ecartes.len(),
                ecartes.iter().map(|e| libelle_motif_ecart(&e.motif)).collect::<Vec<_>>().join(", "))/>
        })}
        <ul class="jvs-liste">
            {groupe.participants.iter().map(|p| {
                let eleve = p.eleve_id;
                let nom = nom_participant(p);
                let retirable = actions.inviter && p.etat != "retire";
                view! {
                    <li class="jvs-ligne">
                        <strong>{nom.clone()}</strong>
                        <Badge libelle=libelle_etat_participant(&p.etat) ton=ton_etat_participant(&p.etat)/>
                        {p.reponse_qualite.clone().map(|q| view! { <span class="texte-attenue">{format!("réponse : {}", q.replace('_', " "))}</span> })}
                        {move || (retirable && moteur.get().peut_pointer_internat()).then(|| view! {
                            <Bouton variante=Variante::Discret taille=Taille::Compacte en_cours=ecriture.en_cours
                                libelle_accessible=format!("Retirer {nom} de la sortie")
                                on_click=Callback::new(move |_| ecriture.lancer(async move {
                                    session::client().retirer_eleve_groupe_internat(id, eleve).await?;
                                    Ok("Élève retiré de la sortie.".to_string())
                                }))>
                                "Retirer"
                            </Bouton>
                        })}
                    </li>
                }
            }).collect_view()}
        </ul>
        {move || (actions.inviter && moteur.get().peut_pointer_internat()).then(|| view! {
            <RechercheEleve id=format!("grp-inviter-{id}") libelle="Inviter un élève (nom, prénom ou classe)"
                action="Inviter à la sortie"
                on_choisir=Callback::new(move |(eleve, _): (Uuid, String)| ecriture.lancer(async move {
                    let g = session::client().inviter_groupe_internat(id, vec![eleve]).await?;
                    Ok(if g.ecartes.is_empty() { "Élève invité : la famille est prévenue.".to_string() } else { "Élève écarté de l'invitation (voir le motif).".to_string() })
                }))/>
        })}
        {move || erreur_de(erreurs, "grp-motif").get().map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
        {move || moteur.get().peut_pointer_internat().then(|| {
            let (depart, retour) = (depart.clone(), retour.clone());
            view! {
                <div class="ra-actions">
                    {actions.soumettre.then(|| view! {
                        <Bouton variante=Variante::Primaire en_cours=ecriture.en_cours
                            on_click=Callback::new(move |_| ecriture.lancer(async move {
                                session::client().soumettre_groupe_internat(id).await?;
                                Ok("Sortie envoyée à la direction.".to_string())
                            }))>
                            "Envoyer à la direction"
                        </Bouton>
                    })}
                    {actions.depart.then(|| {
                        let corps = depart.clone();
                        view! {
                            <Bouton variante=Variante::Primaire en_cours=ecriture.en_cours
                                on_click=Callback::new(move |_| {
                                    let corps = corps.clone();
                                    ecriture.lancer(async move {
                                        let r = session::client().depart_groupe_internat(id, &corps).await?;
                                        Ok(resume_appel(&r))
                                    });
                                })>
                                "Appel de départ des élèves autorisés"
                            </Bouton>
                        }
                    })}
                    {actions.retour.then(|| {
                        let corps = retour.clone();
                        view! {
                            <Bouton variante=Variante::Primaire en_cours=ecriture.en_cours
                                on_click=Callback::new(move |_| {
                                    let corps = corps.clone();
                                    ecriture.lancer(async move {
                                        let r = session::client().retour_groupe_internat(id, &corps).await?;
                                        Ok(resume_appel(&r))
                                    });
                                })>
                                "Appel de retour"
                            </Bouton>
                        }
                    })}
                </div>
            }
        })}
        {move || (actions.decider && moteur.get().peut_valider_internat()).then(|| view! {
            <Selection id="grp-motif" libelle="Motif (pour un refus)" valeur=motif_refus options=options(&MOTIFS_REFUS, "— motif —") erreur=erreur_de(erreurs, "grp-motif")/>
            <div class="ra-actions">
                <Bouton variante=Variante::Primaire en_cours=ecriture.en_cours
                    on_click=Callback::new(move |_| ecriture.lancer(async move {
                        session::client().decider_groupe_internat(id, &composer_acceptation()).await?;
                        Ok("Sortie acceptée : les familles sont prévenues.".to_string())
                    }))>
                    "Accepter la sortie"
                </Bouton>
                <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours
                    on_click=Callback::new(move |_| match composer_refus(&motif_refus.get_untracked()) {
                        Err(e) => erreurs.set(e),
                        Ok(corps) => {
                            erreurs.set(Vec::new());
                            ecriture.lancer(async move {
                                session::client().decider_groupe_internat(id, &corps).await?;
                                Ok("Sortie refusée.".to_string())
                            });
                        }
                    })>
                    "Refuser la sortie"
                </Bouton>
            </div>
        })}
        {move || (actions.clore && moteur.get().peut_pointer_internat()).then(|| view! {
            <Selection id="grp-bilan" libelle="Bilan de la sortie" valeur=bilan options=options(&BILANS, "— bilan —") erreur=erreur_de(erreurs, "grp-bilan")/>
            <Bouton variante=Variante::Primaire en_cours=ecriture.en_cours
                on_click=Callback::new(move |_| match composer_cloture(&bilan.get_untracked()) {
                    Err(e) => erreurs.set(e),
                    Ok(corps) => {
                        erreurs.set(Vec::new());
                        ecriture.lancer(async move {
                            session::client().clore_groupe_internat(id, &corps).await?;
                            Ok("Sortie close.".to_string())
                        });
                    }
                })>
                "Clore la sortie"
            </Bouton>
        })}
        {move || (actions.annuler && moteur.get().peut_pointer_internat()).then(|| view! {
            <Selection id="grp-annul" libelle="Motif d'annulation" valeur=motif_annul options=options(&MOTIFS_ANNULATION, "— motif —")/>
            <Bouton variante=Variante::Discret en_cours=ecriture.en_cours
                on_click=Callback::new(move |_| match composer_annulation(&motif_annul.get_untracked()) {
                    Err(e) => erreurs.set(e),
                    Ok(corps) => {
                        erreurs.set(Vec::new());
                        ecriture.lancer(async move {
                            session::client().annuler_groupe_internat(id, &corps).await?;
                            Ok("Sortie annulée : les familles sont prévenues.".to_string())
                        });
                    }
                })>
                "Annuler la sortie"
            </Bouton>
        })}
    }
}
