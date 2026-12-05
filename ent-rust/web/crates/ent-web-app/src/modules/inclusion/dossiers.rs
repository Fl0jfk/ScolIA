//! Besoins signalés et dossiers d'inclusion (socle 35, W3a) : `/web/inclusion/besoins` et `/web/inclusion/dossiers`,
//! pour la gestion (direction, référents). Les listes sont chargées **une fois** (lecture tracée par élève) ; le détail
//! d'un dossier est chargé à la demande ; chaque geste est confirmé et le serveur revérifie. Aucun identifiant d'élève
//! dans l'adresse. Versions et signatures : tranche suivante.

use ent_types::inclusion::{BesoinDto, DossierDto, OuvrirDossierDto};
use ent_web_ui::{
    AccesRefuse, Alerte, Badge, Bouton, ChampTexte, EnTetePage, EtatVide, Niveau, Selection,
    Squelette, Taille, TonEtat, Variante,
};
use leptos::prelude::*;
use leptos_meta::Title;
use uuid::Uuid;

use super::dossiers_modele::{
    filtrer, gestes, libelle_etape, libelle_motif, libelle_piste, lire_echeance, motifs, nom_eleve,
    phrase, pistes,
};
use super::modeles_modele::resultat_incertain;
use crate::composants_metier::confirmation_detaillee::ConfirmationDetaillee;
use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::ecriture::{Ecriture, RetourEcriture};
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use crate::noyau::temps::{date_complete, date_heure_paris};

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
pub fn PageBesoins() -> impl IntoView {
    porte(
        "Besoins signalés",
        "Les difficultés signalées par les équipes, à traiter.",
        "Les besoins signalés sont réservés à la direction et aux référents de l'inclusion.",
        || view! { <ContenuBesoins/> }.into_any(),
    )
}

#[component]
pub fn PageDossiers() -> impl IntoView {
    porte(
        "Dossiers d'inclusion",
        "PPRE, PAP et demandes MDPH en cours.",
        "Les dossiers d'inclusion sont réservés à la direction et aux référents de l'inclusion.",
        || view! { <ContenuDossiers/> }.into_any(),
    )
}

#[component]
fn ContenuBesoins() -> impl IntoView {
    let liste = LocalResource::new(|| async { session::client().inclusion_besoins().await });
    view! {
        <Alerte niveau=Niveau::Info titre="La consultation de cette file est enregistrée, élève par élève."/>
        {move || match liste.get() {
            None => view! { <Squelette lignes=4 libelle="Chargement des besoins…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun besoin en attente" message="Tous les besoins signalés ont été traités."/> }.into_any(),
            Some(Ok(l)) => view! { <Besoins besoins=l liste=liste/> }.into_any(),
        }}
    }
}

#[component]
fn Besoins(
    besoins: Vec<BesoinDto>,
    liste: LocalResource<Result<Vec<BesoinDto>, ent_web_api::ApiError>>,
) -> impl IntoView {
    let ecriture = Ecriture::nouveau(Callback::new(move |_| liste.refetch()));
    let choix = RwSignal::new(None::<(Uuid, Uuid, String)>);
    let confirmer_sans_suite = RwSignal::new(false);
    let ouvrir = RwSignal::new(None::<(Uuid, Uuid, String)>);
    let sans_suite = Callback::new(move |_| {
        let Some((id, _, _)) = choix.get_untracked() else {
            return;
        };
        ecriture.lancer(async move {
            session::client()
                .inclusion_besoin_sans_suite(id)
                .await
                .map(|()| "Besoin classé sans suite.".to_string())
        });
    });
    view! {
        <RetourEcriture ecriture=ecriture/>
        <p aria-live="polite">{format!("{} besoin(s) à traiter.", besoins.len())}</p>
        <ul class="inc-liste inc-cartes">
            {besoins.into_iter().map(|b| {
                let nom = nom_eleve(&b.prenom, &b.nom);
                let (id, eleve) = (b.id, b.eleve_id);
                let (n1, n2) = (nom.clone(), nom.clone());
                view! {
                    <li class="inc-carte">
                        <h2 class="vs-section-titre">{nom.clone()}</h2>
                        <p class="texte-attenue">{format!("Signalé le {}", date_heure_paris(b.signale_le))}</p>
                        <p class="inc-texte">{b.texte.clone()}</p>
                        <div class="inc-filtres">
                            <Bouton variante=Variante::Primaire taille=Taille::Compacte
                                desactive=Signal::derive(move || ecriture.en_cours.get())
                                libelle_accessible=format!("Ouvrir un dossier pour {n1}")
                                on_click=Callback::new(move |_| ouvrir.set(Some((id, eleve, n1.clone()))))>
                                "Ouvrir un dossier"
                            </Bouton>
                            <Bouton variante=Variante::Secondaire taille=Taille::Compacte
                                desactive=Signal::derive(move || ecriture.en_cours.get())
                                libelle_accessible=format!("Classer sans suite le besoin de {n2}")
                                on_click=Callback::new(move |_| { choix.set(Some((id, eleve, n2.clone()))); confirmer_sans_suite.set(true); })>
                                "Sans suite"
                            </Bouton>
                        </div>
                    </li>
                }
            }).collect_view()}
        </ul>
        {move || ouvrir.get().map(|(besoin, eleve, nom)| view! {
            <FormulaireOuverture eleve=eleve nom=nom besoin=Some(besoin) ecriture=ecriture on_fini=Callback::new(move |_| ouvrir.set(None))/>
        })}
        <ConfirmationDetaillee
            ouvert=confirmer_sans_suite
            id="inc-b-confirmer-sans-suite"
            titre="Classer ce besoin sans suite ?"
            message=Signal::derive(move || choix.get().map(|(_, _, n)| format!("Le besoin signalé pour {n} sortira de la file. Aucun dossier ne sera ouvert.")).unwrap_or_default())
            libelle_confirmer="Classer sans suite"
            on_confirmer=sans_suite
        />
    }
}

#[component]
fn FormulaireOuverture(
    eleve: Uuid,
    nom: String,
    besoin: Option<Uuid>,
    ecriture: Ecriture,
    on_fini: Callback<()>,
) -> impl IntoView {
    let piste = RwSignal::new(String::new());
    let echeance = RwSignal::new(String::new());
    let err_piste = RwSignal::new(None::<String>);
    let err_ech = RwSignal::new(None::<String>);
    let confirmer = RwSignal::new(false);
    let a_envoyer = RwSignal::new(None::<OuvrirDossierDto>);
    let mut options = vec![(String::new(), "Choisir…".to_string())];
    options.extend(pistes());
    let verifier = move |_| {
        err_piste.set(
            piste
                .get_untracked()
                .is_empty()
                .then(|| "Choisissez une piste.".to_string()),
        );
        match lire_echeance(&echeance.get_untracked()) {
            Ok(e) if err_piste.get_untracked().is_none() => {
                err_ech.set(None);
                a_envoyer.set(Some(OuvrirDossierDto {
                    eleve_id: eleve,
                    piste: piste.get_untracked(),
                    echeance: e,
                    besoin_id: besoin,
                }));
                confirmer.set(true);
            }
            Ok(_) => err_ech.set(None),
            Err(m) => err_ech.set(Some(m)),
        }
    };
    let envoyer = Callback::new(move |_| {
        let Some(o) = a_envoyer.get_untracked() else {
            return;
        };
        ecriture.lancer(async move {
            let r = session::client().inclusion_ouvrir_dossier(&o).await;
            match r {
                Ok(d) => Ok(format!("Dossier ouvert : {}.", libelle_piste(&d.piste))),
                Err(e) => {
                    let _ = resultat_incertain(&e);
                    Err(e)
                }
            }
        });
        on_fini.run(());
    });
    let nom_conf = nom.clone();
    view! {
        <section aria-labelledby="inc-d-ouvrir">
            <h2 id="inc-d-ouvrir" class="vs-section-titre">{format!("Ouvrir un dossier pour {nom}")}</h2>
            <Selection id="inc-d-piste" libelle="Piste" valeur=piste options=options requis=true erreur=err_piste/>
            <ChampTexte id="inc-d-echeance" libelle="Échéance (facultative)" valeur=echeance aide="Au format 2027-03-31. Pas de date passée." erreur=err_ech/>
            <div class="inc-filtres">
                <Bouton variante=Variante::Primaire on_click=Callback::new(verifier)>"Ouvrir le dossier"</Bouton>
                <Bouton variante=Variante::Secondaire on_click=Callback::new(move |_| on_fini.run(()))>"Annuler"</Bouton>
            </div>
        </section>
        <ConfirmationDetaillee
            ouvert=confirmer
            id="inc-d-confirmer-ouvrir"
            titre="Ouvrir ce dossier ?"
            message=Signal::derive(move || a_envoyer.get().map(|o| format!("Un dossier « {} » sera ouvert pour {nom_conf}. Il ne peut y en avoir qu'un d'ouvert par piste.", libelle_piste(&o.piste))).unwrap_or_default())
            libelle_confirmer="Ouvrir"
            on_confirmer=envoyer
        />
    }
}

#[component]
fn ContenuDossiers() -> impl IntoView {
    let avec_clos = RwSignal::new(false);
    let liste = LocalResource::new(move || {
        let c = avec_clos.get();
        async move { session::client().inclusion_dossiers(c).await }
    });
    view! {
        <Alerte niveau=Niveau::Info titre="La consultation des dossiers est enregistrée, élève par élève."/>
        <ent_web_ui::Case id="inc-d-clos" libelle="Afficher aussi les dossiers clos" coche=avec_clos/>
        {move || match liste.get() {
            None => view! { <Squelette lignes=4 libelle="Chargement des dossiers…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| liste.refetch())/> }.into_any(),
            Some(Ok(l)) if l.is_empty() => view! { <EtatVide titre="Aucun dossier" message="Aucun dossier d'inclusion n'est ouvert. Ouvrez-en un depuis un besoin signalé."/> }.into_any(),
            Some(Ok(l)) => view! { <Dossiers dossiers=l liste=liste/> }.into_any(),
        }}
    }
}

#[component]
fn Dossiers(
    dossiers: Vec<DossierDto>,
    liste: LocalResource<Result<Vec<DossierDto>, ent_web_api::ApiError>>,
) -> impl IntoView {
    let piste = RwSignal::new(String::new());
    let recherche = RwSignal::new(String::new());
    let mut opts = vec![(String::new(), "Toutes les pistes".to_string())];
    opts.extend(pistes());
    let dossiers = StoredValue::new(dossiers);
    view! {
        <div class="inc-filtres">
            <ChampTexte id="inc-d-recherche" libelle="Chercher un élève" valeur=recherche/>
            <Selection id="inc-d-f-piste" libelle="Piste" valeur=piste options=opts/>
        </div>
        {move || {
            let gardes: Vec<DossierDto> = dossiers.with_value(|l| filtrer(l, &piste.get(), &recherche.get()).into_iter().cloned().collect());
            if gardes.is_empty() {
                view! { <EtatVide titre="Aucun dossier" message="Aucun dossier ne correspond aux filtres."/> }.into_any()
            } else {
                view! { <ul class="inc-liste inc-cartes">{gardes.into_iter().map(|d| view! { <li class="inc-carte"><Dossier dossier=d liste=liste/></li> }).collect_view()}</ul> }.into_any()
            }
        }}
    }
}

#[component]
fn Dossier(
    dossier: DossierDto,
    liste: LocalResource<Result<Vec<DossierDto>, ent_web_api::ApiError>>,
) -> impl IntoView {
    let id = dossier.id;
    let g = gestes(&dossier);
    let nom = nom_eleve(&dossier.prenom, &dossier.nom);
    let detail = RwSignal::new(false);
    let fiche = LocalResource::new(move || {
        let voulu = detail.get();
        async move {
            if voulu {
                Some(session::client().inclusion_dossier(id).await)
            } else {
                None
            }
        }
    });
    let ecriture = Ecriture::nouveau(Callback::new(move |_| {
        liste.refetch();
        if detail.get_untracked() {
            fiche.refetch();
        }
    }));
    let confirmer_redaction = RwSignal::new(false);
    let confirmer_avis = RwSignal::new(false);
    let confirmer_cloture = RwSignal::new(false);
    let motif = RwSignal::new(String::new());
    let err_motif = RwSignal::new(None::<String>);
    let mut opts = vec![(String::new(), "Choisir…".to_string())];
    opts.extend(motifs());
    let ton = if dossier.etape == "clos" {
        TonEtat::Neutre
    } else {
        TonEtat::Ok
    };
    let redaction = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_dossier_redaction(id)
                .await
                .map(|_| "Dossier passé en rédaction.".to_string())
        })
    });
    let avis = Callback::new(move |_| {
        ecriture.lancer(async move {
            session::client()
                .inclusion_demander_avis(id)
                .await
                .map(|_| "Avis du médecin demandé.".to_string())
        })
    });
    let clore = Callback::new(move |_| {
        let m = motif.get_untracked();
        ecriture.lancer(async move {
            session::client()
                .inclusion_clore_dossier(id, &m)
                .await
                .map(|_| "Dossier clos.".to_string())
        });
    });
    let (n1, n2, n3, n4) = (nom.clone(), nom.clone(), nom.clone(), nom.clone());
    view! {
        <RetourEcriture ecriture=ecriture/>
        <h2 class="vs-section-titre"><span class="ui-sr">{phrase(&dossier)}</span><span aria-hidden="true">{nom}</span></h2>
        <p aria-hidden="true">{libelle_piste(&dossier.piste)}" "<Badge libelle=libelle_etape(&dossier.etape) ton=ton/></p>
        {dossier.echeance.map(|e| view! { <p class="texte-attenue">{format!("Échéance : {}", date_complete(e))}</p> })}
        {dossier.motif_fin.as_deref().map(|m| view! { <p class="texte-attenue">{format!("Clos : {}", libelle_motif(m))}</p> })}
        {g.clore.then(|| view! { <Selection id=format!("inc-d-motif-{id}") libelle="Motif de clôture (pour clore)" valeur=motif options=opts.clone() erreur=err_motif/> })}
        <div class="inc-filtres">
            <Bouton variante=Variante::Secondaire taille=Taille::Compacte libelle_accessible=format!("Voir le détail du dossier de {n1}") on_click=Callback::new(move |_| detail.set(true))>"Voir le détail"</Bouton>
            {g.redaction.then(|| view! { <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get()) libelle_accessible=format!("Passer le dossier de {n2} en rédaction") on_click=Callback::new(move |_| confirmer_redaction.set(true))>"Passer en rédaction"</Bouton> })}
            {g.demander_avis.then(|| view! { <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get()) libelle_accessible=format!("Demander l'avis du médecin pour {n3}") on_click=Callback::new(move |_| confirmer_avis.set(true))>"Demander l'avis du médecin"</Bouton> })}
            {g.clore.then(|| view! { <Bouton variante=Variante::Secondaire taille=Taille::Compacte desactive=Signal::derive(move || ecriture.en_cours.get()) libelle_accessible=format!("Clore le dossier de {n4}") on_click=Callback::new(move |_| { if motif.get_untracked().is_empty() { err_motif.set(Some("Choisissez un motif.".into())); } else { err_motif.set(None); confirmer_cloture.set(true); } })>"Clore"</Bouton> })}
        </div>
        {move || detail.get().then(|| match fiche.get().flatten() {
            None => view! { <Squelette lignes=2 libelle="Chargement du dossier…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| fiche.refetch())/> }.into_any(),
            Some(Ok(d)) => view! {
                <h3>"Étapes"</h3>
                <ul>{d.etapes.iter().map(|e| view! { <li>{format!("{} — {}", libelle_etape(&e.etape), date_heure_paris(e.le))}</li> }).collect_view()}</ul>
                {(!d.avis.is_empty()).then(|| view! {
                    <h3>"Avis du médecin"</h3>
                    <ul>{d.avis.iter().map(|a| view! { <li>{match (&a.sens, a.rendu_le) {
                        (Some(s), Some(le)) => format!("Avis {s} rendu le {}", date_heure_paris(le)),
                        _ => format!("Demandé le {}, en attente", date_heure_paris(a.demande_le)),
                    }}</li> }).collect_view()}</ul>
                })}
                {(!d.versions.is_empty()).then(|| view! {
                    <h3>"Versions"</h3>
                    <ul>{d.versions.iter().map(|v| view! { <li>{format!("Version {}, créée le {}{}", v.numero, date_heure_paris(v.cree_le),
                        v.en_vigueur_du.map(|d| format!(", en vigueur depuis le {}", date_complete(d))).unwrap_or_default())}</li> }).collect_view()}</ul>
                })}
            }.into_any(),
        })}
        <ConfirmationDetaillee ouvert=confirmer_redaction id=format!("inc-d-red-{id}") titre="Passer en rédaction ?"
            message=Signal::derive(|| "La préparation est terminée : la première version pourra être rédigée.".to_string())
            libelle_confirmer="Passer en rédaction" on_confirmer=redaction/>
        <ConfirmationDetaillee ouvert=confirmer_avis id=format!("inc-d-avis-{id}") titre="Demander l'avis du médecin ?"
            message=Signal::derive(|| "Le médecin verra le nom de l'élève et la date de la demande, rien d'autre.".to_string())
            libelle_confirmer="Demander l'avis" on_confirmer=avis/>
        <ConfirmationDetaillee ouvert=confirmer_cloture id=format!("inc-d-clore-{id}") titre="Clore ce dossier ?"
            message=Signal::derive(move || format!("Motif : {}. Les mesures cesseront à la date de clôture et les versions non signées seront abandonnées.", libelle_motif(&motif.get())))
            libelle_confirmer="Clore le dossier" danger=true
            on_confirmer=clore/>
    }
}
