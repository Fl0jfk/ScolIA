//! Demandes d'achat, commandes et réceptions, reliquats et contrats (CG3, CG4) : `/web/comptabilite/achats`.
//! Le demandeur voit ses demandes et le disponible de **ses** enveloppes ; le valideur sa file ; le comptable les commandes et les
//! réceptions. Le serveur décide : circuit (responsable puis direction), personne ne valide sa propre demande, deux devis au-delà
//! du seuil, dépassement décidé et tracé (pas interdit), engagement à la commande.

use ent_types::comptabilite_achats::{
    CommandeDetailDto, CommandeDto, DemandeDetailDto, DemandeDto,
};
use ent_web_api::ApiError;
use ent_web_ui::{
    Bouton, Case, ChampTexte, EnTetePage, EtatVide, OptionSegment, Segmente, Selection, Squelette,
    Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::commun::{a_un, message_section, ActionMotif, EditeurLignes, Lignes};
use super::modele::*;
use crate::modules::finances::modele::euros;
use crate::noyau::coquille::use_droits_moteur;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;

#[component]
pub fn PageAchats() -> impl IntoView {
    let section = RwSignal::new("demandes".to_string());
    let version = RwSignal::new(0u32);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| version.update(|v| *v += 1)));
    let options = vec![
        OptionSegment::new("demandes", "Demandes d'achat"),
        OptionSegment::new("commandes", "Commandes"),
        OptionSegment::new("reliquats", "Livraisons attendues"),
        OptionSegment::new("contrats", "Contrats"),
    ];
    view! {
        <Title text="Achats"/>
        <EnTetePage
            surtitre="Comptabilité".to_string()
            titre="Achats".to_string()
            sous_titre="De la demande à la réception : le disponible de l'enveloppe, le circuit de validation, la commande et ce qui reste à livrer.".to_string()
        />
        <RetourEcriture ecriture=ecriture/>
        <Segmente nom="ach-section" legende="Section" options=options valeur=section/>
        {move || match section.get().as_str() {
            "commandes" => view! { <Commandes version=version ecriture=ecriture/> }.into_any(),
            "reliquats" => view! { <Reliquats version=version/> }.into_any(),
            "contrats" => view! { <Contrats version=version/> }.into_any(),
            _ => view! { <Demandes version=version ecriture=ecriture/> }.into_any(),
        }}
    }
}

// ───────────────────────── demandes ─────────────────────────

#[component]
fn Demandes(version: RwSignal<u32>, ecriture: Ecriture) -> impl IntoView {
    let moteur = use_droits_moteur();
    let portee = RwSignal::new("mes".to_string());
    let etat = RwSignal::new(String::new());
    let choisie = RwSignal::new(None::<Uuid>);
    let liste = LocalResource::new(move || {
        let _ = version.get();
        let (p, e) = (portee.get(), etat.get());
        async move {
            session::client()
                .ach_demandes(Some(p.as_str()), Some(e.as_str()))
                .await
        }
    });
    let portees = vec![
        ("mes".to_string(), "Mes demandes".to_string()),
        ("a_valider".to_string(), "À ma validation".to_string()),
        (
            "toutes".to_string(),
            "Toutes (droit de valider ou de commander)".to_string(),
        ),
    ];
    let etats = vec![
        (String::new(), "Tous les états".to_string()),
        ("brouillon".to_string(), "Brouillons".to_string()),
        ("soumise".to_string(), "Soumises".to_string()),
        ("a_completer".to_string(), "À compléter".to_string()),
        ("validee".to_string(), "Validées".to_string()),
        ("refusee".to_string(), "Refusées".to_string()),
        ("commandee".to_string(), "Commandées".to_string()),
        ("annulee".to_string(), "Annulées".to_string()),
    ];
    view! {
        {move || moteur.get().a("achats.demander").then(|| view! { <NouvelleDemande ecriture=ecriture/> })}
        <section aria-labelledby="ach-d-liste">
            <h2 id="ach-d-liste" class="vs-section-titre">"Demandes d'achat"</h2>
            <Selection id="ach-d-portee" libelle="Afficher" valeur=portee options=portees/>
            <Selection id="ach-d-etat" libelle="État" valeur=etat options=etats/>
            {move || match liste.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des demandes…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucune demande" message="Rien ne correspond à ce filtre."/> }.into_any(),
                Some(Ok(l)) => view! { <ListeDemandes demandes=l choisie=choisie/> }.into_any(),
            }}
        </section>
        {move || choisie.get().map(|id| view! { <FicheDemande id=id version=version ecriture=ecriture choisie=choisie/> })}
    }
}

#[component]
fn ListeDemandes(demandes: Vec<DemandeDto>, choisie: RwSignal<Option<Uuid>>) -> impl IntoView {
    view! {
        <ul class="voy-liste voy-liste--simple">
            {demandes.into_iter().map(|d| {
                let id = d.id;
                let texte = phrase_demande(&d);
                let circuit = phrase_circuit(&d);
                view! {
                    <li class="voy-ligne">
                        <span>{texte}</span>
                        {(!circuit.is_empty()).then(|| view! { <span class="texte-attenue">{circuit}</span> })}
                        {d.depassement.then(|| view! { <span role="status">"Dépassement du disponible"</span> })}
                        <Bouton variante=Variante::Secondaire libelle_accessible=format!("Ouvrir la demande {}", d.numero) on_click=Callback::new(move |_| choisie.set(Some(id)))>"Ouvrir"</Bouton>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

#[component]
fn NouvelleDemande(ecriture: Ecriture) -> impl IntoView {
    let objet = RwSignal::new(String::new());
    let fournisseur = RwSignal::new(String::new());
    let suggere = RwSignal::new(String::new());
    let souhaitee = RwSignal::new(String::new());
    let lieu = RwSignal::new(String::new());
    let justification = RwSignal::new(String::new());
    let lignes = Lignes::nouveau();
    let erreur = RwSignal::new(None::<String>);
    let fournisseurs = LocalResource::new(|| async {
        session::client()
            .ach_fournisseurs(Some("actif"), None)
            .await
    });
    view! {
        <section aria-labelledby="ach-d-nouvelle">
            <h2 id="ach-d-nouvelle" class="vs-section-titre">"Nouvelle demande"</h2>
            <details>
                <summary>"Faire une demande d'achat"</summary>
                <p class="texte-attenue">"La demande est d'abord un brouillon. Au moment de la soumettre, l'écran vous montre le disponible de l'enveloppe, les doublons probables et les devis exigés."</p>
                <ChampTexte id="ach-d-objet" libelle="Objet" valeur=objet requis=true/>
                {move || {
                    let options: Vec<(String, String)> = std::iter::once((String::new(), "Aucun (à suggérer ci-dessous)".to_string()))
                        .chain(
                            fournisseurs.get().and_then(Result::ok).unwrap_or_default().into_iter()
                                .map(|f| (f.id.to_string(), format!("{} · {}", f.numero, f.raison_sociale))),
                        )
                        .collect();
                    view! { <Selection id="ach-d-fournisseur" libelle="Fournisseur connu" valeur=fournisseur options=options/> }
                }}
                <ChampTexte id="ach-d-suggere" libelle="Fournisseur suggéré (s'il n'est pas dans la liste)" valeur=suggere/>
                <ChampTexte id="ach-d-date" libelle="Date souhaitée" valeur=souhaitee genre="date"/>
                <ChampTexte id="ach-d-lieu" libelle="Lieu de livraison" valeur=lieu/>
                <ChampTexte id="ach-d-justif" libelle="Justification" valeur=justification/>
                <EditeurLignes prefixe="ach-d-l" lignes=lignes/>
                <p aria-live="polite">{move || format!("Total HT indicatif : {}", euros(total_ht_saisi(&lignes.saisies())))}</p>
                {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
                <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    match composer_demande(
                        &objet.get_untracked(), &fournisseur.get_untracked(), &suggere.get_untracked(), &souhaitee.get_untracked(),
                        &lieu.get_untracked(), &justification.get_untracked(), &lignes.saisies_sans_suivi(),
                    ) {
                        Err(m) => erreur.set(Some(m)),
                        Ok(b) => {
                            erreur.set(None);
                            ecriture.lancer(async move {
                                let d = session::client().ach_creer_demande(&b).await?;
                                Ok(format!("Demande {} enregistrée en brouillon.", d.demande.numero))
                            })
                        }
                    }
                })>"Enregistrer le brouillon"</Bouton>
            </details>
        </section>
    }
}

#[component]
fn FicheDemande(
    id: Uuid,
    version: RwSignal<u32>,
    ecriture: Ecriture,
    choisie: RwSignal<Option<Uuid>>,
) -> impl IntoView {
    let detail = LocalResource::new(move || {
        let _ = version.get();
        async move { session::client().ach_demande(id).await }
    });
    view! {
        <section aria-labelledby="ach-d-fiche">
            <h2 id="ach-d-fiche" class="vs-section-titre">"Demande"</h2>
            <Bouton variante=Variante::Discret on_click=Callback::new(move |_| choisie.set(None))>"Fermer"</Bouton>
            {move || match detail.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement de la demande…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| detail.refetch())/> }.into_any(),
                Some(Ok(d)) => view! { <DetailDemande d=d ecriture=ecriture/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn DetailDemande(d: DemandeDetailDto, ecriture: Ecriture) -> impl IntoView {
    let moteur = use_droits_moteur();
    let a = actions_demande(&d.demande.etat);
    let id = d.demande.id;
    let entete = phrase_demande(&d.demande);
    let circuit = phrase_circuit(&d.demande);
    let avertissements = avertissements_controle(&d.controles);
    let disponibles: Vec<String> = d
        .controles
        .disponibles
        .iter()
        .map(phrase_disponible)
        .collect();
    let totaux = format!(
        "{} HT · TVA {} · {} TTC",
        euros(d.demande.total_ht_centimes),
        euros(d.demande.total_tva_centimes),
        euros(d.demande.total_ttc_centimes)
    );
    let derogation = d.demande.derogation_devis_motif.clone();
    view! {
        <p>{entete}</p>
        <p class="texte-attenue">{totaux}</p>
        {(!circuit.is_empty()).then(|| view! { <p>{circuit}</p> })}
        {derogation.map(|m| view! { <p role="status">{format!("Dérogation à la règle des deux devis : {m}")}</p> })}
        <h3>"Lignes"</h3>
        <ul class="voy-liste voy-liste--simple">
            {d.lignes.iter().map(|l| view! {
                <li class="voy-ligne">{format!("{} × {} {} à {} HT · compte {} · {} HT", l.designation, l.quantite, l.unite, euros(l.pu_ht_centimes), l.compte_numero, euros(l.total_ht_centimes))}</li>
            }).collect_view()}
        </ul>
        <h3>"Contrôles"</h3>
        {(!disponibles.is_empty()).then(|| view! {
            <ul class="voy-liste voy-liste--simple">
                {disponibles.into_iter().map(|t| view! { <li>{t}</li> }).collect_view()}
            </ul>
        })}
        {(!avertissements.is_empty()).then(|| view! {
            <ul class="voy-liste voy-liste--simple" role="status">
                {avertissements.into_iter().map(|t| view! { <li>{t}</li> }).collect_view()}
            </ul>
        })}
        <h3>"Devis"</h3>
        {if d.devis.is_empty() {
            view! { <p class="texte-attenue">"Aucun devis joint."</p> }.into_any()
        } else {
            view! {
                <ul class="voy-liste voy-liste--simple">
                    {d.devis.iter().map(|v| view! {
                        <li class="voy-ligne">{format!("{} · {} TTC{}{}", v.libelle, euros(v.montant_ttc_centimes), if v.retenu { " · retenu" } else { "" }, v.piece_reference.as_ref().map(|p| format!(" · pièce {p}")).unwrap_or_default())}</li>
                    }).collect_view()}
                </ul>
            }.into_any()
        }}
        {move || (a.devis && moteur.get().a("achats.demander")).then(|| view! { <AjouterDevis id=id ecriture=ecriture/> })}
        <h3>"Historique"</h3>
        <ul class="voy-liste voy-liste--simple">
            {d.validations.iter().map(|v| view! {
                <li class="voy-ligne">{format!("{} : {}{}", libelle_etape_decision(&v.etape), v.decision.replace('_', " "), v.motif.as_ref().map(|m| format!(" ({m})")).unwrap_or_default())}</li>
            }).collect_view()}
        </ul>
        <div class="ach-actions">
            {move || (a.soumettre && moteur.get().a("achats.demander")).then(|| view! { <Soumettre id=id ecriture=ecriture/> })}
            {move || (a.decider && a_un(&moteur.get(), &["achats.valider", "budget.voter"])).then(|| view! {
                <ValiderDemande id=id ecriture=ecriture/>
                <ActionMotif id=format!("ach-d-refuser-{id}") libelle="Refuser" variante=Variante::Danger ecriture=ecriture
                    on_valider=Callback::new(move |m: String| {
                        ecriture.lancer(async move {
                            session::client().ach_decider_demande(id, "refuser", Some(&m)).await?;
                            Ok("Demande refusée.".to_string())
                        })
                    })/>
                <ActionMotif id=format!("ach-d-renvoyer-{id}") libelle="Renvoyer pour complément" variante=Variante::Secondaire ecriture=ecriture
                    on_valider=Callback::new(move |m: String| {
                        ecriture.lancer(async move {
                            session::client().ach_decider_demande(id, "renvoyer", Some(&m)).await?;
                            Ok("Demande renvoyée au demandeur.".to_string())
                        })
                    })/>
            })}
            {move || (a.annuler && a_un(&moteur.get(), &["achats.demander", "achats.valider"])).then(|| view! {
                <ActionMotif id=format!("ach-d-annuler-{id}") libelle="Annuler la demande" variante=Variante::Discret ecriture=ecriture
                    on_valider=Callback::new(move |m: String| {
                        ecriture.lancer(async move {
                            session::client().ach_decider_demande(id, "annuler", Some(&m)).await?;
                            Ok("Demande annulée.".to_string())
                        })
                    })/>
            })}
        </div>
    }
}

#[component]
fn AjouterDevis(id: Uuid, ecriture: Ecriture) -> impl IntoView {
    let libelle = RwSignal::new(String::new());
    let montant = RwSignal::new(String::new());
    let piece = RwSignal::new(String::new());
    let retenu = RwSignal::new(false);
    let erreur = RwSignal::new(None::<String>);
    view! {
        <details>
            <summary>"Joindre un devis"</summary>
            <ChampTexte id=format!("ach-dv-lib-{id}") libelle="Fournisseur ou libellé du devis" valeur=libelle/>
            <ChampTexte id=format!("ach-dv-mt-{id}") libelle="Montant TTC (€)" valeur=montant inputmode="decimal"/>
            <ChampTexte id=format!("ach-dv-piece-{id}") libelle="Référence de la pièce (facultatif)" valeur=piece/>
            <Case id=format!("ach-dv-retenu-{id}") libelle="Devis retenu" coche=retenu/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_devis(&libelle.get_untracked(), &montant.get_untracked(), &piece.get_untracked(), retenu.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(b) => {
                        erreur.set(None);
                        ecriture.lancer(async move {
                            session::client().ach_ajouter_devis(id, &b).await?;
                            Ok("Devis ajouté.".to_string())
                        })
                    }
                }
            })>"Ajouter le devis"</Bouton>
        </details>
    }
}

#[component]
fn Soumettre(id: Uuid, ecriture: Ecriture) -> impl IntoView {
    let derogation = RwSignal::new(String::new());
    view! {
        <details>
            <summary>"Soumettre à validation"</summary>
            <p class="texte-attenue">"Au-delà du seuil, deux devis sont exigés. Pour passer outre, expliquez pourquoi (fournisseur unique, urgence…)."</p>
            <ChampTexte id=format!("ach-s-derog-{id}") libelle="Motif de dérogation (facultatif)" valeur=derogation/>
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                let b = composer_soumission(&derogation.get_untracked());
                ecriture.lancer(async move {
                    session::client().ach_soumettre_demande(id, &b).await?;
                    Ok("Demande soumise.".to_string())
                })
            })>"Soumettre"</Bouton>
        </details>
    }
}

#[component]
fn ValiderDemande(id: Uuid, ecriture: Ecriture) -> impl IntoView {
    let motif = RwSignal::new(String::new());
    view! {
        <details>
            <summary>"Valider"</summary>
            <p class="texte-attenue">"Vous ne pouvez pas valider votre propre demande. En cas de dépassement du disponible, la décision se motive : elle est tracée."</p>
            <ChampTexte id=format!("ach-v-motif-{id}") libelle="Motif (obligatoire en cas de dépassement)" valeur=motif/>
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                let m = motif.get_untracked().trim().to_string();
                ecriture.lancer(async move {
                    let motif = (!m.is_empty()).then_some(m);
                    session::client().ach_decider_demande(id, "valider", motif.as_deref()).await?;
                    Ok("Demande validée.".to_string())
                })
            })>"Valider la demande"</Bouton>
        </details>
    }
}

// ───────────────────────── commandes ─────────────────────────

#[component]
fn Commandes(version: RwSignal<u32>, ecriture: Ecriture) -> impl IntoView {
    let moteur = use_droits_moteur();
    let etat = RwSignal::new(String::new());
    let choisie = RwSignal::new(None::<Uuid>);
    let liste = LocalResource::new(move || {
        let _ = version.get();
        let e = etat.get();
        async move { session::client().ach_commandes(Some(e.as_str())).await }
    });
    let etats = vec![
        (String::new(), "Tous les états".to_string()),
        ("emise".to_string(), "Émises".to_string()),
        ("partielle".to_string(), "Reçues en partie".to_string()),
        ("recue".to_string(), "Reçues".to_string()),
        ("close".to_string(), "Closes".to_string()),
        ("annulee".to_string(), "Annulées".to_string()),
    ];
    view! {
        {move || moteur.get().a("achats.commander").then(|| view! {
            <CommanderDemandes version=version ecriture=ecriture/>
            <CommandeUrgence ecriture=ecriture/>
        })}
        <section aria-labelledby="ach-c-liste">
            <h2 id="ach-c-liste" class="vs-section-titre">"Commandes"</h2>
            <Selection id="ach-c-etat" libelle="État" valeur=etat options=etats/>
            {move || match liste.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des commandes…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucune commande" message="Les demandes validées se transforment en bons de commande numérotés."/> }.into_any(),
                Some(Ok(l)) => view! { <ListeCommandes commandes=l choisie=choisie/> }.into_any(),
            }}
        </section>
        {move || choisie.get().map(|id| view! { <FicheCommande id=id version=version ecriture=ecriture choisie=choisie/> })}
    }
}

#[component]
fn ListeCommandes(commandes: Vec<CommandeDto>, choisie: RwSignal<Option<Uuid>>) -> impl IntoView {
    view! {
        <ul class="voy-liste voy-liste--simple">
            {commandes.into_iter().map(|c| {
                let id = c.id;
                let texte = phrase_commande(&c);
                view! {
                    <li class="voy-ligne">
                        <span>{texte}</span>
                        {c.depassement.then(|| view! { <span role="status">"Dépassement du disponible décidé"</span> })}
                        {c.motif_sans_demande.clone().map(|m| view! { <span class="texte-attenue">{format!("Sans demande : {m}")}</span> })}
                        <Bouton variante=Variante::Secondaire libelle_accessible=format!("Ouvrir la commande {}", c.numero) on_click=Callback::new(move |_| choisie.set(Some(id)))>"Ouvrir"</Bouton>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

#[component]
fn CommanderDemandes(version: RwSignal<u32>, ecriture: Ecriture) -> impl IntoView {
    let validees = LocalResource::new(move || {
        let _ = version.get();
        async {
            session::client()
                .ach_demandes(Some("toutes"), Some("validee"))
                .await
        }
    });
    let cochees = RwSignal::new(Vec::<Uuid>::new());
    let livraison = RwSignal::new(String::new());
    let lieu = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    view! {
        <section aria-labelledby="ach-c-depuis">
            <h2 id="ach-c-depuis" class="vs-section-titre">"Commander des demandes validées"</h2>
            {move || match validees.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des demandes validées…"/> }.into_any(),
                Some(Err(e)) => view! { <p class="texte-attenue">{message_section("Demandes validées", &e)}</p> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucune demande validée à commander."</p> }.into_any(),
                Some(Ok(l)) => view! {
                    <p class="texte-attenue">"Cochez des demandes d'un même fournisseur : elles forment une commande. L'engagement budgétaire est pris à la création."</p>
                    <ul class="voy-liste voy-liste--simple">
                        {l.into_iter().map(|d| {
                            let id = d.id;
                            let coche = RwSignal::new(false);
                            Effect::new(move |_| {
                                let c = coche.get();
                                cochees.update(|v| {
                                    v.retain(|x| *x != id);
                                    if c { v.push(id); }
                                });
                            });
                            let texte = format!("{} · {} · {}", phrase_demande(&d), d.fournisseur_numero.clone().unwrap_or_else(|| d.fournisseur_suggere.clone().unwrap_or_else(|| "fournisseur à préciser".to_string())), d.date_souhaitee.map(|j| format!("souhaitée le {}", jour(j))).unwrap_or_default());
                            view! {
                                <li class="voy-ligne">
                                    <Case id=format!("ach-c-sel-{id}") libelle=texte coche=coche/>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any(),
            }}
            <ChampTexte id="ach-c-livraison" libelle="Livraison prévue" valeur=livraison genre="date"/>
            <ChampTexte id="ach-c-lieu" libelle="Lieu de livraison" valeur=lieu/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_commande_demandes(&cochees.get_untracked(), &livraison.get_untracked(), &lieu.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(b) => {
                        erreur.set(None);
                        ecriture.lancer(async move {
                            let c = session::client().ach_creer_commande(&b).await?;
                            Ok(format!("Commande {} créée.", c.commande.numero))
                        })
                    }
                }
            })>"Créer la commande"</Bouton>
        </section>
    }
}

#[component]
fn CommandeUrgence(ecriture: Ecriture) -> impl IntoView {
    let fournisseur = RwSignal::new(String::new());
    let objet = RwSignal::new(String::new());
    let motif = RwSignal::new(String::new());
    let livraison = RwSignal::new(String::new());
    let lieu = RwSignal::new(String::new());
    let lignes = Lignes::nouveau();
    let erreur = RwSignal::new(None::<String>);
    let fournisseurs = LocalResource::new(|| async {
        session::client()
            .ach_fournisseurs(Some("actif"), None)
            .await
    });
    view! {
        <section aria-labelledby="ach-u">
            <h2 id="ach-u" class="vs-section-titre">"Commande sans demande"</h2>
            <details>
                <summary>"Commande d'urgence"</summary>
                <p class="texte-attenue">"Réservée aux urgences : le motif est visible du responsable de l'enveloppe."</p>
                {move || {
                    let options: Vec<(String, String)> = std::iter::once((String::new(), "Choisir…".to_string()))
                        .chain(
                            fournisseurs.get().and_then(Result::ok).unwrap_or_default().into_iter()
                                .map(|f| (f.id.to_string(), format!("{} · {}", f.numero, f.raison_sociale))),
                        )
                        .collect();
                    view! { <Selection id="ach-u-fournisseur" libelle="Fournisseur" valeur=fournisseur options=options/> }
                }}
                <ChampTexte id="ach-u-objet" libelle="Objet" valeur=objet/>
                <ChampTexte id="ach-u-motif" libelle="Motif de l'urgence" valeur=motif/>
                <ChampTexte id="ach-u-livraison" libelle="Livraison prévue" valeur=livraison genre="date"/>
                <ChampTexte id="ach-u-lieu" libelle="Lieu de livraison" valeur=lieu/>
                <EditeurLignes prefixe="ach-u-l" lignes=lignes/>
                {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
                <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    match composer_commande_urgence(
                        &fournisseur.get_untracked(), &objet.get_untracked(), &motif.get_untracked(),
                        &livraison.get_untracked(), &lieu.get_untracked(), &lignes.saisies_sans_suivi(),
                    ) {
                        Err(m) => erreur.set(Some(m)),
                        Ok(b) => {
                            erreur.set(None);
                            ecriture.lancer(async move {
                                let c = session::client().ach_creer_commande(&b).await?;
                                Ok(format!("Commande d'urgence {} créée.", c.commande.numero))
                            })
                        }
                    }
                })>"Créer la commande d'urgence"</Bouton>
            </details>
        </section>
    }
}

#[component]
fn FicheCommande(
    id: Uuid,
    version: RwSignal<u32>,
    ecriture: Ecriture,
    choisie: RwSignal<Option<Uuid>>,
) -> impl IntoView {
    let detail = LocalResource::new(move || {
        let _ = version.get();
        async move { session::client().ach_commande(id).await }
    });
    view! {
        <section aria-labelledby="ach-c-fiche">
            <h2 id="ach-c-fiche" class="vs-section-titre">"Commande"</h2>
            <Bouton variante=Variante::Discret on_click=Callback::new(move |_| choisie.set(None))>"Fermer"</Bouton>
            {move || match detail.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement de la commande…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| detail.refetch())/> }.into_any(),
                Some(Ok(d)) => view! { <DetailCommande d=d ecriture=ecriture/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn DetailCommande(d: CommandeDetailDto, ecriture: Ecriture) -> impl IntoView {
    let moteur = use_droits_moteur();
    let a = actions_commande(&d.commande);
    let id = d.commande.id;
    let entete = phrase_commande(&d.commande);
    let lieu = d.commande.lieu_livraison.clone();
    let prevue = d.commande.date_livraison_prevue.map(jour);
    view! {
        <p>{entete}</p>
        <p class="texte-attenue">{format!(
            "{}{}{}",
            if d.demandes.is_empty() { "Commande d'urgence".to_string() } else { format!("Demandes : {}", d.demandes.join(", ")) },
            prevue.map(|p| format!(" · livraison prévue le {p}")).unwrap_or_default(),
            lieu.map(|l| format!(" · {l}")).unwrap_or_default()
        )}</p>
        {d.commande.envoyee_le.is_some().then(|| view! { <p>"Envoyée au fournisseur."</p> })}
        <h3>"Lignes"</h3>
        <ul class="voy-liste voy-liste--simple">
            {d.lignes.iter().map(|l| view! { <li class="voy-ligne">{phrase_ligne_commande(l)}</li> }).collect_view()}
        </ul>
        <h3>"Engagement budgétaire"</h3>
        <ul class="voy-liste voy-liste--simple">
            {d.engagements.iter().map(|e| view! {
                <li class="voy-ligne">{format!(
                    "Compte {} : engagé {} (initial {}){}",
                    e.compte_numero, euros(e.montant_courant_centimes), euros(e.montant_initial_centimes),
                    e.libere_motif.as_ref().map(|m| format!(" · libéré ({m})")).unwrap_or_default()
                )}</li>
            }).collect_view()}
        </ul>
        <h3>"Réceptions"</h3>
        {if d.receptions.is_empty() {
            view! { <p class="texte-attenue">"Aucune réception."</p> }.into_any()
        } else {
            view! {
                <ul class="voy-liste voy-liste--simple">
                    {d.receptions.iter().map(|r| view! {
                        <li class="voy-ligne">{format!(
                            "{} · {} le {}{}{}",
                            r.numero,
                            if r.nature == "service_fait" { "service fait" } else { "livraison" },
                            jour(r.date_reception),
                            r.bon_livraison_reference.as_ref().map(|b| format!(" · BL {b}")).unwrap_or_default(),
                            if r.lignes.iter().any(|l| l.quantite_ecart > 0) { " · avec écart" } else { "" }
                        )}</li>
                    }).collect_view()}
                </ul>
            }.into_any()
        }}
        <div class="ach-actions">
            {move || (a.envoyer && moteur.get().a("achats.commander")).then(|| view! {
                <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    ecriture.lancer(async move {
                        session::client().ach_envoyer_commande(id).await?;
                        Ok("Commande envoyée au fournisseur.".to_string())
                    })
                })>"Envoyer au fournisseur"</Bouton>
            })}
            {move || (a.solder && moteur.get().a("achats.commander")).then(|| view! {
                <ActionMotif id=format!("ach-c-solder-{id}") libelle="Solder la commande" variante=Variante::Secondaire ecriture=ecriture
                    on_valider=Callback::new(move |m: String| {
                        ecriture.lancer(async move {
                            session::client().ach_decider_commande(id, "solder", Some(&m)).await?;
                            Ok("Commande soldée : l'engagement restant est libéré.".to_string())
                        })
                    })/>
            })}
            {move || (a.annuler && moteur.get().a("achats.commander")).then(|| view! {
                <ActionMotif id=format!("ach-c-annuler-{id}") libelle="Annuler la commande" variante=Variante::Danger ecriture=ecriture
                    on_valider=Callback::new(move |m: String| {
                        ecriture.lancer(async move {
                            session::client().ach_decider_commande(id, "annuler", Some(&m)).await?;
                            Ok("Commande annulée : l'engagement est libéré.".to_string())
                        })
                    })/>
            })}
        </div>
        {move || (a.receptionner && a_un(&moteur.get(), &["achats.commander", "achats.receptionner", "achats.demander"])).then(|| view! { <Reception d=d.clone() ecriture=ecriture/> })}
    }
}

/// Ligne de commande, libellé et zones saisies (conforme, écart, nature de l'écart, commentaire).
type ChampsReception = (
    Uuid,
    String,
    RwSignal<String>,
    RwSignal<String>,
    RwSignal<String>,
    RwSignal<String>,
);

/// Saisie d'une réception : quantités conformes et en écart par ligne, ou « service fait » pour une prestation.
#[component]
fn Reception(d: CommandeDetailDto, ecriture: Ecriture) -> impl IntoView {
    let id = d.commande.id;
    let nature = RwSignal::new("livraison".to_string());
    let jour_reception = RwSignal::new(String::new());
    let bon = RwSignal::new(String::new());
    let commentaire = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    let alertes = RwSignal::new(Vec::<String>::new());
    // Un jeu de signaux par ligne de commande.
    let champs: Vec<ChampsReception> = d
        .lignes
        .iter()
        .map(|l| {
            (
                l.id,
                format!("{} (reste {})", l.designation, l.reste_a_recevoir),
                RwSignal::new(String::new()),
                RwSignal::new(String::new()),
                RwSignal::new(String::new()),
                RwSignal::new(String::new()),
            )
        })
        .collect();
    let champs = StoredValue::new(champs);
    let natures = vec![
        ("livraison".to_string(), "Livraison".to_string()),
        (
            "service_fait".to_string(),
            "Service fait (prestation)".to_string(),
        ),
    ];
    let natures_ecart: Vec<(String, String)> = std::iter::once((String::new(), "—".to_string()))
        .chain(
            NATURES_ECART
                .iter()
                .map(|(c, l)| (c.to_string(), l.to_string())),
        )
        .collect();
    view! {
        <details>
            <summary>"Enregistrer une réception"</summary>
            <p class="texte-attenue">"Seules les commandes dont vous êtes le demandeur se réceptionnent sans le droit de réception. Une quantité reçue au-delà du commandé lève une alerte."</p>
            <Selection id=format!("ach-r-nature-{id}") libelle="Nature" valeur=nature options=natures/>
            <ChampTexte id=format!("ach-r-date-{id}") libelle="Date de réception" valeur=jour_reception genre="date"/>
            <ChampTexte id=format!("ach-r-bl-{id}") libelle="Référence du bon de livraison" valeur=bon/>
            <ChampTexte id=format!("ach-r-comm-{id}") libelle="Commentaire" valeur=commentaire/>
            {move || (nature.get() == "livraison").then(|| view! {
                <ul class="voy-liste">
                    {champs.get_value().into_iter().map(|(lid, libelle, conforme, ecart, nat, com)| view! {
                        <li class="ach-ligne">
                            <p>{libelle}</p>
                            <ChampTexte id=format!("ach-r-conf-{lid}") libelle="Quantité conforme" valeur=conforme inputmode="numeric"/>
                            <ChampTexte id=format!("ach-r-ecart-{lid}") libelle="Quantité en écart" valeur=ecart inputmode="numeric"/>
                            <Selection id=format!("ach-r-nat-{lid}") libelle="Nature de l'écart" valeur=nat options=natures_ecart.clone()/>
                            <ChampTexte id=format!("ach-r-lc-{lid}") libelle="Commentaire de la ligne" valeur=com/>
                        </li>
                    }).collect_view()}
                </ul>
            })}
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                let saisies: Vec<LigneReceptionSaisie> = champs.get_value().into_iter().map(|(lid, _, c, e, n, k)| LigneReceptionSaisie {
                    ligne_id: Some(lid),
                    conforme: c.get_untracked(),
                    ecart: e.get_untracked(),
                    nature_ecart: n.get_untracked(),
                    commentaire: k.get_untracked(),
                }).collect();
                match composer_reception(&nature.get_untracked(), &jour_reception.get_untracked(), &bon.get_untracked(), &commentaire.get_untracked(), &saisies) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(b) => {
                        erreur.set(None);
                        ecriture.lancer(async move {
                            let r = session::client().ach_enregistrer_reception(id, &b).await?;
                            alertes.set(r.alertes.clone());
                            Ok(format!("Réception {} enregistrée : commande {}.", r.reception.numero, libelle_etat_commande(&r.commande_etat).to_lowercase()))
                        })
                    }
                }
            })>"Enregistrer la réception"</Bouton>
            {move || {
                let a = alertes.get();
                (!a.is_empty()).then(|| view! {
                    <ul class="voy-liste voy-liste--simple" role="status">
                        {a.into_iter().map(|t| view! { <li>{t}</li> }).collect_view()}
                    </ul>
                })
            }}
        </details>
    }
}

// ───────────────────────── livraisons attendues et contrats ─────────────────────────

#[component]
fn Reliquats(version: RwSignal<u32>) -> impl IntoView {
    let liste = LocalResource::new(move || {
        let _ = version.get();
        async { session::client().ach_reliquats().await }
    });
    view! {
        <section aria-labelledby="ach-rq">
            <h2 id="ach-rq" class="vs-section-titre">"Livraisons attendues"</h2>
            <p class="texte-attenue">"Ce qui reste à recevoir. Une relance au fournisseur est proposée quand la date prévue est dépassée."</p>
            {move || match liste.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des livraisons attendues…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Rien à recevoir" message="Toutes les commandes envoyées sont livrées."/> }.into_any(),
                Some(Ok(l)) => view! {
                    <ul class="voy-liste voy-liste--simple">
                        {l.iter().map(|r| view! { <li class="voy-ligne">{phrase_reliquat(r)}</li> }).collect_view()}
                    </ul>
                }.into_any(),
            }}
        </section>
    }
}

#[component]
fn Contrats(version: RwSignal<u32>) -> impl IntoView {
    let liste = LocalResource::new(move || {
        let _ = version.get();
        async { session::client().ach_contrats().await }
    });
    let a_echoir = LocalResource::new(move || {
        let _ = version.get();
        async { session::client().ach_contrats_a_echoir(None).await }
    });
    view! {
        <section aria-labelledby="ach-ct">
            <h2 id="ach-ct" class="vs-section-titre">"Contrats et abonnements"</h2>
            {move || match a_echoir.get() {
                Some(Ok(l)) if !l.is_empty() => view! {
                    <p role="status">"Reconduction tacite proche : dernier jour pour résilier"</p>
                    <ul class="voy-liste voy-liste--simple">
                        {l.iter().map(|c| view! { <li class="voy-ligne">{format!("{} · {} : avant le {}", c.numero, c.objet, jour(c.date_limite_resiliation))}</li> }).collect_view()}
                    </ul>
                }.into_any(),
                Some(Err(e)) => view! { <p class="texte-attenue">{message_section("Contrats à échéance", &e)}</p> }.into_any(),
                _ => view! { <span></span> }.into_any(),
            }}
            {move || match liste.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des contrats…"/> }.into_any(),
                Some(Err(ApiError::Interdit(m))) => view! { <p class="texte-attenue">{format!("Contrats : non accessibles ({m}).")}</p> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun contrat" message="Les contrats pluriannuels et leurs échéances apparaissent ici."/> }.into_any(),
                Some(Ok(l)) => view! {
                    <ul class="voy-liste voy-liste--simple">
                        {l.iter().map(|c| view! {
                            <li class="voy-ligne">{format!(
                                "{} · {} · {} · {} HT par échéance · du {} au {}{} · {}",
                                c.numero, c.fournisseur_numero, c.objet, euros(c.montant_echeance_ht_centimes), jour(c.date_debut), jour(c.date_fin),
                                if c.reconduction_tacite { " · reconduction tacite" } else { "" },
                                if c.etat == "resilie" { "résilié" } else { "actif" }
                            )}</li>
                        }).collect_view()}
                    </ul>
                }.into_any(),
            }}
        </section>
    }
}
