//! Inclusion (socle 35) : accueil du module web `/web/inclusion` (tranche W0). La page redemande au serveur les
//! capacités de la personne (`GET /inclusion/mes-acces`) à chaque ouverture : un retrait de droit se voit sans
//! se reconnecter. Les écrans (modèles traduits, paramètres, référents, mes élèves…) arrivent par tranches ;
//! `docs/socles/35_INCLUSION_WEB_CONCEPTION.md`. Aucun lien vers un écran qui n'existe pas encore.

pub mod accompagnes;
pub mod accompagnes_modele;
pub mod application;
pub mod application_modele;
pub mod avis;
pub mod collectifs;
pub mod collectifs_modele;
pub mod convocations;
pub mod convocations_modele;
pub mod dossiers;
pub mod dossiers_modele;
pub mod eleves_amenages;
pub mod eleves_amenages_modele;
pub mod examens;
pub mod examens_modele;
pub mod journal;
pub mod journal_modele;
pub mod liaisons;
pub mod liaisons_modele;
pub mod mes_mesures;
pub mod mes_mesures_modele;
pub mod modele;
pub mod modeles;
pub mod modeles_modele;
pub mod parametres;
pub mod parametres_modele;
pub mod pilotage;
pub mod pilotage_modele;
pub mod ppre;
pub mod ppre_modele;
pub mod referents;
pub mod referents_modele;
pub mod reunions;
pub mod reunions_modele;
pub mod tutorat;
pub mod tutorat_modele;

pub use accompagnes::PageMesAccompagnes;
pub use collectifs::{PageCollectifs, PageMonCollectif};
pub use convocations::PageMesConvocations;
pub use dossiers::{PageBesoins, PageDossiers};
pub use eleves_amenages::PageElevesAmenages;
pub use examens::{PageExamens, PageMesDemandesExamen};
pub use liaisons::{PageLiaisons, PageMesLiaisons};
pub mod signaler;
pub mod versions;
pub mod versions_modele;

pub use application::PageApplication;
pub use avis::PageAvisARendre;
pub use journal::{PageInvites, PageJournal};
pub use mes_mesures::PageMesAmenagements;
pub use modeles::PageModelesTraduits;
pub use parametres::PageParametresInclusion;
pub use pilotage::PagePilotage;
pub use ppre::{PageMonPpre, PagePpre};
pub use referents::PageReferentsInclusion;
pub use reunions::{PageMesBilans, PageReunions};
pub use signaler::PageSignalerBesoin;
pub use tutorat::{PageMesTutores, PageMonTutorat, PageTutorats};
pub use versions::PageASigner;

use ent_web_ui::{EnTetePage, EtatVide, Squelette};
use leptos::prelude::*;
use leptos_meta::Title;

use crate::noyau::acces_inclusion::AccesInclusion;
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;
use modele::{accueil, liens, Accueil};

#[component]
pub fn PageInclusion() -> impl IntoView {
    let acces = LocalResource::new(|| async { session::client().inclusion_mes_acces().await });
    view! {
        <Title text="Inclusion"/>
        <EnTetePage
            surtitre="Accompagnement".to_string()
            titre="Inclusion".to_string()
            sous_titre="Aménagements, accompagnements et dispositifs des élèves.".to_string()
        />
        {move || match acces.get() {
            None => view! { <Squelette lignes=3 libelle="Vérification de vos accès…"/> }.into_any(),
            Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| acces.refetch())/> }.into_any(),
            Some(Ok(dto)) => { let dto2 = dto.clone(); match accueil(&AccesInclusion::new(dto)) {
                Accueil::Aucun => view! {
                    <EtatVide
                        titre="Aucun accès à l'inclusion".to_string()
                        message="Votre profil n'a pas d'accès à l'inclusion. Si vous pensez que c'est une erreur, adressez-vous à la direction.".to_string()
                    />
                }.into_any(),
                Accueil::Capacites(phrases) => {
                    let liens = liens(&AccesInclusion::new(dto2));
                    view! {
                    <section aria-labelledby="inc-acces">
                        <h2 id="inc-acces" class="vs-section-titre">"Votre rôle"</h2>
                        <ul>
                            {phrases.into_iter().map(|p| view! { <li>{p}</li> }).collect_view()}
                        </ul>
                        <nav aria-label="Écrans de l'inclusion">
                            <ul>
                                {liens.into_iter().map(|(libelle, href)| view! { <li><a href=href>{libelle}</a></li> }).collect_view()}
                            </ul>
                        </nav>
                        <p class="texte-attenue">"Les autres écrans de l'inclusion s'ouvrent ici au fur et à mesure."</p>
                    </section>
                }.into_any()},
            }},
        }}
    }
}
