//! Factures fournisseurs (CG6) : `/web/comptabilite/factures-fournisseurs`. Dépôt (facture ou avoir), file selon l'état,
//! rapprochement commande ↔ réception ↔ facture, blocages (doublon, IBAN différent), bon à payer, litiges. Le serveur décide :
//! droits `factures_fournisseurs.*`, tolérances, séparation des tâches (le second bon à payer vient d'une autre personne) et
//! écriture d'achat unique par facture validée. L'IBAN imprimé sur la facture n'est jamais utilisé pour payer et n'est pas affiché
//! en clair.

use ent_types::comptabilite_achats::{FactureDetailDto, FactureFournisseurDto};
use ent_web_ui::{Bouton, ChampTexte, EnTetePage, EtatVide, Selection, Squelette, Variante};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::commun::{a_un, ActionMotif, EditeurLignes, Lignes};
use super::modele::*;
use crate::modules::finances::modele::euros;
use crate::noyau::coquille::use_droits_moteur;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;

#[component]
pub fn PageFacturesFournisseurs() -> impl IntoView {
    let moteur = use_droits_moteur();
    let version = RwSignal::new(0u32);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| version.update(|v| *v += 1)));
    let etat = RwSignal::new(String::new());
    let choisie = RwSignal::new(None::<Uuid>);
    let liste = LocalResource::new(move || {
        let _ = version.get();
        let e = etat.get();
        async move { session::client().ach_factures(Some(e.as_str()), None).await }
    });
    let etats = vec![
        (String::new(), "Toutes".to_string()),
        ("a_rapprocher".to_string(), "À rapprocher".to_string()),
        ("rapprochee".to_string(), "Rapprochées".to_string()),
        ("bloquee".to_string(), "Bloquées".to_string()),
        ("litige".to_string(), "En litige".to_string()),
        (
            "bon_a_payer_1".to_string(),
            "Premier bon à payer donné".to_string(),
        ),
        ("bon_a_payer".to_string(), "Bon à payer".to_string()),
        ("payee".to_string(), "Payées".to_string()),
        ("annulee".to_string(), "Annulées".to_string()),
    ];
    view! {
        <Title text="Factures fournisseurs"/>
        <EnTetePage
            surtitre="Comptabilité".to_string()
            titre="Factures fournisseurs".to_string()
            sous_titre="Dépôt, rapprochement avec la commande et la réception, bon à payer et litiges.".to_string()
        />
        <RetourEcriture ecriture=ecriture/>
        {move || moteur.get().a("factures_fournisseurs.deposer").then(|| view! { <Deposer ecriture=ecriture liste=liste/> })}
        <section aria-labelledby="ach-f-liste">
            <h2 id="ach-f-liste" class="vs-section-titre">"Factures"</h2>
            <Selection id="ach-ff-etat" libelle="État" valeur=etat options=etats/>
            {move || match liste.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement des factures…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucune facture" message="Déposez une facture reçue, ou changez le filtre."/> }.into_any(),
                Some(Ok(l)) => view! { <ListeFactures factures=l choisie=choisie/> }.into_any(),
            }}
        </section>
        {move || choisie.get().map(|id| view! { <Fiche id=id version=version ecriture=ecriture choisie=choisie/> })}
    }
}

#[component]
fn ListeFactures(
    factures: Vec<FactureFournisseurDto>,
    choisie: RwSignal<Option<Uuid>>,
) -> impl IntoView {
    view! {
        <ul class="voy-liste voy-liste--simple">
            {factures.into_iter().map(|f| {
                let id = f.id;
                let texte = phrase_facture(&f);
                let blocage = phrase_blocage(&f);
                view! {
                    <li class="voy-ligne">
                        <span>{texte}</span>
                        {blocage.map(|b| view! { <span role="status">{b}</span> })}
                        <Bouton variante=Variante::Secondaire libelle_accessible=format!("Ouvrir la facture {}", f.numero) on_click=Callback::new(move |_| choisie.set(Some(id)))>"Ouvrir"</Bouton>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

#[component]
fn Deposer(
    ecriture: Ecriture,
    liste: LocalResource<Result<Vec<FactureFournisseurDto>, ent_web_api::ApiError>>,
) -> impl IntoView {
    let fournisseur = RwSignal::new(String::new());
    let nature = RwSignal::new("facture".to_string());
    let origine = RwSignal::new(String::new());
    let commande = RwSignal::new(String::new());
    let reference = RwSignal::new(String::new());
    let jour_facture = RwSignal::new(String::new());
    let echeance = RwSignal::new(String::new());
    let iban = RwSignal::new(String::new());
    let piece = RwSignal::new(String::new());
    let lignes = Lignes::nouveau();
    let erreur = RwSignal::new(None::<String>);
    let fournisseurs = LocalResource::new(|| async {
        session::client()
            .ach_fournisseurs(Some("actif"), None)
            .await
    });
    let commandes = LocalResource::new(|| async { session::client().ach_commandes(None).await });
    let natures = vec![
        ("facture".to_string(), "Facture".to_string()),
        ("avoir".to_string(), "Avoir (note de crédit)".to_string()),
    ];
    view! {
        <section aria-labelledby="ach-ff-depot">
            <h2 id="ach-ff-depot" class="vs-section-titre">"Déposer une facture"</h2>
            <details>
                <summary>"Saisir une facture ou un avoir reçu"</summary>
                <p class="texte-attenue">"Le rapprochement avec la commande et la réception se fait ensuite. Un doublon ou un IBAN imprimé différent de l'IBAN validé bloque la facture."</p>
                {move || {
                    let options: Vec<(String, String)> = std::iter::once((String::new(), "Choisir…".to_string()))
                        .chain(
                            fournisseurs.get().and_then(Result::ok).unwrap_or_default().into_iter()
                                .map(|f| (f.id.to_string(), format!("{} · {}", f.numero, f.raison_sociale))),
                        )
                        .collect();
                    view! { <Selection id="ach-ff-fournisseur" libelle="Fournisseur" valeur=fournisseur options=options requis=true/> }
                }}
                <Selection id="ach-ff-nature" libelle="Nature" valeur=nature options=natures/>
                {move || (nature.get() == "avoir").then(|| {
                    let options: Vec<(String, String)> = std::iter::once((String::new(), "Choisir la facture d'origine…".to_string()))
                        .chain(
                            liste.get().and_then(Result::ok).unwrap_or_default().into_iter()
                                .filter(|f| f.nature == "facture")
                                .map(|f| (f.id.to_string(), format!("{} · {} · {}", f.numero, f.fournisseur_nom, f.reference_fournisseur))),
                        )
                        .collect();
                    view! { <Selection id="ach-ff-origine" libelle="Facture d'origine" valeur=origine options=options/> }
                })}
                {move || {
                    let options: Vec<(String, String)> = std::iter::once((String::new(), "Aucune (énergie, eau, téléphone, contrat…)".to_string()))
                        .chain(
                            commandes.get().and_then(Result::ok).unwrap_or_default().into_iter()
                                .map(|c| (c.id.to_string(), format!("{} · {}", c.numero, c.fournisseur_nom))),
                        )
                        .collect();
                    view! { <Selection id="ach-ff-commande" libelle="Commande concernée" valeur=commande options=options/> }
                }}
                <ChampTexte id="ach-ff-ref" libelle="Référence portée par la facture" valeur=reference requis=true/>
                <ChampTexte id="ach-ff-date" libelle="Date de la facture" valeur=jour_facture genre="date" requis=true/>
                <ChampTexte id="ach-ff-echeance" libelle="Échéance (vide : conditions du fournisseur)" valeur=echeance genre="date"/>
                <ChampTexte id="ach-ff-iban" libelle="IBAN imprimé sur la facture (comparé, jamais utilisé pour payer)" valeur=iban autocomplete="off"/>
                <ChampTexte id="ach-ff-piece" libelle="Référence de la pièce (scan)" valeur=piece/>
                <EditeurLignes prefixe="ach-ff-l" lignes=lignes/>
                <p aria-live="polite">{move || format!("Total HT indicatif : {}", euros(total_ht_saisi(&lignes.saisies())))}</p>
                {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
                <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    match composer_facture(
                        &fournisseur.get_untracked(), &nature.get_untracked(), &origine.get_untracked(), &commande.get_untracked(),
                        &reference.get_untracked(), &jour_facture.get_untracked(), &echeance.get_untracked(), &iban.get_untracked(),
                        &piece.get_untracked(), &lignes.saisies_sans_suivi(),
                    ) {
                        Err(m) => erreur.set(Some(m)),
                        Ok(b) => {
                            erreur.set(None);
                            iban.set(String::new());
                            ecriture.lancer(async move {
                                let d = session::client().ach_deposer_facture(&b).await?;
                                let f = d.facture;
                                Ok(match phrase_blocage(&f) {
                                    Some(blocage) => format!("Facture {} déposée. {blocage}", f.numero),
                                    None => format!("Facture {} déposée : {}.", f.numero, libelle_etat_facture(&f.etat).to_lowercase()),
                                })
                            })
                        }
                    }
                })>"Déposer"</Bouton>
            </details>
        </section>
    }
}

#[component]
fn Fiche(
    id: Uuid,
    version: RwSignal<u32>,
    ecriture: Ecriture,
    choisie: RwSignal<Option<Uuid>>,
) -> impl IntoView {
    let detail = LocalResource::new(move || {
        let _ = version.get();
        async move { session::client().ach_facture(id).await }
    });
    view! {
        <section aria-labelledby="ach-ff-fiche">
            <h2 id="ach-ff-fiche" class="vs-section-titre">"Facture"</h2>
            <Bouton variante=Variante::Discret on_click=Callback::new(move |_| choisie.set(None))>"Fermer"</Bouton>
            {move || match detail.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement de la facture…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| detail.refetch())/> }.into_any(),
                Some(Ok(d)) => view! { <Detail d=d ecriture=ecriture/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn Detail(d: FactureDetailDto, ecriture: Ecriture) -> impl IntoView {
    let moteur = use_droits_moteur();
    let f = d.facture.clone();
    let id = f.id;
    let a = actions_facture(&f.etat);
    let entete = phrase_facture(&f);
    let totaux = phrase_totaux_facture(&f);
    let blocage = phrase_blocage(&f);
    let niveau = format!(
        "Bon à payer : {}{}.",
        libelle_niveau(&f.niveau_bap),
        if f.niveau_bap == "direction" {
            " (au-delà du seuil, la direction donne le second accord)"
        } else {
            ""
        }
    );
    let rapprochement = d.rapprochement.as_ref().map(phrase_rapprochement);
    let iban = f.iban_imprime_masque.clone();
    let ecriture_passee = f.ecriture_id.is_some();
    view! {
        <p>{entete}</p>
        <p class="texte-attenue">{totaux}</p>
        {blocage.map(|b| view! { <p role="status">{b}</p> })}
        {iban.map(|m| view! { <p class="texte-attenue">{format!("IBAN imprimé sur le document : {m} (jamais utilisé pour payer)")}</p> })}
        <p>{niveau}</p>
        {ecriture_passee.then(|| view! { <p class="texte-attenue">"L'écriture d'achat est passée (une seule par facture validée)."</p> })}
        {f.annulee_motif.clone().map(|m| view! { <p>{format!("Annulée : {m}")}</p> })}
        <h3>"Lignes"</h3>
        <ul class="voy-liste voy-liste--simple">
            {d.lignes.iter().map(|l| view! {
                <li class="voy-ligne">{format!("{} × {} à {} HT · TVA {} · compte {}", l.designation, l.quantite, euros(l.prix_unitaire_ht_centimes), euros(l.total_tva_centimes), l.compte_numero)}</li>
            }).collect_view()}
        </ul>
        <h3>"Rapprochement"</h3>
        <p>{rapprochement.unwrap_or_else(|| "Pas encore rapprochée.".to_string())}</p>
        {d.litiges.iter().map(|l| {
            let clos = l.clos_le.is_some();
            view! {
                <h3>{if clos { "Litige clos" } else { "Litige en cours" }}</h3>
                <p>{format!(
                    "{}{}{}",
                    l.motif,
                    l.avoir_attendu_centimes.map(|c| format!(" · avoir attendu {}", euros(c))).unwrap_or_default(),
                    l.resolution.as_ref().map(|r| format!(" · résolution : {r}")).unwrap_or_default()
                )}</p>
                <ul class="voy-liste voy-liste--simple">
                    {l.echanges.iter().map(|e| view! { <li>{e.message.clone()}</li> }).collect_view()}
                </ul>
            }
        }).collect_view()}
        <h3>"Décisions"</h3>
        <ul class="voy-liste voy-liste--simple">
            {d.decisions.iter().map(|x| view! { <li class="voy-ligne">{format!("{}{}", x.etape.replace('_', " "), x.motif.as_ref().map(|m| format!(" : {m}")).unwrap_or_default())}</li> }).collect_view()}
        </ul>
        <div class="ach-actions">
            {move || (a.rapprocher && moteur.get().a("factures_fournisseurs.gerer")).then(|| view! {
                <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    ecriture.lancer(async move {
                        let d = session::client().ach_action_facture(id, "rapprocher").await?;
                        Ok(format!("Rapprochement fait : {}.", libelle_etat_facture(&d.facture.etat).to_lowercase()))
                    })
                })>"Rapprocher de la commande"</Bouton>
            })}
            {move || (a.accepter_ecart && moteur.get().a("factures_fournisseurs.gerer")).then(|| view! {
                <ActionMotif id=format!("ach-ff-ecart-{id}") libelle="Accepter l'écart" variante=Variante::Secondaire ecriture=ecriture
                    on_valider=Callback::new(move |m: String| {
                        ecriture.lancer(async move {
                            session::client().ach_decider_facture(id, "accepter-ecart", &m).await?;
                            Ok("Écart accepté : l'engagement s'ajuste.".to_string())
                        })
                    })/>
            })}
            {move || (a.debloquer && moteur.get().a("factures_fournisseurs.valider")).then(|| view! {
                <ActionMotif id=format!("ach-ff-debloquer-{id}") libelle="Débloquer après vérification" variante=Variante::Secondaire ecriture=ecriture
                    on_valider=Callback::new(move |m: String| {
                        ecriture.lancer(async move {
                            session::client().ach_decider_facture(id, "debloquer", &m).await?;
                            Ok("Facture débloquée.".to_string())
                        })
                    })/>
            })}
            {move || (a.bon_a_payer && a_un(&moteur.get(), &["factures_fournisseurs.valider", "budget.voter"])).then(|| view! {
                <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    ecriture.lancer(async move {
                        let d = session::client().ach_action_facture(id, "bon-a-payer").await?;
                        Ok(format!("Bon à payer enregistré : {}.", libelle_etat_facture(&d.facture.etat).to_lowercase()))
                    })
                })>"Donner le bon à payer"</Bouton>
            })}
            {move || (a.litige && moteur.get().a("factures_fournisseurs.gerer")).then(|| view! { <OuvrirLitige id=id ecriture=ecriture/> })}
            {move || (a.echanger && moteur.get().a("factures_fournisseurs.gerer")).then(|| view! { <Echange id=id ecriture=ecriture/> })}
            {move || (a.clore_litige && moteur.get().a("factures_fournisseurs.gerer")).then(|| view! { <CloreLitige id=id ecriture=ecriture/> })}
            {move || (a.annuler && moteur.get().a("factures_fournisseurs.gerer")).then(|| view! {
                <ActionMotif id=format!("ach-ff-annuler-{id}") libelle="Annuler la facture" variante=Variante::Danger ecriture=ecriture
                    on_valider=Callback::new(move |m: String| {
                        ecriture.lancer(async move {
                            session::client().ach_decider_facture(id, "annuler", &m).await?;
                            Ok("Facture annulée.".to_string())
                        })
                    })/>
            })}
        </div>
    }
}

#[component]
fn OuvrirLitige(id: Uuid, ecriture: Ecriture) -> impl IntoView {
    let motif = RwSignal::new(String::new());
    let avoir = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    view! {
        <details>
            <summary>"Ouvrir un litige"</summary>
            <p class="texte-attenue">"La facture sort des échéances : elle ne sera pas payée tant que le litige est ouvert."</p>
            <ChampTexte id=format!("ach-li-motif-{id}") libelle="Motif" valeur=motif/>
            <ChampTexte id=format!("ach-li-avoir-{id}") libelle="Avoir attendu (€, facultatif)" valeur=avoir inputmode="decimal"/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_litige(&motif.get_untracked(), &avoir.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(b) => {
                        erreur.set(None);
                        ecriture.lancer(async move {
                            session::client().ach_ouvrir_litige(id, &b).await?;
                            Ok("Litige ouvert.".to_string())
                        })
                    }
                }
            })>"Ouvrir le litige"</Bouton>
        </details>
    }
}

#[component]
fn Echange(id: Uuid, ecriture: Ecriture) -> impl IntoView {
    let message = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    view! {
        <details>
            <summary>"Consigner un échange"</summary>
            <ChampTexte id=format!("ach-le-msg-{id}") libelle="Échange avec le fournisseur" valeur=message/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_motif(&message.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(m) => {
                        erreur.set(None);
                        message.set(String::new());
                        ecriture.lancer(async move {
                            session::client().ach_echange_litige(id, &m).await?;
                            Ok("Échange consigné.".to_string())
                        })
                    }
                }
            })>"Consigner"</Bouton>
        </details>
    }
}

#[component]
fn CloreLitige(id: Uuid, ecriture: Ecriture) -> impl IntoView {
    let resolution = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    let options: Vec<(String, String)> = std::iter::once((String::new(), "Choisir…".to_string()))
        .chain(
            RESOLUTIONS_LITIGE
                .iter()
                .map(|(c, l)| (c.to_string(), l.to_string())),
        )
        .collect();
    view! {
        <details>
            <summary>"Clore le litige"</summary>
            <Selection id=format!("ach-lc-res-{id}") libelle="Résolution" valeur=resolution options=options/>
            <ChampTexte id=format!("ach-lc-msg-{id}") libelle="Message (facultatif)" valeur=message/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_cloture_litige(&resolution.get_untracked(), &message.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(b) => {
                        erreur.set(None);
                        ecriture.lancer(async move {
                            session::client().ach_clore_litige(id, &b).await?;
                            Ok("Litige clos : la facture revient dans le circuit.".to_string())
                        })
                    }
                }
            })>"Clore le litige"</Bouton>
        </details>
    }
}
