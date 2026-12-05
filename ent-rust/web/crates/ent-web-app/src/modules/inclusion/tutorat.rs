//! Tutorat (socle 35, W5d) : `/web/inclusion/tutorats` (direction et référents : désigner un tuteur adulte ou un
//! élève pair, noter les rencontres, clore), `/web/inclusion/mes-tutores` (tuteur adulte : mes élèves, rencontres) et
//! `/web/inclusion/mon-tutorat` (famille ou élève : nature, objectif, dates ; **jamais** l'identité d'un tuteur pair
//! ni les notes). Listes chargées à la demande (lectures tracées), rechargées après chaque écriture.

use ent_types::inclusion::{MonTutoratDto, MonTutoreDto, TutoratDto};
use ent_web_api::{Enfant, Moi};
use ent_web_ui::{
    AccesRefuse, Alerte, Badge, Bouton, Case, ChampTexte, EnTetePage, EtatVide, Niveau, Squelette,
    Taille, TonEtat, Variante, ZoneTexte,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::modeles_modele::resultat_incertain;
use super::tutorat_modele::{
    designer_adulte, designer_pair, est_clos, libelle_nature, lire_rencontre, peut_noter,
    phrase_famille, phrase_suivi, trier,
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

type Liste = LocalResource<Result<Vec<TutoratDto>, ent_web_api::ApiError>>;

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
pub fn PageTutorats() -> impl IntoView {
    porte(
        "Tutorat",
        "Un adulte ou un élève pair qui accompagne un élève vers plus d'autonomie.",
        "Le tutorat est réservé à la direction et aux référents de l'inclusion.",
        |a| a.gere(),
        || view! { <ContenuTutorats/> }.into_any(),
    )
}

#[component]
pub fn PageMesTutores() -> impl IntoView {
    porte(
        "Mes élèves tutorés",
        "Les élèves que vous accompagnez comme tuteur, et vos rencontres.",
        "Cet écran est réservé au personnel qui accompagne des élèves.",
        |a| a.gere() || a.lecture_mesures() || a.accompagnant(),
        || view! { <ContenuMesTutores/> }.into_any(),
    )
}

#[component]
fn ContenuTutorats() -> impl IntoView {
    let eleve = RwSignal::new(None::<(Uuid, String)>);
    view! {
        <Alerte niveau=Niveau::Info titre="La consultation du tutorat est enregistrée, élève par élève."/>
        <section aria-labelledby="inc-t-choix">
            <h2 id="inc-t-choix" class="vs-section-titre">"Choisir un élève"</h2>
            <RechercheEleve id="inc-t-eleve" libelle="Nom ou prénom de l'élève" action="Voir le tutorat de"
                on_choisir=Callback::new(move |(id, nom)| eleve.set(Some((id, nom))))/>
        </section>
        {move || eleve.get().map(|(id, nom)| view! { <TutoratsEleve eleve=id nom=nom/> })}
    }
}

#[component]
fn TutoratsEleve(eleve: Uuid, nom: String) -> impl IntoView {
    let liste: Liste =
        LocalResource::new(
            move || async move { session::client().inclusion_tutorats(eleve).await },
        );
    let annuaire = LocalResource::new(|| async {
        session::client()
            .annuaire_personnel("", "actif")
            .await
            .unwrap_or_default()
    });
    let designer = RwSignal::new(false);
    let nom_titre = nom.clone();
    view! {
        <section aria-labelledby="inc-t-liste">
            <h2 id="inc-t-liste" class="vs-section-titre">{format!("Tutorat de {nom_titre}")}</h2>
            <div class="inc-filtres">
                <Bouton variante=Variante::Primaire on_click=Callback::new(move |_| designer.update(|d| *d = !*d))>"Désigner un tuteur"</Bouton>
            </div>
            {move || designer.get().then(|| view! { <FormDesignation eleve=eleve nom=nom.clone() liste=liste annuaire=annuaire on_fini=Callback::new(move |_| designer.set(false))/> })}
            {move || match liste.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement du tutorat…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun tutorat" message="Aucun tuteur n'a été désigné pour cet élève."/> }.into_any(),
                Some(Ok(l)) => {
                    let agents = annuaire.get().unwrap_or_default();
                    view! { <ul class="inc-liste inc-cartes">{trier(l).into_iter().map(|t| {
                        let tuteur = t.tuteur_agent_id.and_then(|a| agents.iter().find(|x| x.agent_id == a).map(|x| x.nom_affiche.clone()));
                        view! { <li class="inc-carte"><Tutorat tutorat=t tuteur=tuteur liste=liste/></li> }
                    }).collect_view()}</ul> }.into_any()
                }
            }}
        </section>
    }
}

#[component]
fn FormDesignation(
    eleve: Uuid,
    nom: String,
    liste: Liste,
    annuaire: LocalResource<Vec<ent_types::personnels::AgentResumeDto>>,
    on_fini: Callback<()>,
) -> impl IntoView {
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let incertain = RwSignal::new(false);
    let pair = RwSignal::new(false);
    let objectif = RwSignal::new(String::new());
    let recherche = RwSignal::new(String::new());
    let agent = RwSignal::new(None::<(Uuid, String)>);
    let eleve_pair = RwSignal::new(None::<(Uuid, String)>);
    let accord_eleve = RwSignal::new(false);
    let accord_pair = RwSignal::new(false);
    let err = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let a_envoyer = RwSignal::new(None);
    let verifier = Callback::new(move |_| {
        let o = objectif.get_untracked();
        let r = if pair.get_untracked() {
            match eleve_pair.get_untracked() {
                Some((p, _)) => designer_pair(
                    eleve,
                    p,
                    accord_eleve.get_untracked(),
                    accord_pair.get_untracked(),
                    &o,
                ),
                None => Err("Choisissez l'élève pair.".to_string()),
            }
        } else {
            match agent.get_untracked() {
                Some((a, _)) => designer_adulte(eleve, a, &o),
                None => Err("Choisissez le tuteur dans le personnel.".to_string()),
            }
        };
        match r {
            Ok(d) => {
                err.set(None);
                a_envoyer.set(Some(d));
                confirmer.set(true);
            }
            Err(m) => err.set(Some(m)),
        }
    });
    let envoyer = Callback::new(move |_| {
        let Some(d) = a_envoyer.get_untracked() else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client().inclusion_designer_tuteur(&d).await {
                Ok(_) => {
                    on_fini.run(());
                    Ok("Tuteur désigné.".to_string())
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
        <section aria-labelledby="inc-t-desi">
            <h3 id="inc-t-desi">{format!("Désigner un tuteur pour {nom}")}</h3>
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="Le tuteur a peut-être été désigné malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            <Case id="inc-t-pair" libelle="Le tuteur est un élève (pair)" coche=pair/>
            {move || if pair.get() {
                view! {
                    <Alerte niveau=Niveau::Info titre="Un tuteur pair exige l'accord des familles des deux élèves, que vous attestez ici. Aucune donnée de l'élève pair n'est montrée à l'autre."/>
                    <RechercheEleve id="inc-t-eleve-pair" libelle="Élève pair" action="Choisir comme tuteur" on_choisir=Callback::new(move |(id, n)| eleve_pair.set(Some((id, n))))/>
                    {move || eleve_pair.get().map(|(_, n)| view! { <p>{format!("Élève pair choisi : {n}")}</p> })}
                    <Case id="inc-t-acc-e" libelle="La famille de l'élève accompagné est d'accord" coche=accord_eleve/>
                    <Case id="inc-t-acc-p" libelle="La famille de l'élève pair est d'accord" coche=accord_pair/>
                }.into_any()
            } else {
                view! {
                    <ChampTexte id="inc-t-rech" libelle="Chercher un tuteur dans le personnel" valeur=recherche aide="Nom ou prénom. Une personne avec un compte."/>
                    {move || agent.get().map(|(_, n)| view! { <p>{format!("Tuteur choisi : {n}")}</p> })}
                    {move || {
                        let q = recherche.get().trim().to_lowercase();
                        let trouves: Vec<_> = annuaire.get().unwrap_or_default().into_iter()
                            .filter(|a| a.user_id.is_some() && !a.identite_restreinte && !q.is_empty() && a.nom_affiche.to_lowercase().contains(&q))
                            .take(10).collect();
                        view! { <ul class="inc-liste">{trouves.into_iter().map(|a| {
                            let (id, n) = (a.agent_id, a.nom_affiche.clone());
                            let pour = n.clone();
                            view! { <li class="inc-ligne"><span>{n.clone()}</span>
                                <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Choisir {pour} comme tuteur")
                                    on_click=Callback::new(move |_| agent.set(Some((id, n.clone()))))>"Choisir"</Bouton></li> }
                        }).collect_view()}</ul> }
                    }}
                }.into_any()
            }}
            <ZoneTexte id="inc-t-objectif" libelle="Objectif du tutorat" valeur=objectif requis=true aide="300 caractères au plus. Ce que le tutorat vise, sans nommer de trouble ni de diagnostic."/>
            {move || err.get().map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
            <div class="inc-filtres">
                <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=verifier>"Désigner"</Bouton>
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| on_fini.run(()))>"Fermer"</Bouton>
            </div>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id="inc-t-conf-desi" titre="Désigner ce tuteur ?"
            message=Signal::derive(move || if pair.get() { "Un élève pair sera tuteur. Vous attestez que les familles des deux élèves sont d'accord.".to_string() } else { "Le tuteur verra l'objectif et pourra noter les rencontres.".to_string() })
            libelle_confirmer="Désigner" on_confirmer=envoyer/>
    }
}

#[component]
fn Tutorat(tutorat: TutoratDto, tuteur: Option<String>, liste: Liste) -> impl IntoView {
    let id = tutorat.id;
    let clos = est_clos(&tutorat);
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let voir = RwSignal::new(false);
    let noter = RwSignal::new(false);
    let confirmer_clore = RwSignal::new(false);
    let clore = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_clore_tutorat(id)
                .await
                .map(|()| "Tutorat clos.".to_string())
        });
    });
    let debut = tutorat.du;
    let qui = match (tutorat.nature.as_str(), tuteur) {
        ("pair", _) => "un élève pair".to_string(),
        (_, Some(n)) => n,
        _ => "un adulte du personnel".to_string(),
    };
    view! {
        <RetourEcriture ecriture=ecriture/>
        <h3 class="vs-section-titre">{libelle_nature(&tutorat.nature)}" : "{qui}" "
            {if clos { view! { <Badge libelle="Clos" ton=TonEtat::Neutre/> } } else { view! { <Badge libelle="En cours" ton=TonEtat::Ok/> } }}</h3>
        <p class="inc-texte" dir="auto">{tutorat.objectif.clone()}</p>
        <p class="texte-attenue">{format!("Depuis le {}{}. ", date_complete(tutorat.du), tutorat.au.map(|d| format!(", clos le {}", date_complete(d))).unwrap_or_default())}{phrase_suivi(tutorat.rencontres, tutorat.derniere_rencontre)}</p>
        <div class="inc-filtres">
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte on_click=Callback::new(move |_| voir.update(|v| *v = !*v))>{move || if voir.get() { "Masquer les rencontres" } else { "Voir les rencontres" }}</Bouton>
            {peut_noter(&tutorat).then(|| view! {
                <Bouton variante=Variante::Secondaire taille=Taille::Compacte on_click=Callback::new(move |_| noter.update(|v| *v = !*v))>"Noter une rencontre"</Bouton>
                <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(move |_| confirmer_clore.set(true))>"Clore le tutorat"</Bouton>
            })}
        </div>
        {move || voir.get().then(|| view! { <Rencontres id=id/> })}
        {move || noter.get().then(|| view! { <FormRencontre id=id debut=debut on_fini=Callback::new(move |_| noter.set(false)) recharger=Callback::new(move |_| liste.refetch())/> })}
        <ConfirmationDetaillee ouvert=confirmer_clore id=format!("inc-t-clore-{id}") titre="Clore ce tutorat ?"
            message=Signal::derive(|| "Le tutorat prend fin aujourd'hui, une seule fois ; les rencontres restent consultables.".to_string())
            libelle_confirmer="Clore" danger=true on_confirmer=clore/>
    }
}

#[component]
fn Rencontres(id: Uuid) -> impl IntoView {
    let liste = LocalResource::new(move || async move {
        session::client().inclusion_rencontres_tutorat(id).await
    });
    view! {
        <section aria-label="Rencontres">
            <h4>"Rencontres"</h4>
            {move || match liste.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des rencontres…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucune rencontre notée."</p> }.into_any(),
                Some(Ok(l)) => view! { <ul class="inc-liste">{l.into_iter().map(|r| view! {
                    <li><strong>{date_complete(r.le)}</strong>{r.note.map(|n| view! { <p class="inc-texte" dir="auto">{n}</p> })}<p class="texte-attenue">{format!("Notée le {}", date_heure_paris(r.cree_le))}</p></li>
                }).collect_view()}</ul> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn FormRencontre(
    id: Uuid,
    debut: chrono::NaiveDate,
    on_fini: Callback<()>,
    recharger: Callback<()>,
) -> impl IntoView {
    let ecriture = Ecriture::nouveau(recharger);
    let incertain = RwSignal::new(false);
    let jour = RwSignal::new(String::new());
    let note = RwSignal::new(String::new());
    let (e_jour, e_note) = (RwSignal::new(None::<String>), RwSignal::new(None::<String>));
    let confirmer = RwSignal::new(false);
    let a_envoyer = RwSignal::new(None);
    let verifier = Callback::new(move |_| {
        match lire_rencontre(
            &jour.get_untracked(),
            &note.get_untracked(),
            debut,
            aujourdhui(),
        ) {
            Ok(n) => {
                e_jour.set(None);
                e_note.set(None);
                a_envoyer.set(Some(n));
                confirmer.set(true);
            }
            Err((j, n)) => {
                e_jour.set(j);
                e_note.set(n);
            }
        }
    });
    let envoyer = Callback::new(move |_| {
        let Some(n) = a_envoyer.get_untracked() else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client().inclusion_noter_rencontre(id, &n).await {
                Ok(_) => {
                    on_fini.run(());
                    Ok("Rencontre notée.".to_string())
                }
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
        <section aria-label="Noter une rencontre">
            <h4>"Noter une rencontre"</h4>
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="La rencontre a peut-être été notée malgré l'erreur : vérifiez les rencontres avant de réessayer."/> })}
            <ChampTexte id=format!("inc-t-jour-{id}") libelle="Jour de la rencontre" valeur=jour aide="Au format 2027-03-31, au plus tard aujourd'hui." requis=true erreur=e_jour/>
            <ZoneTexte id=format!("inc-t-note-{id}") libelle="Note (facultative)" valeur=note erreur=e_note aide="300 caractères au plus. Ce qui a été fait, sans donnée sensible ni diagnostic. Une note ne se modifie pas."/>
            <div class="inc-filtres">
                <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=verifier>"Noter"</Bouton>
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| on_fini.run(()))>"Fermer"</Bouton>
            </div>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-t-conf-renc-{id}") titre="Noter cette rencontre ?"
            message=Signal::derive(|| "La rencontre est ajoutée telle quelle et ne se modifie plus.".to_string())
            libelle_confirmer="Noter" on_confirmer=envoyer/>
    }
}

#[component]
fn ContenuMesTutores() -> impl IntoView {
    let liste = LocalResource::new(|| async { session::client().inclusion_mes_tutores().await });
    view! {
        <Alerte niveau=Niveau::Info titre="La consultation de vos élèves est enregistrée."/>
        {move || match liste.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement de vos élèves…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun élève tutoré" message="Vous n'êtes tuteur d'aucun élève pour l'instant."/> }.into_any(),
            Some(Ok(l)) => view! { <ul class="inc-liste inc-cartes">{l.into_iter().map(|t| view! { <li class="inc-carte"><MonTutore t=t liste=liste/></li> }).collect_view()}</ul> }.into_any(),
        }}
    }
}

#[component]
fn MonTutore(
    t: MonTutoreDto,
    liste: LocalResource<Result<Vec<MonTutoreDto>, ent_web_api::ApiError>>,
) -> impl IntoView {
    let id = t.tutorat_id;
    let nom = format!("{} {}", t.prenom.trim(), t.nom.trim());
    let voir = RwSignal::new(false);
    let noter = RwSignal::new(false);
    let debut = t.du;
    view! {
        <h2 class="vs-section-titre">{nom}</h2>
        <p class="inc-texte" dir="auto">{t.objectif.clone()}</p>
        <p class="texte-attenue">{format!("Depuis le {}. {}", date_complete(t.du), t.derniere_rencontre.map(|d| format!("Dernière rencontre le {}.", date_complete(d))).unwrap_or_else(|| "Aucune rencontre notée.".to_string()))}</p>
        <div class="inc-filtres">
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte on_click=Callback::new(move |_| voir.update(|v| *v = !*v))>{move || if voir.get() { "Masquer les rencontres" } else { "Voir les rencontres" }}</Bouton>
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte on_click=Callback::new(move |_| noter.update(|v| *v = !*v))>"Noter une rencontre"</Bouton>
        </div>
        {move || voir.get().then(|| view! { <Rencontres id=id/> })}
        {move || noter.get().then(|| view! { <FormRencontre id=id debut=debut on_fini=Callback::new(move |_| noter.set(false)) recharger=Callback::new(move |_| liste.refetch())/> })}
    }
}

// ── Famille et élève ───────────────────────────────────────────────────────────────────────────────────────────────

#[component]
pub fn PageMonTutorat() -> impl IntoView {
    let droits = use_droits();
    let ctx = session::use_session();
    view! {
        <Title text="Tutorat"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Tutorat".to_string()
            sous_titre="Qui accompagne l'élève, pour quoi, et depuis quand.".to_string()
        />
        {move || match ctx.moi.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| ctx.moi.refetch())/> }.into_any(),
            Some(Ok(moi)) => {
                let d = droits.get();
                if d.portail_famille { view! { <TutoratFamille/> }.into_any() }
                else if d.mes_absences { view! { <TutoratEleve moi=moi/> }.into_any() }
                else { view! { <AccesRefuse message="Cet écran est réservé aux familles et aux élèves."/> }.into_any() }
            }
        }}
    }
}

#[component]
fn TutoratFamille() -> impl IntoView {
    let enfants = LocalResource::new(|| async { session::client().enfants_famille().await });
    view! {
        {move || match enfants.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement de vos enfants…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| enfants.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun enfant rattaché" message="Aucun enfant n'est lié à votre compte. Contactez le secrétariat de l'établissement."/> }.into_any(),
            Some(Ok(l)) => view! { <TutoratEnfants enfants=l/> }.into_any(),
        }}
    }
}

#[component]
fn TutoratEnfants(enfants: Vec<Enfant>) -> impl IntoView {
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
    view! { <ChoixEnfant enfants=enfants choisi=choisi/><TutoratChoisi eleve=eleve/> }
}

#[component]
fn TutoratEleve(moi: Moi) -> impl IntoView {
    match moi.eleve_id {
        Some(id) => view! { <TutoratChoisi eleve=Signal::derive(move || Some(id))/> }.into_any(),
        None => view! { <EtatVide titre="Compte non lié à une fiche élève" message="Le tutorat ne peut pas être affiché. Contactez le secrétariat."/> }.into_any(),
    }
}

#[component]
fn TutoratChoisi(eleve: Signal<Option<Uuid>>) -> impl IntoView {
    let liste: LocalResource<Option<Result<Vec<MonTutoratDto>, ent_web_api::ApiError>>> =
        LocalResource::new(move || {
            let id = eleve.get();
            async move {
                match id {
                    Some(id) => Some(session::client().inclusion_mon_tutorat(id).await),
                    None => None,
                }
            }
        });
    view! {
        {move || match liste.get().flatten() {
            None => view! { <Squelette lignes=3 libelle="Chargement du tutorat…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun tutorat" message="Aucun tutorat n'est en place pour cet élève."/> }.into_any(),
            Some(Ok(l)) => view! { <ul class="inc-liste inc-cartes">{l.into_iter().map(|t| view! {
                <li class="inc-carte">
                    <h2 class="vs-section-titre">{phrase_famille(&t)}</h2>
                    <p class="inc-texte" dir="auto">{t.objectif.clone()}</p>
                    <p class="texte-attenue">{if t.rencontres.is_empty() { "Aucune rencontre pour l'instant.".to_string() } else { format!("Rencontres : {}.", t.rencontres.iter().map(|d| d.format("%d/%m/%Y").to_string()).collect::<Vec<_>>().join(", ")) }}</p>
                </li>
            }).collect_view()}</ul> }.into_any(),
        }}
    }
}
