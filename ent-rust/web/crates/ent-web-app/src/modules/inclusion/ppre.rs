//! PPRE : objectifs et bilans (socle 35, W6). `/web/inclusion/ppre` (direction et référents : ouvrir un PPRE,
//! ajouter des objectifs, bilan ou retrait) et `/web/inclusion/mon-ppre` (famille ou élève : objectifs et bilans,
//! en lecture). Listes chargées à la demande (lectures tracées), rechargées après chaque écriture ; chaque geste
//! est confirmé et le serveur revérifie (échéance, plafonds, mots de diagnostic).

use ent_types::inclusion::{BilanObjectifPpreDto, DossierDto, OuvrirPpreDto, PpreDto};
use ent_web_api::{Enfant, Moi};
use ent_web_ui::{
    AccesRefuse, Alerte, Badge, Bouton, ChampTexte, EnTetePage, EtatVide, Niveau, Selection,
    Squelette, Taille, TonEtat, Variante, ZoneTexte,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::dossiers_modele::{lire_echeance, nom_eleve};
use super::modeles_modele::resultat_incertain;
use super::ppre_modele::{
    actifs, bilans, libelle_bilan, peut_ajouter, peut_evaluer, ppre_ouverts, verifier_objectif,
};
use crate::composants_metier::choix_enfant::{enfant_choisi, ChoixEnfant};
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::composants_metier::recherche_eleve::RechercheEleve;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::coquille::use_droits;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::{aujourdhui, date_complete, date_heure_paris};

type Liste = LocalResource<Result<Vec<DossierDto>, ent_web_api::ApiError>>;

fn porte(
    titre: &'static str,
    sous: &'static str,
    refus: &'static str,
    contenu: fn() -> AnyView,
) -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text=titre/>
        <EnTetePage surtitre="Inclusion".to_string() titre=titre.to_string() sous_titre=sous.to_string()/>
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => {
                if AccesInclusion::new(dto).gere() { contenu() } else { view! { <AccesRefuse message=refus/> }.into_any() }
            }
        }}
    }
}

#[component]
pub fn PagePpre() -> impl IntoView {
    porte(
        "PPRE",
        "Programme personnalisé de réussite éducative : objectifs, actions et bilans.",
        "Le PPRE est réservé à la direction et aux référents de l'inclusion.",
        || view! { <ContenuPpre/> }.into_any(),
    )
}

#[component]
fn ContenuPpre() -> impl IntoView {
    let liste: Liste =
        LocalResource::new(|| async { session::client().inclusion_dossiers(false).await });
    view! {
        <Alerte niveau=Niveau::Info titre="La consultation d'un PPRE est enregistrée, élève par élève."/>
        <OuvrirPpre liste=liste/>
        <h2 class="vs-section-titre">"PPRE ouverts"</h2>
        {move || match liste.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement des PPRE…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) => {
                let ouverts: Vec<DossierDto> = ppre_ouverts(&l).into_iter().cloned().collect();
                if ouverts.is_empty() {
                    view! { <EtatVide titre="Aucun PPRE ouvert" message="Ouvrez un PPRE pour un élève ci-dessus."/> }.into_any()
                } else {
                    view! { <ul class="inc-liste inc-cartes">{ouverts.into_iter().map(|d| view! { <li class="inc-carte"><PpreEleve dossier=d/></li> }).collect_view()}</ul> }.into_any()
                }
            }
        }}
    }
}

#[component]
fn OuvrirPpre(liste: Liste) -> impl IntoView {
    let eleve = RwSignal::new(None::<(Uuid, String)>);
    let echeance = RwSignal::new(String::new());
    let err_ech = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let incertain = RwSignal::new(false);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let envoyer = Callback::new(move |_| {
        let (Some((id, _)), Ok(e)) = (
            eleve.get_untracked(),
            lire_echeance(&echeance.get_untracked()),
        ) else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_ouvrir_ppre(&OuvrirPpreDto {
                    eleve_id: id,
                    echeance: e,
                })
                .await
            {
                Ok(_) => {
                    eleve.set(None);
                    echeance.set(String::new());
                    Ok("PPRE ouvert.".to_string())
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
        <section aria-labelledby="inc-p-ouvrir">
            <h2 id="inc-p-ouvrir" class="vs-section-titre">"Ouvrir un PPRE"</h2>
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="Le PPRE a peut-être été ouvert malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            <RechercheEleve id="inc-p-eleve" libelle="Nom ou prénom de l'élève" action="Ouvrir un PPRE pour"
                on_choisir=Callback::new(move |(id, nom)| eleve.set(Some((id, nom))))/>
            {move || eleve.get().map(|(_, n)| view! { <p>{format!("Élève choisi : {n}")}</p> })}
            <ChampTexte id="inc-p-echeance" libelle="Échéance du PPRE (facultative)" valeur=echeance aide="Au format 2027-06-30, pas dans le passé." erreur=err_ech/>
            <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get() || eleve.get().is_none())
                on_click=Callback::new(move |_| match lire_echeance(&echeance.get_untracked()) {
                    Ok(_) => { err_ech.set(None); confirmer.set(true); }
                    Err(m) => err_ech.set(Some(m)),
                })>"Ouvrir le PPRE"</Bouton>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id="inc-p-conf-ouvrir" titre="Ouvrir un PPRE ?"
            message=Signal::derive(move || format!("Un PPRE sera ouvert pour {}. Un élève n'en a qu'un à la fois ; la famille le lit dans « Mon PPRE ».", eleve.get().map(|(_, n)| n).unwrap_or_default()))
            libelle_confirmer="Ouvrir le PPRE" on_confirmer=envoyer/>
    }
}

#[component]
fn PpreEleve(dossier: DossierDto) -> impl IntoView {
    let id = dossier.id;
    let nom = nom_eleve(&dossier.prenom, &dossier.nom);
    let voir = RwSignal::new(false);
    let fiche = LocalResource::new(move || {
        let voulu = voir.get();
        async move {
            if voulu {
                Some(session::client().inclusion_objectifs_ppre(id).await)
            } else {
                None
            }
        }
    });
    let pour = nom.clone();
    view! {
        <h3 class="vs-section-titre">{nom}</h3>
        {dossier.echeance.map(|e| view! { <p class="texte-attenue">{format!("Échéance du PPRE : {}", date_complete(e))}</p> })}
        <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Voir les objectifs de {pour}")
            on_click=Callback::new(move |_| { if voir.get_untracked() { fiche.refetch(); } else { voir.set(true); } })>
            {move || if voir.get() { "Recharger les objectifs" } else { "Voir les objectifs" }}</Bouton>
        {move || voir.get().then(|| match fiche.get().flatten() {
            None => view! { <Squelette lignes=2 libelle="Chargement des objectifs…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| fiche.refetch())/> }.into_any(),
            Some(Ok(p)) => view! { <Objectifs ppre=p fiche=fiche/> }.into_any(),
        })}
    }
}

type Fiche = LocalResource<Option<Result<PpreDto, ent_web_api::ApiError>>>;

#[component]
fn Objectifs(ppre: PpreDto, fiche: Fiche) -> impl IntoView {
    let dossier = ppre.dossier_id;
    let ecriture = Ecriture::nouveau(Callback::new(move |_| fiche.refetch()));
    let incertain = RwSignal::new(false);
    let ajout = peut_ajouter(&ppre);
    let n_actifs = actifs(&ppre);
    let actifs_phrase = format!("{n_actifs} objectif(s) en cours sur 8 au plus.");
    let corbeille = RwSignal::new(None::<Uuid>);
    let confirmer_retrait = RwSignal::new(false);
    let retirer = Callback::new(move |_| {
        let Some(o) = corbeille.get_untracked() else {
            return;
        };
        ecriture.lancer(async move {
            session::client()
                .inclusion_retirer_objectif_ppre(o)
                .await
                .map(|()| "Objectif retiré.".to_string())
        });
    });
    let lignes = ppre
        .objectifs
        .iter()
        .filter(|o| !o.retire)
        .cloned()
        .collect::<Vec<_>>();
    let ppre_stock = StoredValue::new(ppre);
    view! {
        <RetourEcriture ecriture=ecriture/>
        {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="L'objectif a peut-être été enregistré malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
        <p class="texte-attenue">{actifs_phrase}</p>
        {if lignes.is_empty() {
            view! { <p class="texte-attenue">"Aucun objectif pour l'instant."</p> }.into_any()
        } else {
            view! { <ul class="inc-liste">{lignes.into_iter().map(|o| {
                let evaluable = ppre_stock.with_value(|p| peut_evaluer(p, &o));
                let oid = o.id;
                let titre = o.texte.clone();
                let pour = titre.clone();
                view! { <li class="inc-carte">
                    <p><strong>{titre}</strong></p>
                    {o.competence.clone().map(|c| view! { <p class="texte-attenue">{format!("Compétence : {c}")}</p> })}
                    {o.action.clone().map(|a| view! { <p>{format!("Action : {a}")}</p> })}
                    <p class="texte-attenue">{format!("Échéance : {}", date_complete(o.echeance))}</p>
                    {match (&o.bilan, o.bilan_le) {
                        (Some(b), le) => view! { <p><Badge libelle=libelle_bilan(b) ton=TonEtat::Info/>{le.map(|l| format!(" le {}", date_heure_paris(l)))}</p> }.into_any(),
                        _ => view! { <p><Badge libelle="Sans bilan" ton=TonEtat::Neutre/></p> }.into_any(),
                    }}
                    {evaluable.then(|| view! {
                        <BilanObjectif objectif=oid ecriture=ecriture/>
                        <Bouton variante=Variante::Danger taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                            libelle_accessible=format!("Retirer l'objectif : {pour}")
                            on_click=Callback::new(move |_| { corbeille.set(Some(oid)); confirmer_retrait.set(true); })>"Retirer (erreur de saisie)"</Bouton>
                    })}
                </li> }
            }).collect_view()}</ul> }.into_any()
        }}
        {if ajout {
            view! { <NouvelObjectif dossier=dossier ecriture=ecriture incertain=incertain fiche=fiche/> }.into_any()
        } else {
            view! { <p class="texte-attenue">"Plus d'ajout possible : PPRE clos, ou huit objectifs déjà en cours (faites d'abord le bilan)."</p> }.into_any()
        }}
        <ConfirmationDetaillee ouvert=confirmer_retrait id=format!("inc-p-retrait-{dossier}") titre="Retirer cet objectif ?"
            message=Signal::derive(|| "À n'utiliser que pour une erreur de saisie : l'objectif disparaît de la vue de la famille. Un objectif qui a un bilan ne se retire pas.".to_string())
            libelle_confirmer="Retirer" danger=true on_confirmer=retirer/>
    }
}

#[component]
fn BilanObjectif(objectif: Uuid, ecriture: Ecriture) -> impl IntoView {
    let choix = RwSignal::new(String::new());
    let err = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let mut opts = vec![(String::new(), "Choisir…".to_string())];
    opts.extend(bilans());
    let envoyer = Callback::new(move |_| {
        let b = choix.get_untracked();
        ecriture.lancer(async move {
            session::client()
                .inclusion_bilan_objectif_ppre(objectif, &BilanObjectifPpreDto { bilan: b })
                .await
                .map(|()| "Bilan enregistré.".to_string())
        });
    });
    view! {
        <Selection id=format!("inc-p-bilan-{objectif}") libelle="Bilan de l'objectif" valeur=choix options=opts erreur=err aide="Un seul bilan par objectif, définitif."/>
        <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
            on_click=Callback::new(move |_| { if choix.get_untracked().is_empty() { err.set(Some("Choisissez un bilan.".into())); } else { err.set(None); confirmer.set(true); } })>"Enregistrer le bilan"</Bouton>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-p-bilan-conf-{objectif}") titre="Enregistrer ce bilan ?"
            message=Signal::derive(move || format!("Bilan : {}. Il est définitif et visible de la famille.", libelle_bilan(&choix.get())))
            libelle_confirmer="Enregistrer le bilan" on_confirmer=envoyer/>
    }
}

#[component]
fn NouvelObjectif(
    dossier: Uuid,
    ecriture: Ecriture,
    incertain: RwSignal<bool>,
    fiche: Fiche,
) -> impl IntoView {
    let texte = RwSignal::new(String::new());
    let action = RwSignal::new(String::new());
    let competence = RwSignal::new(String::new());
    let echeance = RwSignal::new(String::new());
    let erreurs = RwSignal::new(super::ppre_modele::ErreursObjectif::default());
    let confirmer = RwSignal::new(false);
    let a_envoyer = RwSignal::new(None::<ent_types::inclusion::NouvelObjectifPpreDto>);
    let verifier = Callback::new(move |_| {
        match verifier_objectif(
            &competence.get_untracked(),
            &texte.get_untracked(),
            &action.get_untracked(),
            &echeance.get_untracked(),
            aujourdhui(),
        ) {
            Ok(n) => {
                erreurs.set(Default::default());
                a_envoyer.set(Some(n));
                confirmer.set(true);
            }
            Err(e) => erreurs.set(e),
        }
    });
    let envoyer = Callback::new(move |_| {
        let Some(n) = a_envoyer.get_untracked() else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_ajouter_objectif_ppre(dossier, &n)
                .await
            {
                Ok(_) => {
                    texte.set(String::new());
                    action.set(String::new());
                    competence.set(String::new());
                    echeance.set(String::new());
                    Ok("Objectif ajouté.".to_string())
                }
                Err(e) => {
                    if resultat_incertain(&e) {
                        incertain.set(true);
                        fiche.refetch();
                    }
                    Err(e)
                }
            }
        });
    });
    view! {
        <section aria-label="Ajouter un objectif">
            <h4>"Ajouter un objectif"</h4>
            <Alerte niveau=Niveau::Info titre="Décrivez ce qui est visé et les actions prévues, sans nommer de trouble ni de diagnostic : la famille lit ce texte."/>
            <ZoneTexte id=format!("inc-p-texte-{dossier}") libelle="Objectif visé" valeur=texte requis=true aide="300 caractères au plus." erreur=Signal::derive(move || erreurs.get().texte)/>
            <ZoneTexte id=format!("inc-p-action-{dossier}") libelle="Action prévue (facultative)" valeur=action aide="300 caractères au plus." erreur=Signal::derive(move || erreurs.get().action)/>
            <ChampTexte id=format!("inc-p-comp-{dossier}") libelle="Compétence (facultative)" valeur=competence aide="40 caractères au plus, par exemple « Lecture »." erreur=Signal::derive(move || erreurs.get().competence)/>
            <ChampTexte id=format!("inc-p-ech-{dossier}") libelle="Échéance" valeur=echeance requis=true aide="Au format 2027-03-31, dans l'année qui vient." erreur=Signal::derive(move || erreurs.get().echeance)/>
            <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=verifier>"Ajouter l'objectif"</Bouton>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-p-ajout-conf-{dossier}") titre="Ajouter cet objectif ?"
            message=Signal::derive(move || a_envoyer.get().map(|n| format!("« {} », échéance {}. La famille et l'élève le liront.", n.texte, date_complete(n.echeance))).unwrap_or_default())
            libelle_confirmer="Ajouter" on_confirmer=envoyer/>
    }
}

// ── Famille et élève ──

#[component]
pub fn PageMonPpre() -> impl IntoView {
    let droits = use_droits();
    let ctx = session::use_session();
    view! {
        <Title text="Mon PPRE"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Mon PPRE".to_string()
            sous_titre="Les objectifs fixés avec l'équipe et où ils en sont.".to_string()
        />
        {move || match ctx.moi.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| ctx.moi.refetch())/> }.into_any(),
            Some(Ok(moi)) => {
                let d = droits.get();
                if d.portail_famille { view! { <PpreFamille/> }.into_any() }
                else if d.mes_absences { view! { <PpreEleve2 moi=moi/> }.into_any() }
                else { view! { <AccesRefuse message="Cet écran est réservé aux familles et aux élèves."/> }.into_any() }
            }
        }}
    }
}

#[component]
fn PpreFamille() -> impl IntoView {
    let enfants = LocalResource::new(|| async { session::client().enfants_famille().await });
    view! {
        {move || match enfants.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement de vos enfants…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| enfants.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun enfant rattaché" message="Aucun enfant n'est lié à votre compte. Contactez le secrétariat de l'établissement."/> }.into_any(),
            Some(Ok(l)) => view! { <PpreEnfants enfants=l/> }.into_any(),
        }}
    }
}

#[component]
fn PpreEnfants(enfants: Vec<Enfant>) -> impl IntoView {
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
    view! { <ChoixEnfant enfants=enfants choisi=choisi/><PpreChoisi eleve=eleve/> }
}

#[component]
fn PpreEleve2(moi: Moi) -> impl IntoView {
    match moi.eleve_id {
        Some(id) => view! { <PpreChoisi eleve=Signal::derive(move || Some(id))/> }.into_any(),
        None => view! { <EtatVide titre="Compte non lié à une fiche élève" message="Le PPRE ne peut pas être affiché. Contactez le secrétariat."/> }.into_any(),
    }
}

#[component]
fn PpreChoisi(eleve: Signal<Option<Uuid>>) -> impl IntoView {
    let ppre = LocalResource::new(move || {
        let e = eleve.get();
        async move {
            match e {
                Some(id) => Some(session::client().inclusion_mon_ppre(id).await),
                None => None,
            }
        }
    });
    view! {
        {move || match ppre.get().flatten() {
            None => view! { <Squelette lignes=3 libelle="Chargement du PPRE…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| ppre.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Pas de PPRE" message="Aucun PPRE n'est ouvert pour le moment."/> }.into_any(),
            Some(Ok(l)) => view! { <ul class="inc-liste inc-cartes">{l.into_iter().map(|p| view! { <li class="inc-carte"><PpreLu ppre=p/></li> }).collect_view()}</ul> }.into_any(),
        }}
    }
}

#[component]
fn PpreLu(ppre: PpreDto) -> impl IntoView {
    view! {
        <p>{if ppre.clos { view! { <Badge libelle="Clos" ton=TonEtat::Neutre/> } } else { view! { <Badge libelle="En cours" ton=TonEtat::Ok/> } }}
            {ppre.echeance.map(|e| format!(" Échéance du PPRE : {}", date_complete(e)))}</p>
        {if ppre.objectifs.is_empty() {
            view! { <p class="texte-attenue">"Aucun objectif pour l'instant."</p> }.into_any()
        } else {
            view! { <ul class="inc-liste">{ppre.objectifs.into_iter().map(|o| view! { <li class="inc-ligne">
                <span><strong>{o.texte}</strong>{o.action.map(|a| format!(" — action : {a}"))}{format!(" (pour le {})", date_complete(o.echeance))}</span>
                {match o.bilan {
                    Some(b) => view! { <Badge libelle=libelle_bilan(&b) ton=TonEtat::Info/> }.into_any(),
                    None => view! { <Badge libelle="En cours" ton=TonEtat::Neutre/> }.into_any(),
                }}
            </li> }).collect_view()}</ul> }.into_any()
        }}
    }
}
