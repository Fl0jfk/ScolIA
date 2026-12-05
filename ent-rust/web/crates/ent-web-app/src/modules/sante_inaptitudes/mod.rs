//! Inaptitudes à l'EPS (socle 34, S4) : `/web/infirmerie/inaptitudes`. Le cercle de soins enregistre une
//! inaptitude d'après un certificat (nature, incapacités d'une liste fermée, dates : **jamais un diagnostic**), la
//! lève, et le médecin accuse réception des avis demandés au-delà de trois mois. La direction ne voit que nature et
//! dates. Liste chargée une fois (lecture tracée côté serveur), aucun rafraîchissement automatique, aucun
//! identifiant d'élève dans l'adresse. Le professeur d'EPS lit l'inaptitude à l'appel du jour (autre écran).

pub mod modele;

use ent_types::sante::InaptitudeDto;
use ent_web_ui::{
    AccesRefuse, Alerte, Badge, Bouton, Case, ChampTexte, EnTetePage, EtatVide, Niveau, Selection,
    Squelette, Taille, TonEtat, Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::composants_metier::recherche_eleve::RechercheEleve;
use crate::noyau::coquille::use_droits_moteur;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::navigation;
use crate::noyau::session;
use crate::noyau::temps::{aujourdhui, date_complete};
use modele::{
    composer, filtrer, incapacites, levable, libelle_etat, libelle_incapacite, libelle_nature,
    natures, nom_eleve, phrase,
};

#[component]
pub fn PageInaptitudes() -> impl IntoView {
    let moteur = use_droits_moteur();
    view! {
        <Title text="Inaptitudes à l'EPS"/>
        <nav class="fil-ariane" aria-label="Fil d'Ariane">
            <a href=navigation::INFIRMERIE>"Infirmerie"</a>
            <span aria-hidden="true">" › "</span>
            <span aria-current="page">"Inaptitudes à l'EPS"</span>
        </nav>
        <EnTetePage titre="Inaptitudes à l'EPS".to_string() sous_titre="Certificats d'inaptitude, jamais rétroactifs.".to_string()/>
        {move || {
            let m = moteur.get();
            if m.peut_lire_sante() {
                view! { <Contenu peut_saisir=m.peut_saisir_sante()/> }.into_any()
            } else {
                view! { <AccesRefuse message="Les inaptitudes sont réservées au cercle de soins de l'établissement."/> }.into_any()
            }
        }}
    }
}

#[component]
fn Contenu(peut_saisir: bool) -> impl IntoView {
    let liste = LocalResource::new(|| async { session::client().sante_inaptitudes_annee().await });
    let avis = LocalResource::new(|| async { session::client().sante_inaptitudes_avis().await });
    let recharger = Callback::new(move |_| {
        liste.refetch();
        avis.refetch();
    });
    let ecriture = Ecriture::nouveau(recharger);
    view! {
        <Alerte niveau=Niveau::Info titre="La consultation de ces inaptitudes est enregistrée. Une inaptitude se modifie en la remplaçant par un nouveau certificat : rien n'est réécrit."/>
        <RetourEcriture ecriture=ecriture/>
        {peut_saisir.then(|| view! { <Formulaire ecriture=ecriture/> })}
        {move || avis.get().and_then(Result::ok).filter(|l| !l.is_empty()).map(|l| view! { <AvisAttendus inaptitudes=l ecriture=ecriture/> })}
        {move || match liste.get() {
            None => view! { <Squelette lignes=4 libelle="Chargement des inaptitudes…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucune inaptitude" message="Aucune inaptitude à l'EPS n'est enregistrée pour cette année."/> }.into_any(),
            Some(Ok(l)) => view! { <Liste inaptitudes=l ecriture=ecriture peut_lever=peut_saisir/> }.into_any(),
        }}
    }
}

#[component]
fn Liste(inaptitudes: Vec<InaptitudeDto>, ecriture: Ecriture, peut_lever: bool) -> impl IntoView {
    let etat = RwSignal::new(String::new());
    let recherche = RwSignal::new(String::new());
    let choix = RwSignal::new(None::<(Uuid, String)>);
    let confirmer = RwSignal::new(false);
    let lever = Callback::new(move |_| {
        let Some((id, _)) = choix.get_untracked() else {
            return;
        };
        ecriture.lancer(async move {
            session::client()
                .sante_inaptitude_lever(id)
                .await
                .map(|_| "Inaptitude levée.".to_string())
        });
    });
    let options = vec![
        (String::new(), "Tous les états".to_string()),
        ("en_cours".into(), "En cours".into()),
        ("a_venir".into(), "À venir".into()),
        ("terminee".into(), "Terminées".into()),
        ("levee".into(), "Levées".into()),
    ];
    let inaptitudes = StoredValue::new(inaptitudes);
    view! {
        <section aria-labelledby="inap-liste">
            <h2 id="inap-liste" class="vs-section-titre">"Inaptitudes de l'année"</h2>
            <div class="inc-filtres">
                <ChampTexte id="inap-recherche" libelle="Chercher un élève" valeur=recherche/>
                <Selection id="inap-etat" libelle="État" valeur=etat options=options/>
            </div>
            {move || {
                let gardees: Vec<InaptitudeDto> = inaptitudes.with_value(|l| filtrer(l, &etat.get(), &recherche.get()).into_iter().cloned().collect());
                if gardees.is_empty() {
                    view! { <EtatVide titre="Aucune inaptitude" message="Aucune inaptitude ne correspond aux filtres."/> }.into_any()
                } else {
                    view! { <ul class="inc-liste inc-cartes">{gardees.into_iter().map(|i| {
                        let nom = nom_eleve(&i);
                        let id = i.id;
                        let peut = peut_lever && levable(&i);
                        let ton = match i.etat.as_str() { "en_cours" => TonEtat::Avertissement, "a_venir" => TonEtat::Info, _ => TonEtat::Neutre };
                        let motifs: Vec<String> = i.incapacites.iter().flatten().map(|c| libelle_incapacite(c).to_string()).collect();
                        let pour = nom.clone();
                        view! {
                            <li class="inc-carte">
                                <h3><span class="ui-sr">{phrase(&i)}</span><span aria-hidden="true">{nom.clone()}{i.classe.clone().map(|c| format!(" — {c}"))}</span></h3>
                                <p aria-hidden="true">{libelle_nature(&i.nature)}" · "{format!("du {} au {}", date_complete(i.du), date_complete(i.au))}" "<Badge libelle=libelle_etat(&i.etat) ton=ton/></p>
                                {(!motifs.is_empty()).then(|| view! { <p>{format!("Incapacités : {}.", motifs.join(", "))}</p> })}
                                {i.a_regulariser.unwrap_or(false).then(|| view! { <p class="texte-attenue">"Reprise d'une dispense : à régulariser par un certificat."</p> })}
                                {i.avis_demande.unwrap_or(false).then(|| view! { <p class="texte-attenue">{if i.avis_donne.unwrap_or(false) { "Avis du médecin : accusé." } else { "Avis du médecin demandé (plus de trois mois)." }}</p> })}
                                {peut.then(|| view! {
                                    <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                                        libelle_accessible=format!("Lever l'inaptitude de {pour}")
                                        on_click=Callback::new(move |_| { choix.set(Some((id, nom.clone()))); confirmer.set(true); })>"Lever"</Bouton>
                                })}
                            </li>
                        }
                    }).collect_view()}</ul> }.into_any()
                }
            }}
            <ConfirmationDetaillee ouvert=confirmer id="inap-confirmer-lever" titre="Lever cette inaptitude ?"
                message=Signal::derive(move || choix.get().map(|(_, n)| format!("L'inaptitude de {n} cesse aujourd'hui. La ligne reste dans l'historique.")).unwrap_or_default())
                libelle_confirmer="Lever" danger=true on_confirmer=lever/>
        </section>
    }
}

#[component]
fn AvisAttendus(inaptitudes: Vec<InaptitudeDto>, ecriture: Ecriture) -> impl IntoView {
    let choix = RwSignal::new(None::<(Uuid, String)>);
    let confirmer = RwSignal::new(false);
    let donner = Callback::new(move |_| {
        let Some((id, _)) = choix.get_untracked() else {
            return;
        };
        ecriture.lancer(async move {
            session::client()
                .sante_inaptitude_avis(id)
                .await
                .map(|_| "Avis enregistré.".to_string())
        });
    });
    view! {
        <section aria-labelledby="inap-avis">
            <h2 id="inap-avis" class="vs-section-titre">"Avis du médecin attendus"</h2>
            <p class="texte-attenue">"Inaptitudes de plus de trois mois. L'accusé est donné une seule fois."</p>
            <ul class="inc-liste">{inaptitudes.into_iter().map(|i| {
                let nom = nom_eleve(&i);
                let id = i.id;
                let pour = nom.clone();
                view! { <li class="inc-ligne"><span>{format!("{nom} — {} jusqu'au {}", libelle_nature(&i.nature).to_lowercase(), date_complete(i.au))}</span>
                    <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get())
                        libelle_accessible=format!("Accuser l'avis du médecin pour {pour}")
                        on_click=Callback::new(move |_| { choix.set(Some((id, nom.clone()))); confirmer.set(true); })>"Donner mon avis"</Bouton></li> }
            }).collect_view()}</ul>
            <ConfirmationDetaillee ouvert=confirmer id="inap-confirmer-avis" titre="Enregistrer votre avis ?"
                message=Signal::derive(move || choix.get().map(|(_, n)| format!("Votre avis sur l'inaptitude de {n} sera enregistré, une seule fois.")).unwrap_or_default())
                libelle_confirmer="Enregistrer" on_confirmer=donner/>
        </section>
    }
}

#[component]
fn Formulaire(ecriture: Ecriture) -> impl IntoView {
    let eleve = RwSignal::new(None::<(Uuid, String)>);
    let nature = RwSignal::new(String::new());
    let cases: Vec<(String, String, RwSignal<bool>)> = incapacites()
        .into_iter()
        .map(|(c, l)| (c, l, RwSignal::new(false)))
        .collect();
    let cases = StoredValue::new(cases);
    let du = RwSignal::new(String::new());
    let au = RwSignal::new(String::new());
    let remise = RwSignal::new(String::new());
    let erreurs = RwSignal::new(modele::ErreursSaisie::default());
    let confirmer = RwSignal::new(false);
    let a_envoyer = RwSignal::new(None::<ent_types::sante::EnregistrerInaptitudeBody>);
    let incertain = RwSignal::new(false);
    let verifier = Callback::new(move |_| {
        let choisies: Vec<String> = cases.with_value(|l| {
            l.iter()
                .filter(|(_, _, c)| c.get_untracked())
                .map(|(c, _, _)| c.clone())
                .collect()
        });
        match composer(
            eleve.get_untracked().map(|(i, _)| i),
            &nature.get_untracked(),
            &choisies,
            &du.get_untracked(),
            &au.get_untracked(),
            &remise.get_untracked(),
            aujourdhui(),
        ) {
            Ok(b) => {
                erreurs.set(Default::default());
                a_envoyer.set(Some(b));
                confirmer.set(true);
            }
            Err(e) => erreurs.set(*e),
        }
    });
    let envoyer = Callback::new(move |_| {
        let Some(b) = a_envoyer.get_untracked() else {
            return;
        };
        incertain.set(false);
        ecriture.lancer(async move {
            match session::client().sante_inaptitude_enregistrer(&b).await {
                Ok(r) => Ok(if r.periode_passee_ecartee {
                    "Inaptitude enregistrée à partir de la remise du certificat : la période passée est écartée.".to_string()
                } else if r.avis_demande {
                    "Inaptitude enregistrée ; l'avis du médecin est demandé (plus de trois mois).".to_string()
                } else { "Inaptitude enregistrée.".to_string() }),
                Err(e) => {
                    incertain.set(crate::modules::inclusion::modeles_modele::resultat_incertain(&e));
                    Err(e)
                }
            }
        });
    });
    let err = move |f: fn(&modele::ErreursSaisie) -> Option<String>| {
        Signal::derive(move || erreurs.with(f))
    };
    let options_nature: Vec<(String, String)> =
        std::iter::once((String::new(), "Choisir…".to_string()))
            .chain(natures())
            .collect();
    view! {
        <section aria-labelledby="inap-saisie">
            <h2 id="inap-saisie" class="vs-section-titre">"Enregistrer un certificat"</h2>
            <p class="texte-attenue">"Ni diagnostic ni texte libre : la nature, les incapacités de la liste et les dates du certificat. Un certificat remis en retard est enregistré à partir de sa remise."</p>
            {move || incertain.get().then(|| view! { <Alerte niveau=Niveau::Avertissement titre="L'inaptitude a peut-être été enregistrée malgré l'erreur : vérifiez la liste avant de réessayer."/> })}
            <RechercheEleve id="inap-eleve" libelle="Chercher l'élève" action="Choisir l'élève" on_choisir=Callback::new(move |(id, nom): (Uuid, String)| eleve.set(Some((id, nom))))/>
            {move || eleve.get().map(|(_, n)| view! { <p aria-live="polite"><strong>{format!("Élève choisi : {n}")}</strong></p> })}
            {move || erreurs.with(|e| e.eleve.clone()).map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
            <Selection id="inap-nature" libelle="Nature" valeur=nature options=options_nature requis=true erreur=err(|e| e.nature.clone())/>
            <fieldset>
                <legend>"Incapacités (inaptitude partielle seulement)"</legend>
                {cases.with_value(|l| l.iter().map(|(c, lib, coche)| view! { <Case id=format!("inap-i-{c}") libelle=lib.clone() coche=*coche/> }).collect_view())}
            </fieldset>
            {move || erreurs.with(|e| e.incapacites.clone()).map(|m| view! { <Alerte niveau=Niveau::Erreur titre=m/> })}
            <ChampTexte id="inap-du" libelle="Premier jour" valeur=du aide="Au format 2026-12-05." requis=true erreur=err(|e| e.du.clone())/>
            <ChampTexte id="inap-au" libelle="Dernier jour" valeur=au aide="Au format 2027-01-15. Pas au-delà de la fin de l'année scolaire." requis=true erreur=err(|e| e.au.clone())/>
            <ChampTexte id="inap-remise" libelle="Date de remise du certificat (facultative)" valeur=remise aide="Aujourd'hui par défaut ; sept jours en arrière au plus." erreur=err(|e| e.remise.clone())/>
            <Bouton variante=Variante::Primaire desactive=Signal::derive(move || ecriture.en_cours.get()) on_click=verifier>"Enregistrer l'inaptitude"</Bouton>
            <ConfirmationDetaillee ouvert=confirmer id="inap-confirmer" titre="Enregistrer cette inaptitude ?"
                message=Signal::derive(move || match (eleve.get(), a_envoyer.get()) {
                    (Some((_, n)), Some(b)) => format!("{} pour {n}, du {} au {}.", libelle_nature(&b.nature), date_complete(b.du), date_complete(b.au)),
                    _ => String::new(),
                })
                libelle_confirmer="Enregistrer" on_confirmer=envoyer/>
        </section>
    }
}
