//! Versions et signatures d'un dossier d'inclusion (socle 35, W3b). Les versions d'un dossier se gèrent depuis son
//! détail (gestion) ; « À signer » (`/web/inclusion/a-signer`) sert la direction, les responsables légaux et l'élève.
//! Rien n'est rafraîchi automatiquement (lectures tracées) ; chaque geste est confirmé ; la signature envoie
//! l'empreinte **lue à l'écran** : si la version a changé, le serveur refuse et la personne relit.

use ent_types::inclusion::{DossierDto, VersionDto, VersionResumeDto};
use ent_web_ui::{
    AccesRefuse, Alerte, Badge, Bouton, Case, EnTetePage, EtatVide, Niveau, Squelette, Taille,
    TonEtat, Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::dossiers_modele::{libelle_piste, nom_eleve};
use super::modeles_modele::resultat_incertain;
use super::versions_modele::{
    catalogue, empreinte_lisible, en_cours, etat, gestes, libelle_etat, libelle_partie,
    partie_du_signataire, phrase_signatures, reconductible, verifier_codes, EtatVersion,
};
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::{date_complete, date_heure_paris};

fn ton(e: EtatVersion) -> TonEtat {
    match e {
        EtatVersion::EnVigueur => TonEtat::Ok,
        EtatVersion::EnSignature => TonEtat::Avertissement,
        _ => TonEtat::Neutre,
    }
}

/// Bloc « Versions » du détail d'un dossier (gestion). `recharger` relit le détail après une écriture.
#[component]
pub fn Versions(dossier: DossierDto, recharger: Callback<()>) -> impl IntoView {
    let id = dossier.id;
    let clos = dossier.etape == "clos";
    let redigeable = dossier.piste != "mdph"
        && matches!(
            dossier.etape.as_str(),
            "redaction" | "signature" | "en_vigueur"
        );
    let incertain = RwSignal::new(false);
    let ecriture = Ecriture::nouveau(recharger);
    let resumes: Vec<VersionResumeDto> = dossier.versions.clone();
    let peut_creer = redigeable && !clos && !en_cours(&resumes);
    let peut_reconduire = !clos && reconductible(&resumes);
    let confirmer_reconduire = RwSignal::new(false);
    let reconduire = Callback::new(move |_| {
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client().inclusion_reconduire(id).await {
                Ok(v) => Ok(format!("Version {} créée par reconduction.", v.numero)),
                Err(e) => {
                    incertain.set(resultat_incertain(&e));
                    if incertain.get_untracked() {
                        recharger.run(());
                    }
                    Err(e)
                }
            }
        });
    });
    view! {
        <h3>"Versions"</h3>
        <RetourEcriture ecriture=ecriture/>
        {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="La version a peut-être été créée malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
        {if resumes.is_empty() {
            view! { <p class="texte-attenue">"Aucune version pour l'instant."</p> }.into_any()
        } else {
            view! { <ul class="inc-liste">{resumes.into_iter().map(|r| view! { <li class="inc-ligne"><LigneVersion resume=r piste=dossier.piste.clone() recharger=recharger/></li> }).collect_view()}</ul> }.into_any()
        }}
        {peut_creer.then(|| view! { <FormulaireVersion dossier=id ecriture=ecriture incertain=incertain recharger=recharger/> })}
        {peut_reconduire.then(|| view! {
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                on_click=Callback::new(move |_| confirmer_reconduire.set(true))>"Reconduire la version en vigueur"</Bouton>
        })}
        <ConfirmationDetaillee ouvert=confirmer_reconduire id=format!("inc-v-reconduire-{id}") titre="Reconduire la version en vigueur ?"
            message=Signal::derive(|| "Une nouvelle version, identique à celle en vigueur, sera créée ; elle devra être soumise puis signée.".to_string())
            libelle_confirmer="Reconduire" on_confirmer=reconduire/>
    }
}

#[component]
fn LigneVersion(resume: VersionResumeDto, piste: String, recharger: Callback<()>) -> impl IntoView {
    let id = resume.id;
    let voir = RwSignal::new(false);
    let fiche = LocalResource::new(move || {
        let v = voir.get();
        async move {
            if v {
                Some(session::client().inclusion_version(id).await)
            } else {
                None
            }
        }
    });
    let ecriture = Ecriture::nouveau(Callback::new(move |_| {
        fiche.refetch();
        recharger.run(());
    }));
    let confirmer_soumettre = RwSignal::new(false);
    let confirmer_abandon = RwSignal::new(false);
    let soumettre = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_soumettre_version(id)
                .await
                .map(|_| "Version soumise à la signature.".to_string())
        })
    });
    let abandonner = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_abandonner_version(id)
                .await
                .map(|_| "Version abandonnée.".to_string())
        })
    });
    let numero = resume.numero;
    let _ = piste;
    view! {
        <div>
            <strong>{format!("Version {numero}")}</strong>
            <span class="texte-attenue">{format!(" — créée le {}", date_heure_paris(resume.cree_le))}</span>
        </div>
        <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Voir la version {numero}") on_click=Callback::new(move |_| { voir.set(true); if fiche.get_untracked().is_some() { fiche.refetch(); } })>"Voir"</Bouton>
        <RetourEcriture ecriture=ecriture/>
        {move || voir.get().then(|| match fiche.get().flatten() {
            None => view! { <Squelette lignes=2 libelle="Chargement de la version…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| fiche.refetch())/> }.into_any(),
            Some(Ok(v)) => {
                let g = gestes(&v);
                let e = etat(&v);
                view! { <DetailVersion version=v/>
                    <div class="inc-filtres">
                        {g.soumettre.then(|| view! { <Bouton variante=Variante::Primaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(move |_| confirmer_soumettre.set(true))>"Soumettre à la signature"</Bouton> })}
                        {g.abandonner.then(|| view! { <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(move |_| confirmer_abandon.set(true))>"Abandonner"</Bouton> })}
                        {(e == EtatVersion::EnSignature).then(|| view! { <a href="/web/inclusion/a-signer">"Aller signer"</a> })}
                    </div>
                }.into_any()
            }
        })}
        <ConfirmationDetaillee ouvert=confirmer_soumettre id=format!("inc-v-soumettre-{id}") titre="Soumettre cette version ?"
            message=Signal::derive(|| "Le contenu ne pourra plus changer : il sera présenté à la signature du chef d'établissement et de la famille.".to_string())
            libelle_confirmer="Soumettre" on_confirmer=soumettre/>
        <ConfirmationDetaillee ouvert=confirmer_abandon id=format!("inc-v-abandon-{id}") titre="Abandonner cette version ?"
            message=Signal::derive(|| "La version ne sera jamais en vigueur. Les signatures déjà données sont conservées dans l'historique.".to_string())
            libelle_confirmer="Abandonner" danger=true on_confirmer=abandonner/>
    }
}

#[component]
fn DetailVersion(version: VersionDto) -> impl IntoView {
    let e = etat(&version);
    view! {
        <p><Badge libelle=libelle_etat(e) ton=ton(e)/></p>
        {version.en_vigueur_du.map(|d| view! { <p class="texte-attenue">{format!("En vigueur depuis le {}", date_complete(d))}</p> })}
        <h4>"Mesures"</h4>
        <ul>{version.mesures.iter().map(|m| view! { <li>{m.libelle.clone()}</li> }).collect_view()}</ul>
        <p>{phrase_signatures(&version)}</p>
        <p class="texte-attenue">"Empreinte : "<code>{empreinte_lisible(&version.empreinte)}</code></p>
    }
}

#[component]
fn FormulaireVersion(
    dossier: Uuid,
    ecriture: Ecriture,
    incertain: RwSignal<bool>,
    recharger: Callback<()>,
) -> impl IntoView {
    let cases: Vec<(String, String, RwSignal<bool>)> = catalogue()
        .into_iter()
        .map(|(c, l)| (c, l, RwSignal::new(false)))
        .collect();
    let cases = StoredValue::new(cases);
    let erreur = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let a_envoyer = RwSignal::new(Vec::<String>::new());
    let verifier = move |_| {
        let choisis: Vec<String> = cases.with_value(|l| {
            l.iter()
                .filter(|(_, _, c)| c.get_untracked())
                .map(|(code, _, _)| code.clone())
                .collect()
        });
        match verifier_codes(&choisis) {
            Ok(v) => {
                erreur.set(None);
                a_envoyer.set(v);
                confirmer.set(true);
            }
            Err(m) => erreur.set(Some(m)),
        }
    };
    let envoyer = Callback::new(move |_| {
        let codes = a_envoyer.get_untracked();
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_creer_version(dossier, codes)
                .await
            {
                Ok(v) => Ok(format!("Version {} créée.", v.numero)),
                Err(e) => {
                    incertain.set(resultat_incertain(&e));
                    if incertain.get_untracked() {
                        recharger.run(());
                    }
                    Err(e)
                }
            }
        });
    });
    view! {
        <fieldset>
            <legend>"Nouvelle version : mesures à mettre en place"</legend>
            {cases.with_value(|l| l.iter().map(|(code, libelle, coche)| view! { <Case id=format!("inc-v-m-{dossier}-{code}") libelle=libelle.clone() coche=*coche/> }).collect_view())}
        </fieldset>
        {move || erreur.get().map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
        <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(verifier)>"Créer la version"</Bouton>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-v-creer-{dossier}") titre="Créer cette version ?"
            message=Signal::derive(move || format!("Une version de {} mesure(s) sera créée en brouillon ; rien n'est diffusé avant la signature.", a_envoyer.get().len()))
            libelle_confirmer="Créer" on_confirmer=envoyer/>
    }
}

/// `/web/inclusion/a-signer`.
#[component]
pub fn PageASigner() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="À signer"/>
        <EnTetePage surtitre="Inclusion".to_string() titre="À signer".to_string() sous_titre="Les versions de dossier qui attendent votre signature.".to_string()/>
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => {
                let a = AccesInclusion::new(dto);
                match partie_du_signataire(a.direction(), a.famille(), a.eleve()) {
                    Some(p) => view! { <ASigner partie=p/> }.into_any(),
                    None => view! { <AccesRefuse message="Seuls le chef d'établissement, les responsables légaux et l'élève signent."/> }.into_any(),
                }
            }
        }}
    }
}

#[component]
fn ASigner(partie: &'static str) -> impl IntoView {
    let liste = LocalResource::new(|| async { session::client().inclusion_a_signer().await });
    view! {
        <Alerte niveau=Niveau::Info titre=format!("Vous signez comme : {}. Lisez le contenu et l'empreinte avant de signer.", libelle_partie(partie).to_lowercase())/>
        {move || match liste.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Rien à signer" message="Aucune version n'attend votre signature."/> }.into_any(),
            Some(Ok(l)) => view! { <ul class="inc-liste inc-cartes">{l.into_iter().map(|v| view! { <li class="inc-carte"><Signature version=v partie=partie liste=liste/></li> }).collect_view()}</ul> }.into_any(),
        }}
    }
}

#[component]
fn Signature(
    version: VersionDto,
    partie: &'static str,
    liste: LocalResource<Result<Vec<VersionDto>, ent_web_api::ApiError>>,
) -> impl IntoView {
    let id = version.id;
    let empreinte = version.empreinte.clone();
    let nom = nom_eleve(&version.prenom, &version.nom);
    let confirmer = RwSignal::new(false);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let signer = Callback::new(move |_| {
        let e = empreinte.clone();
        ecriture.lancer(async move {
            session::client()
                .inclusion_signer_version(id, partie, &e)
                .await
                .map(|_| "Signature enregistrée.".to_string())
        });
    });
    let msg_nom = nom.clone();
    view! {
        <RetourEcriture ecriture=ecriture/>
        <h2 class="vs-section-titre">{format!("{nom} — version {}", version.numero)}</h2>
        <p class="texte-attenue">{libelle_piste(&version.piste)}</p>
        <DetailVersion version=version.clone()/>
        <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) libelle_accessible=format!("Signer la version pour {nom}") on_click=Callback::new(move |_| confirmer.set(true))>"Signer"</Bouton>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-v-signer-{id}") titre="Signer cette version ?"
            message=Signal::derive(move || format!("Vous signez pour {msg_nom}, comme {}. Si la version a changé depuis votre lecture, la signature sera refusée : relisez-la.", libelle_partie(partie).to_lowercase()))
            libelle_confirmer="Signer" on_confirmer=signer/>
    }
}
