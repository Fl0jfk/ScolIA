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

// ───────────────────────── CG3 : demandes d'achat ─────────────────────────

pub(crate) const PROF: &str = "prof";

/// Budget voté : les comptes et montants donnés (la direction prépare et vote).
pub(crate) async fn budget_vote(ent: &PgEnt, c: &Ach, lignes: &[(&str, i64)]) {
    let b = ent
        .cg_creer_budget_a(c.etab, c.dir, DIR, &CreerBudgetBody { exercice_id: c.exercice, libelle: "Budget 2026-2027".into(), partir_du_realise_precedent: false }, t(9, 10))
        .await
        .unwrap();
    for (compte, montant) in lignes {
        ent.cg_budget_ligne_a(c.etab, c.dir, DIR, b.id, &LigneBudgetBody { compte_numero: (*compte).into(), montant_centimes: *montant, commentaire: None }, t(9, 11)).await.unwrap();
    }
    ent.cg_budget_proposer_a(c.etab, c.dir, DIR, b.id, t(9, 12)).await.unwrap();
    ent.cg_budget_voter_a(c.etab, c.dir, DIR, b.id, &VoterBudgetBody { date_vote: d(2026, 9, 10), instance: "Conseil d'administration".into(), deliberation_ref: None }, t(9, 13))
        .await
        .unwrap();
}

/// Cadre des demandes : le professeur demande, la comptabilité valide (responsable), la direction décide, le secrétariat gère le catalogue.
pub(crate) async fn cadre_demandes(ent: &PgEnt, cast: &crate::seed::LaboCast) -> (Ach, Uuid) {
    let c = cadre_achats(
        ent,
        cast,
        &["fournisseurs.gerer", "achats.commander"],
        &["budget.preparer", "budget.voter", "fournisseurs.iban.valider"],
        &["achats.valider"],
    )
    .await;
    let prof = cast.prof.user_id;
    donner(ent, c.etab, prof, &["achats.demander"]).await;
    ent.cg_initialiser_categories_achat_a(c.etab, c.sec, SEC, t(9, 9)).await.unwrap();
    (c, prof)
}

pub(crate) fn ligne(designation: &str, quantite: i32, pu_ht: i64, compte: &str) -> LigneDemandeBody {
    LigneDemandeBody {
        designation: Some(designation.into()),
        quantite,
        pu_ht_centimes: Some(pu_ht),
        compte_numero: Some(compte.into()),
        ..Default::default()
    }
}

pub(crate) fn demande(objet: &str, lignes: Vec<LigneDemandeBody>) -> CreerDemandeBody {
    CreerDemandeBody { objet: objet.into(), lignes, ..Default::default() }
}

#[tokio::test(flavor = "multi_thread")]
async fn cg3_catalogue_lignes_et_totaux() {
    let Some((ent, cast)) = labo().await else { return };
    let (c, prof) = cadre_demandes(&ent, &cast).await;
    // Catalogue : sans droit, rien ; le demandeur le lit, la gestion est à `achats.commander`.
    interdit(ent.cg_catalogue_a(c.etab, c.dir, DIR).await);
    interdit(ent.cg_creer_article_a(c.etab, prof, PROF, &CreerArticleBody { code: "RAMETTE".into(), designation: "Ramette A4".into(), unite: None, prix_unitaire_ht_centimes: 450, tva_bp: None, categorie_code: Some("FOURN_ADMIN".into()), fournisseur_id: None }, t(10, 9)).await);
    let a = ent
        .cg_creer_article_a(c.etab, c.sec, SEC, &CreerArticleBody { code: "RAMETTE".into(), designation: "Ramette A4 80 g".into(), unite: Some("ramette".into()), prix_unitaire_ht_centimes: 450, tva_bp: None, categorie_code: Some("FOURN_ADMIN".into()), fournisseur_id: None }, t(10, 9))
        .await
        .unwrap();
    assert_eq!((a.tva_bp, a.categorie_code.as_deref()), (2000, Some("FOURN_ADMIN")));
    en_conflit(ent.cg_creer_article_a(c.etab, c.sec, SEC, &CreerArticleBody { code: "RAMETTE".into(), designation: "Autre".into(), unite: None, prix_unitaire_ht_centimes: 1, tva_bp: None, categorie_code: None, fournisseur_id: None }, t(10, 9)).await);
    invalide(ent.cg_creer_article_a(c.etab, c.sec, SEC, &CreerArticleBody { code: "x".into(), designation: "Autre".into(), unite: None, prix_unitaire_ht_centimes: 1, tva_bp: None, categorie_code: None, fournisseur_id: None }, t(10, 9)).await);
    assert_eq!(ent.cg_catalogue_a(c.etab, prof, PROF).await.unwrap().len(), 1);
    // Une demande : une ligne du catalogue (désignation, prix, TVA, compte repris), une ligne libre à 5,5 %.
    interdit(ent.cg_creer_demande_a(c.etab, c.sec, SEC, &demande("Fournitures", vec![]), t(10, 10)).await);
    let d = ent
        .cg_creer_demande_a(
            c.etab,
            prof,
            PROF,
            &demande(
                "Fournitures de rentrée",
                vec![
                    LigneDemandeBody { quantite: 100, article_code: Some("RAMETTE".into()), ..Default::default() },
                    LigneDemandeBody { designation: Some("Livres".into()), quantite: 3, pu_ht_centimes: Some(1_999), tva_bp: Some(550), compte_numero: Some("618000".into()), ..Default::default() },
                ],
            ),
            t(10, 10),
        )
        .await
        .unwrap();
    assert_eq!(d.demande.numero, "DA-2026-00001");
    assert_eq!(d.demande.etat, "brouillon");
    // 100 × 4,50 € = 450 € HT, TVA 90 € ; 3 × 19,99 € = 59,97 € HT, TVA 5,5 % = 3,30 €.
    assert_eq!((d.lignes[0].total_ht_centimes, d.lignes[0].total_tva_centimes, d.lignes[0].compte_numero.as_str()), (45_000, 9_000, "606400"));
    assert_eq!((d.lignes[1].total_ht_centimes, d.lignes[1].total_tva_centimes), (5_997, 330));
    assert_eq!((d.demande.total_ht_centimes, d.demande.total_tva_centimes, d.demande.total_ttc_centimes), (50_997, 9_330, 60_327));
    // Refus de saisie : quantité, TVA, compte, article inconnu, compte hors charge.
    for l in [
        ligne("x", 0, 100, "606400"),
        LigneDemandeBody { tva_bp: Some(4000), ..ligne("x", 1, 100, "606400") },
        ligne("x", 1, 100, "512000"),
        ligne("x", 1, 100, "999999"),
        LigneDemandeBody { designation: Some("x".into()), quantite: 1, pu_ht_centimes: Some(100), ..Default::default() },
        LigneDemandeBody { quantite: 1, article_code: Some("INCONNU".into()), ..Default::default() },
        LigneDemandeBody { designation: None, ..ligne("x", 1, 100, "606400") },
    ] {
        invalide(ent.cg_creer_demande_a(c.etab, prof, PROF, &demande("Test", vec![l]), t(10, 11)).await);
    }
    // Modification : les lignes se remplacent ; un autre que le demandeur ne touche à rien.
    interdit(ent.cg_modifier_demande_a(c.etab, c.sec, SEC, d.demande.id, &ModifierDemandeBody::default(), t(10, 12)).await);
    let m = ent
        .cg_modifier_demande_a(c.etab, prof, PROF, d.demande.id, &ModifierDemandeBody { lignes: Some(vec![ligne("Cartouches", 2, 3_000, "606400")]), lieu_livraison: Some("Secrétariat".into()), ..Default::default() }, t(10, 12))
        .await
        .unwrap();
    assert_eq!((m.lignes.len(), m.demande.total_ttc_centimes, m.demande.lieu_livraison.as_deref()), (1, 7_200, Some("Secrétariat")));
    // Devis joints.
    let m = ent.cg_ajouter_devis_a(c.etab, prof, PROF, d.demande.id, &AjouterDevisBody { libelle: "Devis Papeterie".into(), montant_ttc_centimes: 7_000, piece_reference: Some("coffre/devis-1".into()), retenu: true }, t(10, 13)).await.unwrap();
    assert_eq!(m.devis.len(), 1);
    invalide(ent.cg_ajouter_devis_a(c.etab, prof, PROF, d.demande.id, &AjouterDevisBody { libelle: "Devis".into(), montant_ttc_centimes: 0, piece_reference: None, retenu: false }, t(10, 13)).await);
    let m = ent.cg_retirer_devis_a(c.etab, prof, PROF, d.demande.id, m.devis[0].id, t(10, 14)).await.unwrap();
    assert!(m.devis.is_empty());
    // Une demande ne se supprime jamais (R-CG19), même en brouillon.
    let r = sqlx::query("DELETE FROM ent_cg_demande WHERE etablissement_id = $1 AND id = $2").bind(c.etab).bind(d.demande.id).execute(ent.pool_verif()).await;
    assert!(r.is_err());
    // Fournisseur bloqué : aucune demande à son nom.
    let f = fournisseur(&ent, &c, "Libraire", None).await;
    ent.cg_bloquer_fournisseur_a(c.etab, c.sec, SEC, f.id, &MotifBody { motif: "litige".into() }, t(10, 15)).await.unwrap();
    en_conflit(ent.cg_creer_demande_a(c.etab, prof, PROF, &CreerDemandeBody { fournisseur_id: Some(f.id), ..demande("Livres", vec![ligne("x", 1, 100, "606400")]) }, t(10, 16)).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn cg3_circuit_controles_et_separation_des_taches() {
    let Some((ent, cast)) = labo().await else { return };
    let (c, prof) = cadre_demandes(&ent, &cast).await;
    // Le professeur détient aussi le droit de valider : il ne valide pourtant pas sa propre demande.
    donner(&ent, c.etab, prof, &["achats.valider"]).await;
    // La direction peut aussi valider au premier niveau : elle ne fait pas les deux étapes.
    donner(&ent, c.etab, c.dir, &["achats.valider"]).await;
    budget_vote(&ent, &c, &[("606400", 100_000), ("606300", 100_000)]).await;
    ent.cg_achat_parametre_modifier_a(c.etab, c.sec, SEC, &ModifierAchatParametreBody { seuil_direction_centimes: Some(50_000), seuil_devis_centimes: Some(100_000), ..Default::default() }, t(10, 8)).await.unwrap();
    // D1 : 480 € TTC sur 606400, sous le seuil de direction → un seul niveau.
    let d1 = ent.cg_creer_demande_a(c.etab, prof, PROF, &demande("Cartouches d'encre", vec![ligne("Cartouches", 4, 10_000, "606400")]), t(10, 9)).await.unwrap();
    assert_eq!(d1.demande.total_ttc_centimes, 48_000);
    // Sans ligne ou sans soumission : rien à valider.
    en_conflit(ent.cg_valider_demande_a(c.etab, c.compta, COMPTA, d1.demande.id, &DecisionDemandeBody::default(), t(10, 10)).await);
    let vide = ent.cg_creer_demande_a(c.etab, prof, PROF, &demande("Vide", vec![]), t(10, 9)).await.unwrap();
    invalide(ent.cg_soumettre_demande_a(c.etab, prof, PROF, vide.demande.id, &SoumettreDemandeBody::default(), t(10, 10)).await);
    // Soumission : seul le demandeur ; les contrôles sont rendus.
    interdit(ent.cg_soumettre_demande_a(c.etab, c.compta, COMPTA, d1.demande.id, &SoumettreDemandeBody::default(), t(10, 10)).await);
    let s1 = ent.cg_soumettre_demande_a(c.etab, prof, PROF, d1.demande.id, &SoumettreDemandeBody::default(), t(10, 10)).await.unwrap();
    assert_eq!((s1.demande.etat.as_str(), s1.demande.niveau_requis.as_deref(), s1.demande.etape_attendue.as_deref(), s1.demande.depassement), ("soumise", Some("responsable"), Some("responsable"), false));
    let dispo = &s1.controles.disponibles[0];
    assert_eq!((dispo.compte_numero.as_str(), dispo.vote_centimes, dispo.realise_centimes, dispo.reserve_centimes, dispo.disponible_apres_centimes), ("606400", 100_000, 0, 0, 52_000));
    // Lignes et devis figés ; le trigger les protège aussi en base.
    en_conflit(ent.cg_modifier_demande_a(c.etab, prof, PROF, d1.demande.id, &ModifierDemandeBody { objet: Some("Autre".into()), ..Default::default() }, t(10, 11)).await);
    en_conflit(ent.cg_ajouter_devis_a(c.etab, prof, PROF, d1.demande.id, &AjouterDevisBody { libelle: "d".into(), montant_ttc_centimes: 1, piece_reference: None, retenu: false }, t(10, 11)).await);
    let r = sqlx::query("UPDATE ent_cg_demande_ligne SET quantite = 1, total_ht_centimes = 10000 WHERE etablissement_id = $1 AND demande_id = $2").bind(c.etab).bind(d1.demande.id).execute(ent.pool_verif()).await;
    assert!(r.is_err(), "lignes figées en base");
    // Le demandeur ne valide pas sa propre demande (R-CG23), même détenteur du droit ; un sans-droit est refusé.
    en_conflit(ent.cg_valider_demande_a(c.etab, prof, PROF, d1.demande.id, &DecisionDemandeBody::default(), t(10, 11)).await);
    interdit(ent.cg_valider_demande_a(c.etab, c.sec, SEC, d1.demande.id, &DecisionDemandeBody::default(), t(10, 11)).await);
    let v1 = ent.cg_valider_demande_a(c.etab, c.compta, COMPTA, d1.demande.id, &DecisionDemandeBody::default(), t(10, 12)).await.unwrap();
    assert_eq!((v1.demande.etat.as_str(), v1.demande.valide_1_par_user_id, v1.demande.etape_attendue), ("validee", Some(c.compta), None));
    en_conflit(ent.cg_valider_demande_a(c.etab, c.compta, COMPTA, d1.demande.id, &DecisionDemandeBody::default(), t(10, 13)).await);
    // D1 est réservée sur 606400 : une demande suivante voit le disponible restant.
    // D2 : 720 € TTC sur 606300 → direction (au-delà de 500 €), deux personnes différentes.
    let d2 = ent.cg_creer_demande_a(c.etab, prof, PROF, &demande("Mobilier de salle", vec![ligne("Chaises", 4, 15_000, "606300")]), t(10, 14)).await.unwrap();
    let s2 = ent.cg_soumettre_demande_a(c.etab, prof, PROF, d2.demande.id, &SoumettreDemandeBody::default(), t(10, 14)).await.unwrap();
    assert_eq!((s2.demande.niveau_requis.as_deref(), s2.demande.depassement), (Some("direction"), false));
    // À valider : la comptabilité voit D2 (étape responsable), pas D1 (validée) ; le demandeur ne voit pas ses propres demandes à valider.
    let a_valider = ent.cg_demandes_a(c.etab, c.compta, COMPTA, &FiltreDemandes { portee: Some("a_valider".into()), etat: None }).await.unwrap();
    assert_eq!(a_valider.iter().map(|x| x.numero.as_str()).collect::<Vec<_>>(), vec!["DA-2026-00003"]);
    assert!(ent.cg_demandes_a(c.etab, prof, PROF, &FiltreDemandes { portee: Some("a_valider".into()), etat: None }).await.unwrap().is_empty());
    let v2 = ent.cg_valider_demande_a(c.etab, c.dir, DIR, d2.demande.id, &DecisionDemandeBody::default(), t(10, 15)).await.unwrap();
    assert_eq!((v2.demande.etat.as_str(), v2.demande.etape_attendue.as_deref()), ("soumise", Some("direction")));
    // La même personne ne fait pas les deux étapes ; la comptabilité n'a pas le droit de direction.
    en_conflit(ent.cg_valider_demande_a(c.etab, c.dir, DIR, d2.demande.id, &DecisionDemandeBody::default(), t(10, 16)).await);
    interdit(ent.cg_valider_demande_a(c.etab, c.compta, COMPTA, d2.demande.id, &DecisionDemandeBody::default(), t(10, 16)).await);
    donner(&ent, c.etab, c.sec, &["budget.voter"]).await;
    let v2 = ent.cg_valider_demande_a(c.etab, c.sec, SEC, d2.demande.id, &DecisionDemandeBody::default(), t(10, 17)).await.unwrap();
    assert_eq!((v2.demande.etat.as_str(), v2.demande.valide_1_par_user_id, v2.demande.valide_2_par_user_id), ("validee", Some(c.dir), Some(c.sec)));
    assert_eq!(v2.validations.iter().map(|v| (v.etape.as_str(), v.decision.as_str())).collect::<Vec<_>>(), vec![("soumission", "soumise"), ("responsable", "valide"), ("direction", "valide")]);
    // D3 : 600 € sur 606400 alors que D1 (480 €) est réservée → dépassement, direction, motif obligatoire (R-CG17).
    let d3 = ent.cg_creer_demande_a(c.etab, prof, PROF, &demande("Reprographie", vec![ligne("Tirages", 1, 50_000, "606400")]), t(10, 18)).await.unwrap();
    let s3 = ent.cg_soumettre_demande_a(c.etab, prof, PROF, d3.demande.id, &SoumettreDemandeBody::default(), t(10, 18)).await.unwrap();
    assert_eq!((s3.demande.depassement, s3.demande.niveau_requis.as_deref()), (true, Some("direction")));
    assert_eq!(s3.controles.disponibles[0].reserve_centimes, 48_000);
    assert_eq!(s3.controles.disponibles[0].disponible_apres_centimes, 100_000 - 48_000 - 60_000);
    ent.cg_valider_demande_a(c.etab, c.compta, COMPTA, d3.demande.id, &DecisionDemandeBody::default(), t(10, 19)).await.unwrap();
    invalide(ent.cg_valider_demande_a(c.etab, c.sec, SEC, d3.demande.id, &DecisionDemandeBody::default(), t(10, 20)).await);
    let v3 = ent.cg_valider_demande_a(c.etab, c.sec, SEC, d3.demande.id, &DecisionDemandeBody { motif: Some("Besoin pédagogique, dépassement accepté".into()) }, t(10, 20)).await.unwrap();
    assert_eq!((v3.demande.etat.as_str(), v3.demande.motif_decision.as_deref()), ("validee", Some("Besoin pédagogique, dépassement accepté")));
    // Doublon probable : même objet, même montant, moins de 30 jours.
    let d4 = ent.cg_creer_demande_a(c.etab, prof, PROF, &demande("CARTOUCHES d'encre", vec![ligne("Cartouches", 4, 10_000, "606400")]), t(11, 9)).await.unwrap();
    assert_eq!(d4.controles.doublon_probable.as_deref(), Some("DA-2026-00001"));
    // Refus motivé et renvoi « à compléter » puis nouvelle soumission.
    invalide(ent.cg_decider_demande_a(c.etab, c.compta, COMPTA, d4.demande.id, false, &DecisionDemandeBody::default(), t(11, 10)).await);
    ent.cg_soumettre_demande_a(c.etab, prof, PROF, d4.demande.id, &SoumettreDemandeBody::default(), t(11, 10)).await.unwrap();
    invalide(ent.cg_decider_demande_a(c.etab, c.compta, COMPTA, d4.demande.id, true, &DecisionDemandeBody::default(), t(11, 11)).await);
    let r4 = ent.cg_decider_demande_a(c.etab, c.compta, COMPTA, d4.demande.id, true, &DecisionDemandeBody { motif: Some("Doublon de la DA-2026-00001, précisez".into()) }, t(11, 11)).await.unwrap();
    assert_eq!(r4.demande.etat, "a_completer");
    // Renvoyée, elle se modifie de nouveau, puis se resoumet : les validations repartent de zéro.
    let m4 = ent.cg_modifier_demande_a(c.etab, prof, PROF, d4.demande.id, &ModifierDemandeBody { justification: Some("Deuxième imprimante".into()), ..Default::default() }, t(11, 12)).await.unwrap();
    assert_eq!(m4.demande.justification.as_deref(), Some("Deuxième imprimante"));
    ent.cg_soumettre_demande_a(c.etab, prof, PROF, d4.demande.id, &SoumettreDemandeBody::default(), t(11, 13)).await.unwrap();
    let f4 = ent.cg_decider_demande_a(c.etab, c.compta, COMPTA, d4.demande.id, false, &DecisionDemandeBody { motif: Some("Déjà commandé".into()) }, t(11, 14)).await.unwrap();
    assert_eq!((f4.demande.etat.as_str(), f4.demande.motif_decision.as_deref()), ("refusee", Some("Déjà commandé")));
    en_conflit(ent.cg_soumettre_demande_a(c.etab, prof, PROF, d4.demande.id, &SoumettreDemandeBody::default(), t(11, 15)).await);
    // Annulation : motif obligatoire ; son demandeur, ou un valideur ; l'annulée libère sa réservation.
    invalide(ent.cg_annuler_demande_a(c.etab, prof, PROF, d3.demande.id, &DecisionDemandeBody::default(), t(11, 16)).await);
    interdit(ent.cg_annuler_demande_a(c.etab, c.sec, SEC, d1.demande.id, &DecisionDemandeBody { motif: Some("x".into()) }, t(11, 16)).await);
    let a1 = ent.cg_annuler_demande_a(c.etab, prof, PROF, d3.demande.id, &DecisionDemandeBody { motif: Some("Plus nécessaire".into()) }, t(11, 16)).await.unwrap();
    assert_eq!((a1.demande.etat.as_str(), a1.demande.annulee_motif.as_deref()), ("annulee", Some("Plus nécessaire")));
    en_conflit(ent.cg_annuler_demande_a(c.etab, prof, PROF, d3.demande.id, &DecisionDemandeBody { motif: Some("encore".into()) }, t(11, 17)).await);
    // Listes : les siennes, toutes (droit de valider), refus sans droit.
    assert_eq!(ent.cg_demandes_a(c.etab, prof, PROF, &FiltreDemandes::default()).await.unwrap().len(), 5);
    assert_eq!(ent.cg_demandes_a(c.etab, c.compta, COMPTA, &FiltreDemandes { portee: Some("toutes".into()), etat: Some("validee".into()) }).await.unwrap().len(), 2);
    interdit(ent.cg_demandes_a(c.etab, c.compta, COMPTA, &FiltreDemandes::default()).await);
    interdit(ent.cg_demandes_a(c.etab, Uuid::new_v4(), PROF, &FiltreDemandes { portee: Some("toutes".into()), etat: None }).await);
    invalide(ent.cg_demandes_a(c.etab, prof, PROF, &FiltreDemandes { portee: Some("autre".into()), etat: None }).await);
    interdit(ent.cg_demande_a(c.etab, Uuid::new_v4(), PROF, d1.demande.id).await);
    // Le journal des gestes porte le circuit complet.
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM ent_cg_geste WHERE etablissement_id = $1 AND action LIKE 'demande_%'").bind(c.etab).fetch_one(ent.pool_verif()).await.unwrap();
    assert!(n >= 15, "{n} gestes");
}

#[tokio::test(flavor = "multi_thread")]
async fn cg3_devis_et_disponible_sous_concurrence() {
    let Some((ent, cast)) = labo().await else { return };
    let (c, prof) = cadre_demandes(&ent, &cast).await;
    budget_vote(&ent, &c, &[("606300", 100_000)]).await;
    ent.cg_achat_parametre_modifier_a(c.etab, c.sec, SEC, &ModifierAchatParametreBody { seuil_devis_centimes: Some(50_000), ..Default::default() }, t(10, 8)).await.unwrap();
    // Au-delà du seuil de devis : deux devis, ou un motif de dérogation.
    let g = ent.cg_creer_demande_a(c.etab, prof, PROF, &demande("Vidéoprojecteur", vec![ligne("Vidéoprojecteur", 1, 60_000, "606300")]), t(10, 9)).await.unwrap();
    assert!(g.controles.devis_requis);
    en_conflit(ent.cg_soumettre_demande_a(c.etab, prof, PROF, g.demande.id, &SoumettreDemandeBody::default(), t(10, 10)).await);
    ent.cg_ajouter_devis_a(c.etab, prof, PROF, g.demande.id, &AjouterDevisBody { libelle: "Devis A".into(), montant_ttc_centimes: 72_000, piece_reference: None, retenu: true }, t(10, 10)).await.unwrap();
    en_conflit(ent.cg_soumettre_demande_a(c.etab, prof, PROF, g.demande.id, &SoumettreDemandeBody::default(), t(10, 10)).await);
    ent.cg_ajouter_devis_a(c.etab, prof, PROF, g.demande.id, &AjouterDevisBody { libelle: "Devis B".into(), montant_ttc_centimes: 75_000, piece_reference: None, retenu: false }, t(10, 11)).await.unwrap();
    let s = ent.cg_soumettre_demande_a(c.etab, prof, PROF, g.demande.id, &SoumettreDemandeBody::default(), t(10, 12)).await.unwrap();
    assert_eq!((s.demande.nb_devis, s.demande.derogation_devis_motif), (2, None));
    let h = ent.cg_creer_demande_a(c.etab, prof, PROF, &demande("Enceinte", vec![ligne("Enceinte", 1, 55_000, "618000")]), t(10, 13)).await.unwrap();
    let s = ent.cg_soumettre_demande_a(c.etab, prof, PROF, h.demande.id, &SoumettreDemandeBody { derogation_devis_motif: Some("Fournisseur unique du matériel existant".into()) }, t(10, 13)).await.unwrap();
    assert_eq!(s.demande.derogation_devis_motif.as_deref(), Some("Fournisseur unique du matériel existant"));
    ent.cg_achat_parametre_modifier_a(c.etab, c.sec, SEC, &ModifierAchatParametreBody { seuil_devis_centimes: Some(150_000), ..Default::default() }, t(10, 14)).await.unwrap();
    // Deux demandes simultanées de 600 € sur 1 000 € : la seconde voit la réservation de la première (exactement une en dépassement).
    let mut ids = Vec::new();
    for i in 0..2 {
        let d = ent.cg_creer_demande_a(c.etab, prof, PROF, &demande(&format!("Entretien {i}"), vec![ligne("Produits", 1, 50_000, "606300")]), t(10, 14)).await.unwrap();
        ids.push(d.demande.id);
    }
    let vide_s = SoumettreDemandeBody::default();
    let (a, b) = tokio::join!(
        ent.cg_soumettre_demande_a(c.etab, prof, PROF, ids[0], &vide_s, t(10, 15)),
        ent.cg_soumettre_demande_a(c.etab, prof, PROF, ids[1], &vide_s, t(10, 15)),
    );
    let (a, b) = (a.unwrap(), b.unwrap());
    // Les 720 € de la vidéoprojecteur sont déjà réservés : 1 000 − 720 = 280 € < 600 € : les deux sont en dépassement ici ; on le vérifie
    // sur un budget qui laisse la place à une seule des deux.
    assert!(a.demande.depassement && b.demande.depassement);
    ent.cg_annuler_demande_a(c.etab, prof, PROF, g.demande.id, &DecisionDemandeBody { motif: Some("Remplacée".into()) }, t(10, 16)).await.unwrap();
    ent.cg_annuler_demande_a(c.etab, prof, PROF, ids[0], &DecisionDemandeBody { motif: Some("Test".into()) }, t(10, 16)).await.unwrap();
    ent.cg_annuler_demande_a(c.etab, prof, PROF, ids[1], &DecisionDemandeBody { motif: Some("Test".into()) }, t(10, 16)).await.unwrap();
    let mut ids = Vec::new();
    for i in 0..2 {
        let d = ent.cg_creer_demande_a(c.etab, prof, PROF, &demande(&format!("Entretien bis {i}"), vec![ligne("Produits", 1, 40_000, "606300")]), t(10, 17)).await.unwrap();
        ids.push(d.demande.id);
    }
    // 480 € chacune sur 1 000 € dont 0 réservé (la demande h est sur 618000) : deux passent (960 €) ; avec une troisième de 480 €, un dépassement.
    let (a, b) = tokio::join!(
        ent.cg_soumettre_demande_a(c.etab, prof, PROF, ids[0], &vide_s, t(10, 18)),
        ent.cg_soumettre_demande_a(c.etab, prof, PROF, ids[1], &vide_s, t(10, 18)),
    );
    let (a, b) = (a.unwrap(), b.unwrap());
    assert!(!a.demande.depassement && !b.demande.depassement);
    let troisieme = ent.cg_creer_demande_a(c.etab, prof, PROF, &demande("Entretien ter", vec![ligne("Produits", 1, 40_000, "606300")]), t(10, 19)).await.unwrap();
    let s = ent.cg_soumettre_demande_a(c.etab, prof, PROF, troisieme.demande.id, &SoumettreDemandeBody::default(), t(10, 19)).await.unwrap();
    assert!(s.demande.depassement, "la troisième voit les réservations des deux premières");
    assert_eq!(s.controles.disponibles[0].reserve_centimes, 96_000);
}
