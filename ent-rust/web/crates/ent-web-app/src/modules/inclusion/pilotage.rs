//! Pilotage de l'inclusion (socle 35, W5a) : `/web/inclusion/pilotage`, pour la direction et les référents. Trois
//! lectures chargées **une fois** chacune (les échéances nominatives et la conformité sont tracées) : le tableau du
//! cycle, les statistiques anonymes (direction seule : cellules de moins de 5 masquées, aucun total) et le relevé de
//! conformité d'un élève (sans aucun contenu). Aucun identifiant d'élève dans l'adresse ; le serveur reste juge.

use ent_types::inclusion::{CelluleStatDto, ConformiteEleveDto, TableauCycleDto};
use ent_web_ui::{AccesRefuse, Alerte, Badge, EnTetePage, EtatVide, Niveau, Squelette, TonEtat};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::dossiers_modele::{libelle_etape, libelle_piste, nom_eleve};
use super::pilotage_modele::{
    cellules, dossiers_par_piste, indicateurs, libelle_cle, libelle_nombre, phrase_minutes,
    phrase_signatures, phrase_version, rubriques_presentes,
};
use crate::composants_metier::recherche_eleve::RechercheEleve;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::date_complete;

#[component]
pub fn PagePilotage() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="Pilotage de l'inclusion"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Pilotage de l'inclusion".to_string()
            sous_titre="Où en est le cycle, qui est concerné, ce qui est en règle.".to_string()
        />
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => {
                let a = AccesInclusion::new(dto);
                if a.gere() {
                    let direction = a.direction();
                    view! { <Cycle/>{direction.then(|| view! { <Statistiques/> })}<Conformite/> }.into_any()
                } else {
                    view! { <AccesRefuse message="Le pilotage est réservé à la direction et aux référents de l'inclusion."/> }.into_any()
                }
            }
        }}
    }
}

#[component]
fn Cycle() -> impl IntoView {
    let cycle = LocalResource::new(|| async { session::client().inclusion_pilotage_cycle().await });
    view! {
        <section aria-labelledby="inc-p-cycle">
            <h2 id="inc-p-cycle" class="vs-section-titre">"Le cycle en cours"</h2>
            <Alerte niveau=Niveau::Info titre="La liste des échéances est nominative : sa consultation est enregistrée."/>
            {move || match cycle.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement du tableau du cycle…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| cycle.refetch())/> }.into_any(),
                Some(Ok(c)) => view! { <TableauCycle c=c/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn TableauCycle(c: TableauCycleDto) -> impl IntoView {
    let minutes = phrase_minutes(&c);
    let groupes = dossiers_par_piste(&c);
    view! {
        <ul class="inc-liste inc-cartes">
            {indicateurs(&c).into_iter().map(|i| view! {
                <li class="inc-carte">
                    <p><strong>{i.valeur.to_string()}</strong>" "{i.libelle}</p>
                    {i.a_traiter.then(|| view! { <Badge libelle="À traiter" ton=TonEtat::Avertissement/> })}
                </li>
            }).collect_view()}
        </ul>
        <p>{minutes}</p>
        <h3>"Dossiers par piste et par étape"</h3>
        {if groupes.is_empty() {
            view! { <p class="texte-attenue">"Aucun dossier ouvert."</p> }.into_any()
        } else {
            view! {
                <table class="inc-tableau">
                    <caption class="ui-sr">"Nombre de dossiers par piste et par étape"</caption>
                    <thead><tr><th scope="col">"Piste"</th><th scope="col">"Étape"</th><th scope="col">"Dossiers"</th></tr></thead>
                    <tbody>
                        {groupes.into_iter().flat_map(|(piste, etapes)| etapes.into_iter().map(move |(etape, n)| view! {
                            <tr><th scope="row">{libelle_piste(&piste)}</th><td>{libelle_etape(&etape)}</td><td>{n.to_string()}</td></tr>
                        })).collect_view()}
                    </tbody>
                </table>
            }.into_any()
        }}
        <h3>"Échéances à venir ou dépassées"</h3>
        {if c.echeances.is_empty() {
            view! { <p class="texte-attenue">"Aucune échéance dans les 60 prochains jours."</p> }.into_any()
        } else {
            view! {
                <ul class="inc-liste">
                    {c.echeances.iter().map(|e| view! {
                        <li>
                            {nom_eleve(&e.prenom, &e.nom)}" : "{libelle_piste(&e.piste)}", "{libelle_etape(&e.etape).to_lowercase()}", échéance le "{date_complete(e.echeance)}" "
                            {e.en_retard.then(|| view! { <Badge libelle="En retard" ton=TonEtat::Mal/> })}
                        </li>
                    }).collect_view()}
                </ul>
            }.into_any()
        }}
        {c.echeances_tronquees.then(|| view! { <Alerte niveau=Niveau::Avertissement titre="La liste est coupée à 200 échéances : les plus lointaines ne sont pas affichées."/> })}
    }
}

#[component]
fn Statistiques() -> impl IntoView {
    let stats =
        LocalResource::new(|| async { session::client().inclusion_pilotage_statistiques().await });
    // Libellés des mesures : le catalogue sert seulement à nommer ; un échec d'accès ne bloque pas les chiffres.
    let catalogue = LocalResource::new(|| async { session::client().catalogue_sante().await });
    view! {
        <section aria-labelledby="inc-p-stats">
            <h2 id="inc-p-stats" class="vs-section-titre">"Statistiques anonymes"</h2>
            <Alerte niveau=Niveau::Info titre="Aucun nom. Une cellule de moins de 5 élèves est masquée et aucun total n'est donné : ce n'est pas un défaut de l'écran."/>
            {move || match stats.get() {
                None => view! { <Squelette lignes=4 libelle="Chargement des statistiques…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| stats.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucune statistique" message="Aucun élève n'est concerné pour l'instant."/> }.into_any(),
                Some(Ok(l)) => {
                    let cat: Vec<(String, String)> = match catalogue.get() {
                        Some(Ok(c)) => c.amenagements.into_iter().map(|e| (e.code, e.libelle)).collect(),
                        _ => Vec::new(),
                    };
                    view! { <Cellules l=l catalogue=cat/> }.into_any()
                }
            }}
        </section>
    }
}

#[component]
fn Cellules(l: Vec<CelluleStatDto>, catalogue: Vec<(String, String)>) -> impl IntoView {
    view! {
        {rubriques_presentes(&l).into_iter().map(|(code, titre)| {
            let lignes = cellules(&l, code);
            view! {
                <table class="inc-tableau">
                    <caption>{titre}</caption>
                    <thead><tr><th scope="col">"Catégorie"</th><th scope="col">"Élèves"</th></tr></thead>
                    <tbody>
                        {lignes.into_iter().map(|c| view! {
                            <tr><th scope="row">{libelle_cle(code, &c.cle, &catalogue)}</th><td>{libelle_nombre(c.nombre)}</td></tr>
                        }).collect_view()}
                    </tbody>
                </table>
            }
        }).collect_view()}
    }
}

#[component]
fn Conformite() -> impl IntoView {
    let eleve = RwSignal::new(None::<(Uuid, String)>);
    view! {
        <section aria-labelledby="inc-p-conf">
            <h2 id="inc-p-conf" class="vs-section-titre">"Conformité d'un élève"</h2>
            <p class="texte-attenue">"Étapes, signatures, lectures et réunions d'un élève, sans aucun contenu. La consultation est enregistrée."</p>
            <RechercheEleve id="inc-p-eleve" libelle="Nom ou prénom de l'élève" action="Voir la conformité de"
                on_choisir=Callback::new(move |(id, nom)| eleve.set(Some((id, nom))))/>
            {move || eleve.get().map(|(id, nom)| view! { <ConformiteEleve eleve=id nom=nom/> })}
        </section>
    }
}

#[component]
fn ConformiteEleve(eleve: Uuid, nom: String) -> impl IntoView {
    let rel = LocalResource::new(move || async move {
        session::client().inclusion_pilotage_conformite(eleve).await
    });
    view! {
        <h3>{format!("Conformité de {nom}")}</h3>
        {move || match rel.get() {
            None => view! { <Squelette lignes=3 libelle="Chargement du relevé…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| rel.refetch())/> }.into_any(),
            Some(Ok(r)) => view! { <Releve r=r/> }.into_any(),
        }}
    }
}

#[component]
fn Releve(r: ConformiteEleveDto) -> impl IntoView {
    let reunions = match r.derniere_reunion {
        Some(d) => format!(
            "{} réunion(s) tenue(s), la dernière le {}.",
            r.reunions_tenues,
            date_complete(d)
        ),
        None => "Aucune réunion tenue.".to_string(),
    };
    view! {
        <p>{reunions}</p>
        <p>{format!("{} accompagnement(s) en cours ; {} signalement(s) ouvert(s).", r.accompagnements_en_cours, r.signalements_ouverts)}</p>
        {if r.dossiers.is_empty() {
            view! { <p class="texte-attenue">"Aucun dossier d'inclusion pour cet élève."</p> }.into_any()
        } else {
            view! {
                <ul class="inc-liste inc-cartes">
                    {r.dossiers.iter().map(|d| view! {
                        <li class="inc-carte">
                            <h4>{libelle_piste(&d.piste)}" "<Badge libelle=libelle_etape(&d.etape) ton=TonEtat::Neutre/></h4>
                            <p>{phrase_version(d)}</p>
                            {d.revision_en_cours.map(|n| view! { <p>{format!("Une révision (version {n}) est en cours.")}</p> })}
                            <p>{format!("Signatures : {}.", phrase_signatures(d))}</p>
                            <p>{format!("Lectures des mesures : {}.", d.lectures)}</p>
                            {d.echeance.map(|e| view! { <p class="texte-attenue">{format!("Échéance le {}.", date_complete(e))}</p> })}
                        </li>
                    }).collect_view()}
                </ul>
            }.into_any()
        }}
    }
}
