//! Socle 20, lot C10 : exercices à correction automatique (§15, CC-64 à CC-67, CC-85, R-C20, R-C31, R-C43), contre la base
//! locale de test (feature `labo`). Sous-module de `tests_cahier` (fixture `Fx`, un établissement neuf par test). Aucun
//! résultat ne dépend de l'heure réelle : l'instant de chaque geste de l'élève est passé explicitement, à partir d'un instant
//! de référence posé après la visibilité du travail.

use super::*;
use chrono::{DateTime, Duration, Utc};
use domain_eleve::DomainError;
use ent_types::cahier_c10::*;
use ent_types::cahier_c2::*;

async fn jour(fx: &Fx) -> NaiveDate {
    fx.ent.jour_etab(fx.cast.etablissement_id).await.unwrap()
}

async fn ouvre(fx: &Fx, a_partir_de: NaiveDate) -> NaiveDate {
    sqlx::query_scalar(
        "SELECT d::date FROM generate_series($2::date, $2::date + 60, interval '1 day') AS d
          WHERE NOT ent_cdt_jour_ferme($1, d::date) ORDER BY 1 LIMIT 1",
    )
    .bind(fx.cast.etablissement_id)
    .bind(a_partir_de)
    .fetch_one(fx.ent.pool())
    .await
    .unwrap()
}

async fn cours_a(fx: &Fx) -> Uuid {
    sqlx::query_scalar("SELECT cours_id FROM ent_service_enseignement WHERE id = $1")
        .bind(fx.service_a)
        .fetch_one(fx.ent.pool())
        .await
        .unwrap()
}

/// Un travail publié et visible pour la classe A (échéance dans quelques jours). Renvoie (travail, instant de référence).
async fn travail_publie(fx: &Fx) -> (Uuid, DateTime<Utc>) {
    let cours = cours_a(fx).await;
    let j = ouvre(fx, jour(fx).await + Duration::days(5)).await;
    let b = TravailC2Body {
        cours_ids: vec![cours],
        seance_donnee_id: None,
        echeance_seance_id: None,
        echeance_prochaine_seance: false,
        echeance_jour: Some(j),
        echeance_heure: NaiveTime::from_hms_opt(18, 0, 0),
        nature: "exercices".into(),
        titre: format!("Exercices {}", &Uuid::new_v4().to_string()[..8]),
        consigne: "Faites l'exercice en ligne.".into(),
        duree_estimee_min: Some(20),
        rendu: "aucun".into(),
        retard_accepte: true,
        formats: vec![],
        eleve_ids: vec![],
        ia_autorisee: "non".into(),
        publication: "maintenant".into(),
        publie_a: None,
        publie_jour: None,
        publie_heure: None,
    };
    let id = fx
        .ent
        .cdt_travaux_creer(&fx.prof(), b)
        .await
        .unwrap()
        .travaux[0]
        .id;
    sqlx::query("UPDATE ent_cdt_travail SET visible_a = now() - interval '1 minute' WHERE id = $1 AND visible_a > now() - interval '1 minute'")
        .bind(id)
        .execute(fx.ent.pool())
        .await
        .unwrap();
    let visible: DateTime<Utc> =
        sqlx::query_scalar("SELECT visible_a FROM ent_cdt_travail WHERE id = $1")
            .bind(id)
            .fetch_one(fx.ent.pool())
            .await
            .unwrap();
    (id, visible + Duration::seconds(30))
}

fn qcm(libelles: &[(&str, bool)]) -> QuestionBody {
    QuestionBody {
        type_question: "choix_unique".into(),
        enonce: "Quelle est la bonne réponse ?".into(),
        points: 2.0,
        explication: Some("Parce que.".into()),
        facultative: false,
        choix: libelles
            .iter()
            .map(|(l, c)| ChoixBody {
                libelle: (*l).into(),
                correct: *c,
                apparie: None,
            })
            .collect(),
        vrai: None,
        reponses: vec![],
        tolerance: None,
        casse: false,
        accents: false,
    }
}

fn courte(enonce: &str, acceptees: &[&str]) -> QuestionBody {
    QuestionBody {
        type_question: "courte".into(),
        enonce: enonce.into(),
        points: 1.0,
        explication: None,
        facultative: false,
        choix: vec![],
        vrai: None,
        reponses: acceptees
            .iter()
            .map(|v| ReponseAttendueBody {
                trou: 1,
                valeur: (*v).into(),
            })
            .collect(),
        tolerance: None,
        casse: false,
        accents: false,
    }
}

fn exercice(titre: &str, questions: Vec<QuestionBody>) -> ExerciceBody {
    ExerciceBody {
        titre: titre.into(),
        consigne: "Répondez.".into(),
        matiere_id: None,
        partage: "prive".into(),
        tentatives_max: 2,
        melange: false,
        correction: "remise".into(),
        duree_limite_min: None,
        questions,
    }
}

fn standard() -> ExerciceBody {
    exercice(
        "Capitales",
        vec![
            qcm(&[("Lyon", false), ("Paris", true), ("Nice", false)]),
            courte("Capitale de l'Italie ?", &["Rome"]),
        ],
    )
}

async fn joindre(fx: &Fx, travail: Uuid, ex: Uuid) {
    fx.ent
        .cdt_c10_joindre(
            &fx.prof(),
            travail,
            JoindreBody {
                exercice_ids: vec![ex],
            },
        )
        .await
        .unwrap();
}

fn choix_par_libelle(t: &TentativeEleveDto, rang: usize, libelle: &str) -> Uuid {
    t.questions[rang]
        .choix
        .iter()
        .find(|c| c.libelle == libelle)
        .unwrap()
        .id
}

fn choisir(appareil: Uuid, c: Uuid) -> ReponseBody {
    ReponseBody {
        appareil,
        elements: vec![ElementBody {
            rang: 1,
            choix_id: Some(c),
            valeur: None,
        }],
    }
}

fn ecrire(appareil: Uuid, v: &str) -> ReponseBody {
    ReponseBody {
        appareil,
        elements: vec![ElementBody {
            rang: 1,
            choix_id: None,
            valeur: Some(v.into()),
        }],
    }
}

fn est_conflit(r: Result<impl std::fmt::Debug, EntDbError>) -> bool {
    matches!(
        r,
        Err(EntDbError::Refus(crate::service::RefusMetier::Conflit, _))
    )
}

#[tokio::test]
async fn c10_banque_privee_editeur_valide_et_versions_figees_a_la_publication() {
    let Some(fx) = fixture().await else {
        eprintln!("skip: ENT_DATABASE_URL");
        return;
    };
    // Éditeur : un choix unique a exactement un bon choix ; un texte à trous numérote ses trous dans l'ordre.
    let faux = exercice("x", vec![qcm(&[("A", true), ("B", true)])]);
    assert!(matches!(
        fx.ent.cdt_c10_exercice_creer(&fx.prof(), faux).await,
        Err(EntDbError::Refus(crate::service::RefusMetier::Invalide, _))
    ));
    let mut trous = courte("Le [[2]] boit du [[1]].", &[]);
    trous.type_question = "trous".into();
    trous.reponses = vec![
        ReponseAttendueBody {
            trou: 1,
            valeur: "chat".into(),
        },
        ReponseAttendueBody {
            trou: 2,
            valeur: "lait".into(),
        },
    ];
    assert!(fx
        .ent
        .cdt_c10_exercice_creer(&fx.prof(), exercice("x", vec![trous]))
        .await
        .is_err());

    let ex = fx
        .ent
        .cdt_c10_exercice_creer(&fx.prof(), standard())
        .await
        .unwrap();
    assert_eq!(
        (
            ex.resume.version,
            ex.resume.fige,
            ex.resume.bareme,
            ex.resume.nb_questions
        ),
        (1, false, 3.0, 2)
    );
    // Banque privée : un collègue ne la lit pas (même réponse qu'un exercice inexistant).
    assert!(matches!(
        fx.ent
            .cdt_c10_exercice_lire(&fx.prof2(), ex.resume.id)
            .await,
        Err(EntDbError::Domain(DomainError::NotFound))
    ));
    assert!(fx
        .ent
        .cdt_c10_banque(&fx.prof2())
        .await
        .map(|b| b.mes.is_empty() && b.discipline.is_empty())
        .unwrap_or(true));
    // Non figé : modifié en place.
    let mut b = standard();
    b.titre = "Capitales d'Europe".into();
    let m = fx
        .ent
        .cdt_c10_exercice_modifier(&fx.prof(), ex.resume.id, b.clone())
        .await
        .unwrap();
    assert_eq!(
        (m.resume.id, m.resume.version, m.nouvelle_version),
        (ex.resume.id, 1, false)
    );

    // Joint à un travail publié : figé ; la structure ne se modifie plus en base.
    let (travail, _) = travail_publie(&fx).await;
    joindre(&fx, travail, ex.resume.id).await;
    let lu = fx
        .ent
        .cdt_c10_exercice_lire(&fx.prof(), ex.resume.id)
        .await
        .unwrap();
    assert!(lu.resume.fige);
    let refus = sqlx::query("UPDATE ent_cdt_question SET enonce = 'autre' WHERE exercice_id = $1")
        .bind(ex.resume.id)
        .execute(fx.ent.pool())
        .await;
    assert!(refus.is_err(), "structure d'un exercice figé modifiable");
    let refus = sqlx::query("DELETE FROM ent_cdt_choix WHERE question_id IN (SELECT id FROM ent_cdt_question WHERE exercice_id = $1)")
        .bind(ex.resume.id)
        .execute(fx.ent.pool())
        .await;
    assert!(refus.is_err());
    assert!(sqlx::query("DELETE FROM ent_cdt_exercice WHERE id = $1")
        .bind(ex.resume.id)
        .execute(fx.ent.pool())
        .await
        .is_err());
    // Modifier un exercice figé crée une nouvelle version ; le travail garde la sienne.
    b.titre = "Capitales (v2)".into();
    let v2 = fx
        .ent
        .cdt_c10_exercice_modifier(&fx.prof(), ex.resume.id, b.clone())
        .await
        .unwrap();
    assert!(v2.nouvelle_version);
    assert_ne!(v2.resume.id, ex.resume.id);
    assert_eq!(
        (
            v2.resume.version,
            v2.racine_id,
            v2.parent_id,
            v2.resume.fige
        ),
        (2, ex.resume.id, Some(ex.resume.id), false)
    );
    let joints = fx.ent.cdt_c10_joints(&fx.prof(), travail).await.unwrap();
    assert_eq!(
        joints.iter().map(|j| j.exercice_id).collect::<Vec<_>>(),
        vec![ex.resume.id]
    );
    // Une ancienne version ne se modifie plus ; la banque ne montre que la dernière.
    assert!(est_conflit(
        fx.ent
            .cdt_c10_exercice_modifier(&fx.prof(), ex.resume.id, b)
            .await
    ));
    let banque = fx.ent.cdt_c10_banque(&fx.prof()).await.unwrap();
    assert_eq!(
        banque.mes.iter().map(|e| e.id).collect::<Vec<_>>(),
        vec![v2.resume.id]
    );
}

#[tokio::test]
async fn c10_passation_sujet_sans_corrige_correction_serveur_et_score_propose() {
    let Some(fx) = fixture().await else {
        eprintln!("skip: ENT_DATABASE_URL");
        return;
    };
    let (notes_avant,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM eva_resultat WHERE etablissement_id = $1 AND eleve_id = $2",
    )
    .bind(fx.cast.etablissement_id)
    .bind(fx.x.id)
    .fetch_one(fx.ent.pool())
    .await
    .unwrap();
    let ex = fx
        .ent
        .cdt_c10_exercice_creer(&fx.prof(), standard())
        .await
        .unwrap();
    let (travail, t0) = travail_publie(&fx).await;
    joindre(&fx, travail, ex.resume.id).await;
    let liste = fx
        .ent
        .cdt_c10_passation(&fx.eleve(&fx.x), travail, t0)
        .await
        .unwrap();
    assert_eq!(
        (
            liste.len(),
            liste[0].tentatives_faites,
            liste[0].peut_commencer,
            liste[0].bareme
        ),
        (1, 0, true, 3.0)
    );
    let appareil = Uuid::new_v4();
    let t = fx
        .ent
        .cdt_c10_commencer(&fx.eleve(&fx.x), travail, ex.resume.id, appareil, t0)
        .await
        .unwrap();
    // R-C31 : ni `correct`, ni réponse acceptée, ni explication dans le sujet avant la correction.
    let json = serde_json::to_string(&t).unwrap();
    assert!(t.corrections.is_empty());
    assert!(
        !json.contains("\"correct\"") && !json.contains("Rome") && !json.contains("Parce que"),
        "{json}"
    );
    assert_eq!(t.score_propose, None);
    let paris = choix_par_libelle(&t, 0, "Paris");
    let r = fx
        .ent
        .cdt_c10_repondre(
            &fx.eleve(&fx.x),
            t.id,
            t.questions[0].id,
            choisir(appareil, paris),
            t0 + Duration::seconds(20),
        )
        .await
        .unwrap();
    assert!(
        r.correction.is_none(),
        "mode « remise » : aucune correction avant la remise"
    );
    // Une réponse se change tant que la tentative est ouverte (au fil de l'eau).
    fx.ent
        .cdt_c10_repondre(
            &fx.eleve(&fx.x),
            t.id,
            t.questions[1].id,
            ecrire(appareil, "Milan"),
            t0 + Duration::seconds(30),
        )
        .await
        .unwrap();
    fx.ent
        .cdt_c10_repondre(
            &fx.eleve(&fx.x),
            t.id,
            t.questions[1].id,
            ecrire(appareil, "  rome "),
            t0 + Duration::seconds(40),
        )
        .await
        .unwrap();
    let fin = fx
        .ent
        .cdt_c10_terminer(&fx.eleve(&fx.x), t.id, appareil, t0 + Duration::seconds(50))
        .await
        .unwrap();
    assert_eq!(
        (fin.score_propose, fin.bareme, fin.terminee_par.as_deref()),
        (Some(3.0), 3.0, Some("eleve"))
    );
    assert_eq!(fin.corrections.len(), 2);
    assert!(fin.corrections.iter().all(|c| c.correcte));
    // Une tentative terminée ne se rouvre pas et ses réponses sont gelées en base.
    assert!(est_conflit(
        fx.ent
            .cdt_c10_repondre(
                &fx.eleve(&fx.x),
                t.id,
                t.questions[0].id,
                choisir(appareil, paris),
                t0 + Duration::seconds(60)
            )
            .await
    ));
    let gel = sqlx::query("DELETE FROM ent_cdt_tentative_element WHERE reponse_id IN (SELECT id FROM ent_cdt_tentative_reponse WHERE tentative_id = $1)")
        .bind(t.id)
        .execute(fx.ent.pool())
        .await;
    assert!(gel.is_err());
    assert!(sqlx::query(
        "UPDATE ent_cdt_tentative SET terminee_le = NULL, terminee_par = NULL WHERE id = $1"
    )
    .bind(t.id)
    .execute(fx.ent.pool())
    .await
    .is_err());
    // R-C20 : aucune note n'est produite ; seulement un score proposé.
    let (notes,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM eva_resultat WHERE etablissement_id = $1 AND eleve_id = $2",
    )
    .bind(fx.cast.etablissement_id)
    .bind(fx.x.id)
    .fetch_one(fx.ent.pool())
    .await
    .unwrap();
    assert_eq!(notes, notes_avant);
    // Statistiques du professeur : par question et par élève du public, sans indicateur cumulé.
    let st = fx
        .ent
        .cdt_c10_statistiques(&fx.prof(), travail, ex.resume.id)
        .await
        .unwrap();
    assert_eq!((st.tentatives_terminees, st.score_moyen), (1, Some(3.0)));
    assert_eq!(
        st.questions[1].frequentes,
        vec![ReponseFrequenteDto {
            reponse: "rome".into(),
            nombre: 1
        }]
    );
    assert_eq!(st.questions[0].taux_reussite, Some(100.0));
    let x = st.eleves.iter().find(|e| e.eleve_id == fx.x.id).unwrap();
    assert_eq!((x.tentatives, x.meilleur_score), (1, Some(3.0)));
    assert!(
        st.eleves.iter().all(|e| e.eleve_id != fx.y.id),
        "élève hors du public"
    );
    let detail = fx
        .ent
        .cdt_c10_tentatives_eleve(&fx.prof(), travail, ex.resume.id, fx.x.id)
        .await
        .unwrap();
    assert_eq!(detail.len(), 1);
    assert_eq!(detail[0].reponses.len(), 2);
}

#[tokio::test]
async fn c10_une_seule_tentative_ouverte_reprise_sur_un_autre_appareil_et_coupure_creditee() {
    let Some(fx) = fixture().await else {
        eprintln!("skip: ENT_DATABASE_URL");
        return;
    };
    let mut b = standard();
    b.duree_limite_min = Some(10);
    let ex = fx.ent.cdt_c10_exercice_creer(&fx.prof(), b).await.unwrap();
    let (travail, t0) = travail_publie(&fx).await;
    joindre(&fx, travail, ex.resume.id).await;
    let (pc, tablette) = (Uuid::new_v4(), Uuid::new_v4());
    let t = fx
        .ent
        .cdt_c10_commencer(&fx.eleve(&fx.x), travail, ex.resume.id, pc, t0)
        .await
        .unwrap();
    assert_eq!(t.fin_prevue_le, Some(t0 + Duration::minutes(10)));
    fx.ent
        .cdt_c10_repondre(
            &fx.eleve(&fx.x),
            t.id,
            t.questions[1].id,
            ecrire(pc, "Rome"),
            t0 + Duration::minutes(1),
        )
        .await
        .unwrap();
    // CC-67 + CC-66 : coupure de 4 minutes, reprise sur la tablette : même tentative, jeton transféré, 4 minutes créditées.
    let r = fx
        .ent
        .cdt_c10_commencer(
            &fx.eleve(&fx.x),
            travail,
            ex.resume.id,
            tablette,
            t0 + Duration::minutes(5),
        )
        .await
        .unwrap();
    assert_eq!((r.id, r.reprise), (t.id, true));
    assert_eq!(r.fin_prevue_le, Some(t0 + Duration::minutes(14)));
    assert_eq!(
        r.reponses.len(),
        1,
        "réponses enregistrées avant la coupure conservées"
    );
    assert!(est_conflit(
        fx.ent
            .cdt_c10_repondre(
                &fx.eleve(&fx.x),
                t.id,
                t.questions[0].id,
                ecrire(pc, "x"),
                t0 + Duration::minutes(6)
            )
            .await
    ));
    let paris = choix_par_libelle(&r, 0, "Paris");
    fx.ent
        .cdt_c10_repondre(
            &fx.eleve(&fx.x),
            t.id,
            t.questions[0].id,
            choisir(tablette, paris),
            t0 + Duration::minutes(6),
        )
        .await
        .unwrap();
    // Contre-revue M2 : une reprise sur le MÊME appareil, sans coupure démontrée, ne crédite rien.
    let r = fx
        .ent
        .cdt_c10_commencer(
            &fx.eleve(&fx.x),
            travail,
            ex.resume.id,
            tablette,
            t0 + Duration::minutes(8),
        )
        .await
        .unwrap();
    assert_eq!(
        (r.reprise, r.fin_prevue_le),
        (false, Some(t0 + Duration::minutes(14))),
        "même appareil : aucun crédit"
    );
    // Le crédit de coupure est plafonné (10 minutes par tentative, et la moitié de la durée accordée : 5 minutes ici, dont
    // 4 déjà créditées).
    let r = fx
        .ent
        .cdt_c10_commencer(
            &fx.eleve(&fx.x),
            travail,
            ex.resume.id,
            pc,
            t0 + Duration::minutes(13),
        )
        .await
        .unwrap();
    assert_eq!(r.fin_prevue_le, Some(t0 + Duration::minutes(15)));
    // Temps écoulé : la tentative est close avec ses réponses, par le temps.
    let close = fx
        .ent
        .cdt_c10_tentative_lire(&fx.eleve(&fx.x), t.id, t0 + Duration::minutes(21))
        .await
        .unwrap();
    assert_eq!(
        (
            close.terminee_par.as_deref(),
            close.terminee_le,
            close.score_propose
        ),
        (Some("temps"), Some(t0 + Duration::minutes(15)), Some(3.0))
    );
    // Contre-revue F2 : la clôture par le temps publie l'événement, comme une remise.
    assert_eq!(fx.nb_evenements("cahier.tentative_terminee").await, 1);
    // Deuxième et dernière tentative, puis plus rien.
    let t2 = fx
        .ent
        .cdt_c10_commencer(
            &fx.eleve(&fx.x),
            travail,
            ex.resume.id,
            pc,
            t0 + Duration::minutes(22),
        )
        .await
        .unwrap();
    assert_eq!(t2.numero, 2);
    fx.ent
        .cdt_c10_terminer(&fx.eleve(&fx.x), t2.id, pc, t0 + Duration::minutes(23))
        .await
        .unwrap();
    assert_eq!(fx.nb_evenements("cahier.tentative_terminee").await, 2);
    assert!(est_conflit(
        fx.ent
            .cdt_c10_commencer(
                &fx.eleve(&fx.x),
                travail,
                ex.resume.id,
                pc,
                t0 + Duration::minutes(24)
            )
            .await
    ));
    // Un exercice déjà passé ne se retire plus du travail.
    assert!(est_conflit(
        fx.ent
            .cdt_c10_joindre(
                &fx.prof(),
                travail,
                JoindreBody {
                    exercice_ids: vec![]
                }
            )
            .await
    ));
}

#[tokio::test]
async fn c10_temps_majore_applique_seul_sans_motif() {
    let Some(fx) = fixture().await else {
        eprintln!("skip: ENT_DATABASE_URL");
        return;
    };
    let auj = jour(&fx).await;
    sqlx::query("INSERT INTO ent_cdt_amenagement_simule (id, etablissement_id, eleve_id, code, valeur_pct, du) VALUES ($1, $2, $3, 'temps_majore', 50, $4)")
        .bind(Uuid::new_v4())
        .bind(fx.cast.etablissement_id)
        .bind(fx.x.id)
        .bind(auj - Duration::days(10))
        .execute(fx.ent.pool())
        .await
        .unwrap();
    let mut b = standard();
    b.duree_limite_min = Some(20);
    let ex = fx.ent.cdt_c10_exercice_creer(&fx.prof(), b).await.unwrap();
    let (travail, t0) = travail_publie(&fx).await;
    joindre(&fx, travail, ex.resume.id).await;
    let lx = fx
        .ent
        .cdt_c10_passation(&fx.eleve(&fx.x), travail, t0)
        .await
        .unwrap();
    let lw = fx
        .ent
        .cdt_c10_passation(&fx.eleve(&fx.w), travail, t0)
        .await
        .unwrap();
    assert_eq!(
        (lx[0].duree_accordee_min, lw[0].duree_accordee_min),
        (Some(30), Some(20))
    );
    let t = fx
        .ent
        .cdt_c10_commencer(&fx.eleve(&fx.x), travail, ex.resume.id, Uuid::new_v4(), t0)
        .await
        .unwrap();
    assert_eq!(t.fin_prevue_le, Some(t0 + Duration::minutes(30)));
    let s = serde_json::to_string(&(lx, t)).unwrap();
    assert!(
        !s.contains("majore")
            && !s.contains("amenagement")
            && !s.contains("pct")
            && !s.contains("motif"),
        "{s}"
    );
}

#[tokio::test]
async fn c10_correction_apres_chaque_question_et_reponse_alors_figee() {
    let Some(fx) = fixture().await else {
        eprintln!("skip: ENT_DATABASE_URL");
        return;
    };
    let mut b = standard();
    b.correction = "question".into();
    // Une seule tentative : la dernière, son corrigé accompagne le verdict (contre-revue M1, voir le test suivant).
    b.tentatives_max = 1;
    let ex = fx.ent.cdt_c10_exercice_creer(&fx.prof(), b).await.unwrap();
    let (travail, t0) = travail_publie(&fx).await;
    joindre(&fx, travail, ex.resume.id).await;
    let ap = Uuid::new_v4();
    let t = fx
        .ent
        .cdt_c10_commencer(&fx.eleve(&fx.x), travail, ex.resume.id, ap, t0)
        .await
        .unwrap();
    let lyon = choix_par_libelle(&t, 0, "Lyon");
    let r = fx
        .ent
        .cdt_c10_repondre(
            &fx.eleve(&fx.x),
            t.id,
            t.questions[0].id,
            choisir(ap, lyon),
            t0 + Duration::seconds(10),
        )
        .await
        .unwrap();
    // CC-85 : la correction de cette question seule, après la réponse.
    let c = r.correction.unwrap();
    assert!(!c.correcte);
    assert_eq!(c.choix_corrects, vec![choix_par_libelle(&t, 0, "Paris")]);
    assert_eq!(c.explication.as_deref(), Some("Parce que."));
    let lue = fx
        .ent
        .cdt_c10_tentative_lire(&fx.eleve(&fx.x), t.id, t0 + Duration::seconds(15))
        .await
        .unwrap();
    assert_eq!(
        lue.corrections
            .iter()
            .map(|c| c.question_id)
            .collect::<Vec<_>>(),
        vec![t.questions[0].id],
        "la question non répondue reste sans corrigé"
    );
    assert!(!serde_json::to_string(&lue).unwrap().contains("Rome"));
    assert!(est_conflit(
        fx.ent
            .cdt_c10_repondre(
                &fx.eleve(&fx.x),
                t.id,
                t.questions[0].id,
                choisir(ap, choix_par_libelle(&t, 0, "Paris")),
                t0 + Duration::seconds(20)
            )
            .await
    ));
}

#[tokio::test]
async fn c10_corrige_faux_rectifie_scores_proposes_recalcules_et_journalises() {
    let Some(fx) = fixture().await else {
        eprintln!("skip: ENT_DATABASE_URL");
        return;
    };
    // Le corrigé désigne « Lyon » à tort.
    let ex = fx
        .ent
        .cdt_c10_exercice_creer(
            &fx.prof(),
            exercice("Capitales", vec![qcm(&[("Lyon", true), ("Paris", false)])]),
        )
        .await
        .unwrap();
    let (travail, t0) = travail_publie(&fx).await;
    joindre(&fx, travail, ex.resume.id).await;
    let mut ids = Vec::new();
    for e in [&fx.x, &fx.w] {
        let ap = Uuid::new_v4();
        let t = fx
            .ent
            .cdt_c10_commencer(&fx.eleve(e), travail, ex.resume.id, ap, t0)
            .await
            .unwrap();
        let paris = choix_par_libelle(&t, 0, "Paris");
        fx.ent
            .cdt_c10_repondre(
                &fx.eleve(e),
                t.id,
                t.questions[0].id,
                choisir(ap, paris),
                t0 + Duration::seconds(5),
            )
            .await
            .unwrap();
        let fin = fx
            .ent
            .cdt_c10_terminer(&fx.eleve(e), t.id, ap, t0 + Duration::seconds(10))
            .await
            .unwrap();
        assert_eq!(fin.score_propose, Some(0.0));
        ids.push(t.id);
    }
    let lu = fx
        .ent
        .cdt_c10_exercice_lire(&fx.prof(), ex.resume.id)
        .await
        .unwrap();
    let q = &lu.questions[0];
    let (lyon, paris) = (q.choix[0].id, q.choix[1].id);
    // Un corrigé incohérent (aucun bon choix) est refusé ; un collègue ne corrige pas.
    let incoherent = CorrectionBody {
        motif: "corrigé faux".into(),
        questions: vec![CorrigeQuestionBody {
            question_id: q.id,
            choix: vec![CorrigeChoixBody {
                choix_id: lyon,
                correct: false,
                apparie: None,
            }],
            vrai: None,
            reponses: None,
            tolerance: None,
            casse: None,
            accents: None,
            explication: None,
        }],
    };
    assert!(fx
        .ent
        .cdt_c10_corriger(&fx.prof(), ex.resume.id, incoherent.clone())
        .await
        .is_err());
    assert!(fx
        .ent
        .cdt_c10_corriger(&fx.prof2(), ex.resume.id, incoherent.clone())
        .await
        .is_err());
    let mut bon = incoherent;
    bon.questions[0].choix.push(CorrigeChoixBody {
        choix_id: paris,
        correct: true,
        apparie: None,
    });
    let c = fx
        .ent
        .cdt_c10_corriger(&fx.prof(), ex.resume.id, bon)
        .await
        .unwrap();
    assert_eq!(
        (
            c.version_corrige,
            c.tentatives_recalculees,
            c.scores_changes
        ),
        (2, 2, 2)
    );
    for id in ids {
        let (score, version): (f64, i32) = sqlx::query_as(
            "SELECT score_propose::float8, version_corrige FROM ent_cdt_tentative WHERE id = $1",
        )
        .bind(id)
        .fetch_one(fx.ent.pool())
        .await
        .unwrap();
        assert_eq!((score, version), (2.0, 2));
    }
    let (journal,): (i64,) = sqlx::query_as("SELECT count(*) FROM ent_cdt_exercice_correction WHERE exercice_id = $1 AND motif = 'corrigé faux'")
        .bind(ex.resume.id)
        .fetch_one(fx.ent.pool())
        .await
        .unwrap();
    assert_eq!(journal, 1);
    assert!(
        sqlx::query("DELETE FROM ent_cdt_exercice_correction WHERE exercice_id = $1")
            .bind(ex.resume.id)
            .execute(fx.ent.pool())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn c10_seul_un_eleve_du_public_passe_l_exercice() {
    let Some(fx) = fixture().await else {
        eprintln!("skip: ENT_DATABASE_URL");
        return;
    };
    let ex = fx
        .ent
        .cdt_c10_exercice_creer(&fx.prof(), standard())
        .await
        .unwrap();
    let (travail, t0) = travail_publie(&fx).await;
    joindre(&fx, travail, ex.resume.id).await;
    // Un élève d'une autre classe : introuvable ; un parent, un professeur : interdit.
    assert!(matches!(
        fx.ent
            .cdt_c10_passation(&fx.eleve(&fx.y), travail, t0)
            .await,
        Err(EntDbError::Domain(DomainError::NotFound))
    ));
    assert!(matches!(
        fx.ent
            .cdt_c10_commencer(&fx.eleve(&fx.y), travail, ex.resume.id, Uuid::new_v4(), t0)
            .await,
        Err(EntDbError::Domain(DomainError::NotFound))
    ));
    assert!(matches!(
        fx.ent
            .cdt_c10_passation(&fx.parent(&fx.x), travail, t0)
            .await,
        Err(EntDbError::Forbidden)
    ));
    assert!(matches!(
        fx.ent
            .cdt_c10_commencer(&fx.prof(), travail, ex.resume.id, Uuid::new_v4(), t0)
            .await,
        Err(EntDbError::Forbidden)
    ));
    // Avant la visibilité du travail : introuvable.
    assert!(matches!(
        fx.ent
            .cdt_c10_passation(&fx.eleve(&fx.x), travail, t0 - Duration::hours(2))
            .await,
        Err(EntDbError::Domain(DomainError::NotFound))
    ));
    // La tentative d'un élève n'est pas lisible d'un autre.
    let t = fx
        .ent
        .cdt_c10_commencer(&fx.eleve(&fx.x), travail, ex.resume.id, Uuid::new_v4(), t0)
        .await
        .unwrap();
    assert!(matches!(
        fx.ent
            .cdt_c10_tentative_lire(&fx.eleve(&fx.w), t.id, t0)
            .await,
        Err(EntDbError::Domain(DomainError::NotFound))
    ));
    // Statistiques : intervenants en saisie du cours seulement.
    assert!(fx
        .ent
        .cdt_c10_statistiques(&fx.prof2(), travail, ex.resume.id)
        .await
        .is_err());
    // On ne joint que son propre exercice.
    // (Contre-revue F9 : l'exercice du collègue existe vraiment, posé en base puisque `prof2` n'enseigne rien ici ; sinon
    // le refus ne prouverait rien.)
    let autre = Uuid::new_v4();
    sqlx::query("INSERT INTO ent_cdt_exercice (id, etablissement_id, auteur_user_id, titre, racine_id) VALUES ($1, $2, $3, 'Du collègue', $1)")
        .bind(autre)
        .bind(fx.cast.etablissement_id)
        .bind(fx.prof2().user_id)
        .execute(fx.ent.pool())
        .await
        .unwrap();
    assert!(fx
        .ent
        .cdt_c10_joindre(
            &fx.prof(),
            travail,
            JoindreBody {
                exercice_ids: vec![ex.resume.id, autre]
            }
        )
        .await
        .is_err());
}

/// Échéance du travail et délai de ramassage de l'année (S20-09), pour poser les instants des tests.
async fn echeance_et_ramassage(fx: &Fx, travail: Uuid) -> (DateTime<Utc>, Duration) {
    let (echeance, jours, fixee): (DateTime<Utc>, i64, bool) = sqlx::query_as(
        "SELECT t.echeance_le,
                COALESCE((SELECT r.cloture_ramassage_jours FROM ent_cdt_reglage r
                           WHERE r.etablissement_id = t.etablissement_id AND r.annee_id = t.annee_id), 14)::int8,
                t.cloture_ramassage_le IS NOT NULL
           FROM ent_cdt_travail t WHERE t.id = $1",
    )
    .bind(travail)
    .fetch_one(fx.ent.pool())
    .await
    .unwrap();
    assert!(
        !fixee,
        "jeu : clôture du ramassage non fixée sur le travail"
    );
    (echeance, Duration::days(jours))
}

/// Remet une tentative de `e` : Paris (bon) ou Lyon (faux) à la question 1, `courte` à la question 2.
async fn passer(
    fx: &Fx,
    e: &LaboEleve,
    travail: Uuid,
    ex: Uuid,
    bon: bool,
    courte: &str,
    quand: DateTime<Utc>,
) -> TentativeEleveDto {
    let ap = Uuid::new_v4();
    let t = fx
        .ent
        .cdt_c10_commencer(&fx.eleve(e), travail, ex, ap, quand)
        .await
        .unwrap();
    let c = choix_par_libelle(&t, 0, if bon { "Paris" } else { "Lyon" });
    fx.ent
        .cdt_c10_repondre(
            &fx.eleve(e),
            t.id,
            t.questions[0].id,
            choisir(ap, c),
            quand + Duration::seconds(5),
        )
        .await
        .unwrap();
    fx.ent
        .cdt_c10_repondre(
            &fx.eleve(e),
            t.id,
            t.questions[1].id,
            ecrire(ap, courte),
            quand + Duration::seconds(10),
        )
        .await
        .unwrap();
    fx.ent
        .cdt_c10_terminer(&fx.eleve(e), t.id, ap, quand + Duration::seconds(15))
        .await
        .unwrap()
}

fn corrige_servi(t: &TentativeEleveDto) -> bool {
    let json = serde_json::to_string(&t.corrections).unwrap();
    json.contains("Rome") || json.contains("Parce que")
}

/// Contre-revue E1 : en mode « après l'échéance », le corrigé n'est servi qu'après la clôture du ramassage la plus tardive
/// du travail, et non dès l'échéance, tant qu'une tentative peut encore commencer (D-069, point 2).
#[tokio::test]
async fn c10_correction_apres_echeance_attend_la_cloture_du_ramassage() {
    let Some(fx) = fixture().await else {
        eprintln!("skip: ENT_DATABASE_URL");
        return;
    };
    let mut b = standard();
    b.correction = "echeance".into();
    b.tentatives_max = 3;
    let ex = fx.ent.cdt_c10_exercice_creer(&fx.prof(), b).await.unwrap();
    let (travail, t0) = travail_publie(&fx).await;
    joindre(&fx, travail, ex.resume.id).await;
    let (echeance, ramassage) = echeance_et_ramassage(&fx, travail).await;
    // Un camarade a un délai individuel de trois jours : sa clôture du ramassage est plus tardive.
    sqlx::query("INSERT INTO ent_cdt_echeance_eleve (id, etablissement_id, travail_id, eleve_id, echeance_le, motif_code) VALUES ($1, $2, $3, $4, $5, 'amenagement')")
        .bind(Uuid::new_v4())
        .bind(fx.cast.etablissement_id)
        .bind(travail)
        .bind(fx.w.id)
        .bind(echeance + Duration::days(3))
        .execute(fx.ent.pool())
        .await
        .unwrap();
    let t1 = passer(&fx, &fx.x, travail, ex.resume.id, false, "Milan", t0).await;
    assert!(t1.corrections.is_empty(), "avant l'échéance : rien");
    // Après l'échéance, avant la clôture : la passation reste ouverte, donc pas de corrigé.
    let apres = echeance + Duration::hours(1);
    let lue = fx
        .ent
        .cdt_c10_tentative_lire(&fx.eleve(&fx.x), t1.id, apres)
        .await
        .unwrap();
    assert!(
        lue.corrections.is_empty() && !corrige_servi(&lue),
        "corrigé servi entre l'échéance et la clôture du ramassage"
    );
    let t2 = passer(&fx, &fx.x, travail, ex.resume.id, true, "Rome", apres).await;
    assert_eq!(t2.numero, 2);
    assert!(t2.corrections.is_empty());
    // La clôture de l'élève est passée, pas celle du camarade à délai prolongé : toujours rien ; lui peut encore commencer.
    let entre = echeance + ramassage + Duration::hours(1);
    let lue = fx
        .ent
        .cdt_c10_tentative_lire(&fx.eleve(&fx.x), t1.id, entre)
        .await
        .unwrap();
    assert!(
        lue.corrections.is_empty(),
        "corrigé servi pendant qu'un camarade peut encore passer l'exercice"
    );
    assert!(est_conflit(
        fx.ent
            .cdt_c10_commencer(
                &fx.eleve(&fx.x),
                travail,
                ex.resume.id,
                Uuid::new_v4(),
                entre
            )
            .await
    ));
    let tw = fx
        .ent
        .cdt_c10_commencer(
            &fx.eleve(&fx.w),
            travail,
            ex.resume.id,
            Uuid::new_v4(),
            entre,
        )
        .await
        .unwrap();
    assert!(tw.corrections.is_empty());
    // Après la clôture la plus tardive : le corrigé complet.
    let fin = echeance + Duration::days(3) + ramassage + Duration::hours(1);
    let lue = fx
        .ent
        .cdt_c10_tentative_lire(&fx.eleve(&fx.x), t1.id, fin)
        .await
        .unwrap();
    assert_eq!(lue.corrections.len(), 2);
    assert!(lue.corrections.iter().all(|c| c.complete));
    assert!(corrige_servi(&lue));
    assert_eq!(
        lue.corrections[0].choix_corrects,
        vec![choix_par_libelle(&lue, 0, "Paris")]
    );
}

/// Contre-revue M1 : modes « remise » et « question » avec plusieurs tentatives : tant que l'élève peut repasser
/// l'exercice, il reçoit le verdict de chaque question, jamais le corrigé ; le corrigé vient avec la dernière tentative.
#[tokio::test]
async fn c10_corrige_reserve_a_la_derniere_tentative() {
    let Some(fx) = fixture().await else {
        eprintln!("skip: ENT_DATABASE_URL");
        return;
    };
    let ex = fx
        .ent
        .cdt_c10_exercice_creer(&fx.prof(), standard())
        .await
        .unwrap();
    let (travail, t0) = travail_publie(&fx).await;
    joindre(&fx, travail, ex.resume.id).await;
    let t1 = passer(&fx, &fx.x, travail, ex.resume.id, false, "Milan", t0).await;
    assert_eq!(t1.corrections.len(), 2);
    assert!(t1.corrections.iter().all(|c| !c.complete
        && !c.correcte
        && c.choix_corrects.is_empty()
        && c.explication.is_none()));
    assert!(!corrige_servi(&t1), "{:?}", t1.corrections);
    let lue = fx
        .ent
        .cdt_c10_tentative_lire(&fx.eleve(&fx.x), t1.id, t0 + Duration::minutes(1))
        .await
        .unwrap();
    assert!(!corrige_servi(&lue));
    // La seconde tentative ouverte : la première ne livre toujours pas le corrigé.
    let ap = Uuid::new_v4();
    let t2 = fx
        .ent
        .cdt_c10_commencer(
            &fx.eleve(&fx.x),
            travail,
            ex.resume.id,
            ap,
            t0 + Duration::minutes(2),
        )
        .await
        .unwrap();
    let lue = fx
        .ent
        .cdt_c10_tentative_lire(&fx.eleve(&fx.x), t1.id, t0 + Duration::minutes(3))
        .await
        .unwrap();
    assert!(
        !corrige_servi(&lue),
        "corrigé servi pendant la dernière tentative"
    );
    let fin = fx
        .ent
        .cdt_c10_terminer(&fx.eleve(&fx.x), t2.id, ap, t0 + Duration::minutes(4))
        .await
        .unwrap();
    assert!(fin.corrections.iter().all(|c| c.complete));
    assert!(corrige_servi(&fin));
    let lue = fx
        .ent
        .cdt_c10_tentative_lire(&fx.eleve(&fx.x), t1.id, t0 + Duration::minutes(5))
        .await
        .unwrap();
    assert!(lue.corrections.iter().all(|c| c.complete) && corrige_servi(&lue));

    // Mode « question », deux tentatives : le verdict de la question répondue, sans son corrigé.
    let mut b = standard();
    b.correction = "question".into();
    let exq = fx.ent.cdt_c10_exercice_creer(&fx.prof(), b).await.unwrap();
    let (travail_q, t0) = travail_publie(&fx).await;
    joindre(&fx, travail_q, exq.resume.id).await;
    let ap = Uuid::new_v4();
    let t = fx
        .ent
        .cdt_c10_commencer(&fx.eleve(&fx.x), travail_q, exq.resume.id, ap, t0)
        .await
        .unwrap();
    let r = fx
        .ent
        .cdt_c10_repondre(
            &fx.eleve(&fx.x),
            t.id,
            t.questions[0].id,
            ReponseBody {
                appareil: ap,
                elements: vec![],
            },
            t0 + Duration::seconds(5),
        )
        .await
        .unwrap();
    let c = r.correction.expect("verdict de la question");
    assert!(!c.correcte && !c.complete && c.choix_corrects.is_empty() && c.explication.is_none());
    let lue = fx
        .ent
        .cdt_c10_tentative_lire(&fx.eleve(&fx.x), t.id, t0 + Duration::seconds(10))
        .await
        .unwrap();
    assert_eq!(lue.corrections.len(), 1);
    assert!(!corrige_servi(&lue));
}

/// Contre-revue M4 : une tentative d'une année close ne bloque plus la rectification d'un corrigé faux ; elle garde son
/// score (R-C28), celles de l'année ouverte sont recalculées.
#[tokio::test]
async fn c10_rectification_epargne_les_tentatives_d_une_annee_close() {
    let Some(fx) = fixture().await else {
        eprintln!("skip: ENT_DATABASE_URL");
        return;
    };
    let pool = fx.ent.pool();
    let etab = fx.cast.etablissement_id;
    let ex = fx
        .ent
        .cdt_c10_exercice_creer(
            &fx.prof(),
            exercice("Capitales", vec![qcm(&[("Lyon", true), ("Paris", false)])]),
        )
        .await
        .unwrap();
    let (travail, t0) = travail_publie(&fx).await;
    joindre(&fx, travail, ex.resume.id).await;
    let ap = Uuid::new_v4();
    let t = fx
        .ent
        .cdt_c10_commencer(&fx.eleve(&fx.x), travail, ex.resume.id, ap, t0)
        .await
        .unwrap();
    let paris = choix_par_libelle(&t, 0, "Paris");
    fx.ent
        .cdt_c10_repondre(
            &fx.eleve(&fx.x),
            t.id,
            t.questions[0].id,
            choisir(ap, paris),
            t0 + Duration::seconds(5),
        )
        .await
        .unwrap();
    fx.ent
        .cdt_c10_terminer(&fx.eleve(&fx.x), t.id, ap, t0 + Duration::seconds(10))
        .await
        .unwrap();
    // Le même exercice a servi une autre année, close depuis : une tentative terminée (Paris, 0 point) y reste.
    let annee_b = Uuid::new_v4();
    sqlx::query("INSERT INTO ent_annee_scolaire (id, etablissement_id, libelle, date_debut, date_fin, courante) VALUES ($1, $2, 'C10 année B', DATE '2030-09-01', DATE '2031-07-01', false)")
        .bind(annee_b)
        .bind(etab)
        .execute(pool)
        .await
        .unwrap();
    let t_b = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO ent_cdt_travail (id, etablissement_id, cours_id, annee_id, donne_le, echeance_mode, echeance_le, nature_id, titre, consigne, auteur_user_id)
         SELECT $3, etablissement_id, cours_id, $2, donne_le, echeance_mode, echeance_le, nature_id, 'Travail de l''année B', consigne, auteur_user_id FROM ent_cdt_travail WHERE id = $1",
    )
    .bind(travail)
    .bind(annee_b)
    .bind(t_b)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO ent_cdt_travail_exercice (etablissement_id, travail_id, exercice_id, ordre, par_user_id) VALUES ($1, $2, $3, 1, $4)")
        .bind(etab)
        .bind(t_b)
        .bind(ex.resume.id)
        .bind(fx.prof().user_id)
        .execute(pool)
        .await
        .unwrap();
    let (tent_b, rep_b) = (Uuid::new_v4(), Uuid::new_v4());
    sqlx::query("INSERT INTO ent_cdt_tentative (id, etablissement_id, exercice_id, travail_id, eleve_id, numero, commencee_le, dernier_signe_le, appareil) VALUES ($1, $2, $3, $4, $5, 1, now(), now(), $6)")
        .bind(tent_b)
        .bind(etab)
        .bind(ex.resume.id)
        .bind(t_b)
        .bind(fx.w.id)
        .bind(Uuid::new_v4())
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO ent_cdt_tentative_reponse (id, etablissement_id, tentative_id, question_id, repondue_le, correcte, points) VALUES ($1, $2, $3, $4, now(), false, 0)")
        .bind(rep_b)
        .bind(etab)
        .bind(tent_b)
        .bind(t.questions[0].id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO ent_cdt_tentative_element (id, etablissement_id, reponse_id, rang, choix_id) VALUES ($1, $2, $3, 1, $4)")
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(rep_b)
        .bind(paris)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("UPDATE ent_cdt_tentative SET terminee_le = now(), terminee_par = 'eleve', score_propose = 0, bareme = 2, version_corrige = 1 WHERE id = $1")
        .bind(tent_b)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE ent_annee_scolaire SET cloturee_le = now() WHERE etablissement_id = $1 AND id = $2",
    )
    .bind(etab)
    .bind(annee_b)
    .execute(pool)
    .await
    .unwrap();
    let lu = fx
        .ent
        .cdt_c10_exercice_lire(&fx.prof(), ex.resume.id)
        .await
        .unwrap();
    let q = &lu.questions[0];
    let bon = CorrectionBody {
        motif: "corrigé faux".into(),
        questions: vec![CorrigeQuestionBody {
            question_id: q.id,
            choix: vec![
                CorrigeChoixBody {
                    choix_id: q.choix[0].id,
                    correct: false,
                    apparie: None,
                },
                CorrigeChoixBody {
                    choix_id: q.choix[1].id,
                    correct: true,
                    apparie: None,
                },
            ],
            vrai: None,
            reponses: None,
            tolerance: None,
            casse: None,
            accents: None,
            explication: None,
        }],
    };
    let c = fx
        .ent
        .cdt_c10_corriger(&fx.prof(), ex.resume.id, bon)
        .await
        .expect("la rectification réussit malgré la tentative de l'année close");
    assert_eq!(
        (
            c.version_corrige,
            c.tentatives_recalculees,
            c.scores_changes
        ),
        (2, 1, 1)
    );
    for (id, attendu) in [(t.id, (2.0, 2)), (tent_b, (0.0, 1))] {
        let got: (f64, i32) = sqlx::query_as(
            "SELECT score_propose::float8, version_corrige FROM ent_cdt_tentative WHERE id = $1",
        )
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(got, attendu);
    }
}

/// Contre-revue M5 : un temps majoré saisi sans pourcentage supprime le chronomètre (§15), il ne laisse pas la durée normale.
#[tokio::test]
async fn c10_temps_majore_sans_pourcentage_sans_chronometre() {
    let Some(fx) = fixture().await else {
        eprintln!("skip: ENT_DATABASE_URL");
        return;
    };
    let auj = jour(&fx).await;
    sqlx::query("INSERT INTO ent_cdt_amenagement_simule (id, etablissement_id, eleve_id, code, valeur_pct, du) VALUES ($1, $2, $3, 'temps_majore', NULL, $4)")
        .bind(Uuid::new_v4())
        .bind(fx.cast.etablissement_id)
        .bind(fx.x.id)
        .bind(auj - Duration::days(10))
        .execute(fx.ent.pool())
        .await
        .unwrap();
    let mut b = standard();
    b.duree_limite_min = Some(20);
    let ex = fx.ent.cdt_c10_exercice_creer(&fx.prof(), b).await.unwrap();
    let (travail, t0) = travail_publie(&fx).await;
    joindre(&fx, travail, ex.resume.id).await;
    let lx = fx
        .ent
        .cdt_c10_passation(&fx.eleve(&fx.x), travail, t0)
        .await
        .unwrap();
    let lw = fx
        .ent
        .cdt_c10_passation(&fx.eleve(&fx.w), travail, t0)
        .await
        .unwrap();
    assert_eq!(
        (lx[0].duree_accordee_min, lw[0].duree_accordee_min),
        (None, Some(20))
    );
    let t = fx
        .ent
        .cdt_c10_commencer(&fx.eleve(&fx.x), travail, ex.resume.id, Uuid::new_v4(), t0)
        .await
        .unwrap();
    assert_eq!((t.fin_prevue_le, t.secondes_restantes), (None, None));
    // Bien au-delà des 20 minutes, la tentative reste ouverte.
    let lue = fx
        .ent
        .cdt_c10_tentative_lire(&fx.eleve(&fx.x), t.id, t0 + Duration::minutes(45))
        .await
        .unwrap();
    assert_eq!(lue.terminee_le, None);
}

/// Contre-revue F1 : un travail retiré de la diffusion pendant une tentative n'accepte plus de réponse (la remise, qui
/// ne fait que clore, reste possible).
#[tokio::test]
async fn c10_travail_retire_plus_de_reponse() {
    let Some(fx) = fixture().await else {
        eprintln!("skip: ENT_DATABASE_URL");
        return;
    };
    let ex = fx
        .ent
        .cdt_c10_exercice_creer(&fx.prof(), standard())
        .await
        .unwrap();
    let (travail, t0) = travail_publie(&fx).await;
    joindre(&fx, travail, ex.resume.id).await;
    let ap = Uuid::new_v4();
    let t = fx
        .ent
        .cdt_c10_commencer(&fx.eleve(&fx.x), travail, ex.resume.id, ap, t0)
        .await
        .unwrap();
    fx.ent
        .cdt_c10_repondre(
            &fx.eleve(&fx.x),
            t.id,
            t.questions[1].id,
            ecrire(ap, "Rome"),
            t0 + Duration::seconds(5),
        )
        .await
        .unwrap();
    fx.ent
        .cdt_travail_retirer(&fx.prof(), travail, "publié par erreur")
        .await
        .unwrap();
    assert!(est_conflit(
        fx.ent
            .cdt_c10_repondre(
                &fx.eleve(&fx.x),
                t.id,
                t.questions[1].id,
                ecrire(ap, "Milan"),
                t0 + Duration::seconds(10)
            )
            .await
    ));
    let fin = fx
        .ent
        .cdt_c10_terminer(&fx.eleve(&fx.x), t.id, ap, t0 + Duration::seconds(15))
        .await
        .unwrap();
    assert_eq!(fin.reponses.len(), 1);
    assert_eq!(fin.score_propose, Some(1.0));
}

/// Contre-revue F10 : cloisonnement par établissement avec de VRAIS objets de A (exercice, travail joint, tentative) visés
/// depuis B : chaque route rend « introuvable » ou un refus, et rien n'est écrit chez A.
#[tokio::test]
async fn c10_un_autre_etablissement_ne_voit_ni_n_ecrit_rien() {
    let Some(fx) = fixture().await else {
        eprintln!("skip: ENT_DATABASE_URL");
        return;
    };
    let Some(fb) = fixture().await else { return };
    assert_ne!(fx.cast.etablissement_id, fb.cast.etablissement_id);
    let ex = fx
        .ent
        .cdt_c10_exercice_creer(&fx.prof(), standard())
        .await
        .unwrap();
    let (travail, t0) = travail_publie(&fx).await;
    joindre(&fx, travail, ex.resume.id).await;
    let ap = Uuid::new_v4();
    let t = fx
        .ent
        .cdt_c10_commencer(&fx.eleve(&fx.x), travail, ex.resume.id, ap, t0)
        .await
        .unwrap();
    let introuvable = |r: Result<(), EntDbError>| {
        matches!(
            r,
            Err(EntDbError::Domain(DomainError::NotFound)) | Err(EntDbError::Forbidden)
        )
    };
    let (pb, eb) = (fb.prof(), fb.eleve(&fb.x));
    assert!(introuvable(
        fb.ent
            .cdt_c10_exercice_lire(&pb, ex.resume.id)
            .await
            .map(|_| ())
    ));
    assert!(introuvable(
        fb.ent
            .cdt_c10_exercice_copier(&pb, ex.resume.id)
            .await
            .map(|_| ())
    ));
    assert!(introuvable(
        fb.ent.cdt_c10_exercice_archiver(&pb, ex.resume.id).await
    ));
    assert!(introuvable(
        fb.ent.cdt_c10_joints(&pb, travail).await.map(|_| ())
    ));
    assert!(introuvable(
        fb.ent
            .cdt_c10_statistiques(&pb, travail, ex.resume.id)
            .await
            .map(|_| ())
    ));
    assert!(introuvable(
        fb.ent
            .cdt_c10_tentatives_eleve(&pb, travail, ex.resume.id, fx.x.id)
            .await
            .map(|_| ())
    ));
    assert!(introuvable(
        fb.ent.cdt_c10_passation(&eb, travail, t0).await.map(|_| ())
    ));
    assert!(introuvable(
        fb.ent
            .cdt_c10_commencer(&eb, travail, ex.resume.id, ap, t0)
            .await
            .map(|_| ())
    ));
    assert!(introuvable(
        fb.ent
            .cdt_c10_tentative_lire(&eb, t.id, t0)
            .await
            .map(|_| ())
    ));
    assert!(introuvable(
        fb.ent
            .cdt_c10_repondre(&eb, t.id, t.questions[1].id, ecrire(ap, "Rome"), t0)
            .await
            .map(|_| ())
    ));
    assert!(introuvable(
        fb.ent.cdt_c10_terminer(&eb, t.id, ap, t0).await.map(|_| ())
    ));
    // Rien n'a bougé chez A : la tentative reste ouverte et sans réponse, l'exercice n'est ni archivé ni copié.
    let (ouverte, reponses, archive, copies): (bool, i64, bool, i64) = sqlx::query_as(
        "SELECT (SELECT terminee_le IS NULL FROM ent_cdt_tentative WHERE id = $1),
                (SELECT count(*) FROM ent_cdt_tentative_reponse WHERE tentative_id = $1),
                (SELECT archivee_le IS NOT NULL FROM ent_cdt_exercice WHERE id = $2),
                (SELECT count(*) FROM ent_cdt_exercice WHERE copie_de_id = $2)",
    )
    .bind(t.id)
    .bind(ex.resume.id)
    .fetch_one(fx.ent.pool())
    .await
    .unwrap();
    assert_eq!((ouverte, reponses, archive, copies), (true, 0, false, 0));
}
