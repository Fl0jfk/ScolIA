//! Réunions d'équipe (socle 35, W4) : `/web/inclusion/reunions` (direction et référents) et
//! `/web/inclusion/mes-bilans` (personnel invité à rédiger un bilan). On choisit d'abord l'élève (aucun identifiant
//! d'élève dans l'adresse) ; l'historique de ses réunions est chargé **une fois** (lecture tracée), rechargé après
//! chaque écriture. Chaque geste est confirmé ou contrôlé localement comme le serveur, qui reste l'autorité.
//! Convoquer la famille ou l'élève demande leur compte : voir la conception (écart W4).

use ent_types::inclusion::{
    AjouterConvoqueDto, BilanARedigerDto, DecisionSaisieDto, DemanderBilansDto, NouveauBilanDto,
    PlanifierReunionDto, PresenceReunionDto, ReporterReunionDto, ReunionDto, TenirReunionDto,
};
use ent_web_ui::{
    AccesRefuse, Alerte, Badge, Bouton, Case, ChampTexte, EnTetePage, EtatVide, Niveau, Selection,
    Squelette, Taille, TonEtat, Variante, ZoneTexte,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::modeles_modele::resultat_incertain;
use super::reunions_modele::{
    candidats_convocation, compteur, decision_avec_mesure, decisions, gestes, libelle_decision,
    libelle_heure, libelle_motif_annulation, libelle_nature, libelle_qualite, libelle_statut,
    lire_heure, lire_jour, lire_jour_facultatif, lire_lieu, lire_matiere, lire_nom_externe,
    lire_texte, motifs_annulation, natures, phrase, qualites_personnel, trier, verifier_decisions,
};
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::composants_metier::recherche_eleve::RechercheEleve;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::{aujourdhui, date_complete, date_heure_paris};

const CANDIDATS_AFFICHES: usize = 20;

type Liste = LocalResource<Result<Vec<ReunionDto>, ent_web_api::ApiError>>;

fn porte(
    titre: &'static str,
    sous: &'static str,
    refus: &'static str,
    admis: fn(&AccesInclusion) -> bool,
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
                if admis(&AccesInclusion::new(dto)) { contenu() } else { view! { <AccesRefuse message=refus/> }.into_any() }
            }
        }}
    }
}

#[component]
pub fn PageReunions() -> impl IntoView {
    porte(
        "Réunions d'équipe",
        "Équipes éducatives, ESS et réunions de suivi : planifier, convoquer, tenir, diffuser.",
        "Les réunions d'équipe sont réservées à la direction et aux référents de l'inclusion.",
        |a| a.gere(),
        || view! { <ContenuReunions/> }.into_any(),
    )
}

#[component]
pub fn PageMesBilans() -> impl IntoView {
    porte(
        "Mes bilans à rédiger",
        "Les réunions pour lesquelles on vous demande un bilan de matière.",
        "Les bilans sont réservés au personnel qui enseigne ou accompagne des élèves concernés.",
        |a| a.lecture_mesures() || a.gere(),
        || view! { <ContenuMesBilans/> }.into_any(),
    )
}

#[component]
fn ContenuReunions() -> impl IntoView {
    let eleve = RwSignal::new(None::<(Uuid, String)>);
    view! {
        <Alerte niveau=Niveau::Info titre="La consultation des réunions est enregistrée, élève par élève."/>
        <section aria-labelledby="inc-r-choix">
            <h2 id="inc-r-choix" class="vs-section-titre">"Choisir un élève"</h2>
            <RechercheEleve id="inc-r-eleve" libelle="Nom ou prénom de l'élève" action="Voir les réunions de"
                on_choisir=Callback::new(move |(id, nom)| eleve.set(Some((id, nom))))/>
        </section>
        {move || eleve.get().map(|(id, nom)| view! { <ReunionsEleve eleve=id nom=nom/> })}
    }
}

#[component]
fn ReunionsEleve(eleve: Uuid, nom: String) -> impl IntoView {
    let liste: Liste =
        LocalResource::new(
            move || async move { session::client().inclusion_reunions(eleve).await },
        );
    let titre = format!("Réunions de {nom}");
    let planifier = RwSignal::new(false);
    view! {
        <section aria-labelledby="inc-r-liste">
            <h2 id="inc-r-liste" class="vs-section-titre">{titre}</h2>
            <div class="inc-filtres">
                <Bouton variante=Variante::Primaire on_click=Callback::new(move |_| planifier.update(|p| *p = !*p))>"Planifier une réunion"</Bouton>
            </div>
            {move || planifier.get().then(|| view! { <FormulairePlanification eleve=eleve liste=liste on_fini=Callback::new(move |_| planifier.set(false))/> })}
            {move || match liste.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement des réunions…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucune réunion" message="Aucune réunion n'a été planifiée pour cet élève."/> }.into_any(),
                Some(Ok(l)) => {
                    let l = trier(l, aujourdhui());
                    view! { <ul class="inc-liste inc-cartes">{l.into_iter().map(|r| view! { <li class="inc-carte"><Reunion reunion=r liste=liste/></li> }).collect_view()}</ul> }.into_any()
                }
            }}
        </section>
    }
}

#[component]
fn FormulairePlanification(eleve: Uuid, liste: Liste, on_fini: Callback<()>) -> impl IntoView {
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let incertain = RwSignal::new(false);
    let nature = RwSignal::new(String::new());
    let jour = RwSignal::new(String::new());
    let heure = RwSignal::new(String::new());
    let lieu = RwSignal::new(String::new());
    let (e_nature, e_jour, e_heure, e_lieu) = (
        RwSignal::new(None::<String>),
        RwSignal::new(None::<String>),
        RwSignal::new(None::<String>),
        RwSignal::new(None::<String>),
    );
    let a_envoyer = RwSignal::new(None::<PlanifierReunionDto>);
    let confirmer = RwSignal::new(false);
    let mut opts = vec![(String::new(), "Choisir…".to_string())];
    opts.extend(natures());
    let verifier = Callback::new(move |_| {
        let n = nature.get_untracked();
        e_nature.set(
            n.is_empty()
                .then(|| "Choisissez la nature de la réunion.".to_string()),
        );
        let j = lire_jour(&jour.get_untracked());
        let h = lire_heure(&heure.get_untracked());
        let l = lire_lieu(&lieu.get_untracked());
        e_jour.set(j.clone().err());
        e_heure.set(h.clone().err());
        e_lieu.set(l.clone().err());
        if let (false, Ok(j), Ok(h), Ok(l)) = (n.is_empty(), j, h, l) {
            a_envoyer.set(Some(PlanifierReunionDto {
                eleve_id: eleve,
                nature: n,
                jour: j,
                heure: h,
                lieu: l,
                dossier_id: None,
            }));
            confirmer.set(true);
        }
    });
    let envoyer = Callback::new(move |_| {
        let Some(p) = a_envoyer.get_untracked() else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client().inclusion_planifier_reunion(&p).await {
                Ok(r) => {
                    on_fini.run(());
                    Ok(format!("Réunion planifiée le {}.", date_complete(r.jour)))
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
        <section aria-labelledby="inc-r-plan">
            <h3 id="inc-r-plan">"Planifier une réunion"</h3>
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="La réunion a peut-être été créée malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            <Selection id="inc-r-nature" libelle="Nature" valeur=nature options=opts requis=true erreur=e_nature/>
            <ChampTexte id="inc-r-jour" libelle="Jour" valeur=jour aide="Au format 2027-03-31, d'aujourd'hui à dans un an." requis=true erreur=e_jour/>
            <ChampTexte id="inc-r-heure" libelle="Heure (facultative)" valeur=heure aide="Au format 14:30." erreur=e_heure/>
            <ChampTexte id="inc-r-lieu" libelle="Lieu (facultatif)" valeur=lieu aide="120 caractères au plus." erreur=e_lieu/>
            <div class="inc-filtres">
                <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=verifier>"Planifier"</Bouton>
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| on_fini.run(()))>"Fermer"</Bouton>
            </div>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id="inc-r-confirmer-plan" titre="Planifier cette réunion ?"
            message=Signal::derive(move || a_envoyer.get().map(|p| format!("{} le {}. Les convoqués se choisissent ensuite.", libelle_nature(&p.nature), date_complete(p.jour))).unwrap_or_default())
            libelle_confirmer="Planifier" on_confirmer=envoyer/>
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Reporter,
    Annuler,
    Convoquer,
    Bilans,
    Tenir,
    ComptesRendus,
    LireBilans,
}

#[component]
fn Reunion(reunion: ReunionDto, liste: Liste) -> impl IntoView {
    let id = reunion.id;
    let g = gestes(&reunion, aujourdhui());
    let action = RwSignal::new(None::<Action>);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let confirmer_diffusion = RwSignal::new(false);
    let ton = match reunion.statut.as_str() {
        "planifiee" => TonEtat::Ok,
        _ => TonEtat::Neutre,
    };
    let diffuser = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_diffuser_reunion(id)
                .await
                .map(|()| "Relevé diffusé aux convoqués.".to_string())
        });
    });
    let bouton = move |a: Action, texte: &'static str| {
        view! {
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte
                desactive=Signal::derive(move || ecriture.en_cours.get())
                on_click=Callback::new(move |_| action.update(|c| *c = if *c == Some(a) { None } else { Some(a) }))>
                {texte}
            </Bouton>
        }
    };
    let ph = phrase(&reunion);
    let r_form = reunion.clone();
    view! {
        <RetourEcriture ecriture=ecriture/>
        <h3 class="vs-section-titre"><span class="ui-sr">{ph}</span>
            <span aria-hidden="true">{libelle_nature(&reunion.nature)}</span></h3>
        <p aria-hidden="true">{date_complete(reunion.jour)}{reunion.heure.as_deref().map(|h| format!(" à {}", libelle_heure(h)))}{reunion.lieu.as_deref().map(|l| format!(", {l}"))}" "
            <Badge libelle=libelle_statut(&reunion.statut) ton=ton/></p>
        {reunion.annulee_motif.as_deref().map(|m| view! { <p class="texte-attenue">{format!("Annulée : {}", libelle_motif_annulation(m))}</p> })}
        {(reunion.reports > 0).then(|| view! { <p class="texte-attenue">{format!("Reportée {} fois.", reunion.reports)}</p> })}
        {(!reunion.convoques.is_empty()).then(|| view! {
            <h4>"Convoqués"</h4>
            <ul>{reunion.convoques.iter().map(|c| {
                let present = match c.present { Some(true) => ", présent", Some(false) => ", absent", None => "" };
                view! { <li>{format!("{}{}{present}", libelle_qualite(&c.qualite), c.libelle.as_deref().map(|l| format!(" : {l}")).unwrap_or_default())}</li> }
            }).collect_view()}</ul>
        })}
        {(!reunion.decisions.is_empty()).then(|| view! {
            <h4>"Décisions"</h4>
            <ul>{reunion.decisions.iter().map(|d| view! { <li>{format!("{}{}", libelle_decision(&d.decision), d.mesure_libelle.as_deref().map(|m| format!(" : {m}")).unwrap_or_default())}</li> }).collect_view()}</ul>
        })}
        {reunion.diffuse_le.map(|le| view! { <p class="texte-attenue">{format!("Relevé diffusé le {}.", date_heure_paris(le))}</p> })}
        <div class="inc-filtres">
            {g.convoquer.then(|| bouton(Action::Convoquer, "Convoquer"))}
            {g.reporter.then(|| bouton(Action::Reporter, "Reporter"))}
            {g.demander_bilans.then(|| bouton(Action::Bilans, "Demander les bilans"))}
            {g.tenir.then(|| bouton(Action::Tenir, "Déclarer tenue"))}
            {g.annuler.then(|| bouton(Action::Annuler, "Annuler la réunion"))}
            {(reunion.statut != "annulee").then(|| bouton(Action::LireBilans, "Lire les bilans"))}
            {g.comptes_rendus.then(|| bouton(Action::ComptesRendus, "Comptes rendus"))}
            {g.diffuser.then(|| view! {
                <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                    on_click=Callback::new(move |_| confirmer_diffusion.set(true))>"Diffuser le relevé"</Bouton>
            })}
        </div>
        {move || action.get().map(|a| {
            let fini = Callback::new(move |_| action.set(None));
            match a {
                Action::Reporter => view! { <FormReport id=id ecriture=ecriture on_fini=fini/> }.into_any(),
                Action::Annuler => view! { <FormAnnulation id=id ecriture=ecriture on_fini=fini/> }.into_any(),
                Action::Convoquer => view! { <FormConvocation reunion=r_form.clone() liste=liste on_fini=fini/> }.into_any(),
                Action::Bilans => view! { <FormDemandeBilans id=id ecriture=ecriture on_fini=fini/> }.into_any(),
                Action::Tenir => view! { <FormTenue reunion=r_form.clone() ecriture=ecriture on_fini=fini/> }.into_any(),
                Action::ComptesRendus => view! { <ComptesRendus id=id/> }.into_any(),
                Action::LireBilans => view! { <BilansLus id=id/> }.into_any(),
            }
        })}
        <ConfirmationDetaillee ouvert=confirmer_diffusion id=format!("inc-r-diff-{id}") titre="Diffuser le relevé ?"
            message=Signal::derive(|| "Le relevé de décisions devient lisible de tous les convoqués. Le compte rendu, lui, n'est jamais diffusé. On ne diffuse qu'une fois.".to_string())
            libelle_confirmer="Diffuser" on_confirmer=diffuser/>
    }
}

#[component]
fn FormReport(id: Uuid, ecriture: Ecriture, on_fini: Callback<()>) -> impl IntoView {
    let jour = RwSignal::new(String::new());
    let heure = RwSignal::new(String::new());
    let (e_jour, e_heure) = (RwSignal::new(None::<String>), RwSignal::new(None::<String>));
    let valider = Callback::new(move |_| {
        let j = lire_jour(&jour.get_untracked());
        let h = lire_heure(&heure.get_untracked());
        e_jour.set(j.clone().err());
        e_heure.set(h.clone().err());
        if let (Ok(jour), Ok(heure)) = (j, h) {
            ecriture.lancer(async move {
                session::client()
                    .inclusion_reporter_reunion(id, &ReporterReunionDto { jour, heure })
                    .await
                    .map(|r| format!("Réunion reportée au {}.", date_complete(r.jour)))
            });
            on_fini.run(());
        }
    });
    view! {
        <section aria-label="Reporter la réunion">
            <h4>"Reporter"</h4>
            <p class="texte-attenue">"Cinq reports au plus ; les convoqués gardent leur convocation."</p>
            <ChampTexte id=format!("inc-r-rep-j-{id}") libelle="Nouveau jour" valeur=jour aide="Au format 2027-03-31." requis=true erreur=e_jour/>
            <ChampTexte id=format!("inc-r-rep-h-{id}") libelle="Nouvelle heure (facultative)" valeur=heure aide="Au format 14:30." erreur=e_heure/>
            <Bouton variante=Variante::Primaire on_click=valider>"Reporter"</Bouton>
        </section>
    }
}

#[component]
fn FormAnnulation(id: Uuid, ecriture: Ecriture, on_fini: Callback<()>) -> impl IntoView {
    let motif = RwSignal::new(String::new());
    let err = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let mut opts = vec![(String::new(), "Choisir…".to_string())];
    opts.extend(motifs_annulation());
    let annuler = Callback::new(move |_| {
        let m = motif.get_untracked();
        ecriture.lancer(async move {
            session::client()
                .inclusion_annuler_reunion(id, &m)
                .await
                .map(|()| "Réunion annulée.".to_string())
        });
        on_fini.run(());
    });
    view! {
        <section aria-label="Annuler la réunion">
            <h4>"Annuler la réunion"</h4>
            <Selection id=format!("inc-r-ann-{id}") libelle="Motif" valeur=motif options=opts requis=true erreur=err/>
            <Bouton variante=Variante::Danger on_click=Callback::new(move |_| {
                if motif.get_untracked().is_empty() { err.set(Some("Choisissez un motif.".into())); } else { err.set(None); confirmer.set(true); }
            })>"Annuler la réunion"</Bouton>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-r-ann-conf-{id}") titre="Annuler cette réunion ?"
            message=Signal::derive(move || format!("Motif : {}. Une réunion annulée ne se rouvre pas.", libelle_motif_annulation(&motif.get())))
            libelle_confirmer="Annuler la réunion" danger=true on_confirmer=annuler/>
    }
}

#[component]
fn FormDemandeBilans(id: Uuid, ecriture: Ecriture, on_fini: Callback<()>) -> impl IntoView {
    let limite = RwSignal::new(String::new());
    let err = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let envoyer = Callback::new(move |_| {
        let Ok(l) = lire_jour_facultatif(&limite.get_untracked()) else {
            return;
        };
        ecriture.lancer(async move {
            session::client()
                .inclusion_demander_bilans(id, &DemanderBilansDto { limite: l })
                .await
                .map(|_| "Bilans demandés aux professeurs de l'élève.".to_string())
        });
        on_fini.run(());
    });
    view! {
        <section aria-label="Demander les bilans">
            <h4>"Demander les bilans"</h4>
            <p class="texte-attenue">"Une seule demande par réunion. Les professeurs de l'élève retrouvent la demande dans « Mes bilans à rédiger »."</p>
            <ChampTexte id=format!("inc-r-bil-{id}") libelle="Date limite (facultative)" valeur=limite aide="Au format 2027-03-31, au plus le jour de la réunion." erreur=err/>
            <Bouton variante=Variante::Primaire on_click=Callback::new(move |_| match lire_jour_facultatif(&limite.get_untracked()) {
                Ok(_) => { err.set(None); confirmer.set(true); }
                Err(m) => err.set(Some(m)),
            })>"Demander les bilans"</Bouton>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-r-bil-conf-{id}") titre="Demander les bilans ?"
            message=Signal::derive(|| "Les professeurs de l'élève pourront rédiger leur bilan jusqu'à la date limite. La demande ne se refait pas.".to_string())
            libelle_confirmer="Demander" on_confirmer=envoyer/>
    }
}

#[component]
fn FormConvocation(reunion: ReunionDto, liste: Liste, on_fini: Callback<()>) -> impl IntoView {
    let id = reunion.id;
    let comptes =
        LocalResource::new(
            move || async move { session::client().inclusion_convocables(id).await },
        );
    let ecriture = Ecriture::nouveau(Callback::new(move |_| {
        liste.refetch();
        comptes.refetch();
    }));
    let annuaire =
        LocalResource::new(|| async { session::client().annuaire_personnel("", "actif").await });
    let recherche = RwSignal::new(String::new());
    let qualite = RwSignal::new(String::new());
    let err_q = RwSignal::new(None::<String>);
    let exterieur = RwSignal::new(false);
    let nom_ext = RwSignal::new(String::new());
    let err_nom = RwSignal::new(None::<String>);
    let reunion = StoredValue::new(reunion);
    let mut opts = vec![(String::new(), "Choisir…".to_string())];
    opts.extend(qualites_personnel());
    let envoyer = move |corps: AjouterConvoqueDto, nom: String| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_convoquer(id, &corps)
                .await
                .map(|_| format!("{nom} est convoqué."))
        });
    };
    view! {
        <section aria-label="Convoquer">
            <h4>"Convoquer"</h4>
            <RetourEcriture ecriture=ecriture/>
            <h5>"Famille et élève"</h5>
            {move || match comptes.get() {
                None => view! { <Squelette lignes=1 libelle="Chargement des comptes…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| comptes.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucun compte famille ou élève à proposer (déjà convoqués, ou sans autorité parentale d'un mineur)."</p> }.into_any(),
                Some(Ok(l)) => view! { <ul class="inc-liste">{l.into_iter().map(|c| {
                    let nom = c.libelle.clone().unwrap_or_else(|| libelle_qualite(&c.qualite).to_string());
                    let pour = nom.clone();
                    let (u, q) = (c.user_id, c.qualite.clone());
                    view! { <li class="inc-ligne"><span>{libelle_qualite(&c.qualite)}{c.libelle.clone().map(|l| format!(" : {l}"))}</span>
                        <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                            libelle_accessible=format!("Convoquer {pour}")
                            on_click=Callback::new(move |_| {
                                envoyer(AjouterConvoqueDto { qualite: q.clone(), agent_id: None, user_id: Some(u), nom_externe: None }, nom.clone());
                            })>"Convoquer"</Bouton></li> }
                }).collect_view()}</ul> }.into_any(),
            }}
            <h5>"Personnel et intervenants"</h5>
            <Selection id=format!("inc-r-conv-q-{id}") libelle="Qualité" valeur=qualite options=opts requis=true erreur=err_q/>
            <Case id=format!("inc-r-conv-ext-{id}") libelle="Intervenant extérieur (sans compte)" coche=exterieur/>
            {move || if exterieur.get() {
                view! {
                    <ChampTexte id=format!("inc-r-conv-nom-{id}") libelle="Nom de l'intervenant" valeur=nom_ext aide="80 caractères au plus." erreur=err_nom/>
                    <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(move |_| {
                        let q = qualite.get_untracked();
                        err_q.set(q.is_empty().then(|| "Choisissez la qualité.".to_string()));
                        match lire_nom_externe(&nom_ext.get_untracked()) {
                            Ok(n) if !q.is_empty() => {
                                err_nom.set(None);
                                envoyer(AjouterConvoqueDto { qualite: q, agent_id: None, user_id: None, nom_externe: Some(n.clone()) }, n);
                                nom_ext.set(String::new());
                            }
                            Ok(_) => err_nom.set(None),
                            Err(m) => err_nom.set(Some(m)),
                        }
                    })>"Convoquer l'intervenant"</Bouton>
                }.into_any()
            } else {
                view! {
                    <ChampTexte id=format!("inc-r-conv-rech-{id}") libelle="Chercher dans le personnel" valeur=recherche aide="Nom ou prénom."/>
                    {move || match annuaire.get() {
                        None => view! { <Squelette lignes=2 libelle="Chargement du personnel…"/> }.into_any(),
                        Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| annuaire.refetch())/> }.into_any(),
                        Some(Ok(agents)) => {
                            let trouves: Vec<_> = reunion.with_value(|r| candidats_convocation(&agents, r, &recherche.get(), CANDIDATS_AFFICHES).into_iter().cloned().collect());
                            if trouves.is_empty() {
                                view! { <EtatVide titre="Personne à proposer" message="Aucune personne du personnel ne correspond."/> }.into_any()
                            } else {
                                view! { <ul class="inc-liste">{trouves.into_iter().map(|a| {
                                    let (agent, nom) = (a.agent_id, a.nom_affiche.clone());
                                    let pour = nom.clone();
                                    view! { <li class="inc-ligne"><span>{nom.clone()}{a.fonction_libelle.clone().map(|f| format!(" — {f}"))}</span>
                                        <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                                            libelle_accessible=format!("Convoquer {pour}")
                                            on_click=Callback::new(move |_| {
                                                let q = qualite.get_untracked();
                                                if q.is_empty() { err_q.set(Some("Choisissez la qualité.".into())); return; }
                                                err_q.set(None);
                                                envoyer(AjouterConvoqueDto { qualite: q, agent_id: Some(agent), user_id: None, nom_externe: None }, nom.clone());
                                            })>"Convoquer"</Bouton></li> }
                                }).collect_view()}</ul> }.into_any()
                            }
                        }
                    }}
                }.into_any()
            }}
            <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| on_fini.run(()))>"Fermer"</Bouton>
        </section>
    }
}

#[component]
fn FormTenue(reunion: ReunionDto, ecriture: Ecriture, on_fini: Callback<()>) -> impl IntoView {
    let id = reunion.id;
    let catalogue = LocalResource::new(|| async { session::client().catalogue_sante().await });
    let presents: Vec<(Uuid, String, RwSignal<bool>)> = reunion
        .convoques
        .iter()
        .map(|c| {
            let nom = format!(
                "{}{}",
                libelle_qualite(&c.qualite),
                c.libelle
                    .as_deref()
                    .map(|l| format!(" : {l}"))
                    .unwrap_or_default()
            );
            (c.id, nom, RwSignal::new(true))
        })
        .collect();
    let presents = StoredValue::new(presents);
    let choix = RwSignal::new(Vec::<DecisionSaisieDto>::new());
    let decision = RwSignal::new(String::new());
    let mesure = RwSignal::new(String::new());
    let err_dec = RwSignal::new(None::<String>);
    let err_gen = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let mut opts = vec![(String::new(), "Choisir…".to_string())];
    opts.extend(decisions());
    let ajouter = Callback::new(move |_| {
        let d = decision.get_untracked();
        if d.is_empty() {
            err_dec.set(Some("Choisissez une décision.".into()));
            return;
        }
        let m = mesure.get_untracked();
        let nouveau = DecisionSaisieDto {
            decision: d.clone(),
            mesure_code: decision_avec_mesure(&d)
                .then(|| m.clone())
                .filter(|m| !m.is_empty()),
        };
        let mut essai = choix.get_untracked();
        essai.push(nouveau);
        match verifier_decisions(&essai) {
            Ok(()) => {
                err_dec.set(None);
                choix.set(essai);
                decision.set(String::new());
                mesure.set(String::new());
            }
            Err(m) => err_dec.set(Some(m)),
        }
    });
    let envoyer = Callback::new(move |_| {
        let d = choix.get_untracked();
        if let Err(m) = verifier_decisions(&d) {
            err_gen.set(Some(m));
            return;
        }
        err_gen.set(None);
        let presences: Vec<PresenceReunionDto> = presents.with_value(|p| {
            p.iter()
                .map(|(pid, _, s)| PresenceReunionDto {
                    participant_id: *pid,
                    present: s.get_untracked(),
                })
                .collect()
        });
        let corps = TenirReunionDto {
            presences,
            decisions: d,
        };
        ecriture.lancer(async move {
            session::client()
                .inclusion_tenir_reunion(id, &corps)
                .await
                .map(|_| "Réunion déclarée tenue.".to_string())
        });
        on_fini.run(());
    });
    view! {
        <section aria-label="Déclarer la réunion tenue">
            <h4>"Déclarer la réunion tenue"</h4>
            <p class="texte-attenue">"Présences et décisions ne se modifient plus ensuite : une mesure ajoutée ou retirée ici n'est qu'une décision notée ; elle ne change les mesures de l'élève que par une version de dossier signée."</p>
            {presents.with_value(|p| (!p.is_empty()).then(|| view! {
                <fieldset><legend>"Présences"</legend>
                    {p.iter().map(|(pid, nom, s)| view! { <Case id=format!("inc-r-pres-{pid}") libelle=format!("{nom} : présent") coche=*s/> }).collect_view()}
                </fieldset>
            }))}
            <fieldset><legend>"Décisions (relevé codé)"</legend>
                <ul>{move || choix.get().iter().enumerate().map(|(i, d)| {
                    let l = format!("{}{}", libelle_decision(&d.decision), d.mesure_code.as_deref().map(|m| format!(" : {m}")).unwrap_or_default());
                    let pour = l.clone();
                    view! { <li>{l}" "<Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Retirer la décision {pour}")
                        on_click=Callback::new(move |_| choix.update(|c| { if i < c.len() { c.remove(i); } }))>"Retirer"</Bouton></li> }
                }).collect_view()}</ul>
                <Selection id=format!("inc-r-dec-{id}") libelle="Décision" valeur=decision options=opts erreur=err_dec/>
                {move || decision_avec_mesure(&decision.get()).then(|| {
                    let options = match catalogue.get() {
                        Some(Ok(c)) => { let mut o = vec![(String::new(), "Choisir…".to_string())]; o.extend(c.amenagements.into_iter().map(|e| (e.code, e.libelle))); o }
                        _ => vec![(String::new(), "Chargement du catalogue…".to_string())],
                    };
                    view! { <Selection id=format!("inc-r-mes-{id}") libelle="Mesure du catalogue" valeur=mesure options=options requis=true/> }
                })}
                <Bouton variante=Variante::Secondaire on_click=ajouter>"Ajouter la décision"</Bouton>
            </fieldset>
            {move || err_gen.get().map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
            <div class="inc-filtres">
                <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(move |_| confirmer.set(true))>"Déclarer tenue"</Bouton>
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| on_fini.run(()))>"Fermer"</Bouton>
            </div>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-r-tenue-conf-{id}") titre="Déclarer cette réunion tenue ?"
            message=Signal::derive(move || format!("{} décision(s) seront inscrites au relevé. Présences et décisions ne se modifient plus ensuite.", choix.get().len()))
            libelle_confirmer="Déclarer tenue" on_confirmer=envoyer/>
    }
}

#[component]
fn ComptesRendus(id: Uuid) -> impl IntoView {
    let liste =
        LocalResource::new(
            move || async move { session::client().inclusion_comptes_rendus(id).await },
        );
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let texte = RwSignal::new(String::new());
    let err = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let incertain = RwSignal::new(false);
    let avertissement = RwSignal::new(false);
    let envoyer = Callback::new(move |_| {
        let Ok(t) = lire_texte(&texte.get_untracked()) else {
            return;
        };
        incertain.set(false);
        avertissement.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_ajouter_compte_rendu(id, &t)
                .await
            {
                Ok(r) => {
                    texte.set(String::new());
                    avertissement.set(r.avertissement);
                    Ok("Compte rendu ajouté.".to_string())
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
        <section aria-label="Comptes rendus">
            <h4>"Comptes rendus"</h4>
            <p class="texte-attenue">"Lus par la gestion seulement, jamais diffusés. Un compte rendu est scellé : on ajoute un complément, on ne modifie pas."</p>
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="Le compte rendu a peut-être été ajouté malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            {move || avertissement.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="Le texte semble nommer un trouble : le compte rendu est enregistré, relisez-le avec soin ; il ne peut plus être modifié."/> })}
            {move || match liste.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des comptes rendus…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucun compte rendu pour l'instant."</p> }.into_any(),
                Some(Ok(l)) => view! { <ul class="inc-liste">{l.into_iter().map(|c| view! {
                    <li><p class="texte-attenue">{date_heure_paris(c.le)}</p><p class="inc-texte" dir="auto">{c.texte}</p></li>
                }).collect_view()}</ul> }.into_any(),
            }}
            <ZoneTexte id=format!("inc-r-cr-{id}") libelle="Nouveau compte rendu ou complément" valeur=texte erreur=err aide="4000 caractères au plus. Sans diagnostic : décrivez les faits."/>
            <p class="texte-attenue" aria-live="polite">{move || compteur(&texte.get())}</p>
            <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(move |_| match lire_texte(&texte.get_untracked()) {
                Ok(_) => { err.set(None); confirmer.set(true); }
                Err(m) => err.set(Some(m)),
            })>"Ajouter"</Bouton>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-r-cr-conf-{id}") titre="Sceller ce compte rendu ?"
            message=Signal::derive(|| "Il sera enregistré tel quel et ne pourra plus être modifié ; une correction passe par un complément.".to_string())
            libelle_confirmer="Sceller" on_confirmer=envoyer/>
    }
}

#[component]
fn BilansLus(id: Uuid) -> impl IntoView {
    let bilans =
        LocalResource::new(
            move || async move { session::client().inclusion_bilans_reunion(id).await },
        );
    view! {
        <section aria-label="Bilans des professeurs">
            <h4>"Bilans des professeurs"</h4>
            <p class="texte-attenue">"La lecture est enregistrée dans le journal."</p>
            {move || match bilans.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des bilans…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| bilans.refetch())/> }.into_any(),
                Some(Ok(b)) => view! {
                    {match b.demande {
                        None => view! { <p>"Aucun bilan n'a été demandé pour cette réunion."</p> }.into_any(),
                        Some(d) => view! { <p>{match d.limite { Some(l) => format!("Bilans demandés, à rendre avant le {}.", date_complete(l)), None => "Bilans demandés, sans date limite.".to_string() }}</p> }.into_any(),
                    }}
                    <ul class="inc-liste">{b.bilans.into_iter().map(|x| view! {
                        <li><h5>{x.matiere}</h5><p class="texte-attenue">{date_heure_paris(x.le)}</p><p class="inc-texte" dir="auto">{x.texte}</p></li>
                    }).collect_view()}</ul>
                }.into_any(),
            }}
        </section>
    }
}

#[component]
fn ContenuMesBilans() -> impl IntoView {
    let liste = LocalResource::new(|| async { session::client().inclusion_mes_bilans().await });
    view! {
        {move || match liste.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement de vos bilans…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun bilan à rédiger" message="On ne vous a demandé aucun bilan pour l'instant."/> }.into_any(),
            Some(Ok(l)) => view! { <ul class="inc-liste inc-cartes">{l.into_iter().map(|b| view! { <li class="inc-carte"><BilanARediger bilan=b liste=liste/></li> }).collect_view()}</ul> }.into_any(),
        }}
    }
}

#[component]
fn BilanARediger(
    bilan: BilanARedigerDto,
    liste: LocalResource<Result<Vec<BilanARedigerDto>, ent_web_api::ApiError>>,
) -> impl IntoView {
    let id = bilan.reunion_id;
    let nom = format!("{} {}", bilan.prenom.trim(), bilan.nom.trim());
    let matiere = RwSignal::new(String::new());
    let texte = RwSignal::new(String::new());
    let (e_mat, e_txt) = (RwSignal::new(None::<String>), RwSignal::new(None::<String>));
    let confirmer = RwSignal::new(false);
    let incertain = RwSignal::new(false);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let envoyer = Callback::new(move |_| {
        let (Ok(m), Ok(t)) = (
            lire_matiere(&matiere.get_untracked()),
            lire_texte(&texte.get_untracked()),
        ) else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_saisir_bilan(
                    id,
                    &NouveauBilanDto {
                        matiere: m,
                        texte: t,
                    },
                )
                .await
            {
                Ok(()) => Ok("Bilan enregistré.".to_string()),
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
    let limite = bilan
        .limite
        .map(|l| format!("À rendre avant le {}.", date_complete(l)));
    view! {
        <RetourEcriture ecriture=ecriture/>
        <h2 class="vs-section-titre">{nom.clone()}</h2>
        <p>{format!("Réunion le {}.", date_complete(bilan.jour))}" "{limite}</p>
        {(!bilan.deja_rediges.is_empty()).then(|| view! { <p class="texte-attenue">{format!("Déjà rédigé : {}.", bilan.deja_rediges.join(", "))}</p> })}
        {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="Le bilan a peut-être été enregistré malgré l'erreur : vérifiez « Déjà rédigé » avant de réessayer."/> })}
        <p class="texte-attenue">"Décrivez ce que vous observez en classe, sans nommer de trouble ni de diagnostic. Un bilan est scellé : un par matière."</p>
        <ChampTexte id=format!("inc-b-mat-{id}") libelle="Matière" valeur=matiere aide="80 caractères au plus." requis=true erreur=e_mat/>
        <ZoneTexte id=format!("inc-b-txt-{id}") libelle="Bilan" valeur=texte requis=true erreur=e_txt aide="4000 caractères au plus."/>
        <p class="texte-attenue" aria-live="polite">{move || compteur(&texte.get())}</p>
        <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get())
            libelle_accessible=format!("Rédiger le bilan pour {nom}")
            on_click=Callback::new(move |_| {
                let m = lire_matiere(&matiere.get_untracked());
                let t = lire_texte(&texte.get_untracked());
                e_mat.set(m.clone().err());
                e_txt.set(t.clone().err());
                if m.is_ok() && t.is_ok() { confirmer.set(true); }
            })>"Enregistrer le bilan"</Bouton>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-b-conf-{id}") titre="Sceller ce bilan ?"
            message=Signal::derive(|| "Il sera enregistré tel quel et ne pourra plus être modifié. Il sera lu par la direction et les référents.".to_string())
            libelle_confirmer="Sceller" on_confirmer=envoyer/>
    }
}
