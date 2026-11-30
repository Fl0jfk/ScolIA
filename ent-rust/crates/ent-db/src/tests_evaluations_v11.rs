//! Socle 21, lot V11 « alertes précoces », partie déterministe : tests sur base (feature `labo`). Aucune horloge réelle
//! dans le calcul : jour fixe 2031-10-20 (monde V1 : année 2031-2032, T1 puis T2), dates d'évaluation fixes.

use super::*;
use crate::tests_evaluations::labo;
use crate::tests_evaluations_v1::{
    affecter, d, evaluation, exec, monde_v1, note, statut, u, DIR, PROF, W,
};
use chrono::NaiveDate;
use domain_eleve::evaluation_moteur::{Comptage, ReglesMoteur, StatutCalcul};
use ent_types::evaluations_v11::*;
use uuid::Uuid;

const CPE: &str = "cpe";

fn jour() -> NaiveDate {
    d(2031, 10, 20)
}

struct Fx {
    w: W,
    autre_prof: Uuid,
    cpe: Uuid,
    parent: Uuid,
}

async fn ecrire(ent: &PgEnt, prof: Uuid, ev: Uuid, eleve: Uuid, valeur_m: i64) {
    ent.eva_v1_ecrire_resultat_for_actor_test(prof, ev, eleve, Some(valeur_m), StatutCalcul::Note)
        .await;
}

impl PgEnt {
    /// Écrit un résultat par le service (le professeur du cours), ou échoue le test.
    async fn eva_v1_ecrire_resultat_for_actor_test(
        &self,
        prof: Uuid,
        ev: Uuid,
        eleve: Uuid,
        valeur_m: Option<i64>,
        s: StatutCalcul,
    ) {
        let etab: Uuid =
            sqlx::query_scalar("SELECT etablissement_id FROM eva_evaluation WHERE id = $1")
                .bind(ev)
                .fetch_one(self.pool_verif())
                .await
                .unwrap();
        let corps = match valeur_m {
            Some(v) => note(ev, eleve, v),
            None => statut(ev, eleve, s),
        };
        self.eva_v1_ecrire_resultat_for_actor(etab, prof, PROF, &corps)
            .await
            .unwrap_or_else(|e| panic!("écriture du résultat : {e:?}"));
    }
}

async fn absent(ent: &PgEnt, prof: Uuid, ev: Uuid, eleve: Uuid) {
    ent.eva_v1_ecrire_resultat_for_actor_test(prof, ev, eleve, None, StatutCalcul::Absent)
        .await;
}

/// Évaluation **publiée** : depuis la contre-revue (M1), le PP et le CPE référent ne calculent que sur les évaluations
/// publiées ; le scénario des alertes porte sur des notes que la famille voit.
async fn eval(ent: &PgEnt, w: &W, cours: Uuid, date: NaiveDate, titre: &str) -> Uuid {
    evaluation(
        ent,
        w,
        cours,
        date,
        titre,
        20.0,
        1.0,
        Comptage::Normal,
        true,
    )
    .await
}

/// Le monde des alertes : classe A (Abbott, Bones, Corner), le professeur du labo y est professeur principal et
/// enseigne les maths ; un autre professeur y enseigne le français.
///
/// * Abbott : 16 puis 6 en maths, 14 puis 7 en français → moyenne générale 15 puis 6,5 (baisse de 8,5 points).
/// * Bones : 12 partout ; trois absences aux maths de T2, mais un aménagement de scolarité actif (CE-70).
/// * Corner : 12 partout ; trois absences aux maths de T2, sans aménagement.
async fn monde(ent: &PgEnt, cast: &LaboCast) -> Fx {
    let w = monde_v1(ent, cast).await;
    let autre_prof: Uuid = sqlx::query_scalar(
        "SELECT prof_user_id FROM ent_service_enseignement WHERE etablissement_id = $1 AND cours_id = $2",
    )
    .bind(w.etab)
    .bind(w.cours_fr)
    .fetch_one(ent.pool_verif())
    .await
    .unwrap();
    exec(
        ent,
        "UPDATE ent_service_enseignement SET professeur_principal = true
          WHERE etablissement_id = $1 AND cours_id = $2 AND prof_user_id = $3",
        vec![u(w.etab), u(w.cours_maths), u(w.prof)],
    )
    .await;
    ent.eva_v1_definir_regles_for_actor(
        w.etab,
        w.direction,
        DIR,
        w.annee,
        &ReglesMoteur::default(),
        500,
    )
    .await
    .unwrap();
    let [a, b, c] = [w.eleves_a[0], w.eleves_a[1], w.eleves_a[2]];
    let m1 = eval(ent, &w, w.cours_maths, d(2031, 10, 10), "Maths T1").await;
    let f1 = eval(ent, &w, w.cours_fr, d(2031, 10, 11), "Français T1").await;
    let m2 = eval(ent, &w, w.cours_maths, d(2032, 1, 15), "Maths T2").await;
    let f2 = eval(ent, &w, w.cours_fr, d(2032, 1, 16), "Français T2").await;
    for (ev, prof, va, vb) in [
        (m1, w.prof, 16_000, 12_000),
        (f1, autre_prof, 14_000, 12_000),
        (m2, w.prof, 6_000, 12_000),
        (f2, autre_prof, 7_000, 12_000),
    ] {
        ecrire(ent, prof, ev, a, va).await;
        ecrire(ent, prof, ev, b, vb).await;
        ecrire(ent, prof, ev, c, vb).await;
    }
    for i in 0..3 {
        let ev = eval(
            ent,
            &w,
            w.cours_maths,
            d(2032, 2, 2 + i),
            &format!("Interrogation {i}"),
        )
        .await;
        absent(ent, w.prof, ev, b).await;
        absent(ent, w.prof, ev, c).await;
        ecrire(ent, w.prof, ev, a, 6_000).await;
    }
    exec(
        ent,
        "INSERT INTO ent_amenagement (id, etablissement_id, eleve_id, code, portee, date_debut, defini_par_user_id)
         VALUES ($1, $2, $3, 'emploi_du_temps_amenage', 'les_deux', '2031-09-01', $4)",
        vec![u(Uuid::new_v4()), u(w.etab), u(b), u(w.direction)],
    )
    .await;
    Fx {
        w,
        autre_prof,
        cpe: cast.cpe.user_id,
        parent: cast.parent_lea.user_id,
    }
}

fn regles(e: &EleveAlerteDto) -> Vec<RegleAlerte> {
    e.alertes.iter().map(|a| a.regle).collect()
}

async fn consultations(ent: &PgEnt, etab: Uuid, vue: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM eva_alerte_consultation WHERE etablissement_id = $1 AND vue = $2",
    )
    .bind(etab)
    .bind(vue)
    .fetch_one(ent.pool_verif())
    .await
    .unwrap()
}

#[tokio::test]
async fn v11_alertes_de_classe_expliquees_ce70_reglage_et_journal() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let fx = monde(&ent, &cast).await;
    let w = &fx.w;
    let [a, c] = [w.eleves_a[0], w.eleves_a[2]];

    // Le professeur principal voit les alertes de sa classe (position normale par défaut).
    let v = ent
        .eva_v11_alertes_classe_for_actor(w.etab, w.prof, PROF, jour(), w.classe_a, w.t2)
        .await
        .unwrap();
    assert_eq!(v.seuils.position, PositionAlertes::Normal);
    assert_eq!(v.effectif, 3);
    assert_eq!(v.periode_precedente_id, Some(w.t1));
    let ids: Vec<Uuid> = v.eleves.iter().map(|e| e.eleve_id).collect();
    assert_eq!(
        ids,
        vec![a, c],
        "Bones n'a pas d'alerte (absences sous aménagement, CE-70) ; rangés par nom"
    );
    let abbott = &v.eleves[0];
    assert_eq!(
        regles(abbott),
        vec![RegleAlerte::BaisseGenerale],
        "deux matières sous 8 : sous le seuil de 3"
    );
    assert_eq!(abbott.moyenne_generale_precedente_m, Some(15_000));
    assert!(
        abbott.alertes[0].faits[0].contains("15") && abbott.alertes[0].faits[0].contains("6,5"),
        "{:?}",
        abbott.alertes[0].faits
    );
    assert_eq!(regles(&v.eleves[1]), vec![RegleAlerte::AbsencesEvaluations]);
    assert_eq!(
        v.eleves[1].alertes[0].faits[0],
        "3 absences aux évaluations de la période."
    );
    assert!(v.mention.contains("sans intelligence artificielle"));
    for e in &v.eleves {
        for x in &e.alertes {
            assert!(
                x.faits.iter().all(|t| !t.contains("aménagement")),
                "la nature d'un aménagement n'est jamais dite"
            );
        }
    }

    // T1 : pas de période précédente, aucune baisse ; avertissement explicite.
    let v1 = ent
        .eva_v11_alertes_classe_for_actor(w.etab, w.direction, DIR, jour(), w.classe_a, w.t1)
        .await
        .unwrap();
    assert!(v1.eleves.is_empty());
    assert!(v1
        .avertissements
        .iter()
        .any(|x| x.contains("Aucune période précédente")));

    // Réglage : le professeur le lit, ne le change pas ; la direction passe en strict → deux matières suffisent.
    let r = ent
        .eva_v11_reglage_for_actor(w.etab, w.prof, PROF, w.annee)
        .await
        .unwrap();
    assert_eq!(r.positions.len(), 3);
    let corps = DefinirReglageAlertesBody {
        annee_id: w.annee,
        position: PositionAlertes::Strict,
    };
    assert!(matches!(
        ent.eva_v11_definir_reglage_for_actor(w.etab, w.prof, PROF, &corps)
            .await,
        Err(EntDbError::Forbidden)
    ));
    let r = ent
        .eva_v11_definir_reglage_for_actor(w.etab, w.direction, DIR, &corps)
        .await
        .unwrap();
    assert_eq!(r.seuils.position, PositionAlertes::Strict);
    let v = ent
        .eva_v11_alertes_classe_for_actor(w.etab, w.prof, PROF, jour(), w.classe_a, w.t2)
        .await
        .unwrap();
    assert_eq!(
        regles(&v.eleves[0]),
        vec![RegleAlerte::BaisseGenerale, RegleAlerte::MatieresSousSeuil]
    );

    // Droits : un professeur qui n'est pas PP, un CPE sans mission, une famille : refusés.
    for (qui, role) in [(fx.autre_prof, PROF), (fx.cpe, CPE), (fx.parent, "parent")] {
        assert!(
            matches!(
                ent.eva_v11_alertes_classe_for_actor(w.etab, qui, role, jour(), w.classe_a, w.t2)
                    .await,
                Err(EntDbError::Forbidden)
            ),
            "{role}"
        );
    }
    // Le CPE référent du niveau de la classe (mission) voit les alertes.
    let niveau = Uuid::new_v4();
    exec(
        &ent,
        "INSERT INTO ent_niveau (id, etablissement_id, code, libelle) VALUES ($1, $2, $3, $3)",
        vec![
            u(niveau),
            u(w.etab),
            crate::tests_evaluations_v1::t(&format!("N{}", &niveau.simple().to_string()[..6])),
        ],
    )
    .await;
    exec(
        &ent,
        "UPDATE ent_classe SET niveau_id = $2 WHERE id = $1",
        vec![u(w.classe_a), u(niveau)],
    )
    .await;
    let agent: Uuid = sqlx::query_scalar(
        "SELECT a.id FROM ent_agent a JOIN ent_personne p ON p.etablissement_id = a.etablissement_id AND p.id = a.personne_id
          WHERE a.etablissement_id = $1 AND p.user_id = $2 AND a.fusionne_dans_agent_id IS NULL",
    )
    .bind(w.etab)
    .bind(fx.cpe)
    .fetch_one(ent.pool_verif())
    .await
    .expect("le CPE du labo a un agent");
    {
        let mission = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO ent_mission (id, etablissement_id, type_id, agent_id, du)
             SELECT $1, $2, id, $3, '2031-09-01' FROM ent_mission_type WHERE code = 'cpe_referent' AND etablissement_id IS NULL",
        )
        .bind(mission)
        .bind(w.etab)
        .bind(agent)
        .execute(ent.pool_verif())
        .await
        .unwrap();
        exec(
            &ent,
            "INSERT INTO ent_mission_perimetre (id, etablissement_id, mission_id, nature, cible_id)
             VALUES (gen_random_uuid(), $1, $2, 'niveau', $3)",
            vec![u(w.etab), u(mission), u(niveau)],
        )
        .await;
        let v = ent
            .eva_v11_alertes_classe_for_actor(w.etab, fx.cpe, CPE, jour(), w.classe_a, w.t2)
            .await
            .unwrap();
        assert_eq!(v.eleves.len(), 2);
    }

    // Journal : chaque lecture laisse une ligne ; ajout seul ; la direction seule le lit.
    assert!(consultations(&ent, w.etab, "classe").await >= 3);
    let j = ent
        .eva_v11_consultations_for_actor(
            w.etab,
            w.direction,
            DIR,
            d(2099, 1, 1),
            Some(d(2026, 1, 1)),
            None,
        )
        .await;
    assert!(j.is_err(), "fenêtre de plus d'un an refusée");
    assert!(matches!(
        ent.eva_v11_consultations_for_actor(w.etab, w.prof, PROF, jour(), None, None)
            .await,
        Err(EntDbError::Forbidden)
    ));
    let maj =
        sqlx::query("UPDATE eva_alerte_consultation SET vue = 'cours' WHERE etablissement_id = $1")
            .bind(w.etab)
            .execute(ent.pool_verif())
            .await;
    assert!(maj.is_err(), "journal en ajout seul");
}

#[tokio::test]
async fn v11_alertes_du_cours_pour_son_professeur_seulement() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let fx = monde(&ent, &cast).await;
    let w = &fx.w;
    let v = ent
        .eva_v11_alertes_cours_for_actor(w.etab, w.prof, PROF, jour(), w.cours_maths, w.t2)
        .await
        .unwrap();
    assert_eq!(v.effectif, 3);
    assert_eq!(v.sous_seuil, 1, "« 1 élève sous 8 dans ce groupe »");
    let ids: Vec<Uuid> = v.eleves.iter().map(|e| e.eleve_id).collect();
    assert_eq!(ids, vec![w.eleves_a[0], w.eleves_a[2]]);
    assert_eq!(v.eleves[0].moyenne_cours_m, Some(6_000));
    assert_eq!(v.eleves[0].alertes[0].regle, RegleAlerte::CoursSousSeuil);
    assert_eq!(
        v.eleves[1].alertes[0].regle,
        RegleAlerte::AbsencesEvaluations
    );
    // L'autre professeur ne lit pas le cours de maths ; la famille non plus.
    for (qui, role) in [(fx.autre_prof, PROF), (fx.parent, "parent")] {
        assert!(matches!(
            ent.eva_v11_alertes_cours_for_actor(w.etab, qui, role, jour(), w.cours_maths, w.t2)
                .await,
            Err(EntDbError::Forbidden)
        ));
    }
    // Il lit le sien : Abbott a 7 en français (sous 8).
    let f = ent
        .eva_v11_alertes_cours_for_actor(w.etab, fx.autre_prof, PROF, jour(), w.cours_fr, w.t2)
        .await
        .unwrap();
    assert_eq!(f.sous_seuil, 1);
    assert_eq!(consultations(&ent, w.etab, "cours").await, 2);
}

#[tokio::test]
async fn v11_ce_qui_a_change_et_suites_humaines() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let fx = monde(&ent, &cast).await;
    let w = &fx.w;
    let a = w.eleves_a[0];
    exec(
        &ent,
        "INSERT INTO eva_appreciation (id, etablissement_id, periode_id, eleve_id, type, texte, etat, auteur)
         VALUES ($1, $2, $3, $4, 'generale', 'Très bon trimestre, à poursuivre.', 'validee', $5),
                ($6, $2, $3, $4, 'vie_scolaire', 'Brouillon jamais montré', 'brouillon', $5)",
        vec![u(Uuid::new_v4()), u(w.etab), u(w.t1), u(a), u(w.prof), u(Uuid::new_v4())],
    )
    .await;
    let c = ent
        .eva_v11_changements_for_actor(w.etab, w.prof, PROF, jour(), a, w.t2)
        .await
        .unwrap();
    assert_eq!(c.periode_precedente_id, Some(w.t1));
    assert_eq!(c.generale.avant_m, Some(15_000));
    assert_eq!(c.generale.apres_m, Some(6_500));
    assert_eq!(c.generale.ecart_m, Some(-8_500));
    assert_eq!(c.matieres.len(), 2);
    assert!(c.matieres.iter().all(|m| m.ecart_m.is_some_and(|e| e < 0)));
    assert_eq!(
        c.alertes_nouvelles
            .iter()
            .map(|x| x.regle)
            .collect::<Vec<_>>(),
        vec![RegleAlerte::BaisseGenerale]
    );
    assert!(c.alertes_levees.is_empty() && c.alertes_maintenues.is_empty());
    assert_eq!(
        c.appreciations_precedentes.len(),
        1,
        "seule l'appréciation validée est rappelée"
    );
    assert!(c.suites.is_empty());

    // Suite humaine : posée par le PP, datée, visible dans la vue de classe ; jamais modifiable.
    let corps = PoserSuiteBody {
        periode_id: w.t2,
        nature: NatureSuite::EntretienPrevu,
        commentaire: Some("Entretien avec l'élève jeudi".into()),
    };
    let s = ent
        .eva_v11_poser_suite_for_actor(w.etab, w.prof, PROF, jour(), a, &corps)
        .await
        .unwrap();
    assert_eq!(s.nature, NatureSuite::EntretienPrevu);
    assert_eq!(s.auteur_id, w.prof);
    let v = ent
        .eva_v11_alertes_classe_for_actor(w.etab, w.prof, PROF, jour(), w.classe_a, w.t2)
        .await
        .unwrap();
    assert_eq!(
        v.eleves[0].derniere_suite.as_ref().map(|x| x.id),
        Some(s.id)
    );
    let l = ent
        .eva_v11_suites_for_actor(w.etab, w.direction, DIR, jour(), a, w.t2)
        .await
        .unwrap();
    assert_eq!(l.len(), 1);
    assert!(sqlx::query("DELETE FROM eva_alerte_suite WHERE id = $1")
        .bind(s.id)
        .execute(ent.pool_verif())
        .await
        .is_err());
    // Un professeur qui n'est pas PP ne pose ni ne lit de suite, ni les changements ; la famille non plus.
    for (qui, role) in [(fx.autre_prof, PROF), (fx.parent, "parent")] {
        assert!(matches!(
            ent.eva_v11_poser_suite_for_actor(w.etab, qui, role, jour(), a, &corps)
                .await,
            Err(EntDbError::Forbidden)
        ));
        assert!(matches!(
            ent.eva_v11_changements_for_actor(w.etab, qui, role, jour(), a, w.t2)
                .await,
            Err(EntDbError::Forbidden)
        ));
    }
    // Un commentaire trop long est refusé ; un élève d'une autre classe n'est pas suivi par ce PP.
    let long = PoserSuiteBody {
        commentaire: Some("x".repeat(501)),
        ..corps.clone()
    };
    assert!(ent
        .eva_v11_poser_suite_for_actor(w.etab, w.prof, PROF, jour(), a, &long)
        .await
        .is_err());
    assert!(matches!(
        ent.eva_v11_poser_suite_for_actor(w.etab, w.prof, PROF, jour(), w.eleves_d[0], &corps)
            .await,
        Err(EntDbError::Forbidden)
    ));
    // Un élève arrivé en T2 n'a ni moyenne de T1, ni baisse : aucune alerte inventée.
    let nouveau = crate::tests_evaluations_v1::creer_eleve(&ent, w.etab, "Zabini").await;
    affecter(&ent, w.etab, w.annee, nouveau, w.classe_a, d(2032, 1, 5)).await;
    let c = ent
        .eva_v11_changements_for_actor(w.etab, w.prof, PROF, jour(), nouveau, w.t2)
        .await
        .unwrap();
    assert_eq!(c.generale.avant_m, None);
    assert!(c.alertes_nouvelles.is_empty());
    // Exclusions de l'IA : tout le personnel, pas la famille.
    assert!(ent.eva_v11_exclusions_ia_for_actor(PROF).unwrap().len() >= 4);
    assert!(matches!(
        ent.eva_v11_exclusions_ia_for_actor("parent"),
        Err(EntDbError::Forbidden)
    ));
}

/// Une année passée (2030-2031) : une classe (au niveau donné), son troisième trimestre ; Abbott y était inscrit.
struct AnneePassee {
    annee: Uuid,
    classe: Uuid,
    t3: Uuid,
}

async fn annee_passee(ent: &PgEnt, w: &W, niveau: Option<Uuid>) -> AnneePassee {
    let annee = Uuid::new_v4();
    exec(
        ent,
        "INSERT INTO ent_annee_scolaire (id, etablissement_id, libelle, date_debut, date_fin, courante)
         VALUES ($1, $2, '2030-2031', '2030-09-01', '2031-06-30', false)",
        vec![u(annee), u(w.etab)],
    )
    .await;
    let classe = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO ent_classe (id, etablissement_id, annee_id, code, libelle, niveau_id)
         VALUES ($1, $2, $3, $4, $4, $5)",
    )
    .bind(classe)
    .bind(w.etab)
    .bind(annee)
    .bind(format!("B{}", &classe.simple().to_string()[..6]))
    .bind(niveau)
    .execute(ent.pool_verif())
    .await
    .unwrap();
    let t3 = Uuid::new_v4();
    exec(
        ent,
        "INSERT INTO ent_periode (id, etablissement_id, annee_id, niveau_id, code, libelle, kind, ordre,
                                  date_debut, date_fin, date_arret_notes)
         VALUES ($1, $2, $3, NULL, 'T3', 'T3', 'trimestre', 3, '2031-04-01', '2031-06-30', '2031-06-15')",
        vec![u(t3), u(w.etab), u(annee)],
    )
    .await;
    exec(
        ent,
        "INSERT INTO ent_affectation (id, etablissement_id, annee_id, eleve_id, classe_id, date_debut, date_fin, source)
         VALUES ($1, $2, $3, $4, $5, '2030-09-01', '2031-06-30', 'saisie')",
        vec![u(Uuid::new_v4()), u(w.etab), u(annee), u(w.eleves_a[0]), u(classe)],
    )
    .await;
    AnneePassee { annee, classe, t3 }
}

/// E1 : l'acteur est refusé sur les vues d'élève et de classe et sur la pose d'une suite, pour la période donnée.
async fn refuse_partout(ent: &PgEnt, w: &W, qui: Uuid, role: &str, classe: Uuid, periode: Uuid) {
    let a = w.eleves_a[0];
    let corps = PoserSuiteBody {
        periode_id: periode,
        nature: NatureSuite::CelluleDeVeille,
        commentaire: Some("Suite posée hors de son suivi".into()),
    };
    assert!(
        matches!(
            ent.eva_v11_suites_for_actor(w.etab, qui, role, jour(), a, periode)
                .await,
            Err(EntDbError::Forbidden)
        ),
        "lecture des suites ({role})"
    );
    assert!(
        matches!(
            ent.eva_v11_changements_for_actor(w.etab, qui, role, jour(), a, periode)
                .await,
            Err(EntDbError::Forbidden)
        ),
        "ce qui a changé ({role})"
    );
    assert!(
        matches!(
            ent.eva_v11_poser_suite_for_actor(w.etab, qui, role, jour(), a, &corps)
                .await,
            Err(EntDbError::Forbidden)
        ),
        "pose d'une suite ({role})"
    );
    assert!(
        matches!(
            ent.eva_v11_alertes_classe_for_actor(w.etab, qui, role, jour(), classe, periode)
                .await,
            Err(EntDbError::Forbidden)
        ),
        "vue de classe ({role})"
    );
}

#[tokio::test]
async fn v11_ancien_pp_de_l_an_dernier_refuse_et_suites_bornees_a_l_annee() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let fx = monde(&ent, &cast).await;
    let w = &fx.w;
    let a = w.eleves_a[0];
    let passee = annee_passee(&ent, w, None).await;
    // L'autre professeur était PP de la classe d'Abbott l'an dernier ; son service garde le drapeau.
    exec(
        &ent,
        "INSERT INTO ent_service_enseignement (id, etablissement_id, annee_id, prof_user_id, matiere_id, matiere_libelle,
                                               classe_id, professeur_principal)
         VALUES ($1, $2, $3, $4, $5, '', $6, true)",
        vec![
            u(Uuid::new_v4()),
            u(w.etab),
            u(passee.annee),
            u(fx.autre_prof),
            u(w.francais),
            u(passee.classe),
        ],
    )
    .await;
    // La PP de cette année pose une suite au T2.
    let corps = PoserSuiteBody {
        periode_id: w.t2,
        nature: NatureSuite::EntretienPrevu,
        commentaire: Some("Entretien avec l'élève jeudi".into()),
    };
    let s = ent
        .eva_v11_poser_suite_for_actor(w.etab, w.prof, PROF, jour(), a, &corps)
        .await
        .unwrap();

    // L'ancien PP ne lit ni ne pose rien par la période de l'an dernier (E1, C1).
    refuse_partout(&ent, w, fx.autre_prof, PROF, passee.classe, passee.t3).await;
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM eva_alerte_suite WHERE etablissement_id = $1 AND eleve_id = $2"
        )
        .bind(w.etab)
        .bind(a)
        .fetch_one(ent.pool_verif())
        .await
        .unwrap(),
        1,
        "aucune suite indélébile posée par l'ancien PP"
    );

    // Les suites lues par une période de l'an dernier ne montrent pas celles de cette année (C2).
    let l = ent
        .eva_v11_suites_for_actor(w.etab, w.direction, DIR, jour(), a, passee.t3)
        .await
        .unwrap();
    assert!(l.is_empty(), "{l:?}");
    let l = ent
        .eva_v11_suites_for_actor(w.etab, w.direction, DIR, jour(), a, w.t2)
        .await
        .unwrap();
    assert_eq!(l.iter().map(|x| x.id).collect::<Vec<_>>(), vec![s.id]);

    // Un service de PP terminé avant le jour ne donne plus le suivi.
    exec(
        &ent,
        "UPDATE ent_service_enseignement SET au = '2031-10-01'
          WHERE etablissement_id = $1 AND cours_id = $2 AND prof_user_id = $3",
        vec![u(w.etab), u(w.cours_maths), u(w.prof)],
    )
    .await;
    refuse_partout(&ent, w, w.prof, PROF, w.classe_a, w.t2).await;
}

#[tokio::test]
async fn v11_cpe_referent_d_un_niveau_refuse_sur_une_annee_passee() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let fx = monde(&ent, &cast).await;
    let w = &fx.w;
    // Même niveau pour la classe de cette année et celle de l'an dernier.
    let niveau = Uuid::new_v4();
    exec(
        &ent,
        "INSERT INTO ent_niveau (id, etablissement_id, code, libelle) VALUES ($1, $2, $3, $3)",
        vec![
            u(niveau),
            u(w.etab),
            crate::tests_evaluations_v1::t(&format!("N{}", &niveau.simple().to_string()[..6])),
        ],
    )
    .await;
    exec(
        &ent,
        "UPDATE ent_classe SET niveau_id = $2 WHERE id = $1",
        vec![u(w.classe_a), u(niveau)],
    )
    .await;
    let passee = annee_passee(&ent, w, Some(niveau)).await;
    // Le CPE est référent du niveau cette année (mission en cours au jour).
    let agent: Uuid = sqlx::query_scalar(
        "SELECT a.id FROM ent_agent a JOIN ent_personne p ON p.etablissement_id = a.etablissement_id AND p.id = a.personne_id
          WHERE a.etablissement_id = $1 AND p.user_id = $2 AND a.fusionne_dans_agent_id IS NULL",
    )
    .bind(w.etab)
    .bind(fx.cpe)
    .fetch_one(ent.pool_verif())
    .await
    .expect("le CPE du labo a un agent");
    let mission = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO ent_mission (id, etablissement_id, type_id, agent_id, du)
         SELECT $1, $2, id, $3, '2031-09-01' FROM ent_mission_type WHERE code = 'cpe_referent' AND etablissement_id IS NULL",
    )
    .bind(mission)
    .bind(w.etab)
    .bind(agent)
    .execute(ent.pool_verif())
    .await
    .unwrap();
    exec(
        &ent,
        "INSERT INTO ent_mission_perimetre (id, etablissement_id, mission_id, nature, cible_id)
         VALUES (gen_random_uuid(), $1, $2, 'niveau', $3)",
        vec![u(w.etab), u(mission), u(niveau)],
    )
    .await;
    // Il suit la classe de cette année...
    ent.eva_v11_alertes_classe_for_actor(w.etab, fx.cpe, CPE, jour(), w.classe_a, w.t2)
        .await
        .unwrap();
    ent.eva_v11_suites_for_actor(w.etab, fx.cpe, CPE, jour(), w.eleves_a[0], w.t2)
        .await
        .unwrap();
    // ... mais pas la classe homonyme de niveau de l'an dernier (E1, C1).
    refuse_partout(&ent, w, fx.cpe, CPE, passee.classe, passee.t3).await;
}

#[tokio::test]
async fn v11_ce_qui_a_change_distingue_deux_matieres_de_meme_libelle() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let fx = monde(&ent, &cast).await;
    let w = &fx.w;
    let a = w.eleves_a[0];
    // Une seconde matière « Mathématiques » (autre code), enseignée par l'autre professeur : 10 puis 10.
    let maths_bis = Uuid::new_v4();
    exec(
        &ent,
        "INSERT INTO ent_matiere (id, etablissement_id, code, libelle) VALUES ($1, $2, $3, 'Mathématiques')",
        vec![
            u(maths_bis),
            u(w.etab),
            crate::tests_evaluations_v1::t(&format!("MB{}", &maths_bis.simple().to_string()[..6])),
        ],
    )
    .await;
    exec(
        &ent,
        "INSERT INTO ent_service_enseignement (id, etablissement_id, annee_id, prof_user_id, matiere_id, matiere_libelle, classe_id)
         VALUES ($1, $2, $3, $4, $5, '', $6)",
        vec![
            u(Uuid::new_v4()),
            u(w.etab),
            u(w.annee),
            u(fx.autre_prof),
            u(maths_bis),
            u(w.classe_a),
        ],
    )
    .await;
    let cours_bis: Uuid = sqlx::query_scalar(
        "SELECT cours_id FROM ent_service_enseignement WHERE etablissement_id = $1 AND matiere_id = $2",
    )
    .bind(w.etab)
    .bind(maths_bis)
    .fetch_one(ent.pool_verif())
    .await
    .unwrap();
    for (date, titre) in [
        (d(2031, 10, 12), "Maths bis T1"),
        (d(2032, 1, 17), "Maths bis T2"),
    ] {
        let ev = eval(&ent, w, cours_bis, date, titre).await;
        ecrire(&ent, fx.autre_prof, ev, a, 10_000).await;
    }
    let c = ent
        .eva_v11_changements_for_actor(w.etab, w.prof, PROF, jour(), a, w.t2)
        .await
        .unwrap();
    let maths: Vec<&EvolutionMatiereDto> = c
        .matieres
        .iter()
        .filter(|m| m.libelle == "Mathématiques")
        .collect();
    assert_eq!(
        maths.len(),
        2,
        "deux matières de même libellé ne se confondent pas : {:?}",
        c.matieres
    );
    let premiere = maths
        .iter()
        .find(|m| m.matiere_id == Some(w.maths))
        .expect("les maths du labo");
    assert_eq!(
        (premiere.avant_m, premiere.apres_m),
        (Some(16_000), Some(6_000))
    );
    let bis = maths
        .iter()
        .find(|m| m.matiere_id == Some(maths_bis))
        .expect("la seconde matière");
    assert_eq!(
        (bis.avant_m, bis.apres_m, bis.ecart_m),
        (Some(10_000), Some(10_000), Some(0))
    );
}

/// Contre-revue M1 : une évaluation non publiée d'un autre professeur n'entre pas dans les moyennes que voit le
/// professeur principal (S-119 : pas de note détaillée avant publication) ; la direction la compte.
#[tokio::test]
async fn v11_m1_le_pp_ne_compte_pas_les_notes_non_publiees() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let fx = monde(&ent, &cast).await;
    let w = &fx.w;
    let a = w.eleves_a[0];
    // Français T2 non publié : Abbott 19 (7 publié avant) → 13 en français, 9,5 de moyenne générale pour qui lit tout.
    let cachee = evaluation(
        &ent,
        w,
        w.cours_fr,
        d(2032, 1, 20),
        "Français non publié",
        20.0,
        1.0,
        Comptage::Normal,
        false,
    )
    .await;
    ecrire(&ent, fx.autre_prof, cachee, a, 19_000).await;
    let generale = |v: &AlertesClasseDto| {
        v.eleves
            .iter()
            .find(|e| e.eleve_id == a)
            .and_then(|e| e.moyenne_generale_m)
    };
    let pp = ent
        .eva_v11_alertes_classe_for_actor(w.etab, w.prof, PROF, jour(), w.classe_a, w.t2)
        .await
        .unwrap();
    assert_eq!(generale(&pp), Some(6_500), "le PP ne voit que le publié");
    let dir = ent
        .eva_v11_alertes_classe_for_actor(w.etab, w.direction, DIR, jour(), w.classe_a, w.t2)
        .await
        .unwrap();
    assert_eq!(generale(&dir), Some(9_500), "la direction compte tout");
    let ch = ent
        .eva_v11_changements_for_actor(w.etab, w.prof, PROF, jour(), a, w.t2)
        .await
        .unwrap();
    assert_eq!(ch.generale.apres_m, Some(6_500), "{ch:?}");
}
