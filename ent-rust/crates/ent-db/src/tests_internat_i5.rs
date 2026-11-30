//! Socle 41 (internat), palier I5 « Sécurité de nuit » : règles testées contre la base locale de test (feature `labo`) ;
//! sans `ENT_DATABASE_URL`, elles sont ignorées en local (échec explicite en CI).
//!
//! **Aucun test ne dépend de l'heure réelle** (règle 33) : chaque commande reçoit son instant ; la nuit est celle du
//! samedi 28 mars 2026 (changement d'heure, banc d'I2). Chaque test crée son propre établissement.
//!
//! | Règle / cas | Test(s) |
//! |---|---|
//! | INT-196, R-IT27 (présents en un geste, couverts, journal, compteurs) | `presents_*` |
//! | R-IT30 (portée restreinte), droits | `presents_portee_restreinte`, `presents_sans_droit_*` |
//! | INT-199 (port PPMS, identifiants seuls) | `ppms_*` |
//! | INT-122, R-IT42, R-IT6 (liste imprimée, « à détruire le », aucun motif santé) | `pdf_prevus_*` |
//! | INT-197, R-IT28 (exercice, rassemblement, correction en ajout seul, refus) | `exercice_*` |
//! | Export du registre (formules neutralisées) | `exercice_csv_*` |
//! | INT-198 (obligations, rappel une seule fois) | `exercices_a_faire_et_rappels_uniques` |
//! | INT-127, INT-215 (fiche de nuit, santé non gérée, interdits sans motif) | `fiche_nuit_*` |
//! | Gardes SQL (ajout seul, TRUNCATE) | `gardes_sql_exercices` |
//! | Contre-revue : E1 (troncature dite), M1 (deux bâtiments, écart signé), M2 (protégé masqué sur le papier), M3 (interdiction du lendemain), M7 (sans chambre) | `c1_*`, `c2_*`, `c3_*`, `c4_*`, `c7_*` |
//! | Contre-revue : E2 (présent puis parti, retiré revenu) | `e2_*` |

use super::tests_internat_i2::{
    alea, banc, classes_des_deux_zones, eleve_fixe, est_interdit, heberger, nuit_dst, refus_de,
    soir, utc, Banc, CPE, DIR,
};
use super::tests_internat_i4::{personnel_avec, personnel_portee, PROF};
use super::*;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use domain_eleve::DomainError;
use ent_auth::{Action, Portee};
use ent_types::internat::{ChambreSaisieDto, ZoneSaisieDto};
use ent_types::internat_nuit::{NuitExceptionnelleSaisieDto, RetraitSaisieDto};
use ent_types::internat_securite::*;
use uuid::Uuid;

/// Ouvre un appel « rassemblement » sur tout l'internat et pointe chaque élève avec sa marque.
async fn rassemblement(b: &Banc, marques: &[(Uuid, &str)], mi: u32) -> Uuid {
    let appel = b.ouvrir("rassemblement", "internat", None, mi).await;
    for (i, (eleve, marque)) in marques.iter().enumerate() {
        b.point(appel.appel.id, *eleve, marque, mi + 1 + i as u32)
            .await
            .unwrap();
    }
    appel.appel.id
}

async fn retirer(b: &Banc, eleve: Uuid, motif: &str) {
    b.ent
        .poser_retrait_a(
            b.etab,
            b.cpe,
            CPE,
            &RetraitSaisieDto {
                eleve_id: eleve,
                du_nuit: nuit_dst(),
                au_nuit: nuit_dst(),
                motif_code: motif.into(),
            },
            soir(0),
        )
        .await
        .unwrap();
}

fn ligne(p: &PresentsNuitDto, eleve: Uuid) -> PresentNuitDto {
    p.zones
        .iter()
        .flat_map(|z| z.lignes.iter())
        .find(|l| l.eleve_id == eleve)
        .cloned()
        .unwrap_or_else(|| panic!("élève absent de la liste"))
}

async fn compte_journal(b: &Banc, objet: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM ent_internat_lecture_sensible WHERE etablissement_id = $1 AND objet = $2")
        .bind(b.etab)
        .bind(objet)
        .fetch_one(b.ent.pool_verif())
        .await
        .unwrap()
}

#[tokio::test]
async fn presents_cycle_couverts_et_compteurs() {
    let Some(b) = banc().await else { return };
    retirer(&b, b.b[0], "absence_annoncee").await;
    retirer(&b, b.b[1], "sante").await;
    rassemblement(
        &b,
        &[(b.a[0], "present"), (b.a[1], "absent"), (b.a[2], "parti")],
        0,
    )
    .await;
    let p = b
        .ent
        .presents_nuit_a(b.etab, b.cpe, CPE, None, soir(20))
        .await
        .unwrap();
    assert_eq!(p.nuit, nuit_dst());
    assert_eq!(p.produite_le, soir(20));
    assert_eq!(ligne(&p, b.a[0]).etat, "present");
    assert!(ligne(&p, b.a[0]).dernier_pointage_a.is_some());
    assert_eq!(ligne(&p, b.a[1]).etat, "a_chercher");
    assert_eq!(ligne(&p, b.a[2]).etat, "hors_internat");
    // Attendu, jamais pointé : à chercher.
    assert_eq!(ligne(&p, b.a[3]).etat, "a_chercher");
    assert_eq!(ligne(&p, b.a[3]).derniere_marque, None);
    // Couverts : on ne les cherche pas ; le motif « santé » sort en « excusé » (M2).
    assert_eq!(ligne(&p, b.b[0]).etat, "couvert");
    assert_eq!(
        ligne(&p, b.b[0]).motif_code.as_deref(),
        Some("absence_annoncee")
    );
    assert_eq!(ligne(&p, b.b[1]).motif_code.as_deref(), Some("excuse"));
    assert_eq!(
        (p.presents, p.a_chercher, p.hors_internat, p.couverts),
        (1, 2, 1, 2)
    );
    // Deux zones (ailes A et B), chacune avec ses compteurs.
    assert_eq!(p.zones.len(), 2);
    let za = p
        .zones
        .iter()
        .find(|z| z.zone_id == Some(b.zone_a))
        .unwrap();
    assert_eq!(
        (
            za.presents,
            za.a_chercher,
            za.hors_internat,
            za.lignes.len()
        ),
        (1, 2, 1, 4)
    );
    assert_eq!(za.batiment_id, Some(b.batiment));
    // Journalisée, et publiée en compteurs seulement (aucun nom).
    assert_eq!(compte_journal(&b, "presents").await, 1);
    let evts = b.evenements("internat.presents_produits").await;
    assert_eq!(evts.len(), 1);
    assert_eq!(evts[0]["a_chercher"], 2);
    let texte = evts[0].to_string();
    assert!(
        !texte.contains("Nuit") && !texte.contains("Théo"),
        "aucun nom dans l'événement : {texte}"
    );
}

#[tokio::test]
async fn presents_dernier_fait_de_la_nuit_tous_appels() {
    let Some(b) = banc().await else { return };
    // Absent au soir, puis retrouvé au rassemblement : le dernier fait l'emporte.
    let soir_a = b.ouvrir("soir", "zone", Some(b.zone_a), 0).await;
    b.point(soir_a.appel.id, b.a[0], "absent", 1).await.unwrap();
    rassemblement(&b, &[(b.a[0], "present")], 10).await;
    let p = b
        .ent
        .presents_nuit_a(b.etab, b.cpe, CPE, None, soir(30))
        .await
        .unwrap();
    assert_eq!(ligne(&p, b.a[0]).etat, "present");
    assert_eq!(
        ligne(&p, b.a[0]).derniere_marque.as_deref(),
        Some("present")
    );
    // Filtre par bâtiment : le bâtiment du banc contient tout ; un bâtiment inconnu est introuvable.
    let pb = b
        .ent
        .presents_nuit_a(b.etab, b.cpe, CPE, Some(b.batiment), soir(30))
        .await
        .unwrap();
    assert_eq!(pb.zones.iter().map(|z| z.lignes.len()).sum::<usize>(), 6);
    let r = b
        .ent
        .presents_nuit_a(b.etab, b.cpe, CPE, Some(Uuid::new_v4()), soir(30))
        .await;
    assert!(
        matches!(r, Err(EntDbError::Domain(DomainError::NotFound))),
        "{r:?}"
    );
}

#[tokio::test]
async fn presents_portee_restreinte() {
    let Some(b) = banc().await else { return };
    // Portée « désignés » : la classe des élèves de la zone A seulement (R-IT30).
    let classes = classes_des_deux_zones(&b).await;
    let surveillant = personnel_portee(
        &b,
        &[Action::InternatSecurite],
        Portee::Designes,
        vec![classes[0]],
    )
    .await;
    let p = b
        .ent
        .presents_nuit_a(b.etab, surveillant, "personnel", None, soir(5))
        .await
        .unwrap();
    let mut ids: Vec<Uuid> = p
        .zones
        .iter()
        .flat_map(|z| z.lignes.iter().map(|l| l.eleve_id))
        .collect();
    ids.sort();
    let mut attendus = b.a.clone();
    attendus.sort();
    assert_eq!(ids, attendus);
    assert_eq!(p.zones.len(), 1);
    // Sa fiche de nuit : oui pour un élève de sa portée ; un autre élève est introuvable.
    let lecteur = personnel_portee(
        &b,
        &[Action::InternatLire],
        Portee::Designes,
        vec![classes[0]],
    )
    .await;
    assert!(b
        .ent
        .fiche_nuit_a(b.etab, lecteur, "personnel", b.a[0], soir(5))
        .await
        .is_ok());
    let r = b
        .ent
        .fiche_nuit_a(b.etab, lecteur, "personnel", b.b[0], soir(5))
        .await;
    assert!(
        matches!(r, Err(EntDbError::Domain(DomainError::NotFound))),
        "{r:?}"
    );
}

#[tokio::test]
async fn presents_sans_droit_refuses() {
    let Some(b) = banc().await else { return };
    assert!(est_interdit(
        &b.ent
            .presents_nuit_a(b.etab, b.prof, PROF, None, soir(5))
            .await
    ));
    assert!(est_interdit(
        &b.ent
            .pdf_presents_prevus_a(b.etab, b.prof, PROF, None, soir(5))
            .await
    ));
    assert!(est_interdit(
        &b.ent
            .fiche_nuit_a(b.etab, b.prof, PROF, b.a[0], soir(5))
            .await
    ));
    assert!(est_interdit(
        &b.ent
            .exercices_a_faire_a(b.etab, b.prof, PROF, soir(5))
            .await
    ));
    assert!(est_interdit(
        &b.ent
            .lister_exercices_a(b.etab, b.prof, PROF, None, None)
            .await
    ));
    assert!(est_interdit(
        &b.ent
            .exercices_csv_a(b.etab, b.prof, PROF, None, None, soir(5))
            .await
    ));
    // Un autre établissement ne voit rien de celui-ci.
    let Some(autre) = banc().await else { return };
    let p = autre
        .ent
        .presents_nuit_a(autre.etab, autre.cpe, CPE, None, soir(5))
        .await
        .unwrap();
    let ids: Vec<Uuid> = p
        .zones
        .iter()
        .flat_map(|z| z.lignes.iter().map(|l| l.eleve_id))
        .collect();
    assert!(ids.iter().all(|i| !b.a.contains(i) && !b.b.contains(i)));
    let r = autre
        .ent
        .fiche_nuit_a(autre.etab, autre.cpe, CPE, b.a[0], soir(5))
        .await;
    assert!(
        matches!(r, Err(EntDbError::Domain(DomainError::NotFound))),
        "{r:?}"
    );
}

#[tokio::test]
async fn ppms_identifiants_par_zone() {
    let Some(b) = banc().await else { return };
    retirer(&b, b.b[0], "sortie").await;
    rassemblement(&b, &[(b.a[0], "present"), (b.a[1], "infirmerie")], 0).await;
    let zones = b
        .ent
        .presents_par_zone_ppms_a(b.etab, soir(20))
        .await
        .unwrap();
    let za = zones.iter().find(|z| z.zone_id == Some(b.zone_a)).unwrap();
    assert_eq!(za.presents, vec![b.a[0]]);
    // À l'infirmerie : ni présent dans les chambres, ni à chercher, mais rendu à part (M4, C5).
    assert_eq!(za.a_chercher.len(), 2);
    assert!(!za.a_chercher.contains(&b.a[1]));
    assert_eq!(za.infirmerie, vec![b.a[1]]);
    let zb = zones.iter().find(|z| z.zone_id == Some(b.zone_b)).unwrap();
    assert_eq!(zb.a_chercher, vec![b.b[1]]);
    let evts = b.evenements("internat.presents_produits").await;
    assert_eq!(evts.last().unwrap()["forme"], "ppms");
}

#[tokio::test]
async fn pdf_prevus_a_detruire_et_sans_sante() {
    let Some(b) = banc().await else { return };
    retirer(&b, b.b[1], "sante").await;
    let (c, nuit, _) = b
        .ent
        .contenu_presents_prevus_a(b.etab, b.cpe, CPE, None, soir(0))
        .await
        .unwrap();
    assert_eq!(nuit, nuit_dst());
    let tout = format!(
        "{} {} {} {}",
        c.titre,
        c.intro.join(" "),
        c.conclusion,
        c.lignes
            .iter()
            .map(|(l, _)| l.join(" "))
            .collect::<Vec<_>>()
            .join(" ")
    );
    assert!(tout.contains("À détruire le 29/03/2026"), "{tout}");
    // M5 (C6) : le papier, seul support en panne, porte les numéros d'urgence.
    assert!(
        tout.contains("15 (SAMU)") && tout.contains("18 (pompiers)") && tout.contains("112"),
        "{tout}"
    );
    // Le CPE a la portée établissement : aucune mention de liste limitée.
    assert!(!tout.contains("Liste limitée"), "{tout}");
    assert!(
        tout.contains("6 interne(s) attendu(s)")
            || tout.contains("5 interne(s) attendu(s), 1 excusé(s)"),
        "{tout}"
    );
    assert!(
        !tout.to_lowercase().contains("santé") || tout.contains("sans donnée de santé"),
        "{tout}"
    );
    assert!(
        !tout.contains("(sante)") && !tout.contains("Excusé (santé)"),
        "{tout}"
    );
    // Deux en-têtes de zone et six élèves.
    assert_eq!(c.lignes.iter().filter(|(_, gras)| *gras).count(), 2);
    assert_eq!(c.lignes.iter().filter(|(_, gras)| !*gras).count(), 6);
    let octets = b
        .ent
        .pdf_presents_prevus_a(b.etab, b.cpe, CPE, None, soir(0))
        .await
        .unwrap();
    assert!(octets.starts_with(b"%PDF"));
    assert_eq!(compte_journal(&b, "presents").await, 2);
}

fn saisie(b: &Banc, a: DateTime<Utc>) -> ExerciceSaisieDto {
    ExerciceSaisieDto {
        batiment_id: b.batiment,
        type_exercice: "evacuation".into(),
        a,
        duree_secondes: 240,
        ..Default::default()
    }
}

#[tokio::test]
async fn exercice_rassemblement_et_correction() {
    let Some(b) = banc().await else { return };
    let appel = rassemblement(
        &b,
        &[(b.a[0], "present"), (b.a[1], "present"), (b.a[2], "absent")],
        0,
    )
    .await;
    let resp = personnel_avec(&b, &[Action::InternatSecurite]).await;
    let x = b
        .ent
        .enregistrer_exercice_a(
            b.etab,
            resp,
            "personnel",
            &ExerciceSaisieDto {
                appel_id: Some(appel),
                observations: Some("Sortie de secours B bloquée".into()),
                ..saisie(&b, soir(5))
            },
            soir(15),
        )
        .await
        .unwrap();
    // 21 h 50 à Paris : de nuit ; 6 attendus dans le bâtiment ; 2 présents au rassemblement.
    assert!(x.de_nuit);
    assert_eq!(
        (x.attendus, x.presents_comptes, x.ecart),
        (Some(6), Some(2), Some(4))
    );
    assert!(!x.remplace);
    let evts = b.evenements("internat.exercice_enregistre").await;
    assert_eq!(evts.len(), 1);
    assert!(
        !evts[0].to_string().contains("bloquée"),
        "aucun texte libre dans l'événement"
    );
    // Correction en ajout seul : l'ancienne ligne reste, marquée remplacée.
    let c = b
        .ent
        .enregistrer_exercice_a(
            b.etab,
            resp,
            "personnel",
            &ExerciceSaisieDto {
                duree_secondes: 420,
                presents_comptes: Some(6),
                remplace_id: Some(x.id),
                motif_correction: Some("durée mal relevée".into()),
                ..saisie(&b, soir(5))
            },
            soir(20),
        )
        .await
        .unwrap();
    assert_eq!(c.remplace_id, Some(x.id));
    let liste = b
        .ent
        .lister_exercices_a(b.etab, b.cpe, CPE, None, None)
        .await
        .unwrap();
    assert_eq!(liste.len(), 2);
    assert!(liste.iter().find(|l| l.id == x.id).unwrap().remplace);
    // Une ligne déjà corrigée ne se corrige plus : on corrige la dernière.
    let r = b
        .ent
        .enregistrer_exercice_a(
            b.etab,
            resp,
            "personnel",
            &ExerciceSaisieDto {
                remplace_id: Some(x.id),
                motif_correction: Some("encore".into()),
                ..saisie(&b, soir(5))
            },
            soir(21),
        )
        .await;
    assert!(refus_de(&r, "déjà corrigée"));
}

#[tokio::test]
async fn exercice_refus() {
    let Some(b) = banc().await else { return };
    let t = soir(30);
    let essai = |s: ExerciceSaisieDto| {
        let b = &b;
        async move {
            b.ent
                .enregistrer_exercice_a(b.etab, b.cpe, CPE, &s, t)
                .await
        }
    };
    assert!(refus_de(
        &essai(ExerciceSaisieDto {
            type_exercice: "incendie".into(),
            ..saisie(&b, soir(0))
        })
        .await,
        "type d'exercice"
    ));
    assert!(refus_de(
        &essai(saisie(&b, t + Duration::hours(1))).await,
        "futur"
    ));
    assert!(refus_de(
        &essai(saisie(&b, t - Duration::days(31))).await,
        "30 jours"
    ));
    assert!(refus_de(
        &essai(ExerciceSaisieDto {
            duree_secondes: 0,
            ..saisie(&b, soir(0))
        })
        .await,
        "durée"
    ));
    assert!(refus_de(
        &essai(ExerciceSaisieDto {
            observations: Some("élève en crise d'asthme".into()),
            ..saisie(&b, soir(0))
        })
        .await,
        "santé"
    ));
    assert!(refus_de(
        &essai(ExerciceSaisieDto {
            motif_correction: Some("x".into()),
            ..saisie(&b, soir(0))
        })
        .await,
        "sans ligne"
    ));
    let soir_appel = b.ouvrir("soir", "internat", None, 0).await;
    assert!(refus_de(
        &essai(ExerciceSaisieDto {
            appel_id: Some(soir_appel.appel.id),
            ..saisie(&b, soir(0))
        })
        .await,
        "rassemblement"
    ));
    let ras = b.ouvrir("rassemblement", "internat", None, 2).await;
    assert!(refus_de(
        &essai(ExerciceSaisieDto {
            appel_id: Some(ras.appel.id),
            presents_comptes: Some(3),
            ..saisie(&b, soir(0))
        })
        .await,
        "ne pas les saisir"
    ));
    // Un bâtiment sans zone d'internat n'est pas un bâtiment d'hébergement.
    let site: Uuid = sqlx::query_scalar(
        "SELECT site_id FROM ent_batiment WHERE etablissement_id = $1 AND id = $2",
    )
    .bind(b.etab)
    .bind(b.batiment)
    .fetch_one(b.ent.pool_verif())
    .await
    .unwrap();
    let externat = Uuid::new_v4();
    sqlx::query("INSERT INTO ent_batiment (id, etablissement_id, site_id, code, libelle) VALUES ($1,$2,$3,$4,'Externat')")
        .bind(externat)
        .bind(b.etab)
        .bind(site)
        .bind(format!("X{}", super::tests_internat_i2::alea()))
        .execute(b.ent.pool_verif())
        .await
        .unwrap();
    assert!(refus_de(
        &essai(ExerciceSaisieDto {
            batiment_id: externat,
            ..saisie(&b, soir(0))
        })
        .await,
        "n'héberge pas"
    ));
    // Sans le droit : refusé (le professeur, et un personnel qui n'a que la lecture).
    assert!(est_interdit(
        &b.ent
            .enregistrer_exercice_a(b.etab, b.prof, PROF, &saisie(&b, soir(0)), t)
            .await
    ));
    let lecteur = personnel_avec(&b, &[Action::InternatLire]).await;
    assert!(est_interdit(
        &b.ent
            .enregistrer_exercice_a(b.etab, lecteur, "personnel", &saisie(&b, soir(0)), t)
            .await
    ));
    assert!(b
        .ent
        .lister_exercices_a(b.etab, lecteur, "personnel", None, None)
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn exercice_de_jour_sans_attendus() {
    let Some(b) = banc().await else { return };
    // Samedi 28 mars, 15 h à Paris (UTC+1) : exercice de jour, aucun attendu calculé.
    let jour = soir(0) - Duration::minutes(6 * 60 + 45);
    let x = b
        .ent
        .enregistrer_exercice_a(
            b.etab,
            b.cpe,
            CPE,
            &ExerciceSaisieDto {
                type_exercice: "confinement".into(),
                presents_comptes: Some(40),
                ..saisie(&b, jour)
            },
            soir(0),
        )
        .await
        .unwrap();
    assert!(!x.de_nuit);
    assert_eq!(
        (x.attendus, x.presents_comptes, x.ecart),
        (None, Some(40), None)
    );
}

#[tokio::test]
async fn exercice_csv_registre_et_formules() {
    let Some(b) = banc().await else { return };
    let x = b
        .ent
        .enregistrer_exercice_a(
            b.etab,
            b.cpe,
            CPE,
            &ExerciceSaisieDto {
                observations: Some("=HYPERLINK(\"http://x\")".into()),
                presents_comptes: Some(5),
                ..saisie(&b, soir(5))
            },
            soir(10),
        )
        .await
        .unwrap();
    b.ent
        .enregistrer_exercice_a(
            b.etab,
            b.cpe,
            CPE,
            &ExerciceSaisieDto {
                presents_comptes: Some(6),
                remplace_id: Some(x.id),
                motif_correction: Some("recompte".into()),
                ..saisie(&b, soir(5))
            },
            soir(12),
        )
        .await
        .unwrap();
    let csv = b
        .ent
        .exercices_csv_a(b.etab, b.cpe, CPE, None, None, soir(20))
        .await
        .unwrap();
    assert!(csv.starts_with("\"Trace ScolIA"), "{csv}");
    assert!(csv.contains("ne remplace pas le registre de sécurité"));
    // Une ligne de données : la ligne corrigée n'est pas exportée, la correction l'est (heure murale de Paris).
    let donnees: Vec<&str> = csv.lines().skip(2).collect();
    assert_eq!(donnees.len(), 1, "{csv}");
    assert!(donnees[0].starts_with("\"28/03/2026\";\"21:50\""), "{csv}");
    assert!(donnees[0].contains("\"6\""));
    // Formule neutralisée (elle n'est d'ailleurs que sur la ligne corrigée, qui n'est pas exportée).
    assert!(!csv.contains("\"=HYPERLINK"));
    assert_eq!(compte_journal(&b, "registre").await, 1);
}

/// Année scolaire du banc couvrant la nuit du 28 mars 2026 (celle du labo si elle existe, sinon une année posée ici).
async fn annee_du_banc(b: &Banc) -> NaiveDate {
    let existante: Option<NaiveDate> = sqlx::query_scalar(
        "SELECT date_debut FROM ent_annee_scolaire WHERE etablissement_id = $1 AND date_debut <= '2026-03-28' \
           AND date_fin >= '2026-03-28' ORDER BY courante DESC, date_debut DESC, id LIMIT 1",
    )
    .bind(b.etab)
    .fetch_optional(b.ent.pool_verif())
    .await
    .unwrap();
    if let Some(d) = existante {
        return d;
    }
    sqlx::query(
        "INSERT INTO ent_annee_scolaire (id, etablissement_id, libelle, date_debut, date_fin) \
         VALUES ($1, $2, $3, '2025-09-01', '2026-07-04')",
    )
    .bind(Uuid::new_v4())
    .bind(b.etab)
    .bind(format!("Année I5 {}", super::tests_internat_i2::alea()))
    .execute(b.ent.pool_verif())
    .await
    .unwrap();
    NaiveDate::from_ymd_opt(2025, 9, 1).unwrap()
}

#[tokio::test]
async fn exercices_a_faire_et_rappels_uniques() {
    let Some(b) = banc().await else { return };
    let rentree = annee_du_banc(&b).await;
    let etats = b
        .ent
        .exercices_a_faire_a(b.etab, b.cpe, CPE, soir(0))
        .await
        .unwrap();
    let e = etats
        .iter()
        .find(|e| e.batiment_id == b.batiment)
        .expect("bâtiment d'hébergement");
    assert_eq!(e.rentree, rentree);
    assert_eq!(e.exercices_de_nuit, 0);
    // Le 28 mars, l'échéance du mois de la rentrée est passée.
    assert_eq!(e.premier_mois, "en_retard");
    assert_eq!(
        e.deux_de_nuit,
        if soir(0).date_naive() > e.echeance_deux_de_nuit {
            "en_retard"
        } else {
            "a_faire"
        }
    );
    // Veille : deux rappels pour ce bâtiment, une seule fois.
    let n1 = b.ent.veille_exercices_a(b.etab, soir(0)).await.unwrap();
    assert_eq!(n1, 2);
    assert_eq!(b.ent.veille_exercices_a(b.etab, soir(1)).await.unwrap(), 0);
    let evts = b.evenements("internat.exercice_a_faire").await;
    assert_eq!(evts.len(), 2);
    assert!(
        evts.iter().any(|v| v["motif"] == "premier_mois")
            && evts.iter().any(|v| v["motif"] == "deux_de_nuit")
    );
    // Deux évacuations de nuit : l'obligation annuelle est remplie ; une alerte réelle ne compte pas.
    for (mi, ty) in [(5, "evacuation"), (40, "alerte_reelle"), (60, "evacuation")] {
        b.ent
            .enregistrer_exercice_a(
                b.etab,
                b.cpe,
                CPE,
                &ExerciceSaisieDto {
                    type_exercice: ty.into(),
                    presents_comptes: Some(6),
                    ..saisie(&b, soir(mi))
                },
                soir(mi + 1),
            )
            .await
            .unwrap();
    }
    let etats = b
        .ent
        .exercices_a_faire_a(b.etab, b.cpe, CPE, soir(90))
        .await
        .unwrap();
    let e = etats.iter().find(|e| e.batiment_id == b.batiment).unwrap();
    assert_eq!(e.exercices_de_nuit, 2);
    assert_eq!(e.deux_de_nuit, "fait");
    assert_eq!(
        e.premier_mois, "en_retard",
        "le premier exercice reste en retard : il n'a pas été fait dans le mois"
    );
}

#[tokio::test]
async fn fiche_nuit_sante_non_geree_et_interdits_sans_motif() {
    let Some(b) = banc().await else { return };
    sqlx::query(
        "INSERT INTO ent_eleve_interdiction (id, etablissement_id, eleve_id, personne_libelle, objet, fondement, \
            motif_scelle, consigne, du, decide_par) \
         VALUES ($1, $2, $3, 'Oncle Gaspard', ARRAY['remise']::text[], 'decision_justice', 'MOTIF SECRET', \
            'Ne pas remettre', '2026-01-01', $4)",
    )
    .bind(Uuid::new_v4())
    .bind(b.etab)
    .bind(b.a[0])
    .bind(b.dir)
    .execute(b.ent.pool_verif())
    .await
    .unwrap();
    let f = b
        .ent
        .fiche_nuit_a(b.etab, b.cpe, CPE, b.a[0], soir(5))
        .await
        .unwrap();
    assert_eq!(f.nuit, nuit_dst());
    assert!(f.chambre_code.is_some() && f.lit_numero.is_some());
    assert_eq!(f.statut_nuit.as_deref(), Some("attendu"));
    assert!(!f.sante_geree);
    assert!(f.consigne_sante.contains("classeur de l'infirmerie"));
    assert_eq!(f.ne_pas_laisser_sortir_avec.len(), 1);
    assert_eq!(f.ne_pas_laisser_sortir_avec[0].libelle, "Oncle Gaspard");
    let json = serde_json::to_string(&f).unwrap();
    assert!(
        !json.contains("SECRET")
            && !json.contains("decision_justice")
            && !json.contains("Ne pas remettre"),
        "{json}"
    );
    assert_eq!(compte_journal(&b, "fiche_nuit").await, 1);
    // Un élève qui n'est pas interne : introuvable.
    let externe = eleve_fixe(&b.ent, b.etab, "Léo").await;
    let r = b
        .ent
        .fiche_nuit_a(b.etab, b.cpe, CPE, externe, soir(5))
        .await;
    assert!(
        matches!(r, Err(EntDbError::Domain(DomainError::NotFound))),
        "{r:?}"
    );
}

#[tokio::test]
async fn gardes_sql_exercices() {
    let Some(b) = banc().await else { return };
    b.ent
        .enregistrer_exercice_a(
            b.etab,
            b.cpe,
            CPE,
            &ExerciceSaisieDto {
                presents_comptes: Some(1),
                ..saisie(&b, soir(0))
            },
            soir(1),
        )
        .await
        .unwrap();
    let pool = b.ent.pool_verif();
    for sql in [
        "UPDATE ent_internat_exercice SET duree_secondes = 1 WHERE etablissement_id = $1",
        "DELETE FROM ent_internat_exercice WHERE etablissement_id = $1",
    ] {
        let r = sqlx::query(sql).bind(b.etab).execute(pool).await;
        assert!(r.is_err(), "{sql} doit être refusé (ajout seul)");
    }
    assert!(
        sqlx::query("TRUNCATE ent_internat_exercice")
            .execute(pool)
            .await
            .is_err(),
        "TRUNCATE interdit"
    );
    assert!(
        sqlx::query("TRUNCATE ent_internat_exercice_rappel")
            .execute(pool)
            .await
            .is_err(),
        "TRUNCATE interdit"
    );
}

// ───────────────────────── Correctifs de la contre-revue (C1 à C7) ─────────────────────────

/// Second bâtiment d'hébergement (une aile, une chambre) avec `n` internes hébergés.
async fn second_batiment(b: &Banc, n: usize) -> (Uuid, Vec<Uuid>) {
    let pool = b.ent.pool_verif();
    let site: Uuid = sqlx::query_scalar(
        "SELECT site_id FROM ent_batiment WHERE etablissement_id = $1 AND id = $2",
    )
    .bind(b.etab)
    .bind(b.batiment)
    .fetch_one(pool)
    .await
    .unwrap();
    let batiment = Uuid::new_v4();
    sqlx::query("INSERT INTO ent_batiment (id, etablissement_id, site_id, code, libelle) VALUES ($1,$2,$3,$4,'Bâtiment deux')")
        .bind(batiment)
        .bind(b.etab)
        .bind(site)
        .bind(format!("B{}", alea()))
        .execute(pool)
        .await
        .unwrap();
    let z = b
        .ent
        .creer_zone_internat_for_actor(
            b.etab,
            b.cpe,
            CPE,
            &ZoneSaisieDto {
                batiment_id: batiment,
                code: format!("Z9{}", alea()),
                libelle: "Aile C".into(),
                public: "garcons".into(),
                ordre: Some(2),
            },
        )
        .await
        .unwrap();
    let c = b
        .ent
        .creer_chambre_etendue_for_actor(
            b.etab,
            b.cpe,
            CPE,
            &ChambreSaisieDto {
                zone_id: Some(z.id),
                batiment: "B2".into(),
                etage: 1,
                code: format!("C9{}", alea()),
                capacite: 4,
                public: "garcons".into(),
                accessible_pmr: false,
                douche: false,
                lavabo: false,
                bureau: false,
                notes_entretien: None,
            },
        )
        .await
        .unwrap();
    let lits = b
        .ent
        .lister_lits_internat_for_actor(b.etab, b.cpe, CPE, c.id)
        .await
        .unwrap();
    let mut eleves = Vec::new();
    for lit in lits.iter().take(n) {
        let e = eleve_fixe(&b.ent, b.etab, "Gabin").await;
        heberger(b, e, c.id, Some(lit.id)).await;
        eleves.push(e);
    }
    assert_eq!(eleves.len(), n, "lits du second bâtiment");
    (batiment, eleves)
}

/// E1 (C1) : une liste limitée à la portée le dit — compteur des internes hors portée (sans nom), à l'écran et sur le
/// papier. Les couverts hors portée ne sont pas comptés à l'écran (on ne les cherche pas).
#[tokio::test]
async fn c1_portee_restreinte_compte_les_hors_portee() {
    let Some(b) = banc().await else { return };
    let classes = classes_des_deux_zones(&b).await;
    retirer(&b, b.b[0], "absence_annoncee").await;
    let surveillant = personnel_portee(
        &b,
        &[Action::InternatSecurite],
        Portee::Designes,
        vec![classes[0]],
    )
    .await;
    let p = b
        .ent
        .presents_nuit_a(b.etab, surveillant, "personnel", Some(b.batiment), soir(5))
        .await
        .unwrap();
    assert!(p.portee_restreinte);
    // Zone B : b[1] attendu non pointé (à chercher) hors portée ; b[0] couvert, non compté.
    assert_eq!(p.hors_portee, 1);
    assert_eq!((p.a_chercher, p.zones.len()), (4, 1));
    assert_eq!(
        p.zones[0].hors_portee, 0,
        "zone A : tout est dans la portée"
    );
    let json = serde_json::to_string(&p).unwrap();
    assert!(
        !json.contains(&b.b[1].to_string()),
        "aucun identifiant hors portée"
    );
    // Le CPE (portée établissement) : liste complète, rien hors portée.
    let complet = b
        .ent
        .presents_nuit_a(b.etab, b.cpe, CPE, Some(b.batiment), soir(6))
        .await
        .unwrap();
    assert!(!complet.portee_restreinte);
    assert_eq!(complet.hors_portee, 0);
    // Le papier dit la troncature : deux internes du bâtiment (un attendu, un excusé) n'y figurent pas.
    let (c, _, _) = b
        .ent
        .contenu_presents_prevus_a(b.etab, surveillant, "personnel", Some(b.batiment), soir(7))
        .await
        .unwrap();
    let intro = c.intro.join(" ");
    assert!(
        intro.contains("Liste limitée à votre portée : 2 interne(s)"),
        "{intro}"
    );
}

/// M1 (C2) : un rassemblement de tout l'internat ne compte, pour un bâtiment, que les élèves de ce bâtiment ; l'écart
/// n'est plus ramené à zéro.
#[tokio::test]
async fn c2_rassemblement_compte_le_seul_batiment_et_ecart_signe() {
    let Some(b) = banc().await else { return };
    let (bat2, c) = second_batiment(&b, 3).await;
    let mut marques: Vec<(Uuid, &str)> = vec![
        (b.a[0], "present"),
        (b.a[1], "present"),
        (b.a[2], "present"),
        (b.a[3], "absent"),
        (b.b[0], "present"),
        (b.b[1], "present"),
    ];
    marques.extend(c.iter().map(|e| (*e, "present")));
    let appel = rassemblement(&b, &marques, 0).await;
    let exercice = |batiment: Uuid, appel_id: Option<Uuid>, presents: Option<i32>| {
        let b = &b;
        async move {
            b.ent
                .enregistrer_exercice_a(
                    b.etab,
                    b.cpe,
                    CPE,
                    &ExerciceSaisieDto {
                        batiment_id: batiment,
                        appel_id,
                        presents_comptes: presents,
                        ..saisie(b, soir(15))
                    },
                    soir(20),
                )
                .await
                .unwrap()
        }
    };
    // Bâtiment du banc : 6 attendus, 5 retrouvés (les 3 du second bâtiment ne comptent pas) : un élève manque.
    let x = exercice(b.batiment, Some(appel), None).await;
    assert_eq!(
        (x.attendus, x.presents_comptes, x.ecart),
        (Some(6), Some(5), Some(1))
    );
    let y = exercice(bat2, Some(appel), None).await;
    assert_eq!(
        (y.attendus, y.presents_comptes, y.ecart),
        (Some(3), Some(3), Some(0))
    );
    // Plus de présents comptés que d'attendus : l'écart négatif reste visible (comptage incohérent).
    let z = exercice(b.batiment, None, Some(8)).await;
    assert_eq!(z.ecart, Some(-2));
}

/// M2 (C3) : sur la liste imprimée, un élève protégé n'est jamais nommé, même quand l'imprimeur (la direction) voit son
/// nom à l'écran.
#[tokio::test]
async fn c3_pdf_masque_tout_eleve_protege() {
    let Some(b) = banc().await else { return };
    b.ent
        .poser_confidentialite_a(
            DIR,
            crate::eleve_confidentialite::PoserConfidentialite {
                etablissement_id: b.etab,
                eleve_id: b.a[0],
                motif: "décision de justice".into(),
                mesures: vec![],
                du: NaiveDate::from_ymd_opt(2026, 1, 1),
                au: None,
                acteur: b.dir,
            },
            utc(2026, 3, 1, 10, 0),
        )
        .await
        .unwrap();
    let nom: String =
        sqlx::query_scalar("SELECT nom FROM ent_eleve WHERE etablissement_id = $1 AND id = $2")
            .bind(b.etab)
            .bind(b.a[0])
            .fetch_one(b.ent.pool_verif())
            .await
            .unwrap();
    // La direction voit le nom à l'écran (c'est le cas que le papier doit couvrir).
    let ecran = b
        .ent
        .presents_nuit_a(b.etab, b.dir, DIR, None, soir(0))
        .await
        .unwrap();
    let l = ligne(&ecran, b.a[0]);
    assert!(
        l.protege && l.nom.is_some(),
        "la direction voit le nom à l'écran"
    );
    let (c, _, _) = b
        .ent
        .contenu_presents_prevus_a(b.etab, b.dir, DIR, None, soir(1))
        .await
        .unwrap();
    let cellules: Vec<&Vec<String>> = c
        .lignes
        .iter()
        .filter(|(_, gras)| !*gras)
        .map(|(l, _)| l)
        .collect();
    assert!(
        cellules.iter().all(|l| !l.join(" ").contains(&nom)),
        "élève protégé nommé sur le papier"
    );
    // Retrouvé par son lit : une ligne « Élève protégé » avec chambre et lit.
    let masquee = cellules
        .iter()
        .find(|l| l[2] == "Élève protégé")
        .expect("ligne « Élève protégé »");
    assert!(masquee[0] != "—" && masquee[1] != "—", "{masquee:?}");
}

/// M3 (C4) : une interdiction qui prend effet le lendemain du soir figure sur la fiche dès la nuit (lue à 7 h, au départ
/// du matin) ; celle du surlendemain, non.
#[tokio::test]
async fn c4_interdiction_du_lendemain_sur_la_fiche_de_nuit() {
    let Some(b) = banc().await else { return };
    for (libelle, du) in [
        ("Oncle Firmin", "2026-03-29"),
        ("Tante Ursule", "2026-03-30"),
    ] {
        sqlx::query(
            "INSERT INTO ent_eleve_interdiction (id, etablissement_id, eleve_id, personne_libelle, objet, fondement, \
                motif_scelle, consigne, du, decide_par) \
             VALUES ($1, $2, $3, $4, ARRAY['remise']::text[], 'decision_justice', 'MOTIF SECRET', \
                'Ne pas remettre', $5::date, $6)",
        )
        .bind(Uuid::new_v4())
        .bind(b.etab)
        .bind(b.a[0])
        .bind(libelle)
        .bind(du)
        .bind(b.dir)
        .execute(b.ent.pool_verif())
        .await
        .unwrap();
    }
    // Dimanche 29 mars, 7 h à Paris (UTC+2 après le changement d'heure) : encore la nuit du 28.
    let f = b
        .ent
        .fiche_nuit_a(b.etab, b.cpe, CPE, b.a[0], utc(2026, 3, 29, 5, 0))
        .await
        .unwrap();
    assert_eq!(f.nuit, nuit_dst());
    let libelles: Vec<&str> = f
        .ne_pas_laisser_sortir_avec
        .iter()
        .map(|i| i.libelle.as_str())
        .collect();
    assert_eq!(libelles, vec!["Oncle Firmin"]);
}

/// M7 (C7) : l'interne d'une nuit sans chambre figure sur la liste filtrée par bâtiment (« sans chambre connue ») ; les
/// attendus d'un exercice du bâtiment restent ceux du bâtiment strict.
#[tokio::test]
async fn c7_sans_chambre_garde_au_filtre_de_batiment() {
    let Some(b) = banc().await else { return };
    let invite = eleve_fixe(&b.ent, b.etab, "Invité").await;
    b.ent
        .poser_nuit_exceptionnelle_a(
            b.etab,
            b.cpe,
            CPE,
            &NuitExceptionnelleSaisieDto {
                eleve_id: invite,
                nuit: nuit_dst(),
                motif_code: "examen".into(),
            },
            soir(0),
        )
        .await
        .unwrap();
    let p = b
        .ent
        .presents_nuit_a(b.etab, b.cpe, CPE, Some(b.batiment), soir(2))
        .await
        .unwrap();
    let l = ligne(&p, invite);
    assert_eq!(
        (l.etat.as_str(), l.chambre_code.clone()),
        ("a_chercher", None)
    );
    let sans_chambre = p
        .zones
        .iter()
        .find(|z| z.lignes.iter().any(|l| l.eleve_id == invite))
        .unwrap();
    assert_eq!(
        (sans_chambre.zone_id, sans_chambre.batiment_id),
        (None, None)
    );
    assert_eq!(p.a_chercher, 7);
    // Le papier filtré sur le bâtiment le porte aussi, sous « Sans chambre connue ».
    let (c, _, _) = b
        .ent
        .contenu_presents_prevus_a(b.etab, b.cpe, CPE, Some(b.batiment), soir(3))
        .await
        .unwrap();
    assert!(c
        .lignes
        .iter()
        .any(|(l, gras)| *gras && l[0] == "Sans chambre connue"));
    // Exercice du bâtiment : 6 attendus (bâtiment strict), l'invité sans chambre n'y est pas compté.
    let x = b
        .ent
        .enregistrer_exercice_a(
            b.etab,
            b.cpe,
            CPE,
            &ExerciceSaisieDto {
                presents_comptes: Some(6),
                ..saisie(&b, soir(5))
            },
            soir(10),
        )
        .await
        .unwrap();
    assert_eq!((x.attendus, x.ecart), (Some(6), Some(0)));
}

/// Contre-revue E2 : un élève pointé « présent » puis retiré dans la nuit (retrait « santé » posé à 23 h 05 après un
/// pointage de 20 h 51, départ aux urgences) n'est plus « présent » : il est couvert, sur la liste et au port PPMS. Un
/// élève retiré dès le début de soirée puis vu dans les murs (« non attendu, présent ») reste présent (retiré revenu).
#[tokio::test]
async fn e2_present_puis_parti_couvert_et_retire_revenu_present() {
    let Some(b) = banc().await else { return };
    // a[1] retiré à 20 h 45, puis vu au rassemblement de 20 h 50.
    retirer(&b, b.a[1], "sante").await;
    rassemblement(
        &b,
        &[(b.a[0], "present"), (b.a[1], "non_attendu_present")],
        5,
    )
    .await;
    // a[0] part aux urgences : retrait posé à 23 h 05, sans nouveau pointage.
    b.ent
        .poser_retrait_a(
            b.etab,
            b.cpe,
            CPE,
            &RetraitSaisieDto {
                eleve_id: b.a[0],
                du_nuit: nuit_dst(),
                au_nuit: nuit_dst(),
                motif_code: "sante".into(),
            },
            soir(140),
        )
        .await
        .unwrap();
    let p = b
        .ent
        .presents_nuit_a(b.etab, b.cpe, CPE, None, soir(150))
        .await
        .unwrap();
    assert_eq!(
        ligne(&p, b.a[0]).etat,
        "couvert",
        "parti après son dernier pointage : on ne le cherche pas dans sa chambre"
    );
    assert_eq!(ligne(&p, b.a[1]).etat, "present", "retiré revenu");
    let zones = b
        .ent
        .presents_par_zone_ppms_a(b.etab, soir(150))
        .await
        .unwrap();
    assert!(zones
        .iter()
        .all(|z| !z.presents.contains(&b.a[0]) && !z.a_chercher.contains(&b.a[0])));
    assert!(zones.iter().any(|z| z.presents.contains(&b.a[1])));
}
