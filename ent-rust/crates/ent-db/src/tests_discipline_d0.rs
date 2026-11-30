//! Socle 13, lot D0 : correctifs urgents de la discipline, éprouvés contre PostgreSQL (labo).
//!
//! « Qui voit quoi » dès le départ : parent sous interdiction (`peut_voir_vs = false`), professeur hors de ses
//! classes (cas de l'ancien professeur principal : il n'a plus l'élève dans ses classes), comptabilité,
//! infirmerie et psychologue face aux alertes CPE, famille face aux textes libres et aux sanctions annulées.
//! Les tests qui effacent travaillent dans un **établissement supplémentaire** (`seed_supplementaire`) : un
//! effacement est irréversible et ne doit pas toucher les sanctions dont dépendent les autres tests.

use super::*;
use chrono::{Datelike, Duration, NaiveDate, NaiveTime};
use domain_eleve::{DecisionCommission, DomainError, PrononcerSanction};
use ent_auth::Action;
use uuid::Uuid;

async fn labo() -> Option<(PgEnt, LaboCast)> {
    let url = crate::url_guard::url_labo_ou_echec()?;
    let (ent, cast) = crate::tests_rls_stricte::labo_selon_mode(&url, |e| {
        e.install_brain_p0();
    })
    .await;
    Some((ent, cast))
}

fn suffixe() -> String {
    Uuid::new_v4().simple().to_string()[..8].to_string()
}

async fn type_sanction(ent: &PgEnt, cast: &LaboCast, categorie: Option<&str>) -> Uuid {
    let code = format!("d0_{}", suffixe());
    let typ = ent
        .creer_sanction_type(domain_eleve::CreerReferentielVs {
            etablissement_id: cast.etablissement_id,
            code: code.clone(),
            libelle: code,
            actor_user_id: None,
        })
        .await
        .expect("type");
    if let Some(c) = categorie {
        ent.categoriser_type_sanction(cast.etablissement_id, cast.direction.user_id, "direction", typ.id, c)
            .await
            .expect("catégorie");
    }
    typ.id
}

fn cmd(cast: &LaboCast, eleve: Uuid, type_id: Uuid, jour: NaiveDate, note: Option<&str>) -> PrononcerSanction {
    PrononcerSanction {
        etablissement_id: cast.etablissement_id,
        eleve_id: eleve,
        type_id,
        motif_id: None,
        incident_id: None,
        jour,
        duree_minutes: None,
        note: note.map(str::to_string),
        actor_user_id: cast.direction.user_id,
    }
}

fn engager(cast: &LaboCast, eleve: Uuid, instance: &str, incident: Option<Uuid>) -> crate::EngagerProcedure {
    crate::EngagerProcedure {
        etablissement_id: cast.etablissement_id,
        eleve_id: eleve,
        incident_id: incident,
        instance: instance.into(),
        faits: "Insultes envers un camarade nommé dans le dossier".into(),
        delai_convocation_jours: None,
    }
}

/// Procédure de chef d'établissement engagée et informée il y a une semaine (dates ramenées en base), décidée
/// aujourd'hui.
async fn procedure_decidee(ent: &PgEnt, cast: &LaboCast, eleve: Uuid, aujourdhui: NaiveDate) -> Uuid {
    let dir = (cast.direction.user_id, "direction");
    let p = ent.engager_procedure(dir.0, dir.1, engager(cast, eleve, "chef_etablissement", None)).await.unwrap();
    sqlx::query("UPDATE ent_procedure_disciplinaire SET engagee_le = engagee_le - 10 WHERE id = $1")
        .bind(p.id)
        .execute(ent.pool_verif())
        .await
        .unwrap();
    ent.informer_eleve_procedure(cast.etablissement_id, p.id, dir.0, dir.1, aujourdhui).await.unwrap();
    ent.informer_representants_procedure(cast.etablissement_id, p.id, dir.0, dir.1, aujourdhui).await.unwrap();
    reculer_informations(ent, p.id).await;
    ent.decider_procedure(cast.etablissement_id, p.id, dir.0, dir.1, "Blâme", aujourdhui, None).await.unwrap();
    p.id
}

/// Les informations se saisissent le jour même : on les ramène une semaine en arrière en base pour passer le délai.
async fn reculer_informations(ent: &PgEnt, procedure: Uuid) {
    sqlx::query(
        "UPDATE ent_procedure_disciplinaire SET informe_le = informe_le - 7,
                representant_informe_le = representant_informe_le - 7 WHERE id = $1",
    )
    .bind(procedure)
    .execute(ent.pool_verif())
    .await
    .unwrap();
}

async fn compter(ent: &PgEnt, sql: &str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql).bind(id).fetch_one(ent.pool_verif()).await.unwrap()
}

// ─── T1. Sanction réservée à la direction, après procédure décidée ────────────────────────────────

#[tokio::test]
async fn d0_sanction_par_la_direction_apres_procedure_informee_et_decidee() {
    let Some((ent, base)) = labo().await else { return eprintln!("skip: ENT_DATABASE_URL") };
    let cast = crate::tests_rls_stricte::seed_supplementaire(&ent).await;
    let etab = cast.etablissement_id;
    let (lea, tom) = (cast.eleve_lea_id, cast.eleve_tom_id);
    let dir = (cast.direction.user_id, "direction");
    let auj = ent.aujourdhui_etablissement(etab).await.unwrap();
    let blame = type_sanction(&ent, &cast, Some("blame")).await;
    let exclu = type_sanction(&ent, &cast, Some("exclusion_temporaire_etablissement")).await;
    let autre = type_sanction(&ent, &cast, None).await;
    let definitive = type_sanction(&ent, &cast, Some("exclusion_definitive")).await;

    // Ni le professeur, ni le CPE, ni la direction sans procédure ne prononcent.
    for (u, r) in [(cast.prof.user_id, "prof"), (cast.cpe.user_id, "cpe"), (cast.administratif.user_id, "administratif")] {
        let c = PrononcerSanction { actor_user_id: u, ..cmd(&cast, lea, blame, auj, None) };
        assert!(ent.prononcer_sanction_for_actor(r, None, None, c.clone()).await.is_err(), "{r} ne prononce pas");
    }
    let p = ent.engager_procedure(dir.0, dir.1, engager(&cast, lea, "chef_etablissement", None)).await.unwrap();
    let c = PrononcerSanction { actor_user_id: cast.cpe.user_id, ..cmd(&cast, lea, blame, auj, None) };
    assert!(matches!(
        ent.prononcer_sanction_decidee_for_actor(cast.cpe.user_id, "cpe", p.id, c, None).await,
        Err(EntDbError::Forbidden)
    ));
    assert!(matches!(
        ent.prononcer_sanction_for_actor(dir.1, None, None, cmd(&cast, lea, blame, auj, None)).await,
        Err(EntDbError::Domain(DomainError::Conflit))
    ));
    // Procédure engagée mais non décidée : pas de sanction.
    assert!(matches!(
        ent.prononcer_sanction_for_actor(dir.1, Some(p.id), None, cmd(&cast, lea, blame, auj, None)).await,
        Err(EntDbError::Domain(DomainError::Conflit))
    ));

    // Information préalable : pas de décision sans elle, ni avant la fin du délai de deux jours ouvrables.
    assert!(matches!(
        ent.decider_procedure(etab, p.id, dir.0, dir.1, "Blâme", auj, None).await,
        Err(EntDbError::Domain(DomainError::Conflit))
    ));
    sqlx::query("UPDATE ent_procedure_disciplinaire SET engagee_le = engagee_le - 10 WHERE id = $1")
        .bind(p.id)
        .execute(ent.pool_verif())
        .await
        .unwrap();
    assert!(ent.informer_eleve_procedure(etab, p.id, cast.cpe.user_id, "cpe", auj).await.is_err(), "CPE");
    assert!(ent.informer_eleve_procedure(etab, p.id, dir.0, dir.1, auj + Duration::days(1)).await.is_err(), "futur");
    assert!(ent.informer_eleve_procedure(etab, p.id, dir.0, dir.1, auj - Duration::days(2)).await.is_err(), "antidatée");
    let texte = ent.informer_eleve_procedure(etab, p.id, dir.0, dir.1, auj).await.unwrap();
    assert!(texte.contains(crate::MENTION_DROIT_DE_SE_TAIRE), "droit de se taire : {texte}");
    assert!(texte.contains("Insultes"));
    assert_eq!(ent.texte_information_procedure_for_actor(etab, p.id, dir.0, dir.1).await.unwrap(), texte);
    assert!(crate::decision_possible_le(auj) > auj + Duration::days(2));
    assert!(ent.decider_procedure(etab, p.id, dir.0, dir.1, "Blâme", auj, None).await.is_err(), "délai de défense");
    // Délai écoulé pour l'élève, mais le représentant légal d'un mineur n'est pas informé : refus (M4).
    reculer_informations(&ent, p.id).await;
    assert!(matches!(
        ent.decider_procedure(etab, p.id, dir.0, dir.1, "Blâme", auj, None).await,
        Err(EntDbError::Domain(DomainError::Conflit))
    ), "représentant légal non informé");
    ent.informer_representants_procedure(etab, p.id, dir.0, dir.1, auj).await.unwrap();
    assert!(ent.decider_procedure(etab, p.id, dir.0, dir.1, "Blâme", auj, None).await.is_err(), "le délai court depuis la dernière information");
    reculer_informations(&ent, p.id).await;
    ent.decider_procedure(etab, p.id, dir.0, dir.1, "Blâme", auj, None).await.unwrap();

    // Prononcé : bon élève, catégorie de l'échelle, durée en jours pour l'exclusion seulement.
    assert!(ent.prononcer_sanction_for_actor(dir.1, Some(p.id), None, cmd(&cast, tom, blame, auj, None)).await.is_err(), "autre élève");
    assert!(matches!(
        ent.prononcer_sanction_for_actor(dir.1, Some(p.id), None, cmd(&cast, lea, autre, auj, None)).await,
        Err(EntDbError::Domain(DomainError::Conflit))
    ));
    assert!(ent.prononcer_sanction_for_actor(dir.1, Some(p.id), None, cmd(&cast, lea, exclu, auj, None)).await.is_err(), "durée manquante");
    assert!(ent.prononcer_sanction_for_actor(dir.1, Some(p.id), Some(9), cmd(&cast, lea, exclu, auj, None)).await.is_err(), "9 jours");
    assert!(ent.prononcer_sanction_for_actor(dir.1, Some(p.id), Some(2), cmd(&cast, lea, blame, auj, None)).await.is_err(), "durée sur un blâme");
    let minutes = PrononcerSanction { duree_minutes: Some(60), ..cmd(&cast, lea, blame, auj, None) };
    assert!(ent.prononcer_sanction_for_actor(dir.1, Some(p.id), None, minutes).await.is_err(), "minutes");
    // Isolation : la procédure d'un autre établissement est introuvable ici.
    let ailleurs = PrononcerSanction { etablissement_id: base.etablissement_id, eleve_id: base.eleve_lea_id, actor_user_id: base.direction.user_id, ..cmd(&cast, lea, blame, auj, None) };
    assert!(ent.prononcer_sanction_for_actor(dir.1, Some(p.id), None, ailleurs).await.is_err(), "autre établissement");

    // E2 (R511-14) : l'exclusion définitive n'est jamais prononcée à l'issue d'une procédure du chef seul.
    assert!(matches!(
        ent.prononcer_sanction_for_actor(dir.1, Some(p.id), None, cmd(&cast, lea, definitive, auj, None)).await,
        Err(EntDbError::Domain(DomainError::Conflit))
    ), "exclusion définitive sans conseil");
    // M8 : un autre profil que la direction est refusé même s'il portait l'action.
    assert!(matches!(
        ent.prononcer_sanction_decidee_for_actor(cast.admin.user_id, "admin", p.id, cmd(&cast, lea, blame, auj, None), None).await,
        Err(EntDbError::Forbidden)
    ));
    let s = ent
        .prononcer_sanction_for_actor(dir.1, Some(p.id), None, cmd(&cast, lea, blame, auj - Duration::days(30), Some("note interne")))
        .await
        .unwrap();
    assert_eq!(s.jour, auj, "la date de la sanction est celle de la décision");
    assert!(matches!(
        ent.prononcer_sanction_for_actor(dir.1, Some(p.id), None, cmd(&cast, lea, blame, auj, None)).await,
        Err(EntDbError::Domain(DomainError::Conflit))
    ), "une seule sanction par procédure");
    // Exclusion temporaire avec durée en jours, sur une seconde procédure.
    let p2 = procedure_decidee(&ent, &cast, tom, auj).await;
    let e = ent.prononcer_sanction_for_actor(dir.1, Some(p2), Some(3), cmd(&cast, tom, exclu, auj, None)).await.unwrap();
    assert_eq!(compter(&ent, "SELECT duree_jours::bigint FROM ent_sanction WHERE id = $1", e.id).await, 3);

    // Aucun SMS, un événement dans l'outbox.
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_sms_outbox WHERE source_id = $1", s.id).await, 0);
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_outbox WHERE aggregate_id = $1 AND type = 'eleve.sanction_prononcee'", s.id).await, 1);
    // Le CPE n'annule plus une sanction ; la direction le peut.
    let annuler = |u| domain_eleve::AnnulerSanction { etablissement_id: etab, sanction_id: s.id, actor_user_id: u };
    assert!(ent.annuler_sanction_for_actor("cpe", annuler(cast.cpe.user_id)).await.is_err());
    ent.annuler_sanction_for_actor(dir.1, annuler(dir.0)).await.unwrap();
    // Contrainte en base : une sanction ne se rattache qu'à une procédure.
    let r = sqlx::query("UPDATE ent_procedure_disciplinaire SET sanction_id = $2 WHERE id = $1")
        .bind(p2)
        .bind(s.id)
        .execute(ent.pool_verif())
        .await;
    assert!(r.is_err(), "index unique sanction ↔ procédure");
}

// ─── T2. Effacement en profondeur (R511-13 IV), registre et rejeu ─────────────────────────────────

#[tokio::test]
async fn d0_effacement_en_profondeur_registre_append_only_et_rejeu() {
    let Some((ent, base)) = labo().await else { return eprintln!("skip: ENT_DATABASE_URL") };
    let cast = crate::tests_rls_stricte::seed_supplementaire(&ent).await;
    let etab = cast.etablissement_id;
    let lea = cast.eleve_lea_id;
    let dir = (cast.direction.user_id, "direction");
    let auj = ent.aujourdhui_etablissement(etab).await.unwrap();
    let blame = type_sanction(&ent, &cast, Some("blame")).await;
    let inc_type = ent.list_incident_types(etab).await.unwrap().first().expect("type d'incident").id;
    // Prononcée deux années scolaires avant la rentrée dernière : échue.
    let jour = NaiveDate::from_ymd_opt(auj.year() - 3, 10, 1).unwrap();
    let echeance = crate::echeance_effacement("blame", jour).unwrap();
    assert!(echeance <= auj);
    let incident = ent
        .declarer_incident(domain_eleve::DeclarerIncident {
            etablissement_id: etab,
            eleve_id: lea,
            type_id: inc_type,
            jour,
            description: Some("Témoin : Tom, victime nommée".into()),
            actor_user_id: dir.0,
        })
        .await
        .unwrap();
    let s = ent
        .prononcer_sanction(PrononcerSanction { incident_id: Some(incident.id), ..cmd(&cast, lea, blame, jour, Some("détail confidentiel")) })
        .await
        .unwrap();
    let p = ent.engager_procedure(dir.0, dir.1, engager(&cast, lea, "chef_etablissement", Some(incident.id))).await.unwrap();
    sqlx::query("UPDATE ent_procedure_disciplinaire SET sanction_id = $2 WHERE id = $1")
        .bind(p.id)
        .bind(s.id)
        .execute(ent.pool_verif())
        .await
        .unwrap();
    let commission = ent
        .creer_commission_for_actor(
            "cpe",
            domain_eleve::CreerCommissionVs {
                etablissement_id: etab,
                jour: auj,
                heure: NaiveTime::from_hms_opt(14, 0, 0).unwrap(),
                objet: "Suivi".into(),
                lieu: "Salle 1".into(),
                actor_user_id: cast.cpe.user_id,
            },
        )
        .await
        .unwrap();
    let dossier = ent
        .convoquer_commission_for_actor(
            "cpe",
            domain_eleve::ConvoquerCommission {
                etablissement_id: etab,
                commission_id: commission.id,
                eleve_id: lea,
                motifs: "Motif nominatif".into(),
                note_interne: "Note interne".into(),
                sanction_id: Some(s.id),
                incident_id: None,
                signale_famille: false,
                actor_user_id: cast.cpe.user_id,
            },
        )
        .await
        .unwrap();

    // La veille de l'échéance : rien ; à l'échéance : effacée, une fois.
    let r = ent.discipline_effacer_echues(etab, echeance - Duration::days(1), None).await.unwrap();
    assert!(!r.effacees.contains(&s.id));
    let r = ent.discipline_effacer_echues(etab, echeance, None).await.unwrap();
    assert!(r.effacees.contains(&s.id), "{r:?}");
    let r = ent.discipline_effacer_echues(etab, auj, None).await.unwrap();
    assert!(!r.effacees.contains(&s.id) && !r.rejouees.contains(&s.id), "idempotent");

    // En profondeur : note, incident, procédure, commission.
    let (note, efface): (Option<String>, bool) = sqlx::query_as("SELECT note, effacee_at IS NOT NULL FROM ent_sanction WHERE id = $1")
        .bind(s.id)
        .fetch_one(ent.pool_verif())
        .await
        .unwrap();
    assert!(note.is_none() && efface);
    let (desc,): (Option<String>,) = sqlx::query_as("SELECT description FROM ent_incident WHERE id = $1")
        .bind(incident.id)
        .fetch_one(ent.pool_verif())
        .await
        .unwrap();
    assert!(desc.is_none(), "texte de l'incident effacé");
    let (faits,): (String,) = sqlx::query_as("SELECT faits FROM ent_procedure_disciplinaire WHERE id = $1")
        .bind(p.id)
        .fetch_one(ent.pool_verif())
        .await
        .unwrap();
    assert_eq!(faits, "Contenu effacé (R511-13 IV).");
    let (motifs, note_interne): (String, String) = sqlx::query_as("SELECT motifs, note_interne FROM ent_vs_commission_dossier WHERE id = $1")
        .bind(dossier.id)
        .fetch_one(ent.pool_verif())
        .await
        .unwrap();
    assert!(!motifs.contains("nominatif") && note_interne.is_empty());
    assert!(ent.list_sanctions_eleve_for_actor(etab, dir.0, dir.1, lea).await.unwrap().iter().all(|x| x.id != s.id));

    // Registre : lisible par la direction seule, sans texte, append-only.
    let reg = ent.registre_effacements_for_actor(etab, dir.0, dir.1).await.unwrap();
    let ligne = reg.iter().find(|l| l.sanction_id == s.id).expect("inscrite au registre");
    assert_eq!(ligne.echeance, echeance);
    // M9 : le registre ne garde ni catégorie ni date de prononcé.
    let colonnes: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns WHERE table_name = 'ent_dis_effacement'",
    )
    .fetch_all(ent.pool_verif())
    .await
    .unwrap();
    assert!(!colonnes.iter().any(|c| c == "categorie" || c == "prononcee_le"), "{colonnes:?}");
    assert!(matches!(ent.registre_effacements_for_actor(etab, cast.cpe.user_id, "cpe").await, Err(EntDbError::Forbidden)));
    assert!(matches!(ent.registre_effacements_for_actor(etab, cast.parent_lea.user_id, "parent").await, Err(EntDbError::Forbidden)));
    for sql in [
        "UPDATE ent_dis_effacement SET motif = 'rejeu' WHERE sanction_id = $1",
        "DELETE FROM ent_dis_effacement WHERE sanction_id = $1",
    ] {
        assert!(sqlx::query(sql).bind(s.id).execute(ent.pool_verif()).await.is_err(), "append-only : {sql}");
    }

    assert!(sqlx::query("TRUNCATE ent_dis_effacement").execute(ent.pool_verif()).await.is_err(), "TRUNCATE refusé");
    // Durée de conservation (M9) : une ligne de plus de trois ans est purgée par le passage suivant.
    let vieille_ligne = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO ent_dis_effacement (id, etablissement_id, sanction_id, echeance, motif, created_at)
         VALUES ($1, $2, $3, $4, 'delai_reglementaire', now() - interval '3 years 1 day')",
    )
    .bind(Uuid::new_v4())
    .bind(etab)
    .bind(vieille_ligne)
    .bind(echeance)
    .execute(ent.pool_verif())
    .await
    .unwrap();
    ent.discipline_effacer_echues(etab, echeance - Duration::days(400), None).await.unwrap();
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_dis_effacement WHERE sanction_id = $1", vieille_ligne).await, 0);

    // Rejeu : une restauration fait réapparaître la sanction ; le passage suivant l'efface de nouveau.
    sqlx::query("UPDATE ent_sanction SET effacee_at = NULL, note = 'restaurée' WHERE id = $1")
        .bind(s.id)
        .execute(ent.pool_verif())
        .await
        .unwrap();
    let r = ent.discipline_effacer_echues(etab, echeance - Duration::days(400), None).await.unwrap();
    assert!(r.rejouees.contains(&s.id), "{r:?}");
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_sanction WHERE id = $1 AND note IS NULL AND effacee_at IS NOT NULL", s.id).await, 1);
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_dis_effacement WHERE sanction_id = $1", s.id).await, 1);

    // Isolation : l'effacement de l'établissement de base ne voit pas cette sanction.
    let r = ent.discipline_effacer_echues(base.etablissement_id, echeance, None).await.unwrap();
    assert!(!r.effacees.contains(&s.id) && !r.rejouees.contains(&s.id));
    assert!(ent.registre_effacements_for_actor(base.etablissement_id, base.direction.user_id, "direction").await.unwrap().iter().all(|l| l.sanction_id != s.id));
    // Les types « autre » sont listés à requalifier et ne s'effacent jamais.
    let autre = type_sanction(&ent, &cast, None).await;
    let vieille = ent.prononcer_sanction(cmd(&cast, lea, autre, jour, None)).await.unwrap();
    assert!(!ent.discipline_effacer_echues(etab, auj, None).await.unwrap().effacees.contains(&vieille.id));
    let file = ent.types_sanction_a_requalifier_for_actor(etab, dir.0, dir.1).await.unwrap();
    assert!(file.iter().any(|t| t.id == autre && t.sanctions == 1));
    assert!(ent.categoriser_type_sanction(etab, dir.0, dir.1, autre, "autre").await.is_err(), "« autre » n'est pas une catégorie de l'échelle");
}

// ─── T3. Qui voit quoi ────────────────────────────────────────────────────────────────────────────

#[tokio::test]
async fn d0_qui_voit_quoi_famille_interdiction_alertes_editions_prof() {
    let Some((ent, _)) = labo().await else { return eprintln!("skip: ENT_DATABASE_URL") };
    let cast = crate::tests_rls_stricte::seed_supplementaire(&ent).await;
    let etab = cast.etablissement_id;
    let lea = cast.eleve_lea_id;
    let dir = (cast.direction.user_id, "direction");
    let parent = cast.parent_lea.user_id;
    let auj = ent.aujourdhui_etablissement(etab).await.unwrap();
    let blame = type_sanction(&ent, &cast, Some("blame")).await;
    let inc_type = ent.list_incident_types(etab).await.unwrap().first().expect("type d'incident").id;

    // Famille : ni note interne, ni texte libre de l'incident, ni sanction annulée.
    let incident = ent
        .declarer_incident(domain_eleve::DeclarerIncident {
            etablissement_id: etab,
            eleve_id: lea,
            type_id: inc_type,
            jour: auj,
            description: Some("Tom Martin a été frappé".into()),
            actor_user_id: dir.0,
        })
        .await
        .unwrap();
    let active = ent.prononcer_sanction(cmd(&cast, lea, blame, auj, Some("note interne"))).await.unwrap();
    let annulee = ent.prononcer_sanction(cmd(&cast, lea, blame, auj, Some("erreur de saisie"))).await.unwrap();
    ent.annuler_sanction_for_actor(dir.1, domain_eleve::AnnulerSanction { etablissement_id: etab, sanction_id: annulee.id, actor_user_id: dir.0 })
        .await
        .unwrap();
    sqlx::query("UPDATE ent_eleve_lien SET peut_voir_vs = true WHERE etablissement_id = $1 AND eleve_id = $2 AND user_id = $3")
        .bind(etab)
        .bind(lea)
        .bind(parent)
        .execute(ent.pool_verif())
        .await
        .unwrap();
    let vues = ent.list_sanctions_eleve_for_actor(etab, parent, "parent", lea).await.unwrap();
    assert!(vues.iter().any(|s| s.id == active.id));
    assert!(vues.iter().all(|s| s.id != annulee.id), "sanction annulée masquée");
    assert!(vues.iter().all(|s| s.note.is_none()), "note interne masquée");
    let incs = ent.list_incidents_eleve_for_actor(etab, parent, "parent", lea).await.unwrap();
    assert!(incs.iter().any(|i| i.id == incident.id));
    assert!(incs.iter().all(|i| i.description.is_none()), "texte libre masqué");
    let dossier = ent.get_dossier_for_actor(etab, parent, "parent", lea, auj).await.unwrap().unwrap();
    assert!(dossier.sanctions.iter().all(|s| s.id != annulee.id && s.note.is_none()));
    assert!(dossier.incidents.iter().all(|i| i.description.is_none()));
    // Le personnel garde la vue complète.
    let staff = ent.list_sanctions_eleve_for_actor(etab, dir.0, dir.1, lea).await.unwrap();
    assert!(staff.iter().any(|s| s.id == active.id && s.note.is_some()));
    assert!(staff.iter().any(|s| s.id == annulee.id));

    // Commission : la famille n'a jamais le solde de points ; ni décision « sanction » ni points.
    assert!(matches!(ent.solde_points_vs_for_actor(etab, parent, "parent", lea).await, Err(EntDbError::Forbidden)));
    let commission = ent
        .creer_commission_for_actor(
            "cpe",
            domain_eleve::CreerCommissionVs {
                etablissement_id: etab,
                jour: auj,
                heure: NaiveTime::from_hms_opt(15, 0, 0).unwrap(),
                objet: "Suivi".into(),
                lieu: "Salle 2".into(),
                actor_user_id: cast.cpe.user_id,
            },
        )
        .await
        .unwrap();
    assert!(ent
        .creer_commission_for_actor("prof", domain_eleve::CreerCommissionVs { etablissement_id: etab, jour: auj, heure: NaiveTime::from_hms_opt(15, 0, 0).unwrap(), objet: "x".into(), lieu: "x".into(), actor_user_id: cast.prof.user_id })
        .await
        .is_err());
    let d = ent
        .convoquer_commission_for_actor(
            "cpe",
            domain_eleve::ConvoquerCommission {
                etablissement_id: etab,
                commission_id: commission.id,
                eleve_id: lea,
                motifs: "Retards répétés".into(),
                note_interne: "Contexte familial".into(),
                sanction_id: None,
                incident_id: None,
                signale_famille: true,
                actor_user_id: cast.cpe.user_id,
            },
        )
        .await
        .unwrap();
    let decider = |decision, points| domain_eleve::DeciderCommissionDossier {
        etablissement_id: etab,
        dossier_id: d.id,
        decision,
        decision_texte: "Décision".into(),
        points_retires: points,
        actor_user_id: cast.cpe.user_id,
    };
    assert!(ent.decider_commission_dossier_for_actor("cpe", decider(DecisionCommission::Avertissement, 0)).await.is_err());
    assert!(ent.decider_commission_dossier_for_actor("cpe", decider(DecisionCommission::Autre, 2)).await.is_err());
    ent.decider_commission_dossier_for_actor("cpe", decider(DecisionCommission::Autre, 0)).await.unwrap();
    // Le garde-fou tient aussi en base.
    let r = sqlx::query("UPDATE ent_vs_commission_dossier SET decision = 'avertissement' WHERE id = $1")
        .bind(d.id)
        .execute(ent.pool_verif())
        .await;
    assert!(r.is_err(), "trigger de gel");
    let r = sqlx::query("UPDATE ent_vs_commission_dossier SET points_retires = 3 WHERE id = $1")
        .bind(d.id)
        .execute(ent.pool_verif())
        .await;
    assert!(r.is_err(), "points gelés");
    let vus = ent.list_commissions_eleve_for_actor(etab, parent, "parent", lea).await.unwrap();
    assert!(vus.iter().any(|x| x.id == d.id && x.note_interne.is_empty() && x.motifs.is_empty() && x.decision_texte.is_empty()));

    // Fait constaté par un professeur (M6) : la famille ne le voit pas tant que la vie scolaire ne l'a pas repris.
    let fait = ent
        .declarer_fait_constate_for_actor(
            "prof",
            domain_eleve::DeclarerIncident { etablissement_id: etab, eleve_id: lea, type_id: inc_type, jour: auj, description: None, actor_user_id: cast.prof.user_id },
        )
        .await
        .unwrap();
    assert!(ent.list_incidents_eleve_for_actor(etab, parent, "parent", lea).await.unwrap().iter().all(|i| i.id != fait.id));
    let dossier = ent.get_dossier_for_actor(etab, parent, "parent", lea, auj).await.unwrap().unwrap();
    assert!(dossier.incidents.iter().all(|i| i.id != fait.id));
    assert!(ent.list_incidents_eleve_for_actor(etab, dir.0, dir.1, lea).await.unwrap().iter().any(|i| i.id == fait.id), "la vie scolaire le voit");
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_outbox WHERE aggregate_id = $1", fait.id).await, 0, "aucun événement famille");

    // Lien sans `peut_voir_vs` : plus rien de la vie scolaire.
    let poser_vs = |v: bool| {
        sqlx::query("UPDATE ent_eleve_lien SET peut_voir_vs = $4 WHERE etablissement_id = $1 AND eleve_id = $2 AND user_id = $3")
            .bind(etab)
            .bind(lea)
            .bind(parent)
            .bind(v)
            .execute(ent.pool_verif())
    };
    poser_vs(false).await.unwrap();
    assert!(ent.list_sanctions_eleve_for_actor(etab, parent, "parent", lea).await.unwrap().is_empty());
    assert!(ent.list_incidents_eleve_for_actor(etab, parent, "parent", lea).await.unwrap().is_empty());
    assert!(matches!(ent.list_commissions_eleve_for_actor(etab, parent, "parent", lea).await, Err(EntDbError::Forbidden)));
    poser_vs(true).await.unwrap();
    assert!(!ent.list_sanctions_eleve_for_actor(etab, parent, "parent", lea).await.unwrap().is_empty(), "droit rétabli");

    // E1 : parent sous **interdiction de communication** (vraie ligne, `peut_voir_vs` resté vrai) : plus rien.
    let personne: Uuid = sqlx::query_scalar(
        "SELECT personne_id FROM ent_eleve_lien WHERE etablissement_id = $1 AND eleve_id = $2 AND user_id = $3",
    )
    .bind(etab)
    .bind(lea)
    .bind(parent)
    .fetch_one(ent.pool_verif())
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO ent_eleve_interdiction (id, etablissement_id, eleve_id, personne_id, objet, fondement, consigne, du, decide_par)
         VALUES ($1, $2, $3, $4, ARRAY['communication'], 'decision_justice', 'Aucune information au père', $5, $6)",
    )
    .bind(Uuid::new_v4())
    .bind(etab)
    .bind(lea)
    .bind(personne)
    .bind(auj - Duration::days(1))
    .bind(dir.0)
    .execute(ent.pool_verif())
    .await
    .unwrap();
    assert!(ent.list_sanctions_eleve_for_actor(etab, parent, "parent", lea).await.unwrap().is_empty(), "sanctions");
    assert!(ent.list_incidents_eleve_for_actor(etab, parent, "parent", lea).await.unwrap().is_empty(), "incidents");
    assert!(matches!(ent.list_commissions_eleve_for_actor(etab, parent, "parent", lea).await, Err(EntDbError::Forbidden)));
    let dossier = ent.get_dossier_for_actor(etab, parent, "parent", lea, auj).await.unwrap();
    assert!(dossier.is_none_or(|d| d.sanctions.is_empty() && d.incidents.is_empty()), "dossier");
    // L'autre parent (Tom) ne voit rien de Léa.
    assert!(ent.list_commissions_eleve_for_actor(etab, cast.parent_tom.user_id, "parent", lea).await.is_err());

    // Alertes CPE : jamais famille, comptabilité, infirmerie ni psychologue ; journal non visible famille.
    let alerte = ent
        .creer_alerte_cpe_for_actor(
            "cpe",
            domain_eleve::CreerAlerteCpe {
                etablissement_id: etab,
                eleve_id: lea,
                titre: "Signal faible".into(),
                detail: "Isolement".into(),
                severite: "attention".into(),
                visible_famille: false,
                jour: auj,
                actor_user_id: cast.cpe.user_id,
            },
        )
        .await;
    let alerte = match alerte {
        Ok(a) => a,
        Err(e) => panic!("alerte : {e:?}"),
    };
    assert!(ent.list_alertes_cpe_eleve_for_actor(etab, cast.cpe.user_id, "cpe", lea).await.unwrap().iter().any(|a| a.id == alerte.id));
    assert!(ent.list_alertes_cpe_ouvertes_for_actor(etab, cast.cpe.user_id, "cpe").await.unwrap().iter().any(|a| a.id == alerte.id));
    // Secrétariat (M1, choix prudent) : plus de lecture des alertes.
    let mut refuses = vec![(parent, "parent"), (cast.compta.user_id, "compta"), (cast.administratif.user_id, "administratif")];
    refuses.extend(cast.infirmieres.first().map(|p| (p.user_id, "infirmiere")));
    refuses.extend(cast.psys.first().map(|p| (p.user_id, "psy")));
    for (u, r) in refuses {
        assert!(ent.list_alertes_cpe_eleve_for_actor(etab, u, r, lea).await.is_err(), "{r} ne lit pas les alertes");
        assert!(ent.list_alertes_cpe_ouvertes_for_actor(etab, u, r).await.is_err(), "{r} : alertes ouvertes");
    }
    assert_eq!(
        compter(&ent, "SELECT count(*) FROM ent_journal_modif WHERE eleve_id = $1 AND action = 'alerte_cpe' AND visible_famille", lea).await,
        0
    );

    // Éditions : jamais la comptabilité ; un professeur seulement pour un élève de ses classes.
    let tpl = ent
        .creer_edition_vs_for_actor(
            "cpe",
            domain_eleve::CreerEditionVs {
                etablissement_id: etab,
                code: format!("ed_{}", suffixe()),
                titre: "Convocation".into(),
                corps: "Bonjour".into(),
                actor_user_id: cast.cpe.user_id,
            },
        )
        .await
        .unwrap();
    ent.rendre_edition_vs_for_actor(etab, cast.cpe.user_id, "cpe", tpl.id, lea, auj).await.unwrap();
    assert!(matches!(ent.rendre_edition_vs_for_actor(etab, cast.compta.user_id, "compta", tpl.id, lea, auj).await, Err(EntDbError::Forbidden)));
    assert!(matches!(ent.rendre_edition_vs_for_actor(etab, parent, "parent", tpl.id, lea, auj).await, Err(EntDbError::Forbidden)));

    // Professeur hors de ses classes (ancien professeur principal) : ni incident, ni édition ; un fait constaté.
    let prof = cast.prof.user_id;
    let mut hors = None;
    for e in &cast.eleves {
        if !ent.staff_eleve(etab, prof, "prof", Action::SuiviEleve, e.id).await.unwrap() {
            hors = Some(e.id);
            break;
        }
    }
    let Some(hors) = hors else { return eprintln!("labo : aucun élève hors des classes du professeur") };
    let inc = |eleve| domain_eleve::DeclarerIncident { etablissement_id: etab, eleve_id: eleve, type_id: inc_type, jour: auj, description: None, actor_user_id: prof };
    assert!(matches!(ent.declarer_incident_for_actor("prof", inc(hors)).await, Err(EntDbError::Forbidden)));
    assert!(matches!(ent.rendre_edition_vs_for_actor(etab, prof, "prof", tpl.id, hors, auj).await, Err(EntDbError::Forbidden)));
    let fait = ent.declarer_fait_constate_for_actor("prof", inc(hors)).await.unwrap();
    assert_eq!(compter(&ent, "SELECT count(*) FROM ent_incident WHERE id = $1 AND fait_constate", fait.id).await, 1);
    assert!(ent.list_sanctions_eleve_for_actor(etab, prof, "prof", hors).await.unwrap().is_empty(), "aucune lecture par le fait constaté");
    assert!(ent.declarer_fait_constate_for_actor("parent", domain_eleve::DeclarerIncident { actor_user_id: parent, ..inc(hors) }).await.is_err());
}

// ─── T4. Conseil de discipline : mode, remise et cinq jours ───────────────────────────────────────

#[tokio::test]
async fn d0_conseil_convocation_mode_remise_et_cinq_jours() {
    let Some((ent, _)) = labo().await else { return eprintln!("skip: ENT_DATABASE_URL") };
    let cast = crate::tests_rls_stricte::seed_supplementaire(&ent).await;
    let etab = cast.etablissement_id;
    let dir = (cast.direction.user_id, "direction");
    let auj = ent.aujourdhui_etablissement(etab).await.unwrap();
    // Délai inférieur à cinq jours refusé à l'engagement.
    let mut c = engager(&cast, cast.eleve_lea_id, "conseil_discipline", None);
    c.delai_convocation_jours = Some(4);
    assert!(ent.engager_procedure(dir.0, dir.1, c.clone()).await.is_err());
    c.delai_convocation_jours = Some(5);
    let p = ent.engager_procedure(dir.0, dir.1, c).await.unwrap();
    sqlx::query("UPDATE ent_procedure_disciplinaire SET engagee_le = engagee_le - 10 WHERE id = $1")
        .bind(p.id)
        .execute(ent.pool_verif())
        .await
        .unwrap();
    let envoi = auj - Duration::days(3);
    let remise = auj - Duration::days(1);
    // Le délai court à compter de la remise, pas de l'envoi.
    assert!(ent.convoquer_conseil(etab, p.id, dir.0, dir.1, envoi, "recommande", remise, envoi + Duration::days(5)).await.is_err());
    assert!(ent.convoquer_conseil(etab, p.id, dir.0, dir.1, envoi, "recommande", remise, remise + Duration::days(4)).await.is_err());
    assert!(ent.convoquer_conseil(etab, p.id, dir.0, dir.1, envoi, "courriel", remise, remise + Duration::days(5)).await.is_err());
    assert!(ent.convoquer_conseil(etab, p.id, dir.0, dir.1, envoi, "recommande", envoi - Duration::days(1), remise + Duration::days(5)).await.is_err(), "remise avant envoi");
    assert!(ent.convoquer_conseil(etab, p.id, dir.0, dir.1, envoi, "recommande", auj + Duration::days(1), auj + Duration::days(9)).await.is_err(), "remise future");
    assert!(ent.convoquer_conseil(etab, p.id, cast.cpe.user_id, "cpe", envoi, "recommande", remise, remise + Duration::days(5)).await.is_err());
    let p = ent.convoquer_conseil(etab, p.id, dir.0, dir.1, envoi, "main_propre", remise, remise + Duration::days(5)).await.unwrap();
    assert_eq!((p.convocation_mode.as_deref(), p.convocation_remise_le), (Some("main_propre"), Some(remise)));
    // En base : délai hors bornes et convocation sans mode refusés.
    for sql in [
        "UPDATE ent_procedure_disciplinaire SET delai_convocation_jours = 4 WHERE id = $1",
        "UPDATE ent_procedure_disciplinaire SET convocation_mode = 'pigeon' WHERE id = $1",
        "UPDATE ent_procedure_disciplinaire SET convocation_remise_le = NULL WHERE id = $1",
    ] {
        assert!(sqlx::query(sql).bind(p.id).execute(ent.pool_verif()).await.is_err(), "{sql}");
    }
}

// ─── T5. RLS stricte sur les tables touchées ──────────────────────────────────────────────────────

#[tokio::test]
async fn d0_rls_stricte_registre_procedures_alertes_editions() {
    let Some(url) = crate::url_guard::url_labo_ou_echec() else { return };
    let (proprietaire, strict) = crate::tests_rls_stricte::proprietaire_et_strict(&url).await;
    let a = crate::tests_rls_stricte::seed_supplementaire(&strict).await;
    let b = crate::tests_rls_stricte::seed_supplementaire(&strict).await;
    let auj = strict.aujourdhui_etablissement(a.etablissement_id).await.unwrap();
    // Une ligne par table dans A, par le rôle strict.
    let blame = type_sanction(&proprietaire, &a, Some("blame")).await;
    let jour = NaiveDate::from_ymd_opt(auj.year() - 4, 10, 1).unwrap();
    let s = strict.prononcer_sanction(cmd(&a, a.eleve_lea_id, blame, jour, None)).await.unwrap();
    let r = strict.discipline_effacer_echues(a.etablissement_id, auj, None).await.unwrap();
    assert!(r.effacees.contains(&s.id), "effacement sous rôle strict");
    let p = procedure_decidee(&strict, &a, a.eleve_tom_id, auj).await;
    let tpl = strict
        .creer_edition_vs_for_actor(
            "cpe",
            domain_eleve::CreerEditionVs { etablissement_id: a.etablissement_id, code: format!("ed_{}", suffixe()), titre: "t".into(), corps: "c".into(), actor_user_id: a.cpe.user_id },
        )
        .await
        .unwrap();
    let alerte = strict
        .creer_alerte_cpe_for_actor(
            "cpe",
            domain_eleve::CreerAlerteCpe {
                etablissement_id: a.etablissement_id,
                eleve_id: a.eleve_lea_id,
                titre: "t".into(),
                detail: "d".into(),
                severite: "info".into(),
                visible_famille: false,
                jour: auj,
                actor_user_id: a.cpe.user_id,
            },
        )
        .await
        .unwrap();
    // Le contexte de B ne voit aucune de ces lignes.
    for (table, id, cible) in [
        ("ent_dis_effacement", "sanction_id", s.id),
        ("ent_procedure_disciplinaire", "id", p),
        ("ent_edition_vs", "id", tpl.id),
        ("ent_alerte_cpe", "id", alerte.id),
    ] {
        let mut tx = crate::tenant_tx::TenantTx::begin(strict.pool(), b.etablissement_id).await.unwrap();
        let n: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM {table} WHERE {id} = $1"))
            .bind(cible)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(n, 0, "{table} visible depuis un autre établissement");
        let mut tx = crate::tenant_tx::TenantTx::begin(strict.pool(), a.etablissement_id).await.unwrap();
        let n: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM {table} WHERE {id} = $1"))
            .bind(cible)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(n, 1, "{table} invisible dans son établissement");
    }
    // Le registre de B est vide de A ; la direction de B ne lit pas le registre de A.
    assert!(strict.registre_effacements_for_actor(b.etablissement_id, b.direction.user_id, "direction").await.unwrap().iter().all(|l| l.sanction_id != s.id));
    // (L'établissement d'un appel vient de la session côté API : l'isolation est éprouvée ci-dessus par la RLS.)
}
