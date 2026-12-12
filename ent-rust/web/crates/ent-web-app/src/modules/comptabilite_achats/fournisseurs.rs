//! Fournisseurs (CG5) : `/web/comptabilite/fournisseurs`. Liste, création (avec doublons), fiche (contacts, vigilance, blocage),
//! IBAN (proposition, contre-appel consigné, validation par un second valideur) et fusion. Le serveur décide : droits
//! `fournisseurs.gerer` et `fournisseurs.iban.valider`, second valideur différent du préparateur, carence avant premier paiement.
//! **Aucun IBAN complet n'est affiché** : le clair part une fois à la proposition et ne revient jamais.

use ent_types::comptabilite_achats::{FournisseurDetailDto, FournisseurDto};
use ent_web_api::ApiError;
use ent_web_ui::{Bouton, Case, ChampTexte, EnTetePage, EtatVide, Selection, Squelette, Variante};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::commun::{message_section, ActionMotif};
use super::modele::*;
use crate::noyau::coquille::use_droits_moteur;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;

#[component]
pub fn PageFournisseurs() -> impl IntoView {
    view! {
        <Title text="Fournisseurs"/>
        <EnTetePage
            surtitre="Comptabilité".to_string()
            titre="Fournisseurs".to_string()
            sous_titre="Fiches, coordonnées bancaires contrôlées, vigilance et doublons. Aucun IBAN complet n'est affiché.".to_string()
        />
        <Contenu/>
    }
}

#[component]
fn Contenu() -> impl IntoView {
    let moteur = use_droits_moteur();
    let version = RwSignal::new(0u32);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| version.update(|v| *v += 1)));
    let etat = RwSignal::new(String::new());
    let recherche = RwSignal::new(String::new());
    let q = RwSignal::new(String::new());
    let choisi = RwSignal::new(None::<Uuid>);
    let liste = LocalResource::new(move || {
        let _ = version.get();
        let (e, q) = (etat.get(), q.get());
        async move {
            session::client()
                .ach_fournisseurs(Some(e.as_str()), Some(q.as_str()))
                .await
        }
    });
    let vigilances = LocalResource::new(move || {
        let _ = version.get();
        async { session::client().ach_vigilances(None).await }
    });
    let doublons = LocalResource::new(move || {
        let _ = version.get();
        async { session::client().ach_doublons().await }
    });
    let etats = vec![
        (String::new(), "Tous les états".to_string()),
        ("actif".to_string(), "Actifs".to_string()),
        ("bloque".to_string(), "Bloqués".to_string()),
        ("archive".to_string(), "Archivés".to_string()),
    ];
    view! {
        <RetourEcriture ecriture=ecriture/>
        {move || moteur.get().a("fournisseurs.gerer").then(|| view! { <NouveauFournisseur ecriture=ecriture/> })}
        <Alertes vigilances=vigilances doublons=doublons/>
        <section aria-labelledby="ach-f-liste">
            <h2 id="ach-f-liste" class="vs-section-titre">"Fournisseurs"</h2>
            <Selection id="ach-f-etat" libelle="État" valeur=etat options=etats/>
            <ChampTexte id="ach-f-q" libelle="Rechercher (nom, numéro, SIREN)" valeur=recherche/>
            <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| q.set(recherche.get_untracked().trim().to_string()))>"Rechercher"</Bouton>
            {move || match liste.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement des fournisseurs…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun fournisseur" message="Créez la première fiche, ou changez le filtre."/> }.into_any(),
                Some(Ok(l)) => view! { <ListeFournisseurs fournisseurs=l choisi=choisi/> }.into_any(),
            }}
        </section>
        {move || choisi.get().map(|id| view! { <Fiche id=id version=version ecriture=ecriture liste=liste choisi=choisi/> })}
    }
}

#[component]
fn Alertes(
    vigilances: LocalResource<Result<Vec<ent_types::comptabilite_achats::VigilanceDto>, ApiError>>,
    doublons: LocalResource<
        Result<
            Vec<(
                ent_types::comptabilite_achats::DoublonFournisseurDto,
                ent_types::comptabilite_achats::DoublonFournisseurDto,
            )>,
            ApiError,
        >,
    >,
) -> impl IntoView {
    view! {
        <section aria-labelledby="ach-f-alertes">
            <h2 id="ach-f-alertes" class="vs-section-titre">"À surveiller"</h2>
            {move || match vigilances.get() {
                None => view! { <Squelette lignes=1 libelle="Chargement des attestations…"/> }.into_any(),
                Some(Err(e)) => view! { <p class="texte-attenue">{message_section("Attestations à échéance", &e)}</p> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucune attestation de vigilance à renouveler prochainement."</p> }.into_any(),
                Some(Ok(l)) => view! {
                    <p>"Attestations à renouveler (aucun paiement tant qu'une attestation exigée est expirée) :"</p>
                    <ul class="voy-liste voy-liste--simple">
                        {l.into_iter().map(|v| view! { <li class="voy-ligne">{format!("{} · {}", v.fournisseur_numero, phrase_vigilance(&v))}</li> }).collect_view()}
                    </ul>
                }.into_any(),
            }}
            {move || match doublons.get() {
                Some(Ok(l)) if !l.is_empty() => view! {
                    <p>"Fournisseurs probablement en double (à fusionner après vérification) :"</p>
                    <ul class="voy-liste voy-liste--simple">
                        {l.into_iter().map(|(a, b)| view! {
                            <li class="voy-ligne">{format!("{} {} et {} {} : {}", a.numero, a.raison_sociale, b.numero, b.raison_sociale, libelle_critere_doublon(&a.critere))}</li>
                        }).collect_view()}
                    </ul>
                }.into_any(),
                Some(Err(e)) => view! { <p class="texte-attenue">{message_section("Doublons probables", &e)}</p> }.into_any(),
                _ => view! { <span></span> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn ListeFournisseurs(
    fournisseurs: Vec<FournisseurDto>,
    choisi: RwSignal<Option<Uuid>>,
) -> impl IntoView {
    view! {
        <ul class="voy-liste voy-liste--simple">
            {fournisseurs.into_iter().map(|f| {
                let id = f.id;
                let iban = if f.iban_en_attente { "IBAN en attente de décision".to_string() } else { texte_iban(&f.iban_valide_masque) };
                let texte = format!("{} · {} · {} · {}", f.numero, f.raison_sociale, libelle_etat_fournisseur(&f.etat), iban);
                view! {
                    <li class="voy-ligne">
                        <span>{texte}</span>
                        <Bouton variante=Variante::Secondaire libelle_accessible=format!("Ouvrir la fiche de {}", f.raison_sociale) on_click=Callback::new(move |_| choisi.set(Some(id)))>"Ouvrir la fiche"</Bouton>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

#[component]
fn NouveauFournisseur(ecriture: Ecriture) -> impl IntoView {
    let raison = RwSignal::new(String::new());
    let siren = RwSignal::new(String::new());
    let siret = RwSignal::new(String::new());
    let tva = RwSignal::new(String::new());
    let courriel = RwSignal::new(String::new());
    let telephone = RwSignal::new(String::new());
    let delai = RwSignal::new(String::new());
    let fin_de_mois = RwSignal::new(false);
    let ignorer = RwSignal::new(false);
    let erreur = RwSignal::new(None::<String>);
    view! {
        <section aria-labelledby="ach-f-nouveau">
            <h2 id="ach-f-nouveau" class="vs-section-titre">"Nouveau fournisseur"</h2>
            <details>
                <summary>"Créer une fiche"</summary>
                <p class="texte-attenue">"Un fournisseur n'est jamais créé automatiquement par la lecture d'une facture. L'IBAN se propose ensuite, depuis la fiche."</p>
                <ChampTexte id="ach-f-raison" libelle="Raison sociale" valeur=raison requis=true/>
                <ChampTexte id="ach-f-siren" libelle="SIREN (9 chiffres)" valeur=siren/>
                <ChampTexte id="ach-f-siret" libelle="SIRET (14 chiffres)" valeur=siret/>
                <ChampTexte id="ach-f-tva" libelle="TVA intracommunautaire" valeur=tva/>
                <ChampTexte id="ach-f-courriel" libelle="Courriel" valeur=courriel genre="email"/>
                <ChampTexte id="ach-f-tel" libelle="Téléphone" valeur=telephone genre="tel"/>
                <ChampTexte id="ach-f-delai" libelle="Délai de règlement (jours)" valeur=delai inputmode="numeric"/>
                <Case id="ach-f-fdm" libelle="Règlement fin de mois" coche=fin_de_mois/>
                <Case id="ach-f-ignorer" libelle="Créer malgré un doublon probable (après vérification)" coche=ignorer/>
                {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
                <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    match composer_fournisseur(
                        &raison.get_untracked(), &siren.get_untracked(), &siret.get_untracked(), &tva.get_untracked(),
                        &courriel.get_untracked(), &telephone.get_untracked(), &delai.get_untracked(),
                        fin_de_mois.get_untracked(), ignorer.get_untracked(),
                    ) {
                        Err(m) => erreur.set(Some(m)),
                        Ok(b) => {
                            erreur.set(None);
                            ecriture.lancer(async move {
                                let f = session::client().ach_creer_fournisseur(&b).await?;
                                Ok(format!("Fournisseur {} créé.", f.fournisseur.numero))
                            })
                        }
                    }
                })>"Créer le fournisseur"</Bouton>
            </details>
        </section>
    }
}

#[component]
fn Fiche(
    id: Uuid,
    version: RwSignal<u32>,
    ecriture: Ecriture,
    liste: LocalResource<Result<Vec<FournisseurDto>, ApiError>>,
    choisi: RwSignal<Option<Uuid>>,
) -> impl IntoView {
    let detail = LocalResource::new(move || {
        let _ = version.get();
        async move { session::client().ach_fournisseur(id).await }
    });
    view! {
        <section aria-labelledby="ach-f-fiche">
            <h2 id="ach-f-fiche" class="vs-section-titre">"Fiche du fournisseur"</h2>
            <Bouton variante=Variante::Discret on_click=Callback::new(move |_| choisi.set(None))>"Fermer la fiche"</Bouton>
            {move || match detail.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement de la fiche…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| detail.refetch())/> }.into_any(),
                Some(Ok(d)) => view! { <DetailFournisseur d=d ecriture=ecriture liste=liste/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn DetailFournisseur(
    d: FournisseurDetailDto,
    ecriture: Ecriture,
    liste: LocalResource<Result<Vec<FournisseurDto>, ApiError>>,
) -> impl IntoView {
    let moteur = use_droits_moteur();
    let f = d.fournisseur.clone();
    let id = f.id;
    let actif = f.etat == "actif";
    let bloque = f.etat == "bloque";
    let ouvert = actif || bloque;
    let carence = f.iban_carence_fin.map(jour);
    let identite = format!(
        "{} · {} · {} · délai {} jour(s){}",
        f.numero,
        f.raison_sociale,
        libelle_etat_fournisseur(&f.etat),
        f.delai_reglement_jours,
        if f.fin_de_mois { " fin de mois" } else { "" }
    );
    let coordonnees = [
        f.siren.as_ref().map(|s| format!("SIREN {s}")),
        f.siret.as_ref().map(|s| format!("SIRET {s}")),
        f.tva_intracom.as_ref().map(|s| format!("TVA {s}")),
        f.courriel.clone(),
        f.telephone.clone(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    view! {
        <p>{identite}</p>
        {(!coordonnees.is_empty()).then(|| view! { <p class="texte-attenue">{coordonnees}</p> })}
        {f.bloque_motif.clone().map(|m| view! { <p role="status">{format!("Bloqué : {m}. Aucune nouvelle commande, paiements retenus.")}</p> })}
        <p>{format!("IBAN validé : {}", texte_iban(&f.iban_valide_masque))}</p>
        {carence.map(|c| view! { <p role="status">{format!("Carence : aucun paiement avant le {c}.")}</p> })}
        {(!d.doublons.is_empty()).then(|| view! {
            <p>"Doublons probables :"</p>
            <ul class="voy-liste voy-liste--simple">
                {d.doublons.iter().map(|x| view! { <li class="voy-ligne">{format!("{} {} : {}", x.numero, x.raison_sociale, libelle_critere_doublon(&x.critere))}</li> }).collect_view()}
            </ul>
        })}
        <h3>"Contacts"</h3>
        {if d.contacts.is_empty() {
            view! { <p class="texte-attenue">"Aucun contact. Un contact enregistré avant la proposition d'IBAN sert au contre-appel."</p> }.into_any()
        } else {
            view! {
                <ul class="voy-liste voy-liste--simple">
                    {d.contacts.iter().filter(|c| c.actif).map(|c| {
                        let cid = c.id;
                        let texte = format!("{}{} · {} · {}", c.nom, if c.principal { " (principal)" } else { "" }, c.telephone.clone().unwrap_or_default(), c.courriel.clone().unwrap_or_default());
                        view! {
                            <li class="voy-ligne">
                                <span>{texte}</span>
                                {move || moteur.get().a("fournisseurs.gerer").then(|| view! {
                                    <Bouton variante=Variante::Discret en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                                        ecriture.lancer(async move {
                                            session::client().ach_retirer_contact(id, cid).await?;
                                            Ok("Contact retiré.".to_string())
                                        })
                                    })>"Retirer"</Bouton>
                                })}
                            </li>
                        }
                    }).collect_view()}
                </ul>
            }.into_any()
        }}
        {move || (ouvert && moteur.get().a("fournisseurs.gerer")).then(|| view! { <AjouterContact id=id ecriture=ecriture/> })}
        <h3>"Coordonnées bancaires"</h3>
        <Banques fournisseur=id banques=d.banques.clone() ecriture=ecriture/>
        {move || (ouvert && moteur.get().a("fournisseurs.gerer")).then(|| view! { <ProposerIban id=id ecriture=ecriture/> })}
        <h3>"Vigilance"</h3>
        {if d.vigilances.is_empty() {
            view! { <p class="texte-attenue">"Aucune attestation enregistrée."</p> }.into_any()
        } else {
            view! {
                <ul class="voy-liste voy-liste--simple">
                    {d.vigilances.iter().map(|v| view! { <li class="voy-ligne">{phrase_vigilance(v)}</li> }).collect_view()}
                </ul>
            }.into_any()
        }}
        {move || (ouvert && moteur.get().a("fournisseurs.gerer")).then(|| view! { <SaisirVigilance id=id ecriture=ecriture/> })}
        {move || (ouvert && moteur.get().a("fournisseurs.gerer")).then(|| view! { <ModifierFiche id=id ecriture=ecriture/> })}
        {move || moteur.get().a("fournisseurs.gerer").then(|| view! {
            <div class="ach-actions">
                {actif.then(|| view! {
                    <ActionMotif id=format!("ach-f-bloquer-{id}") libelle="Bloquer le fournisseur" variante=Variante::Danger ecriture=ecriture
                        on_valider=Callback::new(move |m: String| {
                            ecriture.lancer(async move {
                                session::client().ach_bloquer_fournisseur(id, &m).await?;
                                Ok("Fournisseur bloqué.".to_string())
                            })
                        })/>
                })}
                {bloque.then(|| view! {
                    <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                        ecriture.lancer(async move {
                            session::client().ach_debloquer_fournisseur(id).await?;
                            Ok("Fournisseur débloqué.".to_string())
                        })
                    })>"Débloquer"</Bouton>
                })}
                {ouvert.then(|| view! {
                    <Bouton variante=Variante::Discret en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                        ecriture.lancer(async move {
                            session::client().ach_archiver_fournisseur(id).await?;
                            Ok("Fournisseur archivé.".to_string())
                        })
                    })>"Archiver"</Bouton>
                })}
            </div>
        })}
        {move || (ouvert && moteur.get().a("fournisseurs.gerer")).then(|| view! { <Fusion id=id liste=liste ecriture=ecriture/> })}
    }
}

#[component]
fn AjouterContact(id: Uuid, ecriture: Ecriture) -> impl IntoView {
    let nom = RwSignal::new(String::new());
    let fonction = RwSignal::new(String::new());
    let courriel = RwSignal::new(String::new());
    let telephone = RwSignal::new(String::new());
    let principal = RwSignal::new(false);
    let erreur = RwSignal::new(None::<String>);
    view! {
        <details>
            <summary>"Ajouter un contact"</summary>
            <ChampTexte id=format!("ach-c-nom-{id}") libelle="Nom" valeur=nom/>
            <ChampTexte id=format!("ach-c-fonction-{id}") libelle="Fonction" valeur=fonction/>
            <ChampTexte id=format!("ach-c-courriel-{id}") libelle="Courriel" valeur=courriel genre="email"/>
            <ChampTexte id=format!("ach-c-tel-{id}") libelle="Téléphone" valeur=telephone genre="tel"/>
            <Case id=format!("ach-c-principal-{id}") libelle="Contact principal" coche=principal/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_contact(&nom.get_untracked(), &fonction.get_untracked(), &courriel.get_untracked(), &telephone.get_untracked(), principal.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(b) => {
                        erreur.set(None);
                        ecriture.lancer(async move {
                            session::client().ach_ajouter_contact(id, &b).await?;
                            Ok("Contact ajouté.".to_string())
                        })
                    }
                }
            })>"Ajouter le contact"</Bouton>
        </details>
    }
}

#[component]
fn Banques(
    fournisseur: Uuid,
    banques: Vec<ent_types::comptabilite_achats::BanqueFournisseurDto>,
    ecriture: Ecriture,
) -> impl IntoView {
    let _ = fournisseur;
    if banques.is_empty() {
        return view! { <p class="texte-attenue">"Aucun IBAN proposé."</p> }.into_any();
    }
    view! {
        <ul class="voy-liste">
            {banques.into_iter().map(|b| {
                let bid = b.id;
                let en_attente = b.etat == "en_attente";
                let contre_appel_fait = b.contre_appel_le.is_some();
                let texte = phrase_iban_banque(&b);
                let note = b.contre_appel_note.clone();
                view! {
                    <li class="voy-ligne">
                        <span>{texte}</span>
                        {note.map(|n| view! { <span class="texte-attenue">{format!("Contre-appel consigné : {n}")}</span> })}
                        {en_attente.then(|| view! { <DecisionIban banque=bid contre_appel_fait=contre_appel_fait ecriture=ecriture/> })}
                    </li>
                }
            }).collect_view()}
        </ul>
    }
    .into_any()
}

#[component]
fn DecisionIban(banque: Uuid, contre_appel_fait: bool, ecriture: Ecriture) -> impl IntoView {
    let moteur = use_droits_moteur();
    let numero = RwSignal::new(String::new());
    let note = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    view! {
        <div class="ach-actions">
            {move || moteur.get().a("fournisseurs.gerer").then(|| view! {
                <details>
                    <summary>"Consigner le contre-appel"</summary>
                    <p class="texte-attenue">"Appelez le fournisseur au numéro d'un contact enregistré avant la proposition, puis consignez l'appel."</p>
                    <ChampTexte id=format!("ach-ca-num-{banque}") libelle="Numéro appelé" valeur=numero genre="tel"/>
                    <ChampTexte id=format!("ach-ca-note-{banque}") libelle="Note (avec qui, ce qui a été confirmé)" valeur=note/>
                    {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
                    <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                        match composer_contre_appel(&numero.get_untracked(), &note.get_untracked()) {
                            Err(m) => erreur.set(Some(m)),
                            Ok(b) => {
                                erreur.set(None);
                                ecriture.lancer(async move {
                                    session::client().ach_contre_appel(banque, &b).await?;
                                    Ok("Contre-appel consigné.".to_string())
                                })
                            }
                        }
                    })>"Consigner"</Bouton>
                </details>
            })}
            {move || moteur.get().a("fournisseurs.iban.valider").then(|| view! {
                <Bouton en_cours=ecriture.en_cours desactive=!contre_appel_fait on_click=Callback::new(move |_| {
                    ecriture.lancer(async move {
                        session::client().ach_valider_iban(banque).await?;
                        Ok("IBAN validé : la carence avant le premier paiement commence.".to_string())
                    })
                })>"Valider l'IBAN"</Bouton>
                <ActionMotif id=format!("ach-ib-refus-{banque}") libelle="Refuser l'IBAN" variante=Variante::Danger ecriture=ecriture
                    on_valider=Callback::new(move |m: String| {
                        ecriture.lancer(async move {
                            session::client().ach_refuser_iban(banque, &m).await?;
                            Ok("IBAN refusé.".to_string())
                        })
                    })/>
            })}
            {(!contre_appel_fait).then(|| view! { <p class="texte-attenue">"La validation attend le contre-appel."</p> })}
        </div>
    }
}

#[component]
fn ProposerIban(id: Uuid, ecriture: Ecriture) -> impl IntoView {
    let iban = RwSignal::new(String::new());
    let bic = RwSignal::new(String::new());
    let titulaire = RwSignal::new(String::new());
    let rib = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    let alertes = RwSignal::new(Vec::<String>::new());
    view! {
        <details>
            <summary>"Proposer un IBAN"</summary>
            <p class="texte-attenue">"Le comptable propose, un second valideur décide après le contre-appel. L'IBAN saisi n'est plus jamais affiché en clair."</p>
            <ChampTexte id=format!("ach-ib-iban-{id}") libelle="IBAN" valeur=iban autocomplete="off"/>
            <ChampTexte id=format!("ach-ib-bic-{id}") libelle="BIC (facultatif)" valeur=bic/>
            <ChampTexte id=format!("ach-ib-titulaire-{id}") libelle="Titulaire du compte" valeur=titulaire/>
            <ChampTexte id=format!("ach-ib-rib-{id}") libelle="Référence du RIB signé joint (facultatif)" valeur=rib/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_proposition_iban(&iban.get_untracked(), &bic.get_untracked(), &titulaire.get_untracked(), &rib.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(b) => {
                        erreur.set(None);
                        iban.set(String::new());
                        ecriture.lancer(async move {
                            let r = session::client().ach_proposer_iban(id, &b).await?;
                            alertes.set(r.alertes.clone());
                            Ok(format!("IBAN {} proposé : en attente du contre-appel et de la validation.", r.banque.iban_masque))
                        })
                    }
                }
            })>"Proposer cet IBAN"</Bouton>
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

#[component]
fn SaisirVigilance(id: Uuid, ecriture: Ecriture) -> impl IntoView {
    let type_att = RwSignal::new("urssaf".to_string());
    let emise = RwSignal::new(String::new());
    let echeance = RwSignal::new(String::new());
    let reference = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    let types: Vec<(String, String)> = TYPES_VIGILANCE
        .iter()
        .map(|(c, l)| (c.to_string(), l.to_string()))
        .collect();
    view! {
        <details>
            <summary>"Enregistrer une attestation"</summary>
            <Selection id=format!("ach-v-type-{id}") libelle="Type" valeur=type_att options=types/>
            <ChampTexte id=format!("ach-v-emise-{id}") libelle="Émise le" valeur=emise genre="date"/>
            <ChampTexte id=format!("ach-v-echeance-{id}") libelle="Échéance" valeur=echeance genre="date"/>
            <ChampTexte id=format!("ach-v-ref-{id}") libelle="Référence (facultatif)" valeur=reference/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_vigilance(&type_att.get_untracked(), &emise.get_untracked(), &echeance.get_untracked(), &reference.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(b) => {
                        erreur.set(None);
                        ecriture.lancer(async move {
                            session::client().ach_saisir_vigilance(id, &b).await?;
                            Ok("Attestation enregistrée.".to_string())
                        })
                    }
                }
            })>"Enregistrer"</Bouton>
        </details>
    }
}

#[component]
fn ModifierFiche(id: Uuid, ecriture: Ecriture) -> impl IntoView {
    let raison = RwSignal::new(String::new());
    let courriel = RwSignal::new(String::new());
    let telephone = RwSignal::new(String::new());
    let delai = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    view! {
        <details>
            <summary>"Modifier la fiche"</summary>
            <p class="texte-attenue">"Seules les zones remplies changent."</p>
            <ChampTexte id=format!("ach-m-raison-{id}") libelle="Raison sociale" valeur=raison/>
            <ChampTexte id=format!("ach-m-courriel-{id}") libelle="Courriel" valeur=courriel genre="email"/>
            <ChampTexte id=format!("ach-m-tel-{id}") libelle="Téléphone" valeur=telephone genre="tel"/>
            <ChampTexte id=format!("ach-m-delai-{id}") libelle="Délai de règlement (jours)" valeur=delai inputmode="numeric"/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_modification_fournisseur(&raison.get_untracked(), &courriel.get_untracked(), &telephone.get_untracked(), &delai.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(b) => {
                        erreur.set(None);
                        ecriture.lancer(async move {
                            session::client().ach_modifier_fournisseur(id, &b).await?;
                            Ok("Fiche modifiée.".to_string())
                        })
                    }
                }
            })>"Enregistrer les modifications"</Bouton>
        </details>
    }
}

#[component]
fn Fusion(
    id: Uuid,
    liste: LocalResource<Result<Vec<FournisseurDto>, ApiError>>,
    ecriture: Ecriture,
) -> impl IntoView {
    let cible = RwSignal::new(String::new());
    let motif = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    view! {
        <details>
            <summary>"Fusionner dans un autre fournisseur"</summary>
            <p class="texte-attenue">"Les demandes, commandes, contrats et factures sont rattachés au fournisseur choisi ; l'historique est conservé."</p>
            {move || {
                let options: Vec<(String, String)> = std::iter::once((String::new(), "Choisir…".to_string()))
                    .chain(
                        liste.get().and_then(Result::ok).unwrap_or_default().into_iter()
                            .filter(|f| f.id != id && f.etat == "actif")
                            .map(|f| (f.id.to_string(), format!("{} · {}", f.numero, f.raison_sociale))),
                    )
                    .collect();
                view! { <Selection id=format!("ach-fu-cible-{id}") libelle="Fournisseur qui absorbe cette fiche" valeur=cible options=options/> }
            }}
            <ChampTexte id=format!("ach-fu-motif-{id}") libelle="Motif" valeur=motif/>
            {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
            <Bouton variante=Variante::Danger en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                match composer_fusion(&cible.get_untracked(), &motif.get_untracked()) {
                    Err(m) => erreur.set(Some(m)),
                    Ok(b) => {
                        erreur.set(None);
                        ecriture.lancer(async move {
                            let r = session::client().ach_fusionner(id, &b).await?;
                            Ok(phrase_fusion(&r))
                        })
                    }
                }
            })>"Fusionner"</Bouton>
        </details>
    }
}
