//! Appel du matin et de l'après-midi d'une classe d'école (socle 50, lot E50-1).
//!
//! Les règles (jour travaillé, élèves attendus, clôture complète, portée « ma classe ») sont décidées par le
//! serveur ; l'écran n'ajoute que la saisie. Un refus reste affiché tel quel.

use ent_web_api::{ApiError, AppelEcoleApi, ClasseDetailApi};
use ent_web_ui::{Badge, Bouton, EnTetePage, EtatVide, Selection, Squelette, TonEtat, Variante};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_meta::Title;
use leptos_router::hooks::use_params_map;
use uuid::Uuid;

use super::modele::{
    demi_journee_par_defaut, lignes_a_envoyer, nom_eleve, LIBELLE_RETARD_FORMAT, STATUTS_APPEL,
};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::{aujourdhui, maintenant};

/// Écran « Appel » d'une classe d'école : une ligne par élève attendu, enregistrement, clôture.
#[component]
pub fn PageAppelEcole() -> impl IntoView {
    let params = use_params_map();
    let classe = Memo::new(move |_| {
        params
            .with(|p| p.get("classe"))
            .and_then(|i| i.parse::<Uuid>().ok())
    });
    let demi = RwSignal::new(demi_journee_par_defaut(maintenant()).to_string());
    let chargement = LocalResource::new(move || {
        let (classe, dj) = (classe.get(), demi.get());
        async move {
            let Some(classe) = classe else {
                return Err(ApiError::Introuvable(
                    "identifiant de classe invalide".into(),
                ));
            };
            let jour = aujourdhui();
            let detail = session::client().classe(classe, jour).await?;
            let appel = session::client()
                .ecole_appel_ouvrir(classe, jour, &dj)
                .await?;
            Ok((detail, appel))
        }
    });
    view! {
        <Title text="Appel"/>
        <EnTetePage
            surtitre="Premier degré".to_string()
            titre="Appel".to_string()
            sous_titre="Un appel par classe et par demi-journée.".to_string()
        />
        <Selection
            id="appel-demi-journee"
            libelle="Demi-journée"
            valeur=demi
            options=vec![
                ("matin".to_string(), "Matin".to_string()),
                ("apres_midi".to_string(), "Après-midi".to_string()),
            ]
        />
        {move || match chargement.get() {
            None => view! { <Squelette lignes=6 libelle="Ouverture de l'appel…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| chargement.refetch())/> }.into_any(),
            Some(Ok((detail, appel))) if appel.attendus.is_empty() => {
                let _ = detail;
                view! { <EtatVide titre="Aucun élève attendu" message="Aucun élève n'est affecté à cette classe aujourd'hui."/> }.into_any()
            }
            Some(Ok((detail, appel))) => view! { <FeuilleAppelEcole detail=detail appel=appel/> }.into_any(),
        }}
    }
}

#[component]
fn FeuilleAppelEcole(detail: ClasseDetailApi, appel: AppelEcoleApi) -> impl IntoView {
    let notifications = ent_web_ui::use_notifications();
    let appel_id = appel.id;
    let cloture = RwSignal::new(appel.cloture);
    let en_cours = RwSignal::new(false);
    let annonce = RwSignal::new(String::new());
    // Une ligne par élève attendu : statut et heure d'arrivée (retard), reprise de ce qui est déjà saisi.
    let lignes: Vec<(Uuid, String, RwSignal<String>, RwSignal<String>)> = appel
        .attendus
        .iter()
        .map(|e| {
            let deja = appel.lignes.iter().find(|l| l.eleve_id == *e);
            let statut = deja
                .map(|l| l.statut.clone())
                .unwrap_or_else(|| "present".to_string());
            let heure = deja
                .and_then(|l| l.heure_arrivee)
                .map(|h| h.format("%H:%M").to_string())
                .unwrap_or_default();
            (
                *e,
                nom_eleve(&detail.eleves, e),
                RwSignal::new(statut),
                RwSignal::new(heure),
            )
        })
        .collect();
    let lignes = StoredValue::new(lignes);
    let options_statut: Vec<(String, String)> = STATUTS_APPEL
        .iter()
        .map(|(c, l)| (c.to_string(), l.to_string()))
        .collect();

    let envoyer = move |cloturer: bool| {
        if en_cours.get_untracked() {
            return;
        }
        let entrees: Vec<(Uuid, String, String)> = lignes.with_value(|l| {
            l.iter()
                .map(|(e, _, s, h)| (*e, s.get_untracked(), h.get_untracked()))
                .collect()
        });
        let corps = match lignes_a_envoyer(&entrees) {
            Ok(c) => c,
            Err(m) => {
                annonce.set(m);
                return;
            }
        };
        en_cours.set(true);
        spawn_local(async move {
            let client = session::client();
            let mut res = client.ecole_appel_saisir(appel_id, corps).await;
            if cloturer && res.is_ok() {
                res = client.ecole_appel_cloturer(appel_id).await;
            }
            match res {
                Ok(a) => {
                    cloture.set(a.cloture);
                    let t = if a.cloture {
                        "Appel clôturé."
                    } else {
                        "Appel enregistré."
                    };
                    notifications.succes(t);
                    annonce.set(t.to_string());
                }
                Err(e) => annonce.set(e.message_utilisateur()),
            }
            en_cours.set(false);
        });
    };

    view! {
        <p role="status">
            {move || if cloture.get() {
                view! { <Badge libelle="Appel clôturé" ton=TonEtat::Ok/> }.into_any()
            } else {
                view! { <Badge libelle="Appel en cours" ton=TonEtat::Avertissement/> }.into_any()
            }}
        </p>
        <p class="ui-sr" role="status">{move || annonce.get()}</p>
        <p>{move || annonce.get()}</p>
        <ul class="appel-ecole">
            {lignes
                .get_value()
                .into_iter()
                .map(|(e, nom, statut, heure)| {
                    let id = format!("appel-{e}");
                    view! {
                        <li>
                            <Selection
                                id=id.clone()
                                libelle=nom
                                valeur=statut
                                desactive=cloture
                                options=options_statut.clone()
                            />
                            {move || (statut.get() == "retard").then(|| view! {
                                <label>
                                    {LIBELLE_RETARD_FORMAT}
                                    <input
                                        type="time"
                                        prop:value=move || heure.get()
                                        on:input=move |ev| heure.set(event_target_value(&ev))
                                        disabled=move || cloture.get()
                                    />
                                </label>
                            })}
                        </li>
                    }
                })
                .collect_view()}
        </ul>
        <div class="ui-barre-action">
            <Bouton variante=Variante::Secondaire en_cours=en_cours desactive=cloture on_click=Callback::new(move |_| envoyer(false))>
                "Enregistrer"
            </Bouton>
            <Bouton en_cours=en_cours desactive=cloture on_click=Callback::new(move |_| envoyer(true))>
                "Enregistrer et clôturer"
            </Bouton>
        </div>
    }
}
