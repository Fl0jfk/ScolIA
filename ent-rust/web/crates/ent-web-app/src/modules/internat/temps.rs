//! Études et activités du soir de l'internat (socle 41, lot I4) : création, inscriptions, pointage
//! des inscrits, signalement des non-pointés, annulation.
//!
//! Routes d'`ent-api/src/internat_vie.rs`. Le serveur décide des droits, des places et du
//! masquage des élèves protégés ; ni le nombre d'inscrits ni les places ne sont jamais donnés à un
//! élève. Les noms des inscrits viennent de l'attendu de la nuit (liste des internes).

use std::collections::HashMap;

use chrono::NaiveDate;
use ent_types::internat_vie::TempsDto;
use ent_web_ui::{
    Alerte, Badge, Bouton, ChampTexte, EnTetePage, EtatVide, Niveau, Selection, Squelette, Taille,
    TonEtat, Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::modele_temps::{
    composer_temps, decompte, libelle_nature_temps, libelle_pointage, nom_inscrit,
    noms_depuis_attendu, pointages_possibles, texte_places, ton_pointage, SaisieTemps,
    NATURES_TEMPS,
};
use crate::composants_metier::recherche_eleve::RechercheEleve;
use crate::noyau::coquille::use_droits_moteur;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::navigation;
use crate::noyau::session;
use crate::noyau::temps::{a_paris, aujourdhui, date_heure_paris};

#[component]
pub fn PageInternatTemps() -> impl IntoView {
    let jour_texte = RwSignal::new(String::new());
    Effect::new(move |_| {
        if jour_texte.get_untracked().is_empty() {
            jour_texte.set(aujourdhui().to_string());
        }
    });
    let jour =
        Memo::new(move |_| NaiveDate::parse_from_str(jour_texte.get().trim(), "%Y-%m-%d").ok());
    let temps = LocalResource::new(move || {
        let j = jour.get();
        async move {
            match j {
                Some(j) => {
                    let liste = session::client().temps_internat(j, j).await?;
                    // Les noms viennent de l'attendu ; son absence (droit manquant) n'empêche pas l'écran.
                    let noms = session::client()
                        .attendu_internat(j)
                        .await
                        .map(|a| noms_depuis_attendu(&a))
                        .unwrap_or_default();
                    Ok(Some((liste, noms)))
                }
                None => Ok(None),
            }
        }
    });
    let recharger = Callback::new(move |_| temps.refetch());
    let ecriture = Ecriture::nouveau(recharger);

    view! {
        <Title text="Études et activités du soir"/>
        <EnTetePage
            surtitre="Internat".to_string()
            titre="Études et activités du soir".to_string()
            sous_titre="Inscriptions, pointage des inscrits et signalement de ceux qui ne sont pas arrivés.".to_string()
        />
        <RetourEcriture ecriture=ecriture/>
        <div class="jvs-barre">
            <ChampTexte id="tps-jour" libelle="Jour" valeur=jour_texte genre="date"/>
            <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| recharger.run(()))>"Actualiser"</Bouton>
            <a class="ui-bouton ui-bouton--secondaire" href=navigation::INTERNAT>"La nuit"</a>
        </div>
        {move || match temps.get() {
            None => view! { <Squelette lignes=4 libelle="Chargement des temps du soir…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| temps.refetch())/> }.into_any(),
            Some(Ok(None)) => view! { <EtatVide titre="Date invalide" message="Choisissez un jour valide."/> }.into_any(),
            Some(Ok(Some((l, _)))) if l.is_empty() => view! { <EtatVide titre="Rien de prévu" message="Aucune étude ni activité ce jour."/> }.into_any(),
            Some(Ok(Some((l, noms)))) => view! {
                {l.into_iter().map(|t| view! { <CarteTemps temps=t noms=noms.clone() ecriture=ecriture/> }).collect_view()}
            }.into_any(),
        }}
        <NouveauTemps jour=jour ecriture=ecriture/>
    }
}

#[component]
fn CarteTemps(temps: TempsDto, noms: HashMap<Uuid, String>, ecriture: Ecriture) -> impl IntoView {
    let moteur = use_droits_moteur();
    let id = temps.id;
    let (presents, absents, restants, signales) = decompte(&temps);
    let places = texte_places(&temps);
    let annule = temps.statut == "annule";
    let nature = temps.nature.clone();
    let titre = format!(
        "{} — {}",
        libelle_nature_temps(&temps.nature),
        temps.libelle
    );
    let horaire = format!(
        "{} → {}",
        date_heure_paris(temps.debut),
        a_paris(temps.fin).format("%H:%M")
    );
    let etiquette = titre.clone();
    let pointages = temps.pointages.clone();
    view! {
        <section class="ra-section" aria-label=etiquette>
            <h2 class="vs-section-titre">{titre.clone()}</h2>
            <p>
                <span class="texte-attenue">{horaire}</span>
                {temps.lieu.clone().map(|l| format!(" · {l}"))}
                {places.map(|p| format!(" · {p}"))}
                " "
                {annule.then(|| view! { <Badge libelle="Annulé" ton=TonEtat::Neutre/> })}
            </p>
            {(signales > 0).then(|| view! {
                <Alerte niveau=Niveau::Avertissement titre=format!("{signales} inscrit(s) non pointé(s) au-delà du délai : l'équipe est prévenue.")/>
            })}
            <p role="status">{format!("{presents} présent(s), {absents} absent(s), {restants} à pointer.")}</p>
            {if pointages.is_empty() {
                view! { <EtatVide titre="Aucun inscrit" message="Personne n'est encore inscrit."/> }.into_any()
            } else {
                view! {
                    <ul class="jvs-liste">
                        {pointages.into_iter().map(|p| {
                            let eleve = p.eleve_id;
                            let nom = nom_inscrit(&p, &noms);
                            let courant = p.pointage.clone();
                            let nature = nature.clone();
                            view! {
                                <li class="jvs-ligne">
                                    <strong>{nom.clone()}</strong>
                                    <Badge libelle=libelle_pointage(courant.as_deref()) ton=ton_pointage(courant.as_deref())/>
                                    {p.signale.then(|| view! { <Badge libelle="Non pointé : à retrouver" ton=TonEtat::Mal/> })}
                                    {move || (!annule && moteur.get().peut_pointer_internat()).then(|| {
                                        let nom = nom.clone();
                                        let nature = nature.clone();
                                        view! {
                                            <div class="ra-actions">
                                                {pointages_possibles(&nature).into_iter().map(|(code, libelle)| {
                                                    let nom = nom.clone();
                                                    view! {
                                                        <Bouton variante=Variante::Discret taille=Taille::Compacte en_cours=ecriture.en_cours
                                                            libelle_accessible=format!("Pointer {nom} : {libelle}")
                                                            on_click=Callback::new(move |_| ecriture.lancer(async move {
                                                                session::client().pointer_temps_internat(id, eleve, code).await?;
                                                                Ok("Pointage enregistré.".to_string())
                                                            }))>
                                                            {libelle}
                                                        </Bouton>
                                                    }
                                                }).collect_view()}
                                                <Bouton variante=Variante::Discret taille=Taille::Compacte en_cours=ecriture.en_cours
                                                    libelle_accessible=format!("Désinscrire {nom}")
                                                    on_click=Callback::new(move |_| ecriture.lancer(async move {
                                                        session::client().desinscrire_temps_internat(id, eleve).await?;
                                                        Ok("Élève désinscrit.".to_string())
                                                    }))>
                                                    "Désinscrire"
                                                </Bouton>
                                            </div>
                                        }
                                    })}
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any()
            }}
            {move || (!annule && moteur.get().peut_pointer_internat()).then(|| view! {
                <RechercheEleve
                    id=format!("tps-insc-{id}")
                    libelle="Inscrire un élève (nom, prénom ou classe)"
                    action="Inscrire à cette activité"
                    on_choisir=Callback::new(move |(eleve, _): (Uuid, String)| ecriture.lancer(async move {
                        session::client().inscrire_temps_internat(id, eleve).await?;
                        Ok("Élève inscrit.".to_string())
                    }))
                />
                <Bouton variante=Variante::Discret taille=Taille::Compacte en_cours=ecriture.en_cours
                    libelle_accessible=format!("Annuler : {titre}")
                    on_click=Callback::new(move |_| ecriture.lancer(async move {
                        session::client().annuler_temps_internat(id).await?;
                        Ok("Temps du soir annulé.".to_string())
                    }))>
                    "Annuler ce temps du soir"
                </Bouton>
            })}
        </section>
    }
}

#[component]
fn NouveauTemps(jour: Memo<Option<NaiveDate>>, ecriture: Ecriture) -> impl IntoView {
    let moteur = use_droits_moteur();
    let (nature, libelle, lieu, debut, fin, places) = (
        RwSignal::new("etude".to_string()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
    );
    // Pré-remplit le jour choisi (18 h → 19 h 30) sans rien mettre dans le HTML rendu côté serveur.
    Effect::new(move |_| {
        if let Some(j) = jour.get() {
            if debut.get_untracked().is_empty() {
                debut.set(format!("{j}T18:00"));
                fin.set(format!("{j}T19:30"));
            }
        }
    });
    let erreurs = RwSignal::new(Vec::<super::modele::ErreurChamp>::new());
    let erreur_de = move |champ: &'static str| {
        Signal::derive(move || {
            erreurs.with(|e| e.iter().find(|(c, _)| c == champ).map(|(_, m)| m.clone()))
        })
    };
    let natures: Vec<(String, String)> = NATURES_TEMPS
        .iter()
        .map(|(c, l)| (c.to_string(), l.to_string()))
        .collect();
    let envoyer = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let saisie = SaisieTemps {
            nature: nature.get_untracked(),
            libelle: libelle.get_untracked(),
            lieu: lieu.get_untracked(),
            debut: debut.get_untracked(),
            fin: fin.get_untracked(),
            places: places.get_untracked(),
        };
        match composer_temps(&saisie) {
            Err(e) => erreurs.set(e),
            Ok(corps) => {
                erreurs.set(Vec::new());
                ecriture.lancer(async move {
                    session::client().creer_temps_internat(&corps).await?;
                    Ok("Temps du soir créé.".to_string())
                });
                libelle.set(String::new());
            }
        }
    };
    view! {
        {move || moteur.get().peut_pointer_internat().then(|| {
            let natures = natures.clone();
            view! {
                <section class="ra-section" aria-labelledby="tps-nouveau">
                    <h2 id="tps-nouveau" class="vs-section-titre">"Créer une étude ou une activité"</h2>
                    <form class="ra-formulaire" on:submit=envoyer novalidate aria-label="Créer un temps du soir">
                        <Selection id="tps-nature" libelle="Nature" valeur=nature options=natures requis=true erreur=erreur_de("tps-nature")/>
                        <ChampTexte id="tps-libelle" libelle="Libellé" valeur=libelle requis=true erreur=erreur_de("tps-libelle")/>
                        <ChampTexte id="tps-lieu" libelle="Lieu (facultatif)" valeur=lieu erreur=erreur_de("tps-lieu")/>
                        <ChampTexte id="tps-debut" libelle="Début (heure de Paris)" valeur=debut genre="datetime-local" requis=true erreur=erreur_de("tps-debut")/>
                        <ChampTexte id="tps-fin" libelle="Fin (heure de Paris)" valeur=fin genre="datetime-local" requis=true erreur=erreur_de("tps-fin")/>
                        <ChampTexte id="tps-places" libelle="Places (facultatif)" valeur=places genre="number" erreur=erreur_de("tps-places")/>
                        <Bouton soumettre=true en_cours=ecriture.en_cours>"Créer"</Bouton>
                    </form>
                </section>
            }
        })}
    }
}
