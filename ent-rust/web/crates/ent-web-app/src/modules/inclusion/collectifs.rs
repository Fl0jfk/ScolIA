//! Dispositifs collectifs : ULIS, UPE2A, SEGPA (socle 35, W5e). `/web/inclusion/collectifs` (direction, référents et
//! coordonnateur d'un dispositif UPE2A : dispositifs, élèves, inclusions en classe d'accueil, bilans de période,
//! positionnement UPE2A, échéances d'accueil) et `/web/inclusion/mon-collectif` (famille ou élève : appartenance et
//! matières d'inclusion, **jamais** les bilans). Données à la demande (lectures tracées), rechargées après écriture.
//! ULIS est une donnée de santé indirecte : aucun libellé ne nomme un trouble. Pas de nationalité ni de pays d'origine.

use ent_types::inclusion::{CollectifDto, MembreCollectifDto, MonCollectifDto};
use ent_web_api::{Enfant, Moi};
use ent_web_ui::{
    AccesRefuse, Alerte, Badge, Bouton, ChampTexte, EnTetePage, EtatVide, Niveau, Selection,
    Squelette, Taille, TonEtat, Variante, ZoneTexte,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::collectifs_modele::{
    competences, est_ferme, est_sorti, libelle_competence, libelle_nature, libelle_niveau,
    lire_jours, natures, niveaux, phrase_echeance, trier_membres, verifier_bilan,
    verifier_bilan_sortie, verifier_collectif, verifier_inclusion, verifier_positionnement,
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
use crate::noyau::temps::{aujourdhui, date_complete, date_heure_paris};

type Liste = LocalResource<Result<Vec<CollectifDto>, ent_web_api::ApiError>>;
type Membres = LocalResource<Result<Vec<MembreCollectifDto>, ent_web_api::ApiError>>;

#[component]
pub fn PageCollectifs() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="Dispositifs collectifs"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Dispositifs collectifs".to_string()
            sous_titre="ULIS, UPE2A et SEGPA : élèves, inclusions en classe, bilans et positionnement.".to_string()
        />
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => {
                let a = AccesInclusion::new(dto);
                if a.gere() || a.coordonnateur_upe2a() {
                    let gere = a.gere();
                    view! { <Echeances/><Dispositifs gere=gere/> }.into_any()
                } else {
                    view! { <AccesRefuse message="Les dispositifs collectifs sont réservés à la direction, aux référents et aux coordonnateurs d'UPE2A."/> }.into_any()
                }
            }
        }}
    }
}

#[component]
fn Echeances() -> impl IntoView {
    let jours = RwSignal::new("60".to_string());
    let err = RwSignal::new(None::<String>);
    let choisi = RwSignal::new(60_i64);
    let liste = LocalResource::new(move || {
        let j = choisi.get();
        async move { session::client().inclusion_echeances_upe2a(j).await }
    });
    view! {
        <section aria-labelledby="inc-c-ech">
            <h2 id="inc-c-ech" class="vs-section-titre">"Échéances d'accueil en UPE2A"</h2>
            <p class="texte-attenue">"Élèves dont la durée d'accueil usuelle d'un an arrive à échéance (renouvelable). Les élèves que vous n'avez pas à voir n'apparaissent pas."</p>
            <ChampTexte id="inc-c-jours" libelle="Prévenir jusqu'à combien de jours avant ?" valeur=jours erreur=err aide="De 0 à 366 jours."/>
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte on_click=Callback::new(move |_| match lire_jours(&jours.get_untracked()) {
                Ok(n) => { err.set(None); choisi.set(n); }
                Err(m) => err.set(Some(m)),
            })>"Actualiser"</Bouton>
            {move || match liste.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des échéances…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucune échéance dans ce délai."</p> }.into_any(),
                Some(Ok(l)) => view! { <ul class="inc-liste">{l.iter().map(|e| view! { <li>{phrase_echeance(e)}</li> }).collect_view()}</ul> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn Dispositifs(gere: bool) -> impl IntoView {
    let liste: Liste =
        LocalResource::new(|| async { session::client().inclusion_collectifs().await });
    let annuaire = LocalResource::new(|| async {
        session::client()
            .annuaire_personnel("", "actif")
            .await
            .unwrap_or_default()
    });
    let creer = RwSignal::new(false);
    view! {
        <section aria-labelledby="inc-c-disp">
            <h2 id="inc-c-disp" class="vs-section-titre">"Dispositifs"</h2>
            {gere.then(|| view! {
                <div class="inc-filtres"><Bouton variante=Variante::Primaire on_click=Callback::new(move |_| creer.update(|c| *c = !*c))>"Créer un dispositif"</Bouton></div>
                {move || creer.get().then(|| view! { <FormDispositif liste=liste annuaire=annuaire on_fini=Callback::new(move |_| creer.set(false))/> })}
            })}
            {move || match liste.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des dispositifs…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun dispositif" message="Aucun dispositif collectif n'est ouvert."/> }.into_any(),
                Some(Ok(l)) => view! { <ul class="inc-liste inc-cartes">{l.into_iter().map(|c| view! { <li class="inc-carte"><Dispositif c=c liste=liste annuaire=annuaire gere=gere/></li> }).collect_view()}</ul> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn FormDispositif(
    liste: Liste,
    annuaire: LocalResource<Vec<ent_types::personnels::AgentResumeDto>>,
    on_fini: Callback<()>,
) -> impl IntoView {
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let incertain = RwSignal::new(false);
    let nature = RwSignal::new(String::new());
    let libelle = RwSignal::new(String::new());
    let recherche = RwSignal::new(String::new());
    let coord = RwSignal::new(None::<(Uuid, String)>);
    let erreurs = RwSignal::new(Vec::<(&'static str, String)>::new());
    let a_envoyer = RwSignal::new(None);
    let confirmer = RwSignal::new(false);
    let err = move |c: &'static str| {
        Signal::derive(move || {
            erreurs
                .get()
                .iter()
                .find(|(x, _)| *x == c)
                .map(|(_, m)| m.clone())
        })
    };
    let mut opts = vec![(String::new(), "Choisir…".to_string())];
    opts.extend(natures());
    let verifier = Callback::new(move |_| {
        match verifier_collectif(
            &nature.get_untracked(),
            &libelle.get_untracked(),
            coord.get_untracked().map(|(a, _)| a),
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
            match session::client().inclusion_creer_collectif(&n).await {
                Ok(_) => {
                    on_fini.run(());
                    Ok(format!("Dispositif « {} » créé.", n.libelle))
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
        <section aria-labelledby="inc-c-nouv">
            <h3 id="inc-c-nouv">"Créer un dispositif"</h3>
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="Le dispositif a peut-être été créé malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            <Selection id="inc-c-nature" libelle="Nature" valeur=nature options=opts requis=true erreur=err("nature")/>
            <ChampTexte id="inc-c-libelle" libelle="Libellé" valeur=libelle aide="120 caractères au plus." requis=true erreur=err("libelle")/>
            <ChampTexte id="inc-c-coord" libelle="Coordonnateur (facultatif)" valeur=recherche aide="Cherchez dans le personnel (un agent avec un compte)."/>
            {move || coord.get().map(|(_, n)| view! { <p>{format!("Coordonnateur choisi : {n}")}</p> })}
            <ChoixAgent recherche=recherche annuaire=annuaire on_choisir=Callback::new(move |(a, n)| coord.set(Some((a, n))))/>
            <div class="inc-filtres">
                <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=verifier>"Créer"</Bouton>
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| on_fini.run(()))>"Fermer"</Bouton>
            </div>
        </section>
        <ConfirmationDetaillee ouvert=confirmer id="inc-c-conf-creer" titre="Créer ce dispositif ?"
            message=Signal::derive(move || a_envoyer.get().map(|n: ent_types::inclusion::NouveauCollectifDto| format!("« {} » ({}).", n.libelle, libelle_nature(&n.nature))).unwrap_or_default())
            libelle_confirmer="Créer" on_confirmer=envoyer/>
    }
}

/// Propositions d'agents (avec compte, identité non restreinte) selon la recherche ; 10 au plus, rien sans recherche.
#[component]
fn ChoixAgent(
    recherche: RwSignal<String>,
    annuaire: LocalResource<Vec<ent_types::personnels::AgentResumeDto>>,
    on_choisir: Callback<(Uuid, String)>,
) -> impl IntoView {
    view! {
        {move || {
            let q = recherche.get().trim().to_lowercase();
            let trouves: Vec<_> = annuaire.get().unwrap_or_default().into_iter()
                .filter(|a| a.user_id.is_some() && !a.identite_restreinte && !q.is_empty() && a.nom_affiche.to_lowercase().contains(&q))
                .take(10).collect();
            view! { <ul class="inc-liste">{trouves.into_iter().map(|a| {
                let (id, n) = (a.agent_id, a.nom_affiche.clone());
                let pour = n.clone();
                view! { <li class="inc-ligne"><span>{n.clone()}</span>
                    <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Choisir {pour}") on_click=Callback::new(move |_| on_choisir.run((id, n.clone())))>"Choisir"</Bouton></li> }
            }).collect_view()}</ul> }
        }}
    }
}

#[component]
fn Dispositif(
    c: CollectifDto,
    liste: Liste,
    annuaire: LocalResource<Vec<ent_types::personnels::AgentResumeDto>>,
    gere: bool,
) -> impl IntoView {
    let id = c.id;
    let ferme = est_ferme(&c);
    let nature = c.nature.clone();
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let voir = RwSignal::new(false);
    let confirmer_fermer = RwSignal::new(false);
    let changer = RwSignal::new(false);
    let recherche = RwSignal::new(String::new());
    let fermer = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_fermer_collectif(id)
                .await
                .map(|()| "Dispositif fermé.".to_string())
        });
    });
    let coordonnateur = c.coordonnateur_agent_id.and_then(|a| {
        annuaire.get().and_then(|l| {
            l.into_iter()
                .find(|x| x.agent_id == a)
                .map(|x| x.nom_affiche)
        })
    });
    let a_coordo = c.coordonnateur_agent_id.is_some();
    let designer = move |agent: Option<Uuid>| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_coordonnateur_collectif(id, agent)
                .await
                .map(|()| {
                    if agent.is_some() {
                        "Coordonnateur désigné.".to_string()
                    } else {
                        "Coordonnateur retiré.".to_string()
                    }
                })
        });
    };
    let titre = c.libelle.clone();
    let (t1, t2) = (titre.clone(), titre.clone());
    view! {
        <RetourEcriture ecriture=ecriture/>
        <h3 class="vs-section-titre">{titre}" "{if ferme { view! { <Badge libelle="Fermé" ton=TonEtat::Neutre/> } } else { view! { <Badge libelle="Ouvert" ton=TonEtat::Ok/> } }}</h3>
        <p>{libelle_nature(&c.nature)}</p>
        <p class="texte-attenue">{format!("{} élève(s) en cours. Coordonnateur : {}.", c.eleves_en_cours, match (&coordonnateur, a_coordo) { (Some(n), _) => n.clone(), (None, true) => "désigné".to_string(), _ => "aucun".to_string() })}</p>
        <div class="inc-filtres">
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Voir les élèves de {t1}") on_click=Callback::new(move |_| voir.update(|v| *v = !*v))>{move || if voir.get() { "Masquer les élèves" } else { "Voir les élèves" }}</Bouton>
            {(gere && !ferme).then(|| view! {
                <Bouton variante=Variante::Secondaire taille=Taille::Compacte on_click=Callback::new(move |_| changer.update(|v| *v = !*v))>"Changer le coordonnateur"</Bouton>
                <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get()) libelle_accessible=format!("Fermer le dispositif {t2}") on_click=Callback::new(move |_| confirmer_fermer.set(true))>"Fermer le dispositif"</Bouton>
            })}
        </div>
        {move || changer.get().then(|| view! {
            <section aria-label="Coordonnateur">
                <ChampTexte id=format!("inc-c-coord-{id}") libelle="Chercher dans le personnel" valeur=recherche aide="Un agent avec un compte."/>
                <ChoixAgent recherche=recherche annuaire=annuaire on_choisir=Callback::new(move |(a, _)| { designer(Some(a)); changer.set(false); })/>
                <Bouton variante=Variante::Secondaire taille=Taille::Compacte on_click=Callback::new(move |_| { designer(None); changer.set(false); })>"Retirer le coordonnateur"</Bouton>
            </section>
        })}
        {move || voir.get().then(|| view! { <ElevesDispositif id=id nature=nature.clone() ferme=ferme liste=liste/> })}
        <ConfirmationDetaillee ouvert=confirmer_fermer id=format!("inc-c-fermer-{id}") titre="Fermer ce dispositif ?"
            message=Signal::derive(|| "Un dispositif fermé n'accueille plus d'élève. Le serveur refuse tant qu'un élève y est : sortez-les d'abord.".to_string())
            libelle_confirmer="Fermer" danger=true on_confirmer=fermer/>
    }
}

#[component]
fn ElevesDispositif(id: Uuid, nature: String, ferme: bool, liste: Liste) -> impl IntoView {
    let membres: Membres = LocalResource::new(move || async move {
        session::client().inclusion_membres_collectif(id).await
    });
    let recharger = Callback::new(move |_| {
        membres.refetch();
        liste.refetch();
    });
    let ecriture = Ecriture::nouveau(recharger);
    let incertain = RwSignal::new(false);
    let choix = RwSignal::new(None::<(Uuid, String)>);
    let confirmer = RwSignal::new(false);
    let entrer = Callback::new(move |_| {
        let Some((eleve, _)) = choix.get_untracked() else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_entrer_collectif(id, eleve)
                .await
            {
                Ok(_) => Ok("Élève inscrit dans le dispositif.".to_string()),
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
        <section aria-label="Élèves du dispositif">
            <h4>"Élèves"</h4>
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="L'inscription a peut-être été faite malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            {(!ferme).then(|| view! {
                <RechercheEleve id=format!("inc-c-eleve-{id}") libelle="Inscrire un élève" action="Inscrire" on_choisir=Callback::new(move |(e, n)| { choix.set(Some((e, n))); confirmer.set(true); })/>
            })}
            {move || match membres.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des élèves…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| membres.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucun élève inscrit."</p> }.into_any(),
                Some(Ok(l)) => { let nature = nature.clone(); view! { <ul class="inc-liste">{trier_membres(l).into_iter().map(|m| view! { <li class="inc-carte"><Membre m=m nature=nature.clone() recharger=recharger/></li> }).collect_view()}</ul> }.into_any() }
            }}
        </section>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-c-conf-entrer-{id}") titre="Inscrire cet élève ?"
            message=Signal::derive(move || choix.get().map(|(_, n)| format!("{n} sera inscrit dans ce dispositif. Un élève n'a qu'un dispositif de chaque nature à la fois.")).unwrap_or_default())
            libelle_confirmer="Inscrire" on_confirmer=entrer/>
    }
}

#[component]
fn Membre(m: MembreCollectifDto, nature: String, recharger: Callback<()>) -> impl IntoView {
    let id = m.id;
    let nom = format!("{} {}", m.prenom.trim(), m.nom.trim());
    let sorti = est_sorti(&m);
    let ecriture = Ecriture::nouveau(recharger);
    let incertain = RwSignal::new(false);
    let panneau = RwSignal::new(None::<&'static str>);
    let matiere = RwSignal::new(String::new());
    let classe_accueil = RwSignal::new(String::new());
    let err_mat = RwSignal::new(None::<String>);
    let confirmer_inclusion = RwSignal::new(false);
    let bilan_sortie = RwSignal::new(String::new());
    let err_sortie = RwSignal::new(None::<String>);
    let confirmer_sortie = RwSignal::new(false);
    let inclure = Callback::new(move |_| {
        let Ok(n) = verifier_inclusion(&matiere.get_untracked(), &classe_accueil.get_untracked())
        else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_planifier_inclusion(id, &n)
                .await
            {
                Ok(_) => {
                    matiere.set(String::new());
                    classe_accueil.set(String::new());
                    Ok(format!("Inclusion en {} enregistrée.", n.matiere))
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
    let sortir = Callback::new(move |_| {
        let Ok(b) = verifier_bilan_sortie(&bilan_sortie.get_untracked()) else {
            return;
        };
        ecriture.lancer(async move {
            session::client()
                .inclusion_sortir_collectif(id, b)
                .await
                .map(|()| "Élève sorti du dispositif.".to_string())
        });
        panneau.set(None);
    });
    let basculer = move |p: &'static str| {
        move |_| panneau.update(|c| *c = if *c == Some(p) { None } else { Some(p) })
    };
    let upe2a = nature == "upe2a";
    let nom_t = nom.clone();
    view! {
        <RetourEcriture ecriture=ecriture/>
        <h5 class="vs-section-titre">{nom}" "{if sorti { view! { <Badge libelle="Sorti" ton=TonEtat::Neutre/> } } else { view! { <Badge libelle="Présent" ton=TonEtat::Ok/> } }}</h5>
        <p class="texte-attenue">{format!("Depuis le {}{}.", date_complete(m.du), m.au.map(|d| format!(", sorti le {}", date_complete(d))).unwrap_or_default())}</p>
        {(!m.inclusions.is_empty()).then(|| view! {
            <h6>"Inclusions en classe"</h6>
            <ul>{m.inclusions.iter().map(|i| {
                let iid = i.id;
                let en_cours = i.au.is_none();
                let mat = i.matiere.clone();
                let libelle = format!("{} depuis le {}{}", i.matiere, date_complete(i.du), i.au.map(|d| format!(" jusqu'au {}", date_complete(d))).unwrap_or_default());
                let fin = Callback::new(move |_| { ecriture.lancer(async move { session::client().inclusion_fin_inclusion(iid).await.map(|()| "Inclusion terminée.".to_string()) }); });
                view! { <li>{libelle}" "{en_cours.then(|| view! { <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Mettre fin à l'inclusion en {mat}") on_click=fin>"Mettre fin"</Bouton> })}</li> }
            }).collect_view()}</ul>
        })}
        {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="L'inclusion a peut-être été enregistrée malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
        <div class="inc-filtres">
            {(!sorti).then(|| view! { <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Inclure {nom_t} dans une matière") on_click=Callback::new(basculer("inclure"))>"Inclure dans une matière"</Bouton> })}
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte on_click=Callback::new(basculer("bilans"))>"Bilans"</Bouton>
            {upe2a.then(|| view! { <Bouton variante=Variante::Secondaire taille=Taille::Compacte on_click=Callback::new(basculer("positionnement"))>"Positionnement"</Bouton> })}
            {(!sorti).then(|| view! { <Bouton variante=Variante::Secondaire taille=Taille::Compacte on_click=Callback::new(basculer("sortir"))>"Sortir du dispositif"</Bouton> })}
        </div>
        {move || match panneau.get() {
            Some("inclure") => view! {
                <section aria-label="Inclure dans une matière">
                    <ChampTexte id=format!("inc-c-mat-{id}") libelle="Matière" valeur=matiere aide="80 caractères au plus. Une inclusion par matière à la fois." requis=true erreur=err_mat/>
                    <ClasseAccueil id=format!("inc-c-cl-{id}") valeur=classe_accueil/>
                    <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(move |_| match verifier_inclusion(&matiere.get_untracked(), &classe_accueil.get_untracked()) {
                        Ok(_) => { err_mat.set(None); confirmer_inclusion.set(true); }
                        Err(m) => err_mat.set(Some(m)),
                    })>"Inclure"</Bouton>
                </section>
            }.into_any(),
            Some("bilans") => view! { <BilansMembre id=id sorti=sorti/> }.into_any(),
            Some("positionnement") => view! { <Positionnements id=id sorti=sorti/> }.into_any(),
            Some("sortir") => view! {
                <section aria-label="Sortir du dispositif">
                    <p class="texte-attenue">"La sortie met fin aux inclusions de l'élève. Le bilan de sortie est facultatif ; il est scellé."</p>
                    <ZoneTexte id=format!("inc-c-sortie-{id}") libelle="Bilan de sortie (facultatif)" valeur=bilan_sortie erreur=err_sortie aide="4000 caractères au plus."/>
                    <Bouton variante=Variante::Danger on_click=Callback::new(move |_| match verifier_bilan_sortie(&bilan_sortie.get_untracked()) {
                        Ok(_) => { err_sortie.set(None); confirmer_sortie.set(true); }
                        Err(m) => err_sortie.set(Some(m)),
                    })>"Sortir l'élève"</Bouton>
                </section>
            }.into_any(),
            _ => ().into_any(),
        }}
        <ConfirmationDetaillee ouvert=confirmer_inclusion id=format!("inc-c-conf-incl-{id}") titre="Inclure cet élève dans cette matière ?"
            message=Signal::derive(move || format!("L'élève sera inclus en « {} ». Les professeurs ne sont prévenus que si une classe d'accueil est indiquée, ce que cet écran ne propose pas encore.", matiere.get().trim()))
            libelle_confirmer="Inclure" on_confirmer=inclure/>
        <ConfirmationDetaillee ouvert=confirmer_sortie id=format!("inc-c-conf-sortie-{id}") titre="Sortir cet élève du dispositif ?"
            message=Signal::derive(|| "Ses inclusions prennent fin et la sortie ne se défait pas.".to_string())
            libelle_confirmer="Sortir" danger=true on_confirmer=sortir/>
    }
}

#[component]
fn BilansMembre(id: Uuid, sorti: bool) -> impl IntoView {
    let liste = LocalResource::new(move || async move {
        session::client().inclusion_bilans_collectif(id).await
    });
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let incertain = RwSignal::new(false);
    let periode = RwSignal::new(String::new());
    let texte = RwSignal::new(String::new());
    let (e_p, e_t) = (RwSignal::new(None::<String>), RwSignal::new(None::<String>));
    let confirmer = RwSignal::new(false);
    let envoyer = Callback::new(move |_| {
        let Ok(b) = verifier_bilan(&periode.get_untracked(), &texte.get_untracked()) else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client()
                .inclusion_ajouter_bilan_collectif(id, &b)
                .await
            {
                Ok(_) => {
                    periode.set(String::new());
                    texte.set(String::new());
                    Ok("Bilan enregistré.".to_string())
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
        <section aria-label="Bilans de période">
            <h6>"Bilans de période"</h6>
            <p class="texte-attenue">"Lus par la gestion et le coordonnateur seulement, jamais par la famille. Scellés : un par période, ajout seul."</p>
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="Le bilan a peut-être été enregistré malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            {move || match liste.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des bilans…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucun bilan rédigé."</p> }.into_any(),
                Some(Ok(l)) => view! { <ul class="inc-liste">{l.into_iter().map(|b| view! { <li><strong>{b.periode}</strong>" "<span class="texte-attenue">{date_heure_paris(b.cree_le)}</span><p class="inc-texte" dir="auto">{b.texte}</p></li> }).collect_view()}</ul> }.into_any(),
            }}
            {(!sorti).then(|| view! {
                <ChampTexte id=format!("inc-c-per-{id}") libelle="Période" valeur=periode aide="40 caractères au plus, par exemple « Trimestre 1 »." requis=true erreur=e_p/>
                <ZoneTexte id=format!("inc-c-bil-{id}") libelle="Bilan" valeur=texte requis=true erreur=e_t aide="4000 caractères au plus."/>
                <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=Callback::new(move |_| match verifier_bilan(&periode.get_untracked(), &texte.get_untracked()) {
                    Ok(_) => { e_p.set(None); e_t.set(None); confirmer.set(true); }
                    Err((p, t)) => { e_p.set(p); e_t.set(t); }
                })>"Enregistrer le bilan"</Bouton>
            })}
        </section>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-c-conf-bil-{id}") titre="Sceller ce bilan ?"
            message=Signal::derive(|| "Il sera enregistré tel quel, ne pourra plus être modifié, et il n'y en a qu'un par période.".to_string())
            libelle_confirmer="Sceller" on_confirmer=envoyer/>
    }
}

#[component]
fn Positionnements(id: Uuid, sorti: bool) -> impl IntoView {
    let liste =
        LocalResource::new(
            move || async move { session::client().inclusion_positionnements(id).await },
        );
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let incertain = RwSignal::new(false);
    let le = RwSignal::new(String::new());
    let langue = RwSignal::new(String::new());
    let niveaux_choisis: Vec<(&'static str, RwSignal<String>)> = competences()
        .into_iter()
        .map(|c| (c, RwSignal::new(String::new())))
        .collect();
    let niveaux_choisis = StoredValue::new(niveaux_choisis);
    let erreurs = RwSignal::new(Vec::<(&'static str, String)>::new());
    let a_envoyer = RwSignal::new(None);
    let confirmer = RwSignal::new(false);
    let err = move |c: &'static str| {
        Signal::derive(move || {
            erreurs
                .get()
                .iter()
                .find(|(x, _)| *x == c)
                .map(|(_, m)| m.clone())
        })
    };
    let mut opts = vec![(String::new(), "Non évalué".to_string())];
    opts.extend(niveaux());
    let verifier = Callback::new(move |_| {
        let choix: Vec<(&str, String)> = niveaux_choisis
            .with_value(|v| v.iter().map(|(c, s)| (*c, s.get_untracked())).collect());
        match verifier_positionnement(
            &le.get_untracked(),
            &langue.get_untracked(),
            &choix,
            aujourdhui(),
        ) {
            Ok(p) => {
                erreurs.set(Vec::new());
                a_envoyer.set(Some(p));
                confirmer.set(true);
            }
            Err(e) => erreurs.set(e),
        }
    });
    let envoyer = Callback::new(move |_| {
        let Some(p) = a_envoyer.get_untracked() else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client().inclusion_positionner(id, &p).await {
                Ok(()) => Ok("Positionnement enregistré.".to_string()),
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
        <section aria-label="Positionnement">
            <h6>"Positionnement (niveau par compétence)"</h6>
            <RetourEcriture ecriture=ecriture/>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="Le positionnement a peut-être été enregistré malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            {move || match liste.get() {
                None => view! { <Squelette lignes=2 libelle="Chargement des positionnements…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucun positionnement."</p> }.into_any(),
                Some(Ok(l)) => view! { <ul class="inc-liste">{l.into_iter().map(|p| view! { <li>{format!("{} — {} : {} (langue de scolarisation antérieure : {})", date_complete(p.le), libelle_competence(&p.competence), libelle_niveau(&p.niveau), p.langue_scolarisation)}</li> }).collect_view()}</ul> }.into_any(),
            }}
            {(!sorti).then(|| view! {
                <p class="texte-attenue">"Ajout seul. Ni nationalité ni pays d'origine : seulement la langue de scolarisation antérieure, par son code."</p>
                <ChampTexte id=format!("inc-c-pos-le-{id}") libelle="Date du positionnement" valeur=le aide="Au format 2027-03-31, au plus tard aujourd'hui." requis=true erreur=err("le")/>
                <ChampTexte id=format!("inc-c-pos-lg-{id}") libelle="Langue de scolarisation antérieure" valeur=langue aide="Son code : fr, ar, uk…" requis=true erreur=err("langue")/>
                <fieldset><legend>"Niveau par compétence (CECRL)"</legend>
                    {niveaux_choisis.get_value().into_iter().map(|(c, s)| view! { <Selection id=format!("inc-c-pos-{id}-{c}") libelle=libelle_competence(c) valeur=s options=opts.clone()/> }).collect_view()}
                </fieldset>
                {move || err("niveaux").get().map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
                <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=verifier>"Enregistrer le positionnement"</Bouton>
            })}
        </section>
        <ConfirmationDetaillee ouvert=confirmer id=format!("inc-c-conf-pos-{id}") titre="Enregistrer ce positionnement ?"
            message=Signal::derive(|| "Il est ajouté tel quel et ne se modifie pas : un nouveau positionnement s'ajoute à côté.".to_string())
            libelle_confirmer="Enregistrer" on_confirmer=envoyer/>
    }
}

// ── Famille et élève ───────────────────────────────────────────────────────────────────────────────────────────────

#[component]
pub fn PageMonCollectif() -> impl IntoView {
    let droits = use_droits();
    let ctx = session::use_session();
    view! {
        <Title text="Dispositif de l'élève"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Dispositif de l'élève".to_string()
            sous_titre="Le dispositif qui accueille l'élève et les matières où il est inclus en classe.".to_string()
        />
        {move || match ctx.moi.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| ctx.moi.refetch())/> }.into_any(),
            Some(Ok(moi)) => {
                let d = droits.get();
                if d.portail_famille { view! { <CollectifFamille/> }.into_any() }
                else if d.mes_absences { view! { <CollectifEleve moi=moi/> }.into_any() }
                else { view! { <AccesRefuse message="Cet écran est réservé aux familles et aux élèves."/> }.into_any() }
            }
        }}
    }
}

#[component]
fn CollectifFamille() -> impl IntoView {
    let enfants = LocalResource::new(|| async { session::client().enfants_famille().await });
    view! {
        {move || match enfants.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement de vos enfants…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| enfants.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun enfant rattaché" message="Aucun enfant n'est lié à votre compte. Contactez le secrétariat de l'établissement."/> }.into_any(),
            Some(Ok(l)) => view! { <CollectifEnfants enfants=l/> }.into_any(),
        }}
    }
}

#[component]
fn CollectifEnfants(enfants: Vec<Enfant>) -> impl IntoView {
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
    view! { <ChoixEnfant enfants=enfants choisi=choisi/><CollectifChoisi eleve=eleve/> }
}

#[component]
fn CollectifEleve(moi: Moi) -> impl IntoView {
    match moi.eleve_id {
        Some(id) => view! { <CollectifChoisi eleve=Signal::derive(move || Some(id))/> }.into_any(),
        None => view! { <EtatVide titre="Compte non lié à une fiche élève" message="Le dispositif ne peut pas être affiché. Contactez le secrétariat."/> }.into_any(),
    }
}

#[component]
fn CollectifChoisi(eleve: Signal<Option<Uuid>>) -> impl IntoView {
    let liste: LocalResource<Option<Result<Vec<MonCollectifDto>, ent_web_api::ApiError>>> =
        LocalResource::new(move || {
            let id = eleve.get();
            async move {
                match id {
                    Some(id) => Some(session::client().inclusion_mon_collectif(id).await),
                    None => None,
                }
            }
        });
    view! {
        {move || match liste.get().flatten() {
            None => view! { <Squelette lignes=3 libelle="Chargement du dispositif…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun dispositif" message="Cet élève n'est dans aucun dispositif collectif."/> }.into_any(),
            Some(Ok(l)) => view! { <ul class="inc-liste inc-cartes">{l.into_iter().map(|c| view! {
                <li class="inc-carte">
                    <h2 class="vs-section-titre">{libelle_nature(&c.nature)}</h2>
                    <p>{format!("Depuis le {}{}.", date_complete(c.du), c.au.map(|d| format!(", jusqu'au {}", date_complete(d))).unwrap_or_default())}</p>
                    <p class="texte-attenue">{if c.matieres.is_empty() { "Aucune inclusion en classe pour l'instant.".to_string() } else { format!("Inclus en classe en : {}.", c.matieres.join(", ")) }}</p>
                </li>
            }).collect_view()}</ul> }.into_any(),
        }}
    }
}

/// Choix facultatif de la classe d'accueil d'une inclusion (classes de l'année en cours, chargées à l'ouverture du
/// panneau). Sans choix, l'inclusion n'est rattachée à aucune classe ; le serveur refuse une classe d'une année clôturée.
#[component]
fn ClasseAccueil(id: String, valeur: RwSignal<String>) -> impl IntoView {
    let classes = LocalResource::new(|| async {
        session::client()
            .classes(crate::noyau::temps::aujourdhui())
            .await
    });
    view! {
        {move || match classes.get() {
            None => view! { <Squelette lignes=1 libelle="Chargement des classes…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| classes.refetch())/> }.into_any(),
            Some(Ok(l)) => {
                let mut options = vec![(String::new(), "Aucune classe d'accueil".to_string())];
                options.extend(
                    crate::modules::classes::modele::trier_classes(l)
                        .into_iter()
                        .map(|c| (c.id.to_string(), c.libelle)),
                );
                view! { <Selection id=id.clone() libelle="Classe d'accueil (facultative)" valeur=valeur options=options aide="Classe qui accueille l'élève pour cette matière."/> }.into_any()
            }
        }}
    }
}
