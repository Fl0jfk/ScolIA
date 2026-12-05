//! Aménagements d'examens (socle 35, W5b) : `/web/inclusion/examens` (direction et référents : campagnes, candidats,
//! demandes, dépôt, décision, port vers le socle 38) et `/web/inclusion/mes-demandes-examen` (famille ou élève
//! majeur : lire la demande puis la signer sur l'empreinte lue). Chaque liste est chargée **à la demande** (lectures
//! tracées), rechargée après une écriture ; chaque geste est confirmé ; aucun identifiant d'élève dans l'adresse.
//! La reconduction d'une demande d'un examen antérieur n'est pas encore proposée (voir la conception).

use ent_types::inclusion::{
    AFaireExamenDto, DemandeExamenDto, PreparerDemandeExamenDto, SessionExamenDto,
    SignerDemandeExamenDto,
};
use ent_web_api::{Enfant, Moi};
use ent_web_ui::{
    AccesRefuse, Alerte, Badge, Bouton, Case, ChampTexte, EnTetePage, EtatVide, Niveau, Selection,
    Squelette, Taille, TonEtat, Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::examens_modele::{
    a_surveiller, construire_decision, est_ouverte, examens, gestes, libelle_examen,
    libelle_mesure, libelle_motif_a_faire, libelle_partie, libelle_procedure, libelle_statut,
    nom_eleve_a_faire, nom_eleve_demande, phrase_limite, reconductibles, resume_decision,
    verifier_session,
};
use super::modeles_modele::resultat_incertain;
use crate::composants_metier::choix_enfant::{enfant_choisi, ChoixEnfant};
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::coquille::use_droits;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::date_complete;

type Sessions = LocalResource<Result<Vec<SessionExamenDto>, ent_web_api::ApiError>>;
type Demandes = LocalResource<Result<Vec<DemandeExamenDto>, ent_web_api::ApiError>>;

fn catalogue() -> LocalResource<Vec<(String, String)>> {
    // Le catalogue ne sert qu'à nommer les mesures : un échec laisse les codes, sans bloquer l'écran.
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

#[component]
pub fn PageExamens() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="Aménagements d'examens"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Aménagements d'examens".to_string()
            sous_titre="Campagnes d'inscription, demandes des familles, dépôt et décisions.".to_string()
        />
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => {
                if AccesInclusion::new(dto).gere() {
                    view! { <AFaire/><Campagnes/> }.into_any()
                } else {
                    view! { <AccesRefuse message="Les aménagements d'examens sont réservés à la direction et aux référents de l'inclusion."/> }.into_any()
                }
            }
        }}
    }
}

#[component]
fn AFaire() -> impl IntoView {
    let liste =
        LocalResource::new(|| async { session::client().inclusion_examens_a_faire().await });
    view! {
        <section aria-labelledby="inc-x-afaire">
            <h2 id="inc-x-afaire" class="vs-section-titre">"À faire avant les dates limites"</h2>
            {move || match liste.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des échéances…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Rien à faire dans les 15 jours qui viennent."</p> }.into_any(),
                Some(Ok(l)) => view! { <ListeAFaire l=l/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn ListeAFaire(l: Vec<AFaireExamenDto>) -> impl IntoView {
    view! {
        <ul class="inc-liste">
            {l.into_iter().map(|a| view! {
                <li>{format!("{} : {} — {} ({})", nom_eleve_a_faire(&a), libelle_motif_a_faire(&a.motif), a.libelle,
                    match a.jours_avant_limite { n if n < 0 => format!("limite dépassée de {} jours", -n), 0 => "limite aujourd'hui".to_string(), n => format!("limite dans {n} jours") })}</li>
            }).collect_view()}
        </ul>
    }
}

#[component]
fn Campagnes() -> impl IntoView {
    let sessions: Sessions =
        LocalResource::new(|| async { session::client().inclusion_sessions_examen().await });
    let creer = RwSignal::new(false);
    view! {
        <section aria-labelledby="inc-x-camp">
            <h2 id="inc-x-camp" class="vs-section-titre">"Campagnes"</h2>
            <div class="inc-filtres">
                <Bouton variante=Variante::Primaire on_click=Callback::new(move |_| creer.update(|c| *c = !*c))>"Ouvrir une campagne"</Bouton>
            </div>
            {move || creer.get().then(|| view! { <FormCampagne sessions=sessions on_fini=Callback::new(move |_| creer.set(false))/> })}
            {move || match sessions.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des campagnes…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| sessions.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucune campagne" message="Ouvrez une campagne par examen pour recueillir les demandes d'aménagements."/> }.into_any(),
                Some(Ok(l)) => view! { <ul class="inc-liste inc-cartes">{l.into_iter().map(|s| view! { <li class="inc-carte"><Campagne session=s sessions=sessions/></li> }).collect_view()}</ul> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn FormCampagne(sessions: Sessions, on_fini: Callback<()>) -> impl IntoView {
    let ecriture = Ecriture::nouveau(Callback::new(move |_| sessions.refetch()));
    let incertain = RwSignal::new(false);
    let examen = RwSignal::new(String::new());
    let libelle = RwSignal::new(String::new());
    let limite = RwSignal::new(String::new());
    let date_examen = RwSignal::new(String::new());
    let erreurs = RwSignal::new(Vec::<(&'static str, String)>::new());
    let a_envoyer = RwSignal::new(None);
    let confirmer = RwSignal::new(false);
    let err = move |champ: &'static str| {
        Signal::derive(move || {
            erreurs
                .get()
                .iter()
                .find(|(c, _)| *c == champ)
                .map(|(_, m)| m.clone())
        })
    };
    let mut opts = vec![(String::new(), "Choisir…".to_string())];
    opts.extend(examens());
    let verifier = Callback::new(move |_| {
        match verifier_session(
            &examen.get_untracked(),
            &libelle.get_untracked(),
            &limite.get_untracked(),
            &date_examen.get_untracked(),
        ) {
            Ok(n) => {
                erreurs.set(Vec::new());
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
            match session::client().inclusion_creer_session_examen(&n).await {
                Ok(_) => {
                    on_fini.run(());
                    Ok(format!("Campagne « {} » ouverte.", n.libelle))
                }
                Err(e) => {
                    if resultat_incertain(&e) {
                        incertain.set(true);
                        sessions.refetch();
                    }
                    Err(e)
                }
            }
        });
    });
    view! {
        <section aria-labelledby="inc-x-nouv">
            <h3 id="inc-x-nouv">"Ouvrir une campagne"</h3>
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="La campagne a peut-être été ouverte malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            <Selection id="inc-x-examen" libelle="Examen" valeur=examen options=opts requis=true erreur=err("examen")/>
            <ChampTexte id="inc-x-libelle" libelle="Libellé" valeur=libelle aide="Par exemple « DNB 2027 ». 120 caractères au plus." requis=true erreur=err("libelle")/>
            <ChampTexte id="inc-x-limite" libelle="Date limite d'inscription" valeur=limite aide="Au format 2027-02-01." requis=true erreur=err("date_limite")/>
            <ChampTexte id="inc-x-date" libelle="Date de l'examen (facultative)" valeur=date_examen aide="Au format 2027-06-20, pas avant la date limite." erreur=err("date_examen")/>
            <div class="inc-filtres">
                <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=verifier>"Ouvrir la campagne"</Bouton>
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| on_fini.run(()))>"Fermer"</Bouton>
            </div>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id="inc-x-conf-camp" titre="Ouvrir cette campagne ?"
            message=Signal::derive(move || a_envoyer.get().map(|n: ent_types::inclusion::NouvelleSessionExamenDto| format!("« {} » ({}), inscriptions jusqu'au {}.", n.libelle, libelle_examen(&n.examen), date_complete(n.date_limite))).unwrap_or_default())
            libelle_confirmer="Ouvrir" on_confirmer=envoyer/>
    }
}

#[component]
fn Campagne(session: SessionExamenDto, sessions: Sessions) -> impl IntoView {
    let id = session.id;
    let ouverte = est_ouverte(&session);
    let detail = RwSignal::new(false);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| sessions.refetch()));
    let confirmer = RwSignal::new(false);
    let fermer = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_fermer_session_examen(id)
                .await
                .map(|()| "Campagne fermée.".to_string())
        });
    });
    let surveille = a_surveiller(&session);
    let titre = session.libelle.clone();
    let (t1, t2) = (titre.clone(), titre.clone());
    view! {
        <RetourEcriture ecriture=ecriture/>
        <h3 class="vs-section-titre">{titre}" "
            {if ouverte { view! { <Badge libelle="Ouverte" ton=TonEtat::Ok/> } } else { view! { <Badge libelle="Fermée" ton=TonEtat::Neutre/> } }}
        </h3>
        <p>{libelle_examen(&session.examen)}{session.date_examen.map(|d| format!(", le {}", date_complete(d)))}</p>
        <p>{format!("Inscriptions jusqu'au {}. ", date_complete(session.date_limite))}{ouverte.then(|| phrase_limite(&session))}</p>
        {surveille.then(|| view! { <Badge libelle="Date limite proche" ton=TonEtat::Avertissement/> })}
        <p class="texte-attenue">{format!("{} demande(s) en cours.", session.demandes_vivantes)}</p>
        <div class="inc-filtres">
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Voir la campagne {t1}")
                on_click=Callback::new(move |_| detail.update(|d| *d = !*d))>{move || if detail.get() { "Masquer" } else { "Voir les demandes" }}</Bouton>
            {ouverte.then(|| view! {
                <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                    libelle_accessible=format!("Fermer la campagne {t2}") on_click=Callback::new(move |_| confirmer.set(true))>"Fermer la campagne"</Bouton>
            })}
        </div>
        {move || detail.get().then(|| view! { <DetailCampagne id=id ouverte=ouverte sessions=sessions/> })}
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-x-fermer-{id}") titre="Fermer cette campagne ?"
            message=Signal::derive(|| "Une campagne fermée ne reçoit plus de demande. Le serveur refuse tant que des demandes ne sont pas décidées ou abandonnées.".to_string())
            libelle_confirmer="Fermer la campagne" danger=true on_confirmer=fermer/>
    }
}

/// Reconduction d'une décision antérieure : charge à la demande les demandes des autres campagnes, propose celles de
/// l'élève déjà décidées. Le serveur reste l'autorité (seules les mesures accordées et encore en place sont reprises).
#[component]
fn Reconduction(
    eleve: Uuid,
    nom: String,
    courante: Uuid,
    sessions: Sessions,
    on_choisi: Callback<(Uuid, String)>,
) -> impl IntoView {
    let ouvert = RwSignal::new(false);
    let anciennes = LocalResource::new(move || async move {
        if !ouvert.get() {
            return Ok(Vec::new());
        }
        let autres: Vec<SessionExamenDto> = sessions
            .get_untracked()
            .and_then(Result::ok)
            .unwrap_or_default()
            .into_iter()
            .filter(|s| s.id != courante)
            .collect();
        let mut trouvees = Vec::new();
        for s in autres {
            let l = session::client().inclusion_demandes_examen(s.id).await?;
            for d in reconductibles(&l, eleve) {
                trouvees.push(d.clone());
            }
        }
        Ok::<_, ent_web_api::ApiError>(trouvees)
    });
    let pour = nom.clone();
    view! {
        <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Reconduire une décision antérieure de {pour}")
            on_click=Callback::new(move |_| ouvert.update(|o| *o = !*o))>{move || if ouvert.get() { "Masquer les décisions" } else { "Reconduire…" }}</Bouton>
        {move || ouvert.get().then(|| match anciennes.get() {
            None => view! { <Squelette lignes=1 libelle="Recherche des décisions antérieures…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| anciennes.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucune décision antérieure à reconduire pour cet élève."</p> }.into_any(),
            Some(Ok(l)) => view! { <ul class="inc-liste">{l.into_iter().map(|d| {
                let (src, n) = (d.id, nom.clone());
                let titre = format!("{} — décidée{}", d.libelle, d.decision_le.map(|j| format!(" le {}", date_complete(j))).unwrap_or_default());
                let pour = titre.clone();
                view! { <li class="inc-ligne"><span>{titre}</span>
                    <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Reconduire : {pour}")
                        on_click=Callback::new(move |_| on_choisi.run((src, n.clone())))>"Reconduire cette décision"</Bouton></li> }
            }).collect_view()}</ul> }.into_any(),
        })}
    }
}

#[component]
fn DetailCampagne(id: Uuid, ouverte: bool, sessions: Sessions) -> impl IntoView {
    let demandes: Demandes =
        LocalResource::new(
            move || async move { session::client().inclusion_demandes_examen(id).await },
        );
    let candidats = LocalResource::new(move || async move {
        session::client().inclusion_candidats_examen(id).await
    });
    let cat = catalogue();
    let recharger = Callback::new(move |_| {
        demandes.refetch();
        candidats.refetch();
        sessions.refetch();
    });
    let ecriture = Ecriture::nouveau(recharger);
    let incertain = RwSignal::new(false);
    let choix = RwSignal::new(None::<(Uuid, String, Option<Uuid>)>);
    let confirmer = RwSignal::new(false);
    let preparer = Callback::new(move |_| {
        let Some((eleve, _, reconduire)) = choix.get_untracked() else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_preparer_demande_examen(
                    id,
                    &PreparerDemandeExamenDto {
                        eleve_id: eleve,
                        reconduire_de: reconduire,
                    },
                )
                .await
            {
                Ok(d) => Ok(format!(
                    "Demande préparée pour {}, à faire signer par la famille.",
                    nom_eleve_demande(&d)
                )),
                Err(e) => {
                    if resultat_incertain(&e) {
                        incertain.set(true);
                        recharger.run(());
                    }
                    Err(e)
                }
            }
        });
    });
    view! {
        <section aria-label="Détail de la campagne">
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="La demande a peut-être été préparée malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            <h4>"Demandes"</h4>
            {move || match demandes.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des demandes…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| demandes.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucune demande pour l'instant."</p> }.into_any(),
                Some(Ok(l)) => {
                    let c = cat.get().unwrap_or_default();
                    view! { <ul class="inc-liste">{l.into_iter().map(|d| view! { <li class="inc-carte"><DemandeGestion demande=d catalogue=c.clone() recharger=recharger/></li> }).collect_view()}</ul> }.into_any()
                }
            }}
            {ouverte.then(|| view! {
                <h4>"Élèves à qui proposer une demande"</h4>
                <p class="texte-attenue">"Élèves ayant déjà des aménagements d'examen en place et pas encore de demande dans cette campagne. La demande est pré-remplie des mesures en place ; la famille la signe ensuite."</p>
                {move || match candidats.get() {
                    None => view! { <Squelette lignes=2 libelle="Chargement des candidats…"/> }.into_any(),
                    Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| candidats.refetch())/> }.into_any(),
                    Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucun élève à proposer."</p> }.into_any(),
                    Some(Ok(l)) => view! { <ul class="inc-liste">{l.into_iter().map(|c| {
                        let nom = format!("{} {}", c.prenom.trim(), c.nom.trim());
                        let (pour, eleve, n2, pour_r) = (nom.clone(), c.eleve_id, nom.clone(), nom.clone());
                        view! { <li class="inc-ligne"><span>{format!("{nom} — {} mesure(s) d'examen en place", c.mesures)}</span>
                            <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                                libelle_accessible=format!("Préparer la demande de {pour}")
                                on_click=Callback::new(move |_| { choix.set(Some((eleve, n2.clone(), None))); confirmer.set(true); })>"Préparer la demande"</Bouton>
                            <Reconduction eleve=eleve nom=pour_r courante=id sessions=sessions on_choisi=Callback::new(move |(src, n): (Uuid, String)| { choix.set(Some((eleve, n, Some(src)))); confirmer.set(true); })/></li> }
                    }).collect_view()}</ul> }.into_any(),
                }}
            })}
            <h4>"Mesures accordées"</h4>
            <Accordes id=id catalogue=cat/>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-x-prep-{id}") titre="Préparer cette demande ?"
            message=Signal::derive(move || choix.get().map(|(_, n, r)| if r.is_some() {
                format!("Une demande reconduite d'une décision antérieure sera préparée pour {n} : seules les mesures accordées et encore en place sont reprises. La famille la lit puis la signe.")
            } else {
                format!("Une demande pré-remplie des mesures en place sera préparée pour {n}. Son contenu est figé par une empreinte : la famille la lit puis la signe.")
            }).unwrap_or_default())
            libelle_confirmer="Préparer" on_confirmer=preparer/>
    }
}

#[component]
fn Accordes(id: Uuid, catalogue: LocalResource<Vec<(String, String)>>) -> impl IntoView {
    let voir = RwSignal::new(false);
    let liste = LocalResource::new(move || {
        let v = voir.get();
        async move {
            if v {
                Some(session::client().inclusion_accordes_examen(id).await)
            } else {
                None
            }
        }
    });
    view! {
        <p class="texte-attenue">"Ce qui est accordé, élève par élève, pour l'organisation des épreuves. La lecture est enregistrée."</p>
        {move || (!voir.get()).then(|| view! { <Bouton variante=Variante::Secondaire taille=Taille::Compacte on_click=Callback::new(move |_| voir.set(true))>"Afficher les mesures accordées"</Bouton> })}
        {move || voir.get().then(|| match liste.get().flatten() {
            None => view! { <Squelette lignes=2 libelle="Chargement des mesures accordées…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucune décision enregistrée."</p> }.into_any(),
            Some(Ok(l)) => {
                let cat = catalogue.get().unwrap_or_default();
                view! { <ul class="inc-liste">{l.into_iter().map(|a| view! {
                    <li>{format!("{} {} : {}", a.prenom.trim(), a.nom.trim(),
                        if a.codes_accordes.is_empty() { "aucune mesure accordée".to_string() } else { a.codes_accordes.iter().map(|c| libelle_mesure(c, &cat)).collect::<Vec<_>>().join(", ") })}</li>
                }).collect_view()}</ul> }.into_any()
            }
        })}
    }
}

#[component]
fn DemandeGestion(
    demande: DemandeExamenDto,
    catalogue: Vec<(String, String)>,
    recharger: Callback<()>,
) -> impl IntoView {
    let id = demande.id;
    let g = gestes(&demande);
    let nom = nom_eleve_demande(&demande);
    let ecriture = Ecriture::nouveau(recharger);
    let confirmer_depot = RwSignal::new(false);
    let confirmer_abandon = RwSignal::new(false);
    let confirmer_decision = RwSignal::new(false);
    let en_decision = RwSignal::new(false);
    let reponses: Vec<RwSignal<String>> = demande
        .mesures
        .iter()
        .map(|_| RwSignal::new(String::new()))
        .collect();
    let reponses = StoredValue::new(reponses);
    let err_decision = RwSignal::new(None::<String>);
    let d_decision = StoredValue::new(demande.clone());
    let deposer = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_deposer_demande_examen(id)
                .await
                .map(|_| "Demande marquée déposée.".to_string())
        });
    });
    let abandonner = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_abandonner_demande_examen(id)
                .await
                .map(|()| "Demande abandonnée.".to_string())
        });
    });
    let choix = move || -> Vec<Option<bool>> {
        reponses.with_value(|r| {
            r.iter()
                .map(|s| match s.get_untracked().as_str() {
                    "oui" => Some(true),
                    "non" => Some(false),
                    _ => None,
                })
                .collect()
        })
    };
    let decider = Callback::new(move |_| {
        let c = choix();
        match d_decision.with_value(|d| construire_decision(d, &c)) {
            Ok(corps) => {
                err_decision.set(None);
                ecriture.lancer(async move {
                    session::client()
                        .inclusion_decider_demande_examen(id, &corps)
                        .await
                        .map(|_| "Décision enregistrée.".to_string())
                });
                en_decision.set(false);
            }
            Err(m) => err_decision.set(Some(m)),
        }
    });
    let (n1, n2, n3) = (nom.clone(), nom.clone(), nom.clone());
    let ton = match demande.statut.as_str() {
        "decidee" => TonEtat::Ok,
        "preparee" => TonEtat::Avertissement,
        _ => TonEtat::Info,
    };
    view! {
        <RetourEcriture ecriture=ecriture/>
        <h5 class="vs-section-titre">{nom}" "<Badge libelle=libelle_statut(&demande.statut) ton=ton/></h5>
        <p class="texte-attenue">{libelle_procedure(&demande.procedure)}{demande.reconduite.then_some(", reconduite d'un examen antérieur")}</p>
        {demande.signee_partie.as_deref().map(|p| view! { <p>{format!("Signée par le {}.", libelle_partie(p))}</p> })}
        {demande.depose_le.map(|d| view! { <p>{format!("Déposée le {}.", date_complete(d))}</p> })}
        <ul>{demande.mesures.iter().map(|m| view! { <li>{format!("{}{}", libelle_mesure(&m.code, &catalogue), match m.accordee { Some(true) => " — accordée", Some(false) => " — refusée", None => "" })}</li> }).collect_view()}</ul>
        {resume_decision(&demande).map(|r| view! { <p>{r}"."</p> })}
        <div class="inc-filtres">
            {g.deposer.then(|| view! { <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get()) libelle_accessible=format!("Marquer déposée la demande de {n1}") on_click=Callback::new(move |_| confirmer_depot.set(true))>"Marquer déposée"</Bouton> })}
            {g.decider.then(|| view! { <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get()) libelle_accessible=format!("Enregistrer la décision pour {n2}") on_click=Callback::new(move |_| en_decision.update(|d| *d = !*d))>"Enregistrer la décision"</Bouton> })}
            {g.abandonner.then(|| view! { <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get()) libelle_accessible=format!("Abandonner la demande de {n3}") on_click=Callback::new(move |_| confirmer_abandon.set(true))>"Abandonner"</Bouton> })}
        </div>
        {move || (g.decider && en_decision.get()).then(|| view! {
            <fieldset><legend>"Décision, mesure par mesure"</legend>
                {demande.mesures.iter().zip(reponses.get_value()).map(|(m, s)| {
                    let mid = format!("inc-x-dec-{id}-{}", m.code);
                    view! { <Selection id=mid libelle=libelle_mesure(&m.code, &catalogue) valeur=s requis=true
                        options=vec![(String::new(), "Choisir…".to_string()), ("oui".into(), "Accordée".into()), ("non".into(), "Refusée".into())]/> }
                }).collect_view()}
                {move || err_decision.get().map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
                <Bouton variante=Variante::Primaire on_click=Callback::new(move |_| {
                    let c = choix();
                    match d_decision.with_value(|d| construire_decision(d, &c)) { Ok(_) => { err_decision.set(None); confirmer_decision.set(true); } Err(m) => err_decision.set(Some(m)) }
                })>"Enregistrer"</Bouton>
            </fieldset>
        })}
        <ConfirmationDetaillee ouvert=confirmer_depot id=format!("inc-x-depot-{id}") titre="Marquer cette demande déposée ?"
            message=Signal::derive(|| "À faire une fois la demande déposée sur la plateforme de l'académie : ScolIA n'envoie rien à l'académie.".to_string())
            libelle_confirmer="Marquer déposée" on_confirmer=deposer/>
        <ConfirmationDetaillee ouvert=confirmer_abandon id=format!("inc-x-aband-{id}") titre="Abandonner cette demande ?"
            message=Signal::derive(|| "La demande sort de la campagne et ne se rouvre pas.".to_string())
            libelle_confirmer="Abandonner" danger=true on_confirmer=abandonner/>
        <ConfirmationDetaillee ouvert=confirmer_decision id=format!("inc-x-decis-{id}") titre="Enregistrer cette décision ?"
            message=Signal::derive(|| "La décision ne se modifie plus ; les mesures accordées servent à organiser les épreuves.".to_string())
            libelle_confirmer="Enregistrer" on_confirmer=decider/>
    }
}

// ── Famille et élève : lire puis signer ────────────────────────────────────────────────────────────────────────────

#[component]
pub fn PageMesDemandesExamen() -> impl IntoView {
    let droits = use_droits();
    let ctx = session::use_session();
    view! {
        <Title text="Demandes d'aménagements d'examens"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Demandes d'aménagements d'examens".to_string()
            sous_titre="Lire la demande préparée par l'établissement puis la signer.".to_string()
        />
        {move || match ctx.moi.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| ctx.moi.refetch())/> }.into_any(),
            Some(Ok(moi)) => {
                let d = droits.get();
                if d.portail_famille {
                    view! { <DemandesFamille/> }.into_any()
                } else if d.mes_absences {
                    view! { <DemandesEleve moi=moi/> }.into_any()
                } else {
                    view! { <AccesRefuse message="Cet écran est réservé aux familles et aux élèves."/> }.into_any()
                }
            }
        }}
    }
}

#[component]
fn DemandesFamille() -> impl IntoView {
    let enfants = LocalResource::new(|| async { session::client().enfants_famille().await });
    view! {
        {move || match enfants.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement de vos enfants…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| enfants.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun enfant rattaché" message="Aucun enfant n'est lié à votre compte. Contactez le secrétariat de l'établissement."/> }.into_any(),
            Some(Ok(l)) => view! { <DemandesEnfants enfants=l/> }.into_any(),
        }}
    }
}

#[component]
fn DemandesEnfants(enfants: Vec<Enfant>) -> impl IntoView {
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
    view! { <ChoixEnfant enfants=enfants choisi=choisi/><DemandesEleveChoisi eleve=eleve/> }
}

#[component]
fn DemandesEleve(moi: Moi) -> impl IntoView {
    match moi.eleve_id {
        Some(id) => view! { <DemandesEleveChoisi eleve=Signal::derive(move || Some(id))/> }.into_any(),
        None => view! { <EtatVide titre="Compte non lié à une fiche élève" message="Vos demandes ne peuvent pas être affichées. Contactez le secrétariat."/> }.into_any(),
    }
}

#[component]
fn DemandesEleveChoisi(eleve: Signal<Option<Uuid>>) -> impl IntoView {
    // Une lecture par enfant choisi (tracée côté serveur) ; rechargée après une signature seulement.
    let liste: LocalResource<Option<Result<Vec<DemandeExamenDto>, ent_web_api::ApiError>>> =
        LocalResource::new(move || {
            let id = eleve.get();
            async move {
                match id {
                    Some(id) => Some(session::client().inclusion_mes_demandes_examen(id).await),
                    None => None,
                }
            }
        });
    let cat = catalogue();
    view! {
        {move || match liste.get().flatten() {
            None => view! { <Squelette lignes=3 libelle="Chargement des demandes…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucune demande" message="Aucune demande d'aménagement d'examen n'a été préparée."/> }.into_any(),
            Some(Ok(l)) => {
                let c = cat.get().unwrap_or_default();
                view! { <ul class="inc-liste inc-cartes">{l.into_iter().map(|d| view! { <li class="inc-carte"><DemandeFamille demande=d catalogue=c.clone() liste=liste/></li> }).collect_view()}</ul> }.into_any()
            }
        }}
    }
}

#[component]
fn DemandeFamille(
    demande: DemandeExamenDto,
    catalogue: Vec<(String, String)>,
    liste: LocalResource<Option<Result<Vec<DemandeExamenDto>, ent_web_api::ApiError>>>,
) -> impl IntoView {
    let id = demande.id;
    let empreinte = demande.empreinte.clone();
    let lu = RwSignal::new(false);
    let err = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let incertain = RwSignal::new(false);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let signer = Callback::new(move |_| {
        let e = empreinte.clone();
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_signer_demande_examen(id, &SignerDemandeExamenDto { empreinte: e })
                .await
            {
                Ok(_) => Ok("Demande signée. L'établissement va la déposer.".to_string()),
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
    let a_signer = demande.a_signer;
    let ton = match demande.statut.as_str() {
        "decidee" => TonEtat::Ok,
        "preparee" => TonEtat::Avertissement,
        _ => TonEtat::Info,
    };
    view! {
        <RetourEcriture ecriture=ecriture/>
        <h2 class="vs-section-titre">{demande.libelle.clone()}" "<Badge libelle=libelle_statut(&demande.statut) ton=ton/></h2>
        <p>{format!("{} — inscriptions jusqu'au {}.", libelle_examen(&demande.examen), date_complete(demande.date_limite))}</p>
        <p class="texte-attenue">{libelle_procedure(&demande.procedure)}</p>
        <h3>"Mesures demandées"</h3>
        <ul>{demande.mesures.iter().map(|m| view! { <li>{format!("{}{}", libelle_mesure(&m.code, &catalogue), match m.accordee { Some(true) => " — accordée", Some(false) => " — refusée", None => "" })}</li> }).collect_view()}</ul>
        {resume_decision(&demande).map(|r| view! { <p>{r}"."</p> })}
        {demande.signee_partie.as_deref().map(|p| view! { <p>{format!("Signée par le {}.", libelle_partie(p))}</p> })}
        {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="La signature a peut-être été enregistrée malgré l'erreur : la liste a été relue, vérifiez avant de réessayer."/> })}
        {a_signer.then(|| view! {
            <p class="texte-attenue">"Votre signature porte sur le contenu exact affiché ci-dessus. Si l'établissement le modifie avant que vous signiez, la signature est refusée et il faut relire."</p>
            <Case id=format!("inc-x-lu-{id}") libelle="J'ai lu les mesures demandées" coche=lu/>
            {move || err.get().map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
            <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(move |_| {
                if lu.get_untracked() { err.set(None); confirmer.set(true); } else { err.set(Some("Cochez que vous avez lu les mesures demandées.".into())); }
            })>"Signer la demande"</Bouton>
        })}
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-x-sig-{id}") titre="Signer cette demande ?"
            message=Signal::derive(|| "Vous signez la demande d'aménagements telle qu'elle est affichée. La signature ne se retire pas.".to_string())
            libelle_confirmer="Signer" on_confirmer=signer/>
    }
}
