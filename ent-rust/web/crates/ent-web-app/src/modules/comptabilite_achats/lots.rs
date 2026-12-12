//! Lots de paiement fournisseurs et virement SEPA (CG7a) : `/web/comptabilite/paiements-fournisseurs`. Factures à payer
//! (exclusions dites), préparation d'un lot, validation (double au-delà du seuil de lot, avec ré-authentification), fichier de
//! virement, remise. **Un lot « généré » mais non remis n'est jamais « payé »** : l'écran le dit. Le serveur décide : droits
//! `paiements_fournisseurs.*`, valideur différent du préparateur et de l'autre valideur, IBAN validé hors carence. Aucun IBAN
//! complet n'est affiché ; le mot de passe de ré-authentification n'est ni gardé ni affiché.

use ent_types::comptabilite_achats::{FacturePayableDto, LotDetailDto, LotPaiementDto};
use ent_web_api::ApiError;
use ent_web_ui::{Bouton, Case, ChampTexte, EnTetePage, EtatVide, Selection, Squelette, Variante};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::commun::{a_un, message_section, ActionMotif};
use super::modele::*;
use crate::modules::finances::modele::euros;
use crate::noyau::coquille::use_droits_moteur;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::telechargement::enregistrer_telechargement;

#[component]
pub fn PagePaiementsFournisseurs() -> impl IntoView {
    let moteur = use_droits_moteur();
    let version = RwSignal::new(0u32);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| version.update(|v| *v += 1)));
    let etat = RwSignal::new(String::new());
    let choisi = RwSignal::new(None::<Uuid>);
    let lots = LocalResource::new(move || {
        let _ = version.get();
        let e = etat.get();
        async move { session::client().ach_lots(Some(e.as_str())).await }
    });
    let etats = vec![
        (String::new(), "Tous les états".to_string()),
        ("brouillon".to_string(), "Brouillons".to_string()),
        ("a_valider".to_string(), "À valider".to_string()),
        ("valide".to_string(), "Validés".to_string()),
        (
            "genere".to_string(),
            "Fichier généré, non remis".to_string(),
        ),
        ("remis".to_string(), "Remis".to_string()),
        ("annule".to_string(), "Annulés".to_string()),
    ];
    view! {
        <Title text="Paiements fournisseurs"/>
        <EnTetePage
            surtitre="Comptabilité".to_string()
            titre="Paiements fournisseurs".to_string()
            sous_titre="Factures à payer, lots de virement SEPA et double validation. Un fichier généré n'est pas un paiement : il faut le remettre.".to_string()
        />
        <RetourEcriture ecriture=ecriture/>
        <Emetteur version=version ecriture=ecriture/>
        {move || moteur.get().a("paiements_fournisseurs.preparer").then(|| view! { <APayer version=version ecriture=ecriture/> })}
        <section aria-labelledby="ach-l-liste">
            <h2 id="ach-l-liste" class="vs-section-titre">"Lots de paiement"</h2>
            <Selection id="ach-l-etat" libelle="État" valeur=etat options=etats/>
            {move || match lots.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des lots…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| lots.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun lot" message="Préparez un lot à partir des factures à payer."/> }.into_any(),
                Some(Ok(l)) => view! { <ListeLots lots=l choisi=choisi/> }.into_any(),
            }}
        </section>
        {move || choisi.get().map(|id| view! { <FicheLot id=id version=version ecriture=ecriture choisi=choisi/> })}
    }
}

#[component]
fn Emetteur(version: RwSignal<u32>, ecriture: Ecriture) -> impl IntoView {
    let moteur = use_droits_moteur();
    let emetteur = LocalResource::new(move || {
        let _ = version.get();
        async { session::client().ach_emetteur().await }
    });
    view! {
        <section aria-labelledby="ach-l-emetteur">
            <h2 id="ach-l-emetteur" class="vs-section-titre">"Compte émetteur des virements"</h2>
            {move || match emetteur.get() {
                None => view! { <Squelette lignes=1 libelle="Chargement du compte émetteur…"/> }.into_any(),
                Some(Err(e)) => view! { <p class="texte-attenue">{message_section("Compte émetteur", &e)}</p> }.into_any(),
                Some(Ok(None)) => view! { <p role="status">"Aucun compte émetteur défini : aucun lot ne peut être préparé."</p> }.into_any(),
                Some(Ok(Some(e))) => view! { <p>{format!("{} · {}", e.libelle, e.iban_masque)}</p> }.into_any(),
            }}
            {move || moteur.get().a("comptabilite.parametrer").then(|| view! { <DefinirEmetteur ecriture=ecriture/> })}
        </section>
    }
}

#[component]
fn DefinirEmetteur(ecriture: Ecriture) -> impl IntoView {
    let libelle = RwSignal::new(String::new());
    let iban = RwSignal::new(String::new());
    let bic = RwSignal::new(String::new());
    let titulaire = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    view! {
        <details>
            <summary>"Définir le compte émetteur"</summary>
            <p class="texte-attenue">"L'IBAN est scellé à l'enregistrement : seul son masque est ensuite affiché."</p>
            <ChampTexte id="ach-em-libelle" libelle="Libellé du compte" valeur=libelle/>
            <ChampTexte id="ach-em-iban" libelle="IBAN" valeur=iban autocomplete="off"/>
            <ChampTexte id="ach-em-bic" libelle="BIC (facultatif)" valeur=bic/>
            <ChampTexte id="ach-em-titulaire" libelle="Titulaire" valeur=titulaire/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_emetteur(&libelle.get_untracked(), &iban.get_untracked(), &bic.get_untracked(), &titulaire.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(b) => {
                        erreur.set(None);
                        iban.set(String::new());
                        ecriture.lancer(async move {
                            let e = session::client().ach_definir_emetteur(&b).await?;
                            Ok(format!("Compte émetteur {} enregistré.", e.iban_masque))
                        })
                    }
                }
            })>"Enregistrer le compte"</Bouton>
        </details>
    }
}

#[component]
fn APayer(version: RwSignal<u32>, ecriture: Ecriture) -> impl IntoView {
    let horizon = RwSignal::new(String::new());
    let execution = RwSignal::new(String::new());
    let cochees = RwSignal::new(Vec::<Uuid>::new());
    let erreur = RwSignal::new(None::<String>);
    let a_payer = LocalResource::new(move || {
        let _ = version.get();
        let h = horizon.get();
        async move {
            let jours = h
                .trim()
                .parse::<i64>()
                .ok()
                .filter(|j| (1..=365).contains(j));
            session::client().ach_a_payer(jours).await
        }
    });
    view! {
        <section aria-labelledby="ach-l-apayer">
            <h2 id="ach-l-apayer" class="vs-section-titre">"Factures à payer"</h2>
            <p class="texte-attenue">"Les factures dont l'échéance tombe dans l'horizon et qui ont reçu leur bon à payer. Une facture sans IBAN validé hors carence, ou déjà dans un lot, ne peut pas partir."</p>
            <ChampTexte id="ach-l-horizon" libelle="Horizon en jours (vide : réglage de l'établissement)" valeur=horizon inputmode="numeric"/>
            {move || match a_payer.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des factures à payer…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| a_payer.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Rien à payer" message="Aucune facture à échéance dans cet horizon."/> }.into_any(),
                Some(Ok(l)) => view! { <TableauAPayer factures=l cochees=cochees execution=execution erreur=erreur ecriture=ecriture/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn TableauAPayer(
    factures: Vec<FacturePayableDto>,
    cochees: RwSignal<Vec<Uuid>>,
    execution: RwSignal<String>,
    erreur: RwSignal<Option<String>>,
    ecriture: Ecriture,
) -> impl IntoView {
    let affichees = StoredValue::new(factures.clone());
    // Une sélection ne survit pas à un rechargement : on repart de zéro.
    cochees.set(Vec::new());
    view! {
        <ul class="voy-liste voy-liste--simple">
            {factures.into_iter().map(|f| {
                let id = f.facture_id;
                let coche = RwSignal::new(false);
                Effect::new(move |_| {
                    let c = coche.get();
                    cochees.update(|v| {
                        v.retain(|x| *x != id);
                        if c { v.push(id); }
                    });
                });
                let texte = format!("{} · {} · échéance {} · {}", f.numero, f.fournisseur_nom, jour(f.date_echeance), euros(f.montant_centimes));
                let exclusion = f.exclusion.as_deref().map(libelle_exclusion);
                view! {
                    <li class="voy-ligne">
                        <Case id=format!("ach-l-sel-{id}") libelle=texte coche=coche desactive=!f.payable/>
                        {exclusion.map(|e| view! { <span class="texte-attenue">{format!("Ne peut pas partir : {e}.")}</span> })}
                    </li>
                }
            }).collect_view()}
        </ul>
        <p aria-live="polite">{move || {
            let l = affichees.get_value();
            let c = cochees.get();
            let masquees = nb_cochees_masquees(&l, &c);
            format!(
                "{} facture(s) retenue(s) pour {}{}",
                factures_a_envoyer(&l, &c).len(),
                euros(total_selection(&l, &c)),
                if masquees > 0 { format!(" ; {masquees} sélection(s) masquée(s) ou non payable(s) ignorée(s)") } else { String::new() }
            )
        }}</p>
        <ChampTexte id="ach-l-execution" libelle="Date d'exécution demandée (vide : prochain jour ouvré)" valeur=execution genre="date"/>
        {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
        <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
            match composer_preparation_lot(&execution.get_untracked(), &affichees.get_value(), &cochees.get_untracked()) {
                Err(m) => erreur.set(Some(m)),
                Ok(b) => {
                    erreur.set(None);
                    ecriture.lancer(async move {
                        let d = session::client().ach_preparer_lot(&b).await?;
                        Ok(format!("Lot {} préparé en brouillon : {} paiement(s), {}.", d.lot.numero, d.lot.nb_paiements, euros(d.lot.total_centimes)))
                    })
                }
            }
        })>"Préparer un lot"</Bouton>
    }
}

#[component]
fn ListeLots(lots: Vec<LotPaiementDto>, choisi: RwSignal<Option<Uuid>>) -> impl IntoView {
    view! {
        <ul class="voy-liste voy-liste--simple">
            {lots.into_iter().map(|l| {
                let id = l.id;
                let texte = phrase_lot(&l);
                view! {
                    <li class="voy-ligne">
                        <span>{texte}</span>
                        <Bouton variante=Variante::Secondaire libelle_accessible=format!("Ouvrir le lot {}", l.numero) on_click=Callback::new(move |_| choisi.set(Some(id)))>"Ouvrir"</Bouton>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

#[component]
fn FicheLot(
    id: Uuid,
    version: RwSignal<u32>,
    ecriture: Ecriture,
    choisi: RwSignal<Option<Uuid>>,
) -> impl IntoView {
    let detail = LocalResource::new(move || {
        let _ = version.get();
        async move { session::client().ach_lot(id).await }
    });
    view! {
        <section aria-labelledby="ach-l-fiche">
            <h2 id="ach-l-fiche" class="vs-section-titre">"Lot de paiement"</h2>
            <Bouton variante=Variante::Discret on_click=Callback::new(move |_| choisi.set(None))>"Fermer"</Bouton>
            {move || match detail.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement du lot…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| detail.refetch())/> }.into_any(),
                Some(Ok(d)) => view! { <DetailLot d=d ecriture=ecriture/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn DetailLot(d: LotDetailDto, ecriture: Ecriture) -> impl IntoView {
    let moteur = use_droits_moteur();
    let l = d.lot.clone();
    let id = l.id;
    let a = actions_lot(&l.etat);
    let entete = phrase_lot(&l);
    let etape = phrase_etape_lot(&l);
    let emetteur = format!(
        "Compte émetteur : {} · {}",
        l.emetteur_libelle, l.emetteur_iban_masque
    );
    let empreinte = l.fichier_sha256.clone();
    let reference = l.reference_remise.clone();
    let comptabilises = d.nb_paiements_comptabilises;
    let remis = l.etat == "remis";
    view! {
        <p>{entete}</p>
        <p role="status">{etape}</p>
        <p class="texte-attenue">{emetteur}</p>
        {empreinte.map(|e| view! { <p class="texte-attenue">{format!("Empreinte du fichier (SHA-256) : {e}")}</p> })}
        {reference.map(|r| view! { <p class="texte-attenue">{format!("Référence de remise : {r}")}</p> })}
        {remis.then(|| view! { <p>{format!("{comptabilises} paiement(s) comptabilisé(s).")}</p> })}
        <h3>"Paiements du lot"</h3>
        <ul class="voy-liste voy-liste--simple">
            {d.lignes.iter().map(|x| view! {
                <li class="voy-ligne">{format!("{}. {} · facture {} · {} · {}", x.rang, x.fournisseur_nom, x.facture_numero, euros(x.montant_centimes), x.iban_masque)}</li>
            }).collect_view()}
        </ul>
        <div class="ach-actions">
            {move || (a.soumettre && moteur.get().a("paiements_fournisseurs.preparer")).then(|| view! {
                <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    ecriture.lancer(async move {
                        session::client().ach_soumettre_lot(id).await?;
                        Ok("Lot soumis à validation.".to_string())
                    })
                })>"Soumettre à validation"</Bouton>
            })}
            {move || (a.valider && a_un(&moteur.get(), &["paiements_fournisseurs.valider", "budget.voter"])).then(|| view! { <ValiderLot id=id ecriture=ecriture/> })}
            {move || (a.fichier && moteur.get().a("paiements_fournisseurs.valider")).then(|| view! {
                <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    ecriture.lancer(async move {
                        let f = session::client().ach_fichier_lot(id).await?;
                        let nom = nom_fichier_sur(&f.nom);
                        enregistrer_telechargement(&nom, "application/xml", f.contenu.as_bytes())
                            .map_err(ApiError::Invalide)?;
                        Ok(format!("Fichier {nom} généré (SHA-256 {}). Il n'est pas encore remis : aucun paiement n'est enregistré.", f.sha256))
                    })
                })>"Générer et télécharger le fichier de virement"</Bouton>
            })}
            {move || (a.remettre && moteur.get().a("paiements_fournisseurs.valider")).then(|| view! { <RemettreLot id=id ecriture=ecriture/> })}
            {move || (a.annuler && a_un(&moteur.get(), &["paiements_fournisseurs.preparer", "paiements_fournisseurs.valider"])).then(|| view! {
                <ActionMotif id=format!("ach-l-annuler-{id}") libelle="Annuler le lot" variante=Variante::Danger ecriture=ecriture
                    on_valider=Callback::new(move |m: String| {
                        ecriture.lancer(async move {
                            session::client().ach_annuler_lot(id, Some(&m)).await?;
                            Ok("Lot annulé : les factures redeviennent disponibles.".to_string())
                        })
                    })/>
            })}
        </div>
    }
}

#[component]
fn ValiderLot(id: Uuid, ecriture: Ecriture) -> impl IntoView {
    let mot_de_passe = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    view! {
        <details>
            <summary>"Valider le lot"</summary>
            <p class="texte-attenue">"Vous vous réauthentifiez par votre mot de passe. Vous ne pouvez pas valider un lot que vous avez préparé, ni donner les deux validations."</p>
            <ChampTexte id=format!("ach-l-mdp-{id}") libelle="Votre mot de passe actuel" valeur=mot_de_passe genre="password" autocomplete="current-password"/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                let mdp = mot_de_passe.get_untracked();
                if mdp.is_empty() {
                    erreur.set(Some("Saisissez votre mot de passe pour valider.".into()));
                    return;
                }
                erreur.set(None);
                mot_de_passe.set(String::new());
                ecriture.lancer(async move {
                    let d = session::client().ach_valider_lot(id, &mdp).await?;
                    Ok(format!("Validation enregistrée : lot {}.", libelle_etat_lot(&d.lot.etat).to_lowercase()))
                })
            })>"Valider"</Bouton>
        </details>
    }
}

#[component]
fn RemettreLot(id: Uuid, ecriture: Ecriture) -> impl IntoView {
    let reference = RwSignal::new(String::new());
    view! {
        <details>
            <summary>"Marquer comme remis à la banque"</summary>
            <p class="texte-attenue">"À faire seulement une fois le fichier déposé auprès de la banque : les paiements sont alors enregistrés et les factures passent en payées."</p>
            <ChampTexte id=format!("ach-l-ref-{id}") libelle="Référence de remise (facultatif)" valeur=reference/>
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                let r = reference.get_untracked().trim().to_string();
                ecriture.lancer(async move {
                    let r = (!r.is_empty()).then_some(r);
                    let d = session::client().ach_remettre_lot(id, r.as_deref()).await?;
                    Ok(format!("Lot remis : {} paiement(s) enregistré(s).", d.nb_paiements_comptabilises))
                })
            })>"Confirmer la remise"</Bouton>
        </details>
    }
}
