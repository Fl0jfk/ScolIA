//! « Mes convocations » (socle 35, W2c) : `/web/inclusion/mes-convocations`. Les réunions (équipe éducative, ESS,
//! suivi, bilan) auxquelles la personne est convoquée : famille, élève ou personnel. Liste chargée **une fois** (la
//! lecture est tracée par élève, au plus une ligne par heure) ; la famille et l'élève peuvent demander le texte
//! générique de la convocation dans une langue (`?langue=`), rechargement à leur demande seulement. Textes échappés,
//! `lang` et `dir` posés ; aucun identifiant d'élève dans l'adresse ; aucune traduction automatique.

use ent_types::inclusion::MaConvocationDto;
use ent_web_ui::{
    AccesRefuse, Alerte, Bouton, ChampTexte, EnTetePage, EtatVide, Niveau, Squelette, Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;

use super::convocations_modele::{
    heure, langue_demandee, libelle_decision, libelle_nature, libelle_qualite, libelle_statut,
    ordonner, phrase,
};
use super::modeles_modele::sens_texte;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::{date_complete, date_heure_paris};

#[component]
pub fn PageMesConvocations() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="Mes convocations"/>
        <EnTetePage
            surtitre="Inclusion".to_string()
            titre="Mes convocations".to_string()
            sous_titre="Les réunions de suivi auxquelles vous êtes convoqué.".to_string()
        />
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => {
                let a = AccesInclusion::new(dto);
                if a.famille() || a.eleve() || a.accompagnant() || a.lecture_mesures() || a.gere() {
                    view! { <Contenu traduction=a.famille() || a.eleve()/> }.into_any()
                } else {
                    view! { <AccesRefuse message="Cette liste est réservée aux personnes convoquées à une réunion de suivi."/> }.into_any()
                }
            }
        }}
    }
}

#[component]
fn Contenu(traduction: bool) -> impl IntoView {
    let saisie = RwSignal::new(String::new());
    let langue = RwSignal::new(None::<String>);
    let err_langue = RwSignal::new(None::<String>);
    // La langue est lue avant le `async` : c'est ce qui relance le chargement quand la personne la change.
    let liste = LocalResource::new(move || {
        let l = langue.get();
        async move {
            session::client()
                .inclusion_mes_convocations(l.as_deref())
                .await
        }
    });
    let appliquer = Callback::new(move |_| match langue_demandee(&saisie.get_untracked()) {
        Ok(l) => {
            err_langue.set(None);
            langue.set(l);
        }
        Err(e) => err_langue.set(Some(e)),
    });
    view! {
        <Alerte niveau=Niveau::Info titre="La consultation de ces convocations est enregistrée."/>
        {traduction.then(|| view! {
            <section aria-labelledby="inc-c-langue">
                <h2 id="inc-c-langue" class="vs-section-titre">"Lire la convocation dans une autre langue"</h2>
                <p class="texte-attenue">"Si l'établissement a validé un texte dans cette langue, il s'affiche sous la convocation. Seul le texte français fait foi."</p>
                <ChampTexte
                    id="inc-c-langue-code"
                    libelle="Langue (code de 2 ou 3 lettres)"
                    valeur=saisie
                    aide="Par exemple ar, uk, ro. En minuscules."
                    erreur=err_langue
                />
                <Bouton variante=Variante::Secondaire on_click=appliquer>"Afficher dans cette langue"</Bouton>
            </section>
        })}
        {move || match liste.get() {
            None => view! { <Squelette lignes=4 libelle="Chargement des convocations…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! {
                <EtatVide titre="Aucune convocation" message="Vous n'êtes convoqué à aucune réunion de suivi."/>
            }.into_any(),
            Some(Ok(l)) => view! { <Liste convocations=l/> }.into_any(),
        }}
    }
}

#[component]
fn Liste(convocations: Vec<MaConvocationDto>) -> impl IntoView {
    let ordonnees: Vec<MaConvocationDto> = ordonner(&convocations).into_iter().cloned().collect();
    view! {
        <ul class="inc-liste inc-cartes">
            {ordonnees.into_iter().map(|c| {
                let phrase_sr = phrase(&c);
                let h = heure(&c).map(|h| format!(" à {h}"));
                let decisions: Vec<String> = c.releve.iter().flatten().map(libelle_decision).collect();
                view! {
                    <li class="inc-carte">
                        <h2 class="vs-section-titre"><span class="ui-sr">{phrase_sr}</span>
                            <span aria-hidden="true">{libelle_nature(&c.nature)}</span></h2>
                        <p aria-hidden="true">
                            <strong>{format!("{} {}", c.prenom.trim(), c.nom.trim())}</strong>
                            " — "{date_complete(c.jour)}{h}{c.lieu.clone().map(|l| format!(", {l}"))}
                        </p>
                        <p class="texte-attenue">{libelle_statut(&c.statut)}" · "{libelle_qualite(&c.qualite)}</p>
                        {(!decisions.is_empty()).then(|| view! {
                            <h3>"Décisions"</h3>
                            <ul>{decisions.into_iter().map(|d| view! { <li>{d}</li> }).collect_view()}</ul>
                        })}
                        {c.modele_traduit.clone().map(|m| {
                            let sens = sens_texte(&m.langue);
                            view! {
                                <h3>{format!("Texte de la convocation en « {} »", m.langue)}</h3>
                                <div class="inc-texte" lang=m.langue.clone() dir=sens>{m.texte.clone()}</div>
                                <p class="texte-attenue">{format!("Version {}, validée le {}.", m.version, date_heure_paris(m.valide_le))}</p>
                            }
                        })}
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}
