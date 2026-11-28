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
    // Le crédit de coupure est plafonné (10 minutes par tentative).
    let r = fx
        .ent
        .cdt_c10_commencer(
            &fx.eleve(&fx.x),
            travail,
            ex.resume.id,
            tablette,
            t0 + Duration::minutes(13),
        )
        .await
        .unwrap();
    assert_eq!(r.fin_prevue_le, Some(t0 + Duration::minutes(20)));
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
        (Some("temps"), Some(t0 + Duration::minutes(20)), Some(3.0))
    );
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
    let autre = fx.ent.cdt_c10_exercice_creer(&fx.prof2(), standard()).await;
    if let Ok(autre) = autre {
        assert!(fx
            .ent
            .cdt_c10_joindre(
                &fx.prof(),
                travail,
                JoindreBody {
                    exercice_ids: vec![ex.resume.id, autre.resume.id]
                }
            )
            .await
            .is_err());
    }
}
