//! Socle 49 (paie), lot RH2a : contrats, avenants, rémunération de référence (feature `labo`).
//!
//! | Règle | Test |
//! |---|---|
//! | RR-11 CDD : motif, terme, remplaçant ; CDI sans fin ; formes ; droit fin | `contrat_regles_cdd_et_formes` |
//! | contrat signé immuable, un seul contrat vivant, annulation d'un préparé seulement | `signature_immuabilite_chevauchement` |
//! | avenant sur contrat signé, quotité effective à la date, après signature seulement | `avenant_et_quotite_effective` |
//! | rémunération : contrat signé, centimes, périodes sans chevauchement, lecture journalisée et restreinte | `remuneration_restreinte_et_periodes` |
//! | §22.2 « mon contrat » sans identifiant ; le dossier tire son type du contrat | `mon_contrat_et_type_du_dossier` |

use super::*;
use crate::tests_agenda_ag0::labo;
use crate::tests_paie_rh1::*;
use chrono::NaiveDate;
use ent_types::paie_rh::*;
use uuid::Uuid;

fn jour(m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, d).unwrap()
}

pub(crate) fn cdi(du: NaiveDate) -> PreparerContratBody {
    PreparerContratBody {
        type_contrat: "cdi".into(),
        motif_cdd: None,
        remplace_salarie_id: None,
        du,
        au: None,
        terme_imprecis: false,
        quotite_bps: 10_000,
        duree_hebdo_minutes: Some(2_100),
        anciennete_du: None,
        essai_fin: None,
        document_id: None,
    }
}

fn cdd(motif: &str, du: NaiveDate, au: Option<NaiveDate>) -> PreparerContratBody {
    PreparerContratBody {
        type_contrat: "cdd".into(),
        motif_cdd: Some(motif.into()),
        au,
        ..cdi(du)
    }
}

/// Droits de contrat : le secrétariat prépare, la comptabilité signe et gère les rémunérations (rôles de test).
pub(crate) async fn droits_contrat(ent: &PgEnt, cast: &crate::seed::LaboCast) {
    donner(
        ent,
        cast.etablissement_id,
        cast.administratif.user_id,
        &["rh.contrat.preparer"],
    )
    .await;
    donner(
        ent,
        cast.etablissement_id,
        cast.compta.user_id,
        &[
            "rh.contrat.signer",
            "paie.remunerations.gerer",
            "paie.lire_remunerations",
        ],
    )
    .await;
}

pub(crate) fn signature() -> SignerBody {
    SignerBody {
        signe_salarie_le: jour(8, 28),
        signe_employeur_le: jour(8, 29),
    }
}

#[tokio::test]
async fn contrat_regles_cdd_et_formes() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let c = cadre(&ent, &cast).await;
    droits_contrat(&ent, &cast).await;
    let agent = agent_de(&ent, c.etab, cast.prof.user_id).await;
    let s = salarie(&ent, &c, agent).await;
    let essai = |b: PreparerContratBody| {
        let ent = &ent;
        let c = &c;
        async move {
            ent.rh_preparer_contrat_a(c.etab, c.gest, SEC, s.id, &b, t(7, 9))
                .await
        }
    };
    invalide(essai(cdd("remplacement", jour(9, 1), None)).await); // sans terme (précis) ni imprécis, sans remplaçant
    invalide(
        essai(PreparerContratBody {
            motif_cdd: None,
            ..cdd("usage", jour(9, 1), Some(jour(12, 1)))
        })
        .await,
    );
    invalide(essai(cdd("accroissement_temporaire", jour(9, 1), None)).await);
    invalide(
        essai(PreparerContratBody {
            terme_imprecis: true,
            ..cdd("accroissement_temporaire", jour(9, 1), None)
        })
        .await,
    );
    invalide(essai(cdd("remplacement", jour(9, 1), Some(jour(12, 1)))).await); // remplaçant manquant
    invalide(essai(cdd("usage", jour(9, 1), Some(jour(8, 1)))).await); // fin avant début
    invalide(
        essai(PreparerContratBody {
            au: Some(jour(12, 1)),
            ..cdi(jour(9, 1))
        })
        .await,
    );
    invalide(
        essai(PreparerContratBody {
            motif_cdd: Some("usage".into()),
            ..cdi(jour(9, 1))
        })
        .await,
    );
    invalide(
        essai(PreparerContratBody {
            quotite_bps: 0,
            ..cdi(jour(9, 1))
        })
        .await,
    );
    invalide(
        essai(PreparerContratBody {
            type_contrat: "stage".into(),
            ..cdi(jour(9, 1))
        })
        .await,
    );
    invalide(
        essai(PreparerContratBody {
            essai_fin: Some(jour(8, 1)),
            ..cdi(jour(9, 1))
        })
        .await,
    );
    // Le remplacé doit être un autre salarié.
    invalide(
        essai(PreparerContratBody {
            remplace_salarie_id: Some(s.id),
            ..cdd("remplacement", jour(9, 1), Some(jour(12, 1)))
        })
        .await,
    );
    interdit(
        ent.rh_preparer_contrat_a(
            c.etab,
            cast.prof.user_id,
            "prof",
            s.id,
            &cdi(jour(9, 1)),
            t(7, 9),
        )
        .await,
    );
    // Un CDD de remplacement à terme imprécis, avec un autre salarié remplacé : valide.
    let autre = salarie(&ent, &c, agent_de(&ent, c.etab, cast.compta.user_id).await).await;
    let ok = essai(PreparerContratBody {
        remplace_salarie_id: Some(autre.id),
        terme_imprecis: true,
        ..cdd("remplacement", jour(9, 1), None)
    })
    .await
    .unwrap();
    assert_eq!(ok.etat, "prepare");
    assert_eq!(ok.anciennete_du, jour(9, 1));
}

#[tokio::test]
async fn signature_immuabilite_chevauchement() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let c = cadre(&ent, &cast).await;
    droits_contrat(&ent, &cast).await;
    let agent = agent_de(&ent, c.etab, cast.prof.user_id).await;
    let s = salarie(&ent, &c, agent).await;
    let k = ent
        .rh_preparer_contrat_a(c.etab, c.gest, SEC, s.id, &cdi(jour(9, 1)), t(7, 9))
        .await
        .unwrap();
    // Un second contrat vivant sur la même période : refusé.
    en_conflit(
        ent.rh_preparer_contrat_a(
            c.etab,
            c.gest,
            SEC,
            s.id,
            &cdd("usage", jour(10, 1), Some(jour(11, 1))),
            t(7, 9),
        )
        .await,
    );
    // Le secrétariat ne signe pas (droit distinct) ; la comptabilité (droit de test) signe.
    interdit(
        ent.rh_signer_contrat_a(c.etab, c.gest, SEC, k.id, &signature(), t(7, 10))
            .await,
    );
    let signe = ent
        .rh_signer_contrat_a(c.etab, c.valid, COMPTA, k.id, &signature(), t(7, 10))
        .await
        .unwrap();
    assert_eq!(signe.etat, "signe");
    en_conflit(
        ent.rh_signer_contrat_a(c.etab, c.valid, COMPTA, k.id, &signature(), t(7, 11))
            .await,
    );
    // Immuable : la base refuse de changer le contenu d'un contrat signé.
    let r = sqlx::query(
        "UPDATE ent_rh_contrat SET quotite_bps = 5000 WHERE etablissement_id = $1 AND id = $2",
    )
    .bind(c.etab)
    .bind(k.id)
    .execute(ent.pool_verif())
    .await;
    assert!(r.is_err(), "contrat signé modifié");
    // Un signé ne s'annule pas ici.
    en_conflit(
        ent.rh_annuler_contrat_a(c.etab, c.gest, SEC, k.id, t(7, 12))
            .await,
    );
    // Un préparé s'annule ; la période se libère.
    let s2 = salarie(&ent, &c, agent_de(&ent, c.etab, cast.compta.user_id).await).await;
    let p = ent
        .rh_preparer_contrat_a(c.etab, c.gest, SEC, s2.id, &cdi(jour(9, 1)), t(7, 9))
        .await
        .unwrap();
    ent.rh_annuler_contrat_a(c.etab, c.gest, SEC, p.id, t(7, 12))
        .await
        .unwrap();
    ent.rh_preparer_contrat_a(c.etab, c.gest, SEC, s2.id, &cdi(jour(9, 1)), t(7, 13))
        .await
        .unwrap();
}

#[tokio::test]
async fn avenant_et_quotite_effective() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let c = cadre(&ent, &cast).await;
    droits_contrat(&ent, &cast).await;
    let agent = agent_de(&ent, c.etab, cast.prof.user_id).await;
    let s = salarie(&ent, &c, agent).await;
    let k = ent
        .rh_preparer_contrat_a(c.etab, c.gest, SEC, s.id, &cdi(jour(9, 1)), t(7, 9))
        .await
        .unwrap();
    let av = PreparerAvenantBody {
        effet_le: jour(11, 1),
        objet: "quotite".into(),
        nouvelle_quotite_bps: Some(8_000),
        nouveau_terme: None,
        document_id: None,
    };
    // Pas d'avenant sur un contrat non signé.
    invalide(
        ent.rh_preparer_avenant_a(c.etab, c.gest, SEC, k.id, &av, t(7, 10))
            .await,
    );
    ent.rh_signer_contrat_a(c.etab, c.valid, COMPTA, k.id, &signature(), t(7, 10))
        .await
        .unwrap();
    invalide(
        ent.rh_preparer_avenant_a(
            c.etab,
            c.gest,
            SEC,
            k.id,
            &PreparerAvenantBody {
                nouvelle_quotite_bps: None,
                ..av.clone()
            },
            t(7, 11),
        )
        .await,
    );
    invalide(
        ent.rh_preparer_avenant_a(
            c.etab,
            c.gest,
            SEC,
            k.id,
            &PreparerAvenantBody {
                effet_le: jour(8, 1),
                ..av.clone()
            },
            t(7, 11),
        )
        .await,
    );
    invalide(
        ent.rh_preparer_avenant_a(
            c.etab,
            c.gest,
            SEC,
            k.id,
            &PreparerAvenantBody {
                objet: "poste".into(),
                ..av.clone()
            },
            t(7, 11),
        )
        .await,
    );
    let a = ent
        .rh_preparer_avenant_a(c.etab, c.gest, SEC, k.id, &av, t(7, 11))
        .await
        .unwrap();
    // Non signé : sans effet.
    let l = ent
        .rh_contrats_a(c.etab, c.gest, SEC, s.id, jour(12, 1))
        .await
        .unwrap();
    assert_eq!(l[0].quotite_effective_bps, 10_000);
    assert_eq!(l[0].avenants.len(), 1);
    interdit(
        ent.rh_signer_avenant_a(c.etab, c.gest, SEC, a.id, jour(10, 20), t(7, 12))
            .await,
    );
    ent.rh_signer_avenant_a(c.etab, c.valid, COMPTA, a.id, jour(10, 20), t(7, 12))
        .await
        .unwrap();
    en_conflit(
        ent.rh_signer_avenant_a(c.etab, c.valid, COMPTA, a.id, jour(10, 21), t(7, 13))
            .await,
    );
    // Signé : effectif à sa date seulement.
    let avant = ent
        .rh_contrats_a(c.etab, c.gest, SEC, s.id, jour(10, 31))
        .await
        .unwrap();
    let apres = ent
        .rh_contrats_a(c.etab, c.gest, SEC, s.id, jour(11, 1))
        .await
        .unwrap();
    assert_eq!(avant[0].quotite_effective_bps, 10_000);
    assert_eq!(apres[0].quotite_effective_bps, 8_000);
    assert_eq!(
        apres[0].quotite_bps, 10_000,
        "le contrat signé n'a pas changé"
    );
}

#[tokio::test]
async fn remuneration_restreinte_et_periodes() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let c = cadre(&ent, &cast).await;
    droits_contrat(&ent, &cast).await;
    let agent = agent_de(&ent, c.etab, cast.prof.user_id).await;
    let s = salarie(&ent, &c, agent).await;
    let k = ent
        .rh_preparer_contrat_a(c.etab, c.gest, SEC, s.id, &cdi(jour(9, 1)), t(7, 9))
        .await
        .unwrap();
    let fix = |du: NaiveDate, m: i64| FixerRemunerationBody {
        du,
        salaire_base_mensuel_centimes: m,
        taux_horaire_centimes: None,
    };
    // Contrat non signé : refus ; droit absent au secrétariat.
    invalide(
        ent.rh_fixer_remuneration_a(
            c.etab,
            c.valid,
            COMPTA,
            k.id,
            &fix(jour(9, 1), 200_000),
            t(7, 10),
        )
        .await,
    );
    ent.rh_signer_contrat_a(c.etab, c.valid, COMPTA, k.id, &signature(), t(7, 10))
        .await
        .unwrap();
    interdit(
        ent.rh_fixer_remuneration_a(
            c.etab,
            c.gest,
            SEC,
            k.id,
            &fix(jour(9, 1), 200_000),
            t(7, 11),
        )
        .await,
    );
    invalide(
        ent.rh_fixer_remuneration_a(c.etab, c.valid, COMPTA, k.id, &fix(jour(9, 1), 0), t(7, 11))
            .await,
    );
    invalide(
        ent.rh_fixer_remuneration_a(
            c.etab,
            c.valid,
            COMPTA,
            k.id,
            &fix(jour(8, 1), 200_000),
            t(7, 11),
        )
        .await,
    );
    ent.rh_fixer_remuneration_a(
        c.etab,
        c.valid,
        COMPTA,
        k.id,
        &fix(jour(9, 1), 200_000),
        t(7, 11),
    )
    .await
    .unwrap();
    ent.rh_fixer_remuneration_a(
        c.etab,
        c.valid,
        COMPTA,
        k.id,
        &fix(jour(11, 1), 210_000),
        t(7, 12),
    )
    .await
    .unwrap();
    // Antérieure à une période existante : la base refuse le chevauchement.
    en_conflit(
        ent.rh_fixer_remuneration_a(
            c.etab,
            c.valid,
            COMPTA,
            k.id,
            &fix(jour(10, 1), 205_000),
            t(7, 13),
        )
        .await,
    );
    interdit(
        ent.rh_remunerations_a(c.etab, c.gest, SEC, k.id, t(7, 14))
            .await,
    );
    let l = ent
        .rh_remunerations_a(c.etab, c.valid, COMPTA, k.id, t(7, 14))
        .await
        .unwrap();
    assert_eq!(l.len(), 2);
    assert_eq!(
        l[0].au,
        Some(jour(10, 31)),
        "la période ouverte est close la veille"
    );
    assert_eq!(l[1].au, None);
    let lus: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ent_rh_journal WHERE etablissement_id = $1 AND salarie_id = $2 AND action = 'remuneration_lue'",
    )
    .bind(c.etab)
    .bind(s.id)
    .fetch_one(ent.pool_verif())
    .await
    .unwrap();
    assert_eq!(lus, 1);
}

#[tokio::test]
async fn mon_contrat_et_type_du_dossier() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let c = cadre(&ent, &cast).await;
    droits_contrat(&ent, &cast).await;
    let agent = agent_de(&ent, c.etab, cast.prof.user_id).await;
    let s = salarie(&ent, &c, agent).await;
    // Sans contrat : pas de dossier évaluable, donc pas de « complet » possible.
    invalide(
        ent.rh_dossier_a(c.etab, c.gest, SEC, s.id, t(7, 9), jour(12, 7))
            .await,
    );
    assert!(ent
        .rh_mon_dossier_a(c.etab, cast.prof.user_id, jour(12, 7))
        .await
        .is_err());
    let k = ent
        .rh_preparer_contrat_a(
            c.etab,
            c.gest,
            SEC,
            s.id,
            &cdd("usage", jour(9, 1), Some(jour(12, 31))),
            t(7, 9),
        )
        .await
        .unwrap();
    // Préparé : invisible pour le salarié ; le dossier prend le type du contrat (cdd, sans pièce attendue : complet).
    assert!(ent
        .rh_mes_contrats_a(c.etab, cast.prof.user_id, jour(12, 7))
        .await
        .is_err());
    let d = ent
        .rh_dossier_a(c.etab, c.gest, SEC, s.id, t(7, 9), jour(12, 7))
        .await
        .unwrap();
    assert_eq!(d.type_contrat, "cdd");
    ent.rh_signer_contrat_a(c.etab, c.valid, COMPTA, k.id, &signature(), t(7, 10))
        .await
        .unwrap();
    let m = ent
        .rh_mes_contrats_a(c.etab, cast.prof.user_id, jour(12, 7))
        .await
        .unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].id, k.id);
    // Un compte sans dossier de salarié, ou un autre établissement : rien.
    assert!(ent
        .rh_mes_contrats_a(c.etab, cast.compta.user_id, jour(12, 7))
        .await
        .is_err());
    assert!(ent
        .rh_mes_contrats_a(Uuid::new_v4(), cast.prof.user_id, jour(12, 7))
        .await
        .is_err());
}
