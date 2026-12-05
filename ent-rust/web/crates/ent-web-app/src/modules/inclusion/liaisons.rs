//! Dossiers de liaison entre établissements (socle 35, W5c) : `/web/inclusion/liaisons` (direction et référents :
//! proposer le dossier d'un élève qui part, enregistrer celui d'un élève qui arrive, transmettre, relire) et
//! `/web/inclusion/mes-liaisons` (famille ou élève majeur : lire puis répondre, accord ou opposition, sur l'empreinte
//! lue). Rien n'est jamais transmis automatiquement ; seulement des mesures du catalogue, jamais de santé ni de
//! suivi social. Liste chargée une fois (lecture tracée), rechargée après chaque écriture.

use ent_types::inclusion::{
    LiaisonDto, ProposerLiaisonDto, RecevoirLiaisonDto, ReponseLiaisonDto, TransmettreLiaisonDto,
};
use ent_web_api::{Enfant, Moi};
use ent_web_ui::{
    AccesRefuse, Alerte, Badge, Bouton, Case, ChampTexte, EnTetePage, EtatVide, Niveau, Selection,
    Squelette, Taille, TonEtat, Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::examens_modele::libelle_mesure;
use super::liaisons_modele::{
    gestes, libelle_mode, libelle_sens, libelle_statut, lire_correspondant, modes, nom_eleve,
    phrase_reponses, trier, verifier_codes,
};
use super::modeles_modele::resultat_incertain;
use crate::composants_metier::choix_enfant::{enfant_choisi, ChoixEnfant};
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::composants_metier::recherche_eleve::RechercheEleve;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::coquille::use_droits;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::date_complete;

type Liste = LocalResource<Result<Vec<LiaisonDto>, ent_web_api::ApiError>>;

fn catalogue() -> LocalResource<Vec<(String, String)>> {
    LocalResource::new(|| async {
        session::client()
            .catalogue_sante()
            .await
            .map(|c| {
                c.amenagements
                    .into_iter()
                    .map(|e| (e.code, e.libelle))
                    .collect()
            })
            .unwrap_or_default()
    })
}

fn ton(statut: &str) -> TonEtat {
    match statut {
        "transmise" | "relue" => TonEtat::Ok,
        "opposee" => TonEtat::Mal,
        "accordee" | "recue" => TonEtat::Avertissement,
        _ => TonEtat::Neutre,
    }
}

#[component]
pub fn PageLiaisons() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="Dossiers de liaison"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Dossiers de liaison".to_string()
            sous_titre="Les mesures d'un élève qui change d'établissement, avec l'accord de sa famille.".to_string()
        />
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => {
                if AccesInclusion::new(dto).gere() { view! { <ContenuLiaisons/> }.into_any() }
                else { view! { <AccesRefuse message="Les dossiers de liaison sont réservés à la direction et aux référents de l'inclusion."/> }.into_any() }
            }
        }}
    }
}

#[component]
fn ContenuLiaisons() -> impl IntoView {
    let liste: Liste =
        LocalResource::new(|| async { session::client().inclusion_liaisons().await });
    let catalogue = catalogue();
    let depart = RwSignal::new(false);
    let arrivee = RwSignal::new(false);
    view! {
        <Alerte niveau=Niveau::Info titre="Un dossier ne contient que des mesures du catalogue, jamais de santé ni de suivi social. La consultation est enregistrée."/>
        <div class="inc-filtres">
            <Bouton variante=Variante::Primaire on_click=Callback::new(move |_| depart.update(|d| *d = !*d))>"Proposer un dossier de départ"</Bouton>
            <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| arrivee.update(|d| *d = !*d))>"Enregistrer un dossier reçu"</Bouton>
        </div>
        {move || depart.get().then(|| view! { <FormDepart liste=liste on_fini=Callback::new(move |_| depart.set(false))/> })}
        {move || arrivee.get().then(|| view! { <FormArrivee liste=liste catalogue=catalogue on_fini=Callback::new(move |_| arrivee.set(false))/> })}
        {move || match liste.get() {
            None => view! { <Squelette lignes=4 libelle="Chargement des dossiers…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun dossier de liaison" message="Aucun élève n'est en cours de départ ou d'arrivée."/> }.into_any(),
            Some(Ok(l)) => {
                let c = catalogue.get().unwrap_or_default();
                view! { <ul class="inc-liste inc-cartes">{trier(l).into_iter().map(|d| view! { <li class="inc-carte"><LiaisonGestion liaison=d catalogue=c.clone() liste=liste/></li> }).collect_view()}</ul> }.into_any()
            }
        }}
    }
}

#[component]
fn FormDepart(liste: Liste, on_fini: Callback<()>) -> impl IntoView {
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let incertain = RwSignal::new(false);
    let eleve = RwSignal::new(None::<(Uuid, String)>);
    let correspondant = RwSignal::new(String::new());
    let err = RwSignal::new(None::<String>);
    let err_eleve = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let envoyer = Callback::new(move |_| {
        let (Some((id, _)), Ok(c)) = (
            eleve.get_untracked(),
            lire_correspondant(&correspondant.get_untracked()),
        ) else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_proposer_liaison(&ProposerLiaisonDto {
                    eleve_id: id,
                    correspondant: c,
                })
                .await
            {
                Ok(l) => {
                    on_fini.run(());
                    Ok(format!(
                        "Dossier proposé à la famille de {}.",
                        nom_eleve(&l)
                    ))
                }
                Err(e) => {
                    if resultat_incertain(&e) {
                        incertain.set(true);
                        liste.refetch();
                    }
                    Err(e)
                }
            }
        });
    });
    view! {
        <section aria-labelledby="inc-l-depart">
            <h2 id="inc-l-depart" class="vs-section-titre">"Proposer un dossier de départ"</h2>
            <p class="texte-attenue">"Les mesures en vigueur de l'élève sont figées dans le dossier ; sa famille (ou lui-même, s'il est majeur) répond par un accord ou une opposition. Sans accord, rien n'est transmis."</p>
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="Le dossier a peut-être été proposé malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            <RechercheEleve id="inc-l-eleve-d" libelle="Élève qui part" action="Choisir" on_choisir=Callback::new(move |(id, nom)| eleve.set(Some((id, nom))))/>
            {move || eleve.get().map(|(_, n)| view! { <p>{format!("Élève choisi : {n}")}</p> })}
            {move || err_eleve.get().map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
            <ChampTexte id="inc-l-corr-d" libelle="Établissement de destination" valeur=correspondant aide="120 caractères au plus, sur une ligne. Aucune donnée de l'élève." requis=true erreur=err/>
            <div class="inc-filtres">
                <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(move |_| {
                    let c = lire_correspondant(&correspondant.get_untracked());
                    err.set(c.clone().err());
                    err_eleve.set(eleve.get_untracked().is_none().then(|| "Choisissez l'élève.".to_string()));
                    if c.is_ok() && eleve.get_untracked().is_some() { confirmer.set(true); }
                })>"Proposer le dossier"</Bouton>
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| on_fini.run(()))>"Fermer"</Bouton>
            </div>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id="inc-l-conf-depart" titre="Proposer ce dossier de liaison ?"
            message=Signal::derive(move || eleve.get().map(|(_, n)| format!("Le dossier de {n} sera proposé à sa famille. Il ne part jamais sans réponse positive.")).unwrap_or_default())
            libelle_confirmer="Proposer" on_confirmer=envoyer/>
    }
}

#[component]
fn FormArrivee(
    liste: Liste,
    catalogue: LocalResource<Vec<(String, String)>>,
    on_fini: Callback<()>,
) -> impl IntoView {
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let incertain = RwSignal::new(false);
    let eleve = RwSignal::new(None::<(Uuid, String)>);
    let correspondant = RwSignal::new(String::new());
    let err = RwSignal::new(None::<String>);
    let err_codes = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let choix = RwSignal::new(Vec::<(String, String, RwSignal<bool>)>::new());
    Effect::new(move |_| {
        let c = catalogue.get().unwrap_or_default();
        if !c.is_empty() && choix.get_untracked().is_empty() {
            choix.set(
                c.into_iter()
                    .map(|(code, l)| (code, l, RwSignal::new(false)))
                    .collect(),
            );
        }
    });
    let cochees = move || -> Vec<String> {
        choix
            .get_untracked()
            .iter()
            .filter(|(_, _, s)| s.get_untracked())
            .map(|(c, _, _)| c.clone())
            .collect()
    };
    let envoyer = Callback::new(move |_| {
        let (Some((id, _)), Ok(c), Ok(codes)) = (
            eleve.get_untracked(),
            lire_correspondant(&correspondant.get_untracked()),
            verifier_codes(&cochees()),
        ) else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_recevoir_liaison(&RecevoirLiaisonDto {
                    eleve_id: id,
                    correspondant: c,
                    codes,
                })
                .await
            {
                Ok(l) => {
                    on_fini.run(());
                    Ok(format!(
                        "Dossier reçu enregistré pour {}, à relire.",
                        nom_eleve(&l)
                    ))
                }
                Err(e) => {
                    if resultat_incertain(&e) {
                        incertain.set(true);
                        liste.refetch();
                    }
                    Err(e)
                }
            }
        });
    });
    view! {
        <section aria-labelledby="inc-l-arrivee">
            <h2 id="inc-l-arrivee" class="vs-section-titre">"Enregistrer un dossier reçu"</h2>
            <p class="texte-attenue">"Recopiez les mesures transmises par l'établissement d'origine. Elles ne s'appliquent qu'après votre relecture ; la famille signera à la première révision du dossier."</p>
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="Le dossier a peut-être été enregistré malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            <RechercheEleve id="inc-l-eleve-a" libelle="Élève qui arrive" action="Choisir" on_choisir=Callback::new(move |(id, nom)| eleve.set(Some((id, nom))))/>
            {move || eleve.get().map(|(_, n)| view! { <p>{format!("Élève choisi : {n}")}</p> })}
            <ChampTexte id="inc-l-corr-a" libelle="Établissement d'origine" valeur=correspondant aide="120 caractères au plus, sur une ligne." requis=true erreur=err/>
            <fieldset><legend>"Mesures transmises"</legend>
                {move || choix.get().into_iter().map(|(code, l, s)| view! { <Case id=format!("inc-l-m-{code}") libelle=l coche=s/> }).collect_view()}
            </fieldset>
            {move || err_codes.get().map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
            <div class="inc-filtres">
                <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(move |_| {
                    let c = lire_correspondant(&correspondant.get_untracked());
                    let k = verifier_codes(&cochees());
                    err.set(c.clone().err());
                    err_codes.set(match (&k, eleve.get_untracked()) { (Err(m), _) => Some(m.clone()), (_, None) => Some("Choisissez l'élève.".into()), _ => None });
                    if c.is_ok() && k.is_ok() && eleve.get_untracked().is_some() { confirmer.set(true); }
                })>"Enregistrer le dossier"</Bouton>
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| on_fini.run(()))>"Fermer"</Bouton>
            </div>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id="inc-l-conf-arrivee" titre="Enregistrer ce dossier reçu ?"
            message=Signal::derive(move || eleve.get().map(|(_, n)| format!("Le dossier de {n} sera enregistré avec les mesures cochées. Il ne se modifie pas : une erreur se corrige en abandonnant le dossier puis en le ressaisissant.")).unwrap_or_default())
            libelle_confirmer="Enregistrer" on_confirmer=envoyer/>
    }
}

#[component]
fn LiaisonGestion(
    liaison: LiaisonDto,
    catalogue: Vec<(String, String)>,
    liste: Liste,
) -> impl IntoView {
    let id = liaison.id;
    let g = gestes(&liaison);
    let nom = nom_eleve(&liaison);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let mode = RwSignal::new(String::new());
    let err_mode = RwSignal::new(None::<String>);
    let confirmer_transmission = RwSignal::new(false);
    let confirmer_relecture = RwSignal::new(false);
    let confirmer_abandon = RwSignal::new(false);
    let transmettre = Callback::new(move |_| {
        let m = mode.get_untracked();
        ecriture.lancer(async move {
            session::client()
                .inclusion_transmettre_liaison(id, &TransmettreLiaisonDto { mode: m })
                .await
                .map(|_| "Dossier marqué transmis.".to_string())
        });
    });
    let relire = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_relire_liaison(id)
                .await
                .map(|_| "Dossier relu : les mesures sont appliquées.".to_string())
        });
    });
    let abandonner = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_abandonner_liaison(id)
                .await
                .map(|()| "Dossier abandonné.".to_string())
        });
    });
    let mut opts = vec![(String::new(), "Choisir…".to_string())];
    opts.extend(modes());
    let (n1, n2, n3) = (nom.clone(), nom.clone(), nom.clone());
    view! {
        <RetourEcriture ecriture=ecriture/>
        <h2 class="vs-section-titre">{nom}" "<Badge libelle=libelle_statut(&liaison.statut) ton=ton(&liaison.statut)/></h2>
        <p>{format!("{} : {}.", libelle_sens(&liaison.sens), liaison.correspondant)}</p>
        <ul>{liaison.mesures.iter().map(|c| view! { <li>{libelle_mesure(c, &catalogue)}</li> }).collect_view()}</ul>
        {(liaison.sens == "depart").then(|| view! { <p>{phrase_reponses(&liaison)}</p> })}
        {liaison.mode_transmission.as_deref().map(|m| view! { <p>{format!("{}{}.", libelle_mode(m), liaison.transmise_le.map(|d| format!(", le {}", date_complete(d))).unwrap_or_default())}</p> })}
        {liaison.relue_le.map(|d| view! { <p>{format!("Relu le {}.", date_complete(d))}</p> })}
        {g.transmettre.then(|| view! { <Selection id=format!("inc-l-mode-{id}") libelle="Mode de transmission" valeur=mode options=opts.clone() erreur=err_mode/> })}
        <div class="inc-filtres">
            {g.transmettre.then(|| view! { <Bouton variante=Variante::Primaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get()) libelle_accessible=format!("Marquer transmis le dossier de {n1}")
                on_click=Callback::new(move |_| if mode.get_untracked().is_empty() { err_mode.set(Some("Choisissez le mode de transmission.".into())) } else { err_mode.set(None); confirmer_transmission.set(true) })>"Marquer transmis"</Bouton> })}
            {g.relire.then(|| view! { <Bouton variante=Variante::Primaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get()) libelle_accessible=format!("Relire le dossier de {n2}") on_click=Callback::new(move |_| confirmer_relecture.set(true))>"Relire et appliquer"</Bouton> })}
            {g.abandonner.then(|| view! { <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get()) libelle_accessible=format!("Abandonner le dossier de {n3}") on_click=Callback::new(move |_| confirmer_abandon.set(true))>"Abandonner"</Bouton> })}
        </div>
        <ConfirmationDetaillee ouvert=confirmer_transmission id=format!("inc-l-trans-{id}") titre="Marquer ce dossier transmis ?"
            message=Signal::derive(|| "ScolIA n'envoie rien : marquez le dossier transmis une fois remis sur papier ou envoyé par lien. L'accord de la famille a été recueilli.".to_string())
            libelle_confirmer="Marquer transmis" on_confirmer=transmettre/>
        <ConfirmationDetaillee ouvert=confirmer_relecture id=format!("inc-l-rel-{id}") titre="Relire et appliquer ces mesures ?"
            message=Signal::derive(|| "Les mesures reçues deviennent des aménagements saisis (cours et examen) ; une mesure déjà active reste telle quelle. La nouvelle signature se fait à la première révision du dossier.".to_string())
            libelle_confirmer="Appliquer" on_confirmer=relire/>
        <ConfirmationDetaillee ouvert=confirmer_abandon id=format!("inc-l-aband-{id}") titre="Abandonner ce dossier ?"
            message=Signal::derive(|| "Le dossier sort du circuit et ne se rouvre pas.".to_string())
            libelle_confirmer="Abandonner" danger=true on_confirmer=abandonner/>
    }
}

// ── Famille et élève : lire puis répondre ──────────────────────────────────────────────────────────────────────────

#[component]
pub fn PageMesLiaisons() -> impl IntoView {
    let droits = use_droits();
    let ctx = session::use_session();
    view! {
        <Title text="Dossier de liaison"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Dossier de liaison".to_string()
            sous_titre="Quand un élève change d'établissement : accepter ou refuser que ses aménagements suivent.".to_string()
        />
        {move || match ctx.moi.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| ctx.moi.refetch())/> }.into_any(),
            Some(Ok(moi)) => {
                let d = droits.get();
                if d.portail_famille { view! { <LiaisonsFamille/> }.into_any() }
                else if d.mes_absences { view! { <LiaisonsEleve moi=moi/> }.into_any() }
                else { view! { <AccesRefuse message="Cet écran est réservé aux familles et aux élèves."/> }.into_any() }
            }
        }}
    }
}

#[component]
fn LiaisonsFamille() -> impl IntoView {
    let enfants = LocalResource::new(|| async { session::client().enfants_famille().await });
    view! {
        {move || match enfants.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement de vos enfants…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| enfants.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun enfant rattaché" message="Aucun enfant n'est lié à votre compte. Contactez le secrétariat de l'établissement."/> }.into_any(),
            Some(Ok(l)) => view! { <LiaisonsEnfants enfants=l/> }.into_any(),
        }}
    }
}

#[component]
fn LiaisonsEnfants(enfants: Vec<Enfant>) -> impl IntoView {
    let liste = StoredValue::new(enfants.clone());
    let choisi = RwSignal::new(
        enfant_choisi(&enfants, None)
            .map(|i| i.to_string())
            .unwrap_or_default(),
    );
    let eleve = Signal::derive(move || {
        let d = choisi.get().parse::<Uuid>().ok();
        liste.with_value(|l| enfant_choisi(l, d))
    });
    view! { <ChoixEnfant enfants=enfants choisi=choisi/><LiaisonsChoisi eleve=eleve/> }
}

#[component]
fn LiaisonsEleve(moi: Moi) -> impl IntoView {
    match moi.eleve_id {
        Some(id) => view! { <LiaisonsChoisi eleve=Signal::derive(move || Some(id))/> }.into_any(),
        None => view! { <EtatVide titre="Compte non lié à une fiche élève" message="Le dossier ne peut pas être affiché. Contactez le secrétariat."/> }.into_any(),
    }
}

#[component]
fn LiaisonsChoisi(eleve: Signal<Option<Uuid>>) -> impl IntoView {
    let liste: LocalResource<Option<Result<Vec<LiaisonDto>, ent_web_api::ApiError>>> =
        LocalResource::new(move || {
            let id = eleve.get();
            async move {
                match id {
                    Some(id) => Some(session::client().inclusion_mes_liaisons(id).await),
                    None => None,
                }
            }
        });
    let cat = catalogue();
    view! {
        {move || match liste.get().flatten() {
            None => view! { <Squelette lignes=3 libelle="Chargement du dossier…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun dossier" message="Aucun dossier de liaison n'est ouvert pour cet élève."/> }.into_any(),
            Some(Ok(l)) => {
                let c = cat.get().unwrap_or_default();
                view! { <ul class="inc-liste inc-cartes">{l.into_iter().map(|d| view! { <li class="inc-carte"><LiaisonFamille liaison=d catalogue=c.clone() liste=liste/></li> }).collect_view()}</ul> }.into_any()
            }
        }}
    }
}

#[component]
fn LiaisonFamille(
    liaison: LiaisonDto,
    catalogue: Vec<(String, String)>,
    liste: LocalResource<Option<Result<Vec<LiaisonDto>, ent_web_api::ApiError>>>,
) -> impl IntoView {
    let id = liaison.id;
    let a_repondre = liaison.a_repondre;
    let empreinte = liaison.empreinte.clone();
    let lu = RwSignal::new(false);
    let err = RwSignal::new(None::<String>);
    let reponse = RwSignal::new(None::<&'static str>);
    let confirmer = RwSignal::new(false);
    let incertain = RwSignal::new(false);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let envoyer = Callback::new(move |_| {
        let Some(r) = reponse.get_untracked() else {
            return;
        };
        let e = empreinte.clone();
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_repondre_liaison(
                    id,
                    &ReponseLiaisonDto {
                        reponse: r.to_string(),
                        empreinte: e,
                    },
                )
                .await
            {
                Ok(_) => Ok(if r == "accord" {
                    "Votre accord est enregistré."
                } else {
                    "Votre opposition est enregistrée : le dossier ne sera pas transmis."
                }
                .to_string()),
                Err(e) => {
                    if resultat_incertain(&e) {
                        incertain.set(true);
                        liste.refetch();
                    }
                    Err(e)
                }
            }
        });
    });
    let demander = move |r: &'static str| {
        move |_| {
            if lu.get_untracked() {
                err.set(None);
                reponse.set(Some(r));
                confirmer.set(true);
            } else {
                err.set(Some(
                    "Cochez que vous avez lu les mesures du dossier.".into(),
                ));
            }
        }
    };
    view! {
        <RetourEcriture ecriture=ecriture/>
        <h2 class="vs-section-titre">{nom_eleve(&liaison)}" "<Badge libelle=libelle_statut(&liaison.statut) ton=ton(&liaison.statut)/></h2>
        <p>{format!("{} : {}.", libelle_sens(&liaison.sens), liaison.correspondant)}</p>
        <h3>"Mesures du dossier"</h3>
        <ul>{liaison.mesures.iter().map(|c| view! { <li>{libelle_mesure(c, &catalogue)}</li> }).collect_view()}</ul>
        {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="La réponse a peut-être été enregistrée malgré l'erreur : la liste a été relue, vérifiez avant de réessayer."/> })}
        {a_repondre.then(|| view! {
            <p class="texte-attenue">"Votre réponse porte sur le contenu exact affiché ci-dessus. Rien n'est transmis sans accord, et une opposition est définitive."</p>
            <Case id=format!("inc-l-lu-{id}") libelle="J'ai lu les mesures du dossier" coche=lu/>
            {move || err.get().map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
            <div class="inc-filtres">
                <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(demander("accord"))>"Donner mon accord"</Bouton>
                <Bouton variante=Variante::Danger desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(demander("opposition"))>"Refuser la transmission"</Bouton>
            </div>
        })}
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-l-rep-{id}") titre="Confirmer votre réponse ?"
            message=Signal::derive(move || match reponse.get() { Some("accord") => "Vous acceptez que ces mesures soient transmises à l'établissement indiqué.".to_string(), _ => "Vous refusez la transmission : le dossier ne sera pas transmis.".to_string() })
            libelle_confirmer="Confirmer" on_confirmer=envoyer/>
    }
}
