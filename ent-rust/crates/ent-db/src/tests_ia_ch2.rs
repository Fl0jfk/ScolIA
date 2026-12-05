//! Socle 30, lot CH2 : journal de l'assistant (ajout seul, sans contenu) et compteurs, contre la base locale (feature `labo`).

use crate::ia_journal::{CapaciteAppelee, DonneeLue, EntreeJournalIa, FiltreJournalIa};
use crate::service::EntDbError;
use crate::tests_evaluations::labo;
use ent_auth::Role;
use ent_ia::Profil;

fn entree(acteur: uuid::Uuid, decision: &'static str) -> EntreeJournalIa {
    EntreeJournalIa {
        acteur_user_id: acteur,
        session_id: None,
        mobile: false,
        profil: Profil::Personnel,
        tache_code: "question.frequente".into(),
        classe_traitement: "local",
        fournisseur_code: None,
        modele_code: None,
        jetons_entree: 0,
        jetons_sortie: 0,
        cout_millicentimes: 0,
        duree_ms: 12,
        brouillon_id: None,
        conversation_id: None,
        decision,
        capacites: vec![CapaciteAppelee {
            capacite_code: "etablissement.effectif.lire".into(),
            cible_type: None,
            cible_id: None,
            resultat: "servi",
            volume: 1,
        }],
        donnees: vec![DonneeLue { type_entite: "eleve".into(), nombre: 3, classe_sensibilite: "C1", pseudonymise: true }],
        alertes: vec![],
    }
}

#[tokio::test]
async fn le_journal_est_en_ajout_seul_sans_contenu_et_compte_la_consommation() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let etab = cast.etablissement_id;
    let prof = cast.prof.user_id;
    let id = ent.ia_journaliser(etab, &entree(prof, "servie")).await.expect("journal");
    let mut refusee = entree(prof, "refusee");
    refusee.alertes = vec!["injection_suspectee"];
    ent.ia_journaliser(etab, &refusee).await.expect("journal refus");

    // Ajout seul : ni modification ni suppression, même pour le propriétaire des tables.
    for sql in [
        "UPDATE ent_ia_journal SET decision = 'servie' WHERE id = $1",
        "DELETE FROM ent_ia_journal WHERE id = $1",
        "DELETE FROM ent_ia_journal_capacite WHERE journal_id = $1",
        "UPDATE ent_ia_journal_donnee SET nombre = 0 WHERE journal_id = $1",
    ] {
        let r = sqlx::query(sql).bind(id).execute(ent.pool()).await;
        assert!(r.is_err(), "doit être refusé : {sql}");
    }
    // Aucune donnée C3 ni C4 dans le journal.
    let r = sqlx::query(
        "INSERT INTO ent_ia_journal_donnee (id, etablissement_id, journal_id, type_entite, nombre, classe_sensibilite)
         VALUES (gen_random_uuid(), $1, $2, 'sante', 1, 'C3')",
    )
    .bind(etab)
    .bind(id)
    .execute(ent.pool())
    .await;
    assert!(r.is_err(), "C3 refusée par la base");

    // Compteur du jour : deux demandes de la personne pour la tâche.
    let n: i32 = sqlx::query_scalar(
        "SELECT demandes FROM ent_ia_consommation WHERE etablissement_id = $1 AND user_id = $2 AND tache_code = 'question.frequente'
          ORDER BY jour DESC LIMIT 1",
    )
    .bind(etab)
    .bind(prof)
    .fetch_one(ent.pool())
    .await
    .unwrap();
    assert!(n >= 2);

    // Lecture : `ia.journal.lire` seulement (direction oui, professeur non) ; filtre refus et alertes.
    let r = ent.ia_journal_lire(etab, prof, Role::Prof.as_str(), FiltreJournalIa::default()).await;
    assert!(matches!(r, Err(EntDbError::Forbidden)));
    let lignes = ent
        .ia_journal_lire(etab, cast.direction.user_id, Role::Direction.as_str(), FiltreJournalIa { acteur_user_id: Some(prof), ..Default::default() })
        .await
        .expect("lecture");
    assert!(lignes.iter().any(|l| l.id == id && l.capacites == 1));
    let ref_seuls = ent
        .ia_journal_lire(etab, cast.direction.user_id, Role::Direction.as_str(), FiltreJournalIa { refus_ou_alertes: Some(true), ..Default::default() })
        .await
        .unwrap();
    assert!(!ref_seuls.is_empty() && ref_seuls.iter().all(|l| l.decision != "servie"));
}
