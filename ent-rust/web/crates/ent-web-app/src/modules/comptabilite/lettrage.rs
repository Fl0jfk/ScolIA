//! Lettrage (socle 48, lot CG9b) : rapproche les lignes de tiers (factures et règlements) validées. L'écran n'ajoute aucune règle :
//! même tiers, même compte, débits égaux aux crédits et droits `comptabilite.*` sont contrôlés par le serveur.

use ent_types::comptabilite::{LettrerBody, LigneALettrerDto};
use ent_web_ui::{Bouton, ChampTexte, Squelette, Variante};
use leptos::prelude::*;
use uuid::Uuid;

use crate::modules::finances::modele::euros;
use crate::noyau::coquille::use_droits_moteur;
use crate::noyau::ecriture::Ecriture;
use crate::noyau::erreurs::ErreurChargement;
use crate::noyau::session;

/// « 2026-12-03 VT n°12 — Facture : C000123 sur 411000, débit 120,00 € ».
pub fn phrase_ligne_a_lettrer(l: &LigneALettrerDto) -> String {
    let sens = if l.debit_centimes > 0 {
        format!("débit {}", euros(l.debit_centimes))
    } else {
        format!("crédit {}", euros(l.credit_centimes))
    };
    let numero = l.numero.map(|n| format!(" n°{n}")).unwrap_or_default();
    format!(
        "{} {}{} — {} : {} sur {}, {}",
        l.date_ecriture, l.journal_code, numero, l.libelle, l.tiers_numero, l.compte_numero, sens
    )
}

/// Solde de la sélection : débits moins crédits, en centimes (0 = prêt à lettrer).
pub fn solde_selection(lignes: &[LigneALettrerDto], choisies: &[Uuid]) -> i64 {
    lignes
        .iter()
        .filter(|l| choisies.contains(&l.ligne_id))
        .map(|l| l.debit_centimes - l.credit_centimes)
        .sum()
}

#[component]
pub fn Lettrage(ecriture: Ecriture, rev: RwSignal<u32>) -> impl IntoView {
    let moteur = use_droits_moteur();
    let tiers = RwSignal::new(String::new());
    let filtre = RwSignal::new(String::new());
    let choisies = RwSignal::new(Vec::<Uuid>::new());
    let lignes = LocalResource::new(move || {
        let (f, _) = (filtre.get(), rev.get());
        async move { session::client().cg_lignes_a_lettrer(Some(&f)).await }
    });
    view! {
        <section aria-labelledby="cg-lettrage">
            <h2 id="cg-lettrage" class="vs-section-titre">"Lettrage"</h2>
            <p class="texte-attenue">"Lignes de tiers validées, pas encore lettrées. Choisissez des lignes d'un même tiers et d'un même compte dont les débits égalent les crédits."</p>
            <ChampTexte id="cg-lettrage-tiers" libelle="Tiers (numéro, facultatif)" valeur=tiers/>
            <Bouton variante=Variante::Discret on_click=Callback::new(move |_| {
                choisies.set(Vec::new());
                filtre.set(tiers.get_untracked());
            })>"Filtrer"</Bouton>
            {move || match lignes.get() {
                None => view! { <Squelette lignes=3 libelle="Chargement des lignes…"/> }.into_any(),
                Some(Err(e)) => view! { <ErreurChargement erreur=e on_reessayer=Callback::new(move |_| lignes.refetch())/> }.into_any(),
                Some(Ok(l)) if l.is_empty() => view! { <p class="texte-attenue">"Aucune ligne à lettrer."</p> }.into_any(),
                Some(Ok(l)) => {
                    let peut = moteur.get().a("comptabilite.saisir");
                    let pour_solde = l.clone();
                    view! {
                        <ul class="voy-liste voy-liste--simple">
                            {l.into_iter().map(|x| {
                                let id = x.ligne_id;
                                let texte = phrase_ligne_a_lettrer(&x);
                                view! {
                                    <li class="voy-ligne">
                                        {texte}
                                        {peut.then(|| view! {
                                            <Bouton variante=Variante::Discret on_click=Callback::new(move |_| {
                                                choisies.update(|c| {
                                                    if let Some(i) = c.iter().position(|u| *u == id) { c.remove(i); } else { c.push(id); }
                                                })
                                            })>
                                                {move || if choisies.get().contains(&id) { "Retirer de la sélection" } else { "Sélectionner" }}
                                            </Bouton>
                                        })}
                                    </li>
                                }
                            }).collect_view()}
                        </ul>
                        <p class="texte-attenue" aria-live="polite">
                            {move || format!("Sélection : {} ligne(s), écart {}.", choisies.get().len(), euros(solde_selection(&pour_solde, &choisies.get())))}
                        </p>
                    }.into_any()
                }
            }}
            {move || moteur.get().a("comptabilite.saisir").then(|| view! {
                <Bouton en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    let ids = choisies.get_untracked();
                    ecriture.lancer(async move {
                        let r = session::client().cg_lettrer(&LettrerBody { ligne_ids: ids }).await?;
                        choisies.set(Vec::new());
                        rev.update(|n| *n += 1);
                        Ok(format!("Lettrage {} posé ({}).", r.code, euros(r.montant_centimes)))
                    })
                })>"Lettrer la sélection"</Bouton>
                <Bouton variante=Variante::Discret en_cours=ecriture.en_cours on_click=Callback::new(move |_| {
                    ecriture.lancer(async move {
                        let r = session::client().cg_lettrer_auto().await?;
                        choisies.set(Vec::new());
                        rev.update(|n| *n += 1);
                        Ok(format!("{} lettrage(s) posé(s) sur {} ligne(s).", r.lettrages, r.lignes))
                    })
                })>"Lettrage automatique"</Bouton>
            })}
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn l(n: u128, d: i64, c: i64) -> LigneALettrerDto {
        LigneALettrerDto {
            ligne_id: Uuid::from_u128(n),
            date_ecriture: NaiveDate::from_ymd_opt(2026, 12, 3).unwrap(),
            journal_code: "VT".into(),
            numero: Some(12),
            piece_ref: None,
            libelle: "Facture".into(),
            compte_numero: "411000".into(),
            tiers_numero: "C000123".into(),
            debit_centimes: d,
            credit_centimes: c,
        }
    }

    #[test]
    fn phrase_sans_nom_de_tiers() {
        let p = phrase_ligne_a_lettrer(&l(1, 12000, 0));
        assert!(p.contains("C000123") && p.contains("n°12") && p.contains("débit"));
    }

    #[test]
    fn solde_de_la_selection() {
        let (a, b) = (l(1, 12000, 0), l(2, 0, 12000));
        let ids = vec![a.ligne_id, b.ligne_id];
        assert_eq!(solde_selection(&[a.clone(), b], &ids), 0);
        assert_eq!(
            solde_selection(std::slice::from_ref(&a), &[a.ligne_id]),
            12000
        );
    }
}
