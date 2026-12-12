//! Socle 48 (comptabilité), lots CG5 à CG7a : fournisseurs, demandes, commandes, réceptions, factures fournisseurs, lots de paiement
//! (feature `labo`, base locale ; sans `ENT_DATABASE_URL`, scénarios ignorés).
//!
//! | Règle | Test |
//! |---|---|
//! | D-017 droits fins sans rôle par défaut ; réglages bornés | `cg5_droits_et_reglages` |
//! | catégories d'achat : compte de charge ou d'immobilisation, installation idempotente | `cg5_categories_achat` |
//! | fiche : SIREN et SIRET contrôlés, doublon refusé puis confirmé, tiers « fournisseur », blocage par deux personnes | `cg5_fiche_doublons_blocage` |
//! | R-CG26, R-CG47 IBAN scellé, contre-appel à un numéro déjà connu, autre valideur, carence, remplacement | `cg5_iban_circuit_complet` |
//! | vigilance : dernière attestation de chaque type, échéances | `cg5_vigilance` |

#![allow(dead_code)] // assistants partagés par les lots suivants (CG3 à CG7a)

use super::*;
use crate::tests_agenda_ag0::labo;
use crate::tests_paie_rh1::*;
use chrono::{Duration, NaiveDate};
use ent_types::comptabilite::*;
use ent_types::comptabilite_achats::*;
use uuid::Uuid;

pub(crate) const DIR: &str = "direction";
pub(crate) const IBAN_A: &str = "FR76 3000 6000 0112 3456 7890 189";
pub(crate) const IBAN_B: &str = "DE89 3704 0044 0532 0130 00";
pub(crate) const IBAN_C: &str = "FR14 2004 1010 0505 0001 3M02 606";

pub(crate) fn d(y: i32, m: u32, j: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, j).unwrap()
}

/// Entité, exercice 2026-09-01 → 2027-08-31, trois personnes : le secrétariat (prépare), la comptabilité, la direction (décide).
pub(crate) struct Ach {
    pub etab: Uuid,
    pub sec: Uuid,
    pub compta: Uuid,
    pub dir: Uuid,
    pub exercice: Uuid,
}

pub(crate) async fn vider_achats(ent: &PgEnt) {
    let mut c = ent.pool_verif().acquire().await.unwrap();
    sqlx::query("SET session_replication_role = replica").execute(&mut *c).await.unwrap();
    for t in [
        "ent_cg_fournisseur_vigilance",
        "ent_cg_fournisseur_banque",
        "ent_cg_fournisseur_contact",
        "ent_cg_fournisseur",
        "ent_cg_categorie_achat",
        "ent_cg_achat_parametre",
        "ent_cg_ecriture_ligne",
        "ent_cg_ecriture",
        "ent_cg_schema_ligne",
        "ent_cg_schema",
        "ent_cg_tiers",
        "ent_cg_compteur",
        "ent_cg_journal",
        "ent_cg_compte",
        "ent_cg_periode",
        "ent_cg_exercice",
        "ent_cg_geste",
        "ent_cg_entite",
    ] {
        sqlx::query(&format!("DELETE FROM {t}")).execute(&mut *c).await.unwrap();
    }
    sqlx::query("SET session_replication_role = DEFAULT").execute(&mut *c).await.unwrap();
}

pub(crate) async fn cadre_achats(
    ent: &PgEnt,
    cast: &crate::seed::LaboCast,
    droits_sec: &[&str],
    droits_dir: &[&str],
    droits_compta: &[&str],
) -> Ach {
    vider_achats(ent).await;
    let etab = cast.etablissement_id;
    let (sec, compta, dir) = (cast.administratif.user_id, cast.compta.user_id, cast.direction.user_id);
    let mut s = vec!["comptabilite.parametrer", "comptabilite.saisir", "comptabilite.valider"];
    s.extend_from_slice(droits_sec);
    donner(ent, etab, sec, &s).await;
    if !droits_compta.is_empty() {
        donner(ent, etab, compta, droits_compta).await;
    }
    if !droits_dir.is_empty() {
        donner(ent, etab, dir, droits_dir).await;
    }
    ent.cg_creer_entite_a(
        etab,
        sec,
        SEC,
        &CreerEntiteBody {
            raison_sociale: "OGEC de test".into(),
            siren: Some("123456789".into()),
            regime: None,
            seuil_double_validation_centimes: Some(5_000_000),
        },
        t(9, 9),
    )
    .await
    .unwrap();
    let ex =
        ent.cg_ouvrir_exercice_a(etab, sec, SEC, &OuvrirExerciceBody { du: d(2026, 9, 1), au: d(2027, 8, 31) }, t(9, 9)).await.unwrap();
    Ach { etab, sec, compta, dir, exercice: ex.id }
}

pub(crate) fn nouveau_fournisseur(nom: &str, siren: Option<&str>) -> CreerFournisseurBody {
    CreerFournisseurBody { raison_sociale: nom.into(), siren: siren.map(Into::into), ..Default::default() }
}

pub(crate) async fn fournisseur(ent: &PgEnt, c: &Ach, nom: &str, siren: Option<&str>) -> FournisseurDto {
    ent.cg_creer_fournisseur_a(c.etab, c.sec, SEC, &nouveau_fournisseur(nom, siren), t(10, 9)).await.unwrap().fournisseur
}

/// Fournisseur prêt à être payé : contact connu, IBAN proposé par `sec`, contre-appelé, validé par `dir`, carence écoulée.
pub(crate) async fn fournisseur_payable(ent: &PgEnt, c: &Ach, nom: &str, siren: Option<&str>, iban: &str, tel: &str) -> FournisseurDto {
    let f = fournisseur(ent, c, nom, siren).await;
    ent.cg_ajouter_contact_fournisseur_a(
        c.etab,
        c.sec,
        SEC,
        f.id,
        &AjouterContactBody {
            nom: "Service comptable".into(),
            fonction: None,
            courriel: None,
            telephone: Some(tel.into()),
            principal: true,
        },
        t(10, 10),
    )
    .await
    .unwrap();
    let p = ent
        .cg_proposer_iban_a(
            c.etab,
            c.sec,
            SEC,
            f.id,
            &ProposerIbanBody { iban: iban.into(), bic: Some("AGRIFRPP".into()), titulaire: nom.into(), rib_reference: None },
            t(10, 11),
        )
        .await
        .unwrap();
    ent.cg_contre_appel_iban_a(
        c.etab,
        c.sec,
        SEC,
        p.banque.id,
        &ContreAppelBody { numero: tel.into(), note: "RIB confirmé par téléphone".into() },
        t(10, 12),
    )
    .await
    .unwrap();
    ent.cg_valider_iban_a(c.etab, c.dir, DIR, p.banque.id, t(10, 13)).await.unwrap();
    ent.cg_fournisseur_a(c.etab, c.sec, SEC, f.id).await.unwrap().fournisseur
}

#[tokio::test(flavor = "multi_thread")]
async fn cg5_droits_et_reglages() {
    let Some((ent, cast)) = labo().await else { return };
    let c = cadre_achats(&ent, &cast, &["fournisseurs.gerer"], &["fournisseurs.iban.valider"], &[]).await;
    // Sans droit : la comptabilité n'a rien (aucun rôle par défaut).
    interdit(ent.cg_fournisseurs_a(c.etab, c.compta, COMPTA, &FiltreFournisseurs::default()).await);
    interdit(ent.cg_creer_fournisseur_a(c.etab, c.dir, DIR, &nouveau_fournisseur("X", None), t(10, 9)).await);
    interdit(ent.cg_valider_iban_a(c.etab, c.sec, SEC, Uuid::new_v4(), t(10, 9)).await);
    // Réglages par défaut puis modification bornée (comptabilite.parametrer).
    let p = ent.cg_achat_parametre_a(c.etab, c.sec, SEC).await.unwrap();
    assert_eq!((p.carence_iban_jours, p.seuil_devis_centimes, p.horizon_lot_jours), (5, 150_000, 15));
    invalide(
        ent.cg_achat_parametre_modifier_a(
            c.etab,
            c.sec,
            SEC,
            &ModifierAchatParametreBody { carence_iban_jours: Some(61), ..Default::default() },
            t(10, 9),
        )
        .await,
    );
    invalide(
        ent.cg_achat_parametre_modifier_a(
            c.etab,
            c.sec,
            SEC,
            &ModifierAchatParametreBody { seuil_devis_centimes: Some(0), ..Default::default() },
            t(10, 9),
        )
        .await,
    );
    interdit(ent.cg_achat_parametre_modifier_a(c.etab, c.dir, DIR, &ModifierAchatParametreBody::default(), t(10, 9)).await);
    let p = ent
        .cg_achat_parametre_modifier_a(
            c.etab,
            c.sec,
            SEC,
            &ModifierAchatParametreBody { carence_iban_jours: Some(2), seuil_lot_double_centimes: Some(200_000), ..Default::default() },
            t(10, 9),
        )
        .await
        .unwrap();
    assert_eq!((p.carence_iban_jours, p.seuil_lot_double_centimes, p.seuil_devis_centimes), (2, 200_000, 150_000));
}

#[tokio::test(flavor = "multi_thread")]
async fn cg5_categories_achat() {
    let Some((ent, cast)) = labo().await else { return };
    let c = cadre_achats(&ent, &cast, &["fournisseurs.gerer"], &[], &[]).await;
    let l = ent.cg_initialiser_categories_achat_a(c.etab, c.sec, SEC, t(10, 9)).await.unwrap();
    assert!(
        l.len() >= 10
            && l.iter().any(|k| k.code == "INFORMATIQUE" && k.immobilisation)
            && l.iter().any(|k| k.code == "ENERGIE" && !k.immobilisation)
    );
    // Idempotent.
    assert_eq!(ent.cg_initialiser_categories_achat_a(c.etab, c.sec, SEC, t(10, 9)).await.unwrap().len(), l.len());
    // Un compte de tiers (classe 4) ou de banque (5) n'est pas une catégorie d'achat ; code invalide ; doublon de code.
    invalide(
        ent.cg_creer_categorie_achat_a(
            c.etab,
            c.sec,
            SEC,
            &CreerCategorieAchatBody { code: "BANQUE".into(), libelle: "Banque".into(), compte_numero: "512000".into() },
            t(10, 9),
        )
        .await,
    );
    invalide(
        ent.cg_creer_categorie_achat_a(
            c.etab,
            c.sec,
            SEC,
            &CreerCategorieAchatBody { code: "x".into(), libelle: "Banque".into(), compte_numero: "606400".into() },
            t(10, 9),
        )
        .await,
    );
    en_conflit(
        ent.cg_creer_categorie_achat_a(
            c.etab,
            c.sec,
            SEC,
            &CreerCategorieAchatBody { code: "ENERGIE".into(), libelle: "Autre".into(), compte_numero: "606100".into() },
            t(10, 9),
        )
        .await,
    );
    let k = ent
        .cg_creer_categorie_achat_a(
            c.etab,
            c.sec,
            SEC,
            &CreerCategorieAchatBody { code: "SORTIES".into(), libelle: "Sorties".into(), compte_numero: "624800".into() },
            t(10, 9),
        )
        .await
        .unwrap();
    ent.cg_desactiver_categorie_achat_a(c.etab, c.sec, SEC, k.id, t(10, 10)).await.unwrap();
    // Une catégorie désactivée ne se choisit plus.
    invalide(
        ent.cg_creer_fournisseur_a(
            c.etab,
            c.sec,
            SEC,
            &CreerFournisseurBody { categorie_code: Some("SORTIES".into()), ..nouveau_fournisseur("Autocars", None) },
            t(10, 9),
        )
        .await,
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn cg5_fiche_doublons_blocage() {
    let Some((ent, cast)) = labo().await else { return };
    let c = cadre_achats(&ent, &cast, &["fournisseurs.gerer"], &["fournisseurs.gerer"], &[]).await;
    ent.cg_initialiser_categories_achat_a(c.etab, c.sec, SEC, t(10, 9)).await.unwrap();
    invalide(ent.cg_creer_fournisseur_a(c.etab, c.sec, SEC, &nouveau_fournisseur("Papeterie", Some("732829321")), t(10, 9)).await);
    invalide(
        ent.cg_creer_fournisseur_a(
            c.etab,
            c.sec,
            SEC,
            &CreerFournisseurBody { siret: Some("73282932000075".into()), ..nouveau_fournisseur("Papeterie", None) },
            t(10, 9),
        )
        .await,
    );
    invalide(ent.cg_creer_fournisseur_a(c.etab, c.sec, SEC, &nouveau_fournisseur("   ", None), t(10, 9)).await);
    invalide(
        ent.cg_creer_fournisseur_a(
            c.etab,
            c.sec,
            SEC,
            &CreerFournisseurBody { courriel: Some("pas un courriel".into()), ..nouveau_fournisseur("Papeterie", None) },
            t(10, 9),
        )
        .await,
    );
    let d1 = ent
        .cg_creer_fournisseur_a(
            c.etab,
            c.sec,
            SEC,
            &CreerFournisseurBody {
                siret: Some("732 829 320 00074".into()),
                tva_intracom: Some("fr 40 303265045".into()),
                categorie_code: Some("FOURN_ADMIN".into()),
                telephone: Some("02 35 00 00 01".into()),
                ..nouveau_fournisseur("Papeterie Éco-Plus", None)
            },
            t(10, 9),
        )
        .await
        .unwrap();
    let f = d1.fournisseur;
    assert_eq!(f.numero, "F000001");
    assert_eq!(f.siren.as_deref(), Some("732829320"), "le SIREN se déduit du SIRET");
    assert_eq!(f.tva_intracom.as_deref(), Some("FR40303265045"));
    assert_eq!(
        (f.categorie_code.as_deref(), f.delai_reglement_jours, f.telephone.as_deref()),
        (Some("FOURN_ADMIN"), 30, Some("0235000001"))
    );
    // Le moteur d'écritures reçoit un tiers « fournisseur » sur le collectif 401000 : aucun nom dedans (R-CG21).
    let (type_t, collectif): (String, String) = sqlx::query_as(
        "SELECT t.type, c.numero FROM ent_cg_tiers t JOIN ent_cg_compte c ON c.etablissement_id = t.etablissement_id AND c.id = t.compte_collectif_id \
          WHERE t.etablissement_id = $1 AND t.numero = 'F000001'",
    )
    .bind(c.etab)
    .fetch_one(ent.pool_verif())
    .await
    .unwrap();
    assert_eq!((type_t.as_str(), collectif.as_str()), ("fournisseur", "401000"));
    // Doublon : même nom (sans accent ni ponctuation) ou même SIREN → refusé, puis confirmé.
    en_conflit(ent.cg_creer_fournisseur_a(c.etab, c.sec, SEC, &nouveau_fournisseur("PAPETERIE ECO PLUS", None), t(10, 9)).await);
    en_conflit(ent.cg_creer_fournisseur_a(c.etab, c.sec, SEC, &nouveau_fournisseur("Autre nom", Some("732829320")), t(10, 9)).await);
    let d2 = ent
        .cg_creer_fournisseur_a(
            c.etab,
            c.sec,
            SEC,
            &CreerFournisseurBody { ignorer_doublon: true, ..nouveau_fournisseur("Autre nom", Some("732829320")) },
            t(10, 9),
        )
        .await
        .unwrap();
    assert_eq!(d2.fournisseur.numero, "F000002");
    assert_eq!(d2.doublons.iter().map(|x| x.critere.as_str()).collect::<Vec<_>>(), vec!["siren"]);
    let paires = ent.cg_fournisseurs_doublons_a(c.etab, c.sec, SEC).await.unwrap();
    assert_eq!(paires.len(), 1);
    // Modification : la raison sociale change, un champ vidé s'efface, le SIREN reste contrôlé.
    let m = ent
        .cg_modifier_fournisseur_a(
            c.etab,
            c.sec,
            SEC,
            f.id,
            &ModifierFournisseurBody {
                raison_sociale: Some("Papeterie du Centre".into()),
                telephone: Some(String::new()),
                ville: Some("Rouen".into()),
                ..Default::default()
            },
            t(10, 10),
        )
        .await
        .unwrap();
    assert_eq!(
        (m.fournisseur.raison_sociale.as_str(), m.fournisseur.telephone.as_deref(), m.fournisseur.ville.as_deref()),
        ("Papeterie du Centre", None, Some("Rouen"))
    );
    invalide(
        ent.cg_modifier_fournisseur_a(
            c.etab,
            c.sec,
            SEC,
            f.id,
            &ModifierFournisseurBody { siren: Some("111111111".into()), ..Default::default() },
            t(10, 10),
        )
        .await,
    );
    // Recherche.
    let l =
        ent.cg_fournisseurs_a(c.etab, c.sec, SEC, &FiltreFournisseurs { q: Some("centre".into()), ..Default::default() }).await.unwrap();
    assert_eq!(l.len(), 1);
    // Blocage : motif obligatoire, levé par une AUTRE personne (R-CG23).
    invalide(ent.cg_bloquer_fournisseur_a(c.etab, c.sec, SEC, f.id, &MotifBody { motif: "  ".into() }, t(10, 11)).await);
    let b = ent.cg_bloquer_fournisseur_a(c.etab, c.sec, SEC, f.id, &MotifBody { motif: "liquidation".into() }, t(10, 11)).await.unwrap();
    assert_eq!(b.etat, "bloque");
    en_conflit(ent.cg_bloquer_fournisseur_a(c.etab, c.sec, SEC, f.id, &MotifBody { motif: "encore".into() }, t(10, 11)).await);
    en_conflit(ent.cg_debloquer_fournisseur_a(c.etab, c.sec, SEC, f.id, t(10, 12)).await);
    assert_eq!(ent.cg_debloquer_fournisseur_a(c.etab, c.dir, DIR, f.id, t(10, 12)).await.unwrap().etat, "actif");
    // Archivage ; un fournisseur archivé ne change plus ; jamais de suppression en base.
    ent.cg_archiver_fournisseur_a(c.etab, c.sec, SEC, d2.fournisseur.id, t(10, 13)).await.unwrap();
    en_conflit(ent.cg_modifier_fournisseur_a(c.etab, c.sec, SEC, d2.fournisseur.id, &ModifierFournisseurBody::default(), t(10, 14)).await);
    let suppression = sqlx::query("DELETE FROM ent_cg_fournisseur WHERE etablissement_id = $1 AND id = $2")
        .bind(c.etab)
        .bind(f.id)
        .execute(ent.pool_verif())
        .await;
    assert!(suppression.is_err(), "un fournisseur ne se supprime jamais");
    // Cloisonnement : le journal des gestes porte les gestes, jamais de donnée.
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM ent_cg_geste WHERE etablissement_id = $1 AND action IN ('fournisseur_cree', 'fournisseur_bloque', 'fournisseur_debloque')")
        .bind(c.etab)
        .fetch_one(ent.pool_verif())
        .await
        .unwrap();
    assert_eq!(n, 4);
}

#[tokio::test(flavor = "multi_thread")]
async fn cg5_iban_circuit_complet() {
    let Some((ent, cast)) = labo().await else { return };
    let c = cadre_achats(&ent, &cast, &["fournisseurs.gerer"], &["fournisseurs.iban.valider"], &[]).await;
    let f = fournisseur(&ent, &c, "Énergie Plus", Some("732829320")).await;
    // Un contact connu AVANT la proposition ; un autre ajouté APRÈS (le numéro du courrier suspect).
    ent.cg_ajouter_contact_fournisseur_a(
        c.etab,
        c.sec,
        SEC,
        f.id,
        &AjouterContactBody {
            nom: "Compta".into(),
            fonction: Some("comptable".into()),
            courriel: None,
            telephone: Some("02 35 11 22 33".into()),
            principal: true,
        },
        t(10, 9),
    )
    .await
    .unwrap();
    invalide(
        ent.cg_ajouter_contact_fournisseur_a(
            c.etab,
            c.sec,
            SEC,
            f.id,
            &AjouterContactBody { nom: "Sans moyen".into(), fonction: None, courriel: None, telephone: None, principal: false },
            t(10, 9),
        )
        .await,
    );
    let prop = |iban: &str| ProposerIbanBody {
        iban: iban.into(),
        bic: Some("agrifrpp".into()),
        titulaire: "Énergie Plus SAS".into(),
        rib_reference: Some("coffre/rib-001".into()),
    };
    invalide(ent.cg_proposer_iban_a(c.etab, c.sec, SEC, f.id, &prop("FR76 3000 6000 0112 3456 7890 180"), t(10, 10)).await);
    invalide(
        ent.cg_proposer_iban_a(c.etab, c.sec, SEC, f.id, &ProposerIbanBody { bic: Some("XY".into()), ..prop(IBAN_A) }, t(10, 10)).await,
    );
    interdit(ent.cg_proposer_iban_a(c.etab, c.dir, DIR, f.id, &prop(IBAN_A), t(10, 10)).await);
    let p1 = ent.cg_proposer_iban_a(c.etab, c.sec, SEC, f.id, &prop(IBAN_A), t(10, 10)).await.unwrap();
    assert!(p1.alertes.is_empty());
    assert_eq!((p1.banque.etat.as_str(), p1.banque.iban_masque.as_str()), ("en_attente", "FR•• •••• •••• 0189"));
    // En base : rien en clair, ni l'IBAN, ni le BIC, ni le titulaire.
    let (iban_s, bic_s, tit_s, empreinte): (String, String, String, String) = sqlx::query_as(
        "SELECT iban_chiffre, bic_chiffre, titulaire_chiffre, iban_empreinte FROM ent_cg_fournisseur_banque WHERE etablissement_id = $1 AND id = $2",
    )
    .bind(c.etab)
    .bind(p1.banque.id)
    .fetch_one(ent.pool_verif())
    .await
    .unwrap();
    for v in [&iban_s, &bic_s, &tit_s] {
        assert!(v.starts_with("enc:v1:"), "{v}");
    }
    assert!(!iban_s.contains("30006000") && !bic_s.contains("AGRIFRPP") && !tit_s.contains("Plus"));
    assert_eq!(empreinte.len(), 64);
    // L'IBAN d'une ligne ne se réécrit jamais en base.
    let r = sqlx::query("UPDATE ent_cg_fournisseur_banque SET iban_masque = 'FR•• 0000' WHERE etablissement_id = $1 AND id = $2")
        .bind(c.etab)
        .bind(p1.banque.id)
        .execute(ent.pool_verif())
        .await;
    assert!(r.is_err());
    // Validation impossible sans contre-appel, puis sans être une autre personne.
    en_conflit(ent.cg_valider_iban_a(c.etab, c.dir, DIR, p1.banque.id, t(10, 11)).await);
    // Contre-appel : un numéro inconnu, ou celui d'un contact ajouté après la proposition, est refusé (R-CG26).
    let contre = |n: &str| ContreAppelBody { numero: n.into(), note: "RIB confirmé".into() };
    en_conflit(ent.cg_contre_appel_iban_a(c.etab, c.sec, SEC, p1.banque.id, &contre("0600000000"), t(10, 11)).await);
    ent.cg_ajouter_contact_fournisseur_a(
        c.etab,
        c.sec,
        SEC,
        f.id,
        &AjouterContactBody {
            nom: "Courrier".into(),
            fonction: None,
            courriel: None,
            telephone: Some("0699999999".into()),
            principal: false,
        },
        t(10, 11),
    )
    .await
    .unwrap();
    en_conflit(ent.cg_contre_appel_iban_a(c.etab, c.sec, SEC, p1.banque.id, &contre("0699999999"), t(10, 12)).await);
    invalide(
        ent.cg_contre_appel_iban_a(
            c.etab,
            c.sec,
            SEC,
            p1.banque.id,
            &ContreAppelBody { numero: "0235112233".into(), note: " ".into() },
            t(10, 12),
        )
        .await,
    );
    let ca = ent.cg_contre_appel_iban_a(c.etab, c.sec, SEC, p1.banque.id, &contre("02 35 11 22 33"), t(10, 12)).await.unwrap();
    assert_eq!((ca.contre_appel_par_user_id, ca.contre_appel_le), (Some(c.sec), Some(t(10, 12))));
    // Le proposant ne valide pas son propre IBAN, même avec le droit (R-CG23).
    donner(&ent, c.etab, c.sec, &["fournisseurs.iban.valider"]).await;
    en_conflit(ent.cg_valider_iban_a(c.etab, c.sec, SEC, p1.banque.id, t(10, 13)).await);
    interdit(ent.cg_valider_iban_a(c.etab, c.compta, COMPTA, p1.banque.id, t(10, 13)).await);
    let v1 = ent.cg_valider_iban_a(c.etab, c.dir, DIR, p1.banque.id, t(10, 13)).await.unwrap();
    assert_eq!((v1.etat.as_str(), v1.decide_par_user_id), ("valide", Some(c.dir)));
    // Carence de 5 jours (réglage par défaut) : aucun paiement avant le 15 décembre.
    assert_eq!(v1.carence_fin, Some(d(2026, 12, 15)));
    let mut tx = ent.pool_verif().acquire().await.unwrap();
    assert!(crate::comptabilite_fournisseurs::iban_payable(&mut tx, c.etab, f.id, d(2026, 12, 14)).await.unwrap().is_none());
    let pay = crate::comptabilite_fournisseurs::iban_payable(&mut tx, c.etab, f.id, d(2026, 12, 15))
        .await
        .unwrap()
        .expect("payable après la carence");
    assert_eq!(
        (pay.iban.as_str(), pay.bic.as_deref(), pay.titulaire.as_str(), pay.propose_par, pay.decide_par),
        ("FR7630006000011234567890189", Some("AGRIFRPP"), "Énergie Plus SAS", c.sec, c.dir)
    );
    drop(tx);
    // Changement d'IBAN : le même IBAN est refusé ; l'ancien reste payable jusqu'à la décision ; une nouvelle proposition remplace l'en-attente.
    en_conflit(ent.cg_proposer_iban_a(c.etab, c.sec, SEC, f.id, &prop(IBAN_A), t(16, 9)).await);
    let p2 = ent.cg_proposer_iban_a(c.etab, c.sec, SEC, f.id, &prop(IBAN_B), t(16, 10)).await.unwrap();
    assert!(p2.alertes.contains(&"changement_d_iban_paiements_suspendus_jusqu_a_la_decision".to_string()));
    let p3 = ent.cg_proposer_iban_a(c.etab, c.sec, SEC, f.id, &prop(IBAN_C), t(16, 11)).await.unwrap();
    let detail = ent.cg_fournisseur_a(c.etab, c.sec, SEC, f.id).await.unwrap();
    assert_eq!(detail.fournisseur.iban_valide_masque.as_deref(), Some("FR•• •••• •••• 0189"));
    assert!(detail.fournisseur.iban_en_attente);
    let etats: Vec<(&str, &str)> = detail.banques.iter().map(|b| (b.iban_masque.as_str(), b.etat.as_str())).collect();
    assert!(
        etats.contains(&("DE•• •••• •••• 3000", "remplace")) || etats.iter().any(|(m, e)| m.starts_with("DE") && *e == "remplace"),
        "{etats:?}"
    );
    // Refus motivé ; l'IBAN validé reste celui des paiements.
    invalide(ent.cg_refuser_iban_a(c.etab, c.dir, DIR, p3.banque.id, &MotifBody { motif: String::new() }, t(16, 12)).await);
    let r = ent.cg_refuser_iban_a(c.etab, c.dir, DIR, p3.banque.id, &MotifBody { motif: "RIB non signé".into() }, t(16, 12)).await.unwrap();
    assert_eq!((r.etat.as_str(), r.motif_decision.as_deref()), ("refuse", Some("RIB non signé")));
    en_conflit(ent.cg_refuser_iban_a(c.etab, c.dir, DIR, p3.banque.id, &MotifBody { motif: "encore".into() }, t(16, 13)).await);
    let mut tx = ent.pool_verif().acquire().await.unwrap();
    assert_eq!(
        crate::comptabilite_fournisseurs::iban_payable(&mut tx, c.etab, f.id, d(2026, 12, 20)).await.unwrap().unwrap().iban,
        "FR7630006000011234567890189"
    );
    drop(tx);
    // Nouveau cycle complet : l'ancien IBAN passe « remplacé », le nouveau attend sa carence.
    let p4 = ent.cg_proposer_iban_a(c.etab, c.sec, SEC, f.id, &prop(IBAN_B), t(17, 9)).await.unwrap();
    ent.cg_contre_appel_iban_a(c.etab, c.sec, SEC, p4.banque.id, &contre("0235112233"), t(17, 10)).await.unwrap();
    let v4 = ent.cg_valider_iban_a(c.etab, c.dir, DIR, p4.banque.id, t(17, 11)).await.unwrap();
    assert_eq!(v4.carence_fin, Some(d(2026, 12, 22)));
    let mut tx = ent.pool_verif().acquire().await.unwrap();
    assert!(
        crate::comptabilite_fournisseurs::iban_payable(&mut tx, c.etab, f.id, d(2026, 12, 21)).await.unwrap().is_none(),
        "carence du nouvel IBAN"
    );
    assert_eq!(
        crate::comptabilite_fournisseurs::iban_payable(&mut tx, c.etab, f.id, d(2026, 12, 22)).await.unwrap().unwrap().iban,
        "DE89370400440532013000"
    );
    drop(tx);
    let un_seul_valide: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ent_cg_fournisseur_banque WHERE etablissement_id = $1 AND fournisseur_id = $2 AND etat = 'valide'",
    )
    .bind(c.etab)
    .bind(f.id)
    .fetch_one(ent.pool_verif())
    .await
    .unwrap();
    assert_eq!(un_seul_valide, 1);
    // Un IBAN déjà connu chez un autre fournisseur est signalé (fraude par détournement).
    let g = fournisseur(&ent, &c, "Autre Société", Some("552100554")).await;
    let alerte = ent.cg_proposer_iban_a(c.etab, c.sec, SEC, g.id, &prop(IBAN_B), t(18, 9)).await.unwrap();
    assert_eq!(alerte.alertes, vec!["iban_deja_connu_chez_un_autre_fournisseur".to_string()]);
    assert!(ent.cg_fournisseurs_doublons_a(c.etab, c.sec, SEC).await.unwrap().iter().any(|(a, _)| a.critere == "iban"));
    // Fournisseur bloqué : plus de coordonnées payables.
    ent.cg_bloquer_fournisseur_a(c.etab, c.sec, SEC, f.id, &MotifBody { motif: "litige".into() }, t(18, 10)).await.unwrap();
    let mut tx = ent.pool_verif().acquire().await.unwrap();
    assert!(crate::comptabilite_fournisseurs::iban_payable(&mut tx, c.etab, f.id, d(2027, 1, 10)).await.unwrap().is_none());
    drop(tx);
    // Journal : jamais d'IBAN, ni dans le détail d'un geste.
    let fuite: i64 = sqlx::query_scalar("SELECT count(*) FROM ent_cg_geste WHERE etablissement_id = $1 AND detail ILIKE '%FR76%'")
        .bind(c.etab)
        .fetch_one(ent.pool_verif())
        .await
        .unwrap();
    assert_eq!(fuite, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn cg5_vigilance() {
    let Some((ent, cast)) = labo().await else { return };
    let c = cadre_achats(&ent, &cast, &["fournisseurs.gerer"], &[], &[]).await;
    let f = fournisseur(&ent, &c, "Sous-traitant", None).await;
    let att = |type_: &str, e: NaiveDate, ech: NaiveDate| SaisirVigilanceBody {
        type_attestation: type_.into(),
        emise_le: e,
        echeance: ech,
        reference: None,
    };
    invalide(ent.cg_saisir_vigilance_a(c.etab, c.sec, SEC, f.id, &att("inconnu", d(2026, 6, 1), d(2026, 12, 1)), t(10, 9)).await);
    invalide(ent.cg_saisir_vigilance_a(c.etab, c.sec, SEC, f.id, &att("urssaf", d(2026, 6, 1), d(2026, 5, 1)), t(10, 9)).await);
    ent.cg_saisir_vigilance_a(c.etab, c.sec, SEC, f.id, &att("urssaf", d(2026, 1, 1), d(2026, 6, 30)), t(10, 9)).await.unwrap();
    let l = ent.cg_saisir_vigilance_a(c.etab, c.sec, SEC, f.id, &att("fiscale", d(2026, 11, 1), d(2027, 5, 1)), t(10, 9)).await.unwrap();
    assert_eq!(l.len(), 2);
    assert!(l.iter().find(|v| v.type_attestation == "urssaf").unwrap().expiree);
    // La dernière attestation d'un type fait foi : la nouvelle remplace l'échue.
    let l = ent.cg_saisir_vigilance_a(c.etab, c.sec, SEC, f.id, &att("urssaf", d(2026, 12, 1), d(2027, 6, 1)), t(10, 9)).await.unwrap();
    assert_eq!(l.len(), 2);
    assert!(l.iter().all(|v| !v.expiree));
    // Échéances : la fiscale du 1er mai 2027 ne figure pas à 100 jours, elle figure à 150 (l'URSSAF du 1er juin, non).
    assert!(ent.cg_vigilances_a_echoir_a(c.etab, c.sec, SEC, 100, t(10, 9)).await.unwrap().is_empty());
    let a = ent.cg_vigilances_a_echoir_a(c.etab, c.sec, SEC, 150, t(10, 9)).await.unwrap();
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].echeance, d(2027, 5, 1) + Duration::days(0));
    invalide(ent.cg_vigilances_a_echoir_a(c.etab, c.sec, SEC, 400, t(10, 9)).await);
}
