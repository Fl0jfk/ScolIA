//! Clôture d'exercice et FEC conservés (socle 48, lots CG13a et CG8b). Pré-clôture (contrôles, résultat provisoire, rien n'est
//! écrit), clôture définitive avec à-nouveaux de l'exercice suivant, export FEC conservé (numéro continu, empreinte figée), relecture
//! à l'identique et annulation motivée. Le serveur décide : droits `comptabilite.lire`, `.parametrer` et `.exporter`, ordre des
//! périodes, contrôles. L'écran ne propose la clôture qu'une fois la pré-clôture lue, et la fait confirmer.

use chrono::{DateTime, Utc};
use ent_types::comptabilite::{EtatAnnuelDto, EtatAnnuelLigneDto, FecExportDto, PreclotureDto};
use ent_web_ui::{Bouton, Case, ChampTexte, Squelette, Variante};
use leptos::prelude::*;
use uuid::Uuid;

use crate::modules::finances::modele::{euros, lien_telechargement};
use crate::noyau::coquille::use_droits_moteur;
use crate::noyau::ecriture::Ecriture;
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;

pub fn phrase_resultat(centimes: i64) -> String {
    match centimes {
        c if c > 0 => format!("Excédent provisoire : {}.", euros(c)),
        c if c < 0 => format!("Déficit provisoire : {}.", euros(-c)),
        _ => "Résultat provisoire nul.".to_string(),
    }
}

pub fn phrase_preparation(p: &PreclotureDto) -> String {
    let rouges = p.controles.iter().filter(|c| !c.ok).count();
    if p.pret {
        format!(
            "Tous les contrôles sont verts. {}",
            phrase_resultat(p.resultat_centimes)
        )
    } else {
        format!(
            "{rouges} contrôle(s) à corriger avant la clôture. {}",
            phrase_resultat(p.resultat_centimes)
        )
    }
}

/// La clôture n'est proposée que si la pré-clôture lue est entièrement verte ET confirmée (le serveur revérifie tout).
pub fn peut_cloturer(p: &Option<PreclotureDto>, confirme: bool) -> bool {
    confirme && p.as_ref().is_some_and(|p| p.pret)
}

pub fn phrase_export(e: &FecExportDto) -> String {
    let heure = |d: DateTime<Utc>| d.format("%d/%m/%Y").to_string();
    format!(
        "Export n° {} · {} · {} · {} écriture(s), {} ligne(s) · {} anomalie(s) de format · empreinte {}…{}{}",
        e.numero,
        e.nom_fichier,
        if e.provisoire { "provisoire" } else { "définitif" },
        e.nb_ecritures,
        e.nb_lignes,
        e.nb_anomalies,
        e.empreinte.chars().take(12).collect::<String>(),
        format_args!(" · produit le {}", heure(e.produit_le)),
        e.annule_le
            .map(|d| format!(" · ANNULÉ le {} ({})", heure(d), e.annule_motif.clone().unwrap_or_default()))
            .unwrap_or_default()
    )
}

/// Libellé de la section d'un poste des comptes annuels.
pub fn titre_etat(etat_type: &str) -> &'static str {
    match etat_type {
        "bilan_actif" => "Bilan : actif",
        "bilan_passif" => "Bilan : passif",
        "resultat" => "Compte de résultat",
        _ => "Autre état",
    }
}

/// Lignes d'une section, dans l'ordre du serveur.
pub fn lignes_de(e: &EtatAnnuelDto, etat_type: &str) -> Vec<EtatAnnuelLigneDto> {
    let mut l: Vec<_> = e
        .lignes
        .iter()
        .filter(|x| x.etat_type == etat_type)
        .cloned()
        .collect();
    l.sort_by_key(|x| x.ordre);
    l
}

pub fn phrase_etat_annuel(e: &EtatAnnuelDto) -> String {
    let nature = if e.etat == "fige" {
        "figé"
    } else {
        "version de travail"
    };
    let equilibre = if e.total_actif_centimes == e.total_passif_centimes {
        "bilan équilibré".to_string()
    } else {
        format!(
            "BILAN DÉSÉQUILIBRÉ : écart de {}",
            euros(e.total_actif_centimes - e.total_passif_centimes)
        )
    };
    format!(
        "Comptes annuels v{} ({nature}) · actif {} · passif {} · {equilibre} · {}",
        e.version,
        euros(e.total_actif_centimes),
        euros(e.total_passif_centimes),
        phrase_resultat(e.resultat_centimes)
    )
}

pub fn peut_figer(e: &Option<EtatAnnuelDto>) -> bool {
    e.as_ref()
        .is_some_and(|e| e.etat == "brouillon" && e.total_actif_centimes == e.total_passif_centimes)
}

#[component]
fn ComptesAnnuels(
    exercice: RwSignal<String>,
    rev: RwSignal<u32>,
    ecriture: Ecriture,
) -> impl IntoView {
    let moteur = use_droits_moteur();
    let etat = LocalResource::new(move || {
        let _ = rev.get();
        let ex = exercice.get();
        async move {
            match Uuid::parse_str(&ex) {
                Ok(id) => session::client().cg_comptes_annuels(id).await,
                Err(_) => Ok(None),
            }
        }
    });
    view! {
        <section aria-labelledby="cg-annuels">
            <h2 id="cg-annuels" class="vs-section-titre">"Comptes annuels"</h2>
            <p class="texte-attenue">"Bilan et compte de résultat de l'exercice, avec la colonne N-1 reprise de l'état figé précédent. Une version de travail se recalcule ; l'état figé (exercice clos) ne change plus."</p>
            {move || moteur.get().a("comptabilite.valider").then(|| view! {
                <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    let Ok(id) = Uuid::parse_str(&exercice.get_untracked()) else { return };
                    ecriture.lancer(async move {
                        let e = session::client().cg_generer_comptes_annuels(id).await?;
                        Ok(format!("Version {} calculée.", e.version))
                    })
                })>"Calculer une version de travail"</Bouton>
            })}
            {move || match etat.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des comptes annuels…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| etat.refetch())/> }.into_any(),
                Some(Ok(None)) => view! { <p class="texte-attenue">"Aucune version calculée pour cet exercice."</p> }.into_any(),
                Some(Ok(Some(e))) => {
                    let id = e.id;
                    let figeable = peut_figer(&Some(e.clone()));
                    view! {
                        <p role="status">{phrase_etat_annuel(&e)}</p>
                        {["bilan_actif", "bilan_passif", "resultat"].into_iter().map(|t| {
                            let l = lignes_de(&e, t);
                            view! {
                                <h3>{titre_etat(t)}</h3>
                                <div class="fin-tableau"><table>
                                    <thead><tr><th scope="col">"Poste"</th><th scope="col">"Exercice"</th><th scope="col">"N-1"</th></tr></thead>
                                    <tbody>
                                        {l.into_iter().map(|x| view! {
                                            <tr>
                                                <th scope="row">{x.libelle}</th>
                                                <td class="fin-nombre">{euros(x.montant_centimes)}</td>
                                                <td class="fin-nombre">{x.montant_n1_centimes.map(euros).unwrap_or_else(|| "—".to_string())}</td>
                                            </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table></div>
                            }
                        }).collect_view()}
                        {move || (figeable && moteur.get().a("comptabilite.parametrer")).then(|| view! {
                            <Bouton variante=Variante::Danger en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                                ecriture.lancer(async move {
                                    session::client().cg_figer_comptes_annuels(id).await?;
                                    Ok("Comptes annuels figés.".to_string())
                                })
                            })>"Figer les comptes annuels"</Bouton>
                        })}
                    }.into_any()
                }
            }}
        </section>
    }
}

#[component]
pub fn Cloture(
    exercice: RwSignal<String>,
    rev: RwSignal<u32>,
    ecriture: Ecriture,
) -> impl IntoView {
    let moteur = use_droits_moteur();
    let preparation = RwSignal::new(None::<PreclotureDto>);
    let confirme = RwSignal::new(false);
    let exports = LocalResource::new(move || {
        let _ = rev.get();
        let ex = exercice.get();
        async move {
            match Uuid::parse_str(&ex) {
                Ok(id) => session::client().cg_fec_exports(id).await,
                Err(_) => Ok(Vec::new()),
            }
        }
    });
    // Changer d'exercice invalide la pré-clôture lue.
    Effect::new(move |_| {
        let _ = exercice.get();
        preparation.set(None);
        confirme.set(false);
    });
    view! {
        <section aria-labelledby="cg-cloture">
            <h2 id="cg-cloture" class="vs-section-titre">"Clôture de l'exercice"</h2>
            <p class="texte-attenue">"La pré-clôture ne modifie rien : elle contrôle l'exercice et donne le résultat provisoire. La clôture définitive passe les à-nouveaux dans l'exercice suivant et ne se défait pas."</p>
            <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                let Ok(id) = Uuid::parse_str(&exercice.get_untracked()) else { return };
                confirme.set(false);
                ecriture.lancer(async move {
                    let p = session::client().cg_preparation_cloture(id).await?;
                    let phrase = phrase_preparation(&p);
                    preparation.set(Some(p));
                    Ok(phrase)
                })
            })>"Préparer la clôture"</Bouton>
            {move || preparation.get().map(|p| view! {
                <p role="status">{phrase_preparation(&p)}</p>
                <ul class="voy-liste voy-liste--simple">
                    {p.controles.iter().map(|c| view! {
                        <li class="voy-ligne">{format!("{} : {}{}", if c.ok { "OK" } else { "À CORRIGER" }, c.libelle, c.detail.as_ref().map(|d| format!(" ({d})")).unwrap_or_default())}</li>
                    }).collect_view()}
                </ul>
            })}
            {move || (moteur.get().a("comptabilite.parametrer") && preparation.get().is_some_and(|p| p.pret)).then(|| view! {
                <Case id="cg-cloture-confirme" libelle="Je confirme la clôture définitive de cet exercice" coche=confirme/>
                <Bouton variante=Variante::Danger desactive=Signal::derive(move || !peut_cloturer(&preparation.get(), confirme.get())) en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    if !peut_cloturer(&preparation.get_untracked(), confirme.get_untracked()) { return; }
                    let Ok(id) = Uuid::parse_str(&exercice.get_untracked()) else { return };
                    confirme.set(false);
                    ecriture.lancer(async move {
                        let r = session::client().cg_cloturer_exercice(id).await?;
                        Ok(format!("Exercice clos : {} ligne(s) d'à-nouveaux. {}", r.nb_lignes, phrase_resultat(r.resultat_centimes)))
                    })
                })>"Clôturer l'exercice"</Bouton>
            })}
        </section>
        <ComptesAnnuels exercice=exercice rev=rev ecriture=ecriture/>
        {move || moteur.get().a("comptabilite.exporter").then(|| view! {
            <section aria-labelledby="cg-fec-conserve">
                <h2 id="cg-fec-conserve" class="vs-section-titre">"FEC conservés"</h2>
                <p class="texte-attenue">"Chaque export est numéroté et figé avec son empreinte : le relire redonne le même fichier. Un export se corrige en l'annulant avec un motif, puis en en produisant un autre."</p>
                <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    let Ok(id) = Uuid::parse_str(&exercice.get_untracked()) else { return };
                    ecriture.lancer(async move {
                        let e = session::client().cg_fec_enregistrer(id).await?;
                        Ok(format!("Export n° {} conservé.", e.numero))
                    })
                })>"Produire et conserver un FEC"</Bouton>
                {move || match exports.get() {
                    None => view! { <Squelette lignes=2 libelle="Chargement des exports…"/> }.into_any(),
                    Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| exports.refetch())/> }.into_any(),
                    Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucun export conservé pour cet exercice."</p> }.into_any(),
                    Some(Ok(l)) => view! {
                        <ul class="voy-liste">
                            {l.into_iter().map(|e| view! { <ExportFec e=e ecriture=ecriture/> }).collect_view()}
                        </ul>
                    }.into_any(),
                }}
            </section>
        })}
    }
}

#[component]
fn ExportFec(e: FecExportDto, ecriture: Ecriture) -> impl IntoView {
    let id = e.id;
    let annule = e.annule_le.is_some();
    let texte = phrase_export(&e);
    let lien = RwSignal::new(None::<(String, String)>);
    let motif = RwSignal::new(String::new());
    let erreur = RwSignal::new(None::<String>);
    view! {
        <li class="voy-ligne">
            <span>{texte}</span>
            {(!annule).then(|| view! {
                <Bouton variante=Variante::Secondaire en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    ecriture.lancer(async move {
                        let t = session::client().cg_fec_telecharger(id).await?;
                        lien.set(Some((lien_telechargement(&t.contenu, "text/plain"), t.export.nom_fichier.clone())));
                        Ok(format!("Export n° {} relu à l'identique.", t.export.numero))
                    })
                })>"Relire le fichier"</Bouton>
            })}
            {move || lien.get().map(|(href, nom)| view! { <a href=href download=nom.clone()>{format!("Enregistrer {nom}")}</a> })}
            {(!annule).then(|| view! {
                <details>
                    <summary>"Annuler cet export"</summary>
                    <ChampTexte id=format!("cg-fec-motif-{id}") libelle="Motif (obligatoire)" valeur=motif/>
                    {move || erreur.get().map(|m| view! { <p class="champ-erreur" role="alert">{m}</p> })}
                    <Bouton variante=Variante::Danger en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                        let m = motif.get_untracked().trim().to_string();
                        if m.chars().count() < 3 {
                            erreur.set(Some("Le motif est obligatoire (3 caractères au moins).".into()));
                            return;
                        }
                        erreur.set(None);
                        ecriture.lancer(async move {
                            session::client().cg_fec_annuler(id, &m).await?;
                            Ok("Export annulé.".to_string())
                        })
                    })>"Annuler l'export"</Bouton>
                </details>
            })}
        </li>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ent_types::comptabilite::ControleClotureDto;

    fn prep(pret: bool, resultat: i64) -> PreclotureDto {
        PreclotureDto {
            exercice_id: Uuid::from_u128(1),
            controles: vec![ControleClotureDto {
                code: "x".into(),
                libelle: "Équilibre".into(),
                ok: pret,
                detail: None,
            }],
            resultat_centimes: resultat,
            pret,
        }
    }

    #[test]
    fn resultat_dit_excedent_ou_deficit() {
        assert!(phrase_resultat(12_345).contains("Excédent"));
        assert!(phrase_resultat(-500).contains("Déficit"));
        assert!(phrase_resultat(0).contains("nul"));
    }

    #[test]
    fn cloture_exige_precloture_verte_et_confirmation() {
        assert!(!peut_cloturer(&None, true));
        assert!(!peut_cloturer(&Some(prep(false, 0)), true));
        assert!(!peut_cloturer(&Some(prep(true, 0)), false));
        assert!(peut_cloturer(&Some(prep(true, 0)), true));
        assert!(phrase_preparation(&prep(false, 0)).contains("à corriger"));
        assert!(phrase_preparation(&prep(true, 100)).contains("verts"));
    }

    fn etat(actif: i64, passif: i64, e: &str) -> EtatAnnuelDto {
        EtatAnnuelDto {
            id: Uuid::from_u128(1),
            exercice_id: Uuid::from_u128(2),
            version: 2,
            etat: e.into(),
            total_actif_centimes: actif,
            total_passif_centimes: passif,
            resultat_centimes: 100,
            lignes: vec![
                EtatAnnuelLigneDto {
                    etat_type: "resultat".into(),
                    code: "b".into(),
                    libelle: "B".into(),
                    ordre: 2,
                    montant_centimes: 1,
                    montant_n1_centimes: None,
                },
                EtatAnnuelLigneDto {
                    etat_type: "resultat".into(),
                    code: "a".into(),
                    libelle: "A".into(),
                    ordre: 1,
                    montant_centimes: 2,
                    montant_n1_centimes: Some(3),
                },
                EtatAnnuelLigneDto {
                    etat_type: "bilan_actif".into(),
                    code: "c".into(),
                    libelle: "C".into(),
                    ordre: 1,
                    montant_centimes: 5,
                    montant_n1_centimes: None,
                },
            ],
        }
    }

    #[test]
    fn comptes_annuels_lignes_triees_et_bilan_desequilibre_dit() {
        let e = etat(100, 100, "brouillon");
        let l = lignes_de(&e, "resultat");
        assert_eq!(
            l.iter().map(|x| x.code.as_str()).collect::<Vec<_>>(),
            vec!["a", "b"]
        );
        assert_eq!(lignes_de(&e, "bilan_actif").len(), 1);
        assert!(phrase_etat_annuel(&e).contains("équilibré"));
        assert!(phrase_etat_annuel(&etat(100, 90, "brouillon")).contains("DÉSÉQUILIBRÉ"));
    }

    #[test]
    fn figer_seulement_un_brouillon_equilibre() {
        assert!(!peut_figer(&None));
        assert!(peut_figer(&Some(etat(5, 5, "brouillon"))));
        assert!(!peut_figer(&Some(etat(5, 4, "brouillon"))));
        assert!(!peut_figer(&Some(etat(5, 5, "fige"))));
    }

    #[test]
    fn export_annule_est_dit() {
        let e = FecExportDto {
            id: Uuid::from_u128(1),
            exercice_id: Uuid::from_u128(2),
            numero: 2,
            nom_fichier: "123FEC20261231.txt".into(),
            provisoire: false,
            nb_ecritures: 3,
            nb_lignes: 6,
            nb_anomalies: 0,
            empreinte: "abcdef0123456789".into(),
            produit_le: DateTime::from_timestamp(0, 0).unwrap(),
            annule_le: DateTime::from_timestamp(86_400, 0),
            annule_motif: Some("doublon".into()),
        };
        let p = phrase_export(&e);
        assert!(p.contains("ANNULÉ") && p.contains("doublon") && p.contains("n° 2"));
    }
}
