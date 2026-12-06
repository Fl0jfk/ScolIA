//! Socle 33, lot VI1 : garde-fous SQL de la migration 2660 (salles, sessions, participations, journal),
//! contre la base locale (feature `labo`) ; sans `ENT_DATABASE_URL`, ignorés en local.
//!
//! | Règle | Test |
//! |---|---|
//! | R-VI1 une salle naît d'un contexte, une seule par contexte | `contexte_ferme_et_unique` |
//! | R-VI17 chat conservé ⇒ chat ouvert ; R-VI22 enregistrement hors séance et réunion | `chat_et_enregistrement` |
//! | Une session ouverte à la fois, une participation = une personne ou un invité | `sessions_et_participations` |
//! | Journal en ajout seul, clés composites entre établissements | `journal_et_cloisonnement` |

use super::*;
use crate::tests_agenda_ag0::labo;
use uuid::Uuid;

async fn essai(ent: &PgEnt, etab: Uuid, sql: &str, binds: &[Uuid]) -> Result<(), sqlx::Error> {
    let mut tx = ent.pool_verif().begin().await?;
    sqlx::query("SELECT set_config('app.etablissement_id', $1, true)")
        .bind(etab.to_string())
        .execute(&mut *tx)
        .await?;
    let mut q = sqlx::query(sql);
    for b in binds {
        q = q.bind(*b);
    }
    q.execute(&mut *tx).await?;
    tx.commit().await
}

const SALLE: &str = "INSERT INTO ent_visio_salle (id, etablissement_id, contexte, contexte_id, salle_attente) \
                     VALUES ($1, $2, 'seance', $3, false)";

#[tokio::test]
async fn contexte_ferme_et_unique() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let etab = cast.etablissement_id;
    let ctx = Uuid::new_v4();
    essai(&ent, etab, SALLE, &[Uuid::new_v4(), etab, ctx]).await.unwrap();
    // Même contexte : refusé (R-VI1, une salle par contexte).
    assert!(essai(&ent, etab, SALLE, &[Uuid::new_v4(), etab, ctx]).await.is_err());
    // Contexte hors vocabulaire : refusé.
    let sql = "INSERT INTO ent_visio_salle (id, etablissement_id, contexte, contexte_id, salle_attente) \
               VALUES ($1, $2, 'lien_public', $3, false)";
    assert!(essai(&ent, etab, sql, &[Uuid::new_v4(), etab, Uuid::new_v4()]).await.is_err());
}

#[tokio::test]
async fn chat_et_enregistrement() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let etab = cast.etablissement_id;
    let ins = |ctx: &str, extra: &str| {
        format!(
            "INSERT INTO ent_visio_salle (id, etablissement_id, contexte, contexte_id, salle_attente{extra}) \
             VALUES ($1, $2, '{ctx}', $3, false{})",
            if extra.is_empty() { "" } else { ", true" }
        )
    };
    // Enregistrement permis : séance oui, rendez-vous et conseil non (R-VI22).
    essai(&ent, etab, &ins("seance", ", enregistrement_permis"), &[Uuid::new_v4(), etab, Uuid::new_v4()])
        .await
        .unwrap();
    for ctx in ["rdv", "conseil", "permanence", "fil"] {
        assert!(
            essai(&ent, etab, &ins(ctx, ", enregistrement_permis"), &[Uuid::new_v4(), etab, Uuid::new_v4()])
                .await
                .is_err(),
            "{ctx}"
        );
    }
    // Chat conservé sans chat ouvert : refusé (R-VI17).
    assert!(essai(&ent, etab, &ins("reunion", ", chat_conserve"), &[Uuid::new_v4(), etab, Uuid::new_v4()])
        .await
        .is_err());
}

#[tokio::test]
async fn sessions_et_participations() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let etab = cast.etablissement_id;
    let (salle, s1, s2) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    essai(&ent, etab, SALLE, &[salle, etab, Uuid::new_v4()]).await.unwrap();
    let ouvre = "INSERT INTO ent_visio_session (id, etablissement_id, salle_id, debut_prevu, fin_prevue, ouverte_le, hote_personne_id) \
                 VALUES ($1, $2, $3, now(), now() + interval '1 hour', now(), $4)";
    essai(&ent, etab, ouvre, &[s1, etab, salle, Uuid::new_v4()]).await.unwrap();
    // Une seule session ouverte par salle.
    assert!(essai(&ent, etab, ouvre, &[s2, etab, salle, Uuid::new_v4()]).await.is_err());
    // Horaire inversé : refusé.
    let inverse = "INSERT INTO ent_visio_session (id, etablissement_id, salle_id, debut_prevu, fin_prevue, hote_personne_id) \
                   VALUES ($1, $2, $3, now(), now() - interval '1 hour', $4)";
    assert!(essai(&ent, etab, inverse, &[Uuid::new_v4(), etab, salle, Uuid::new_v4()]).await.is_err());
    // Participation : une personne XOR un invité.
    let part = "INSERT INTO ent_visio_participation (etablissement_id, session_id, personne_id, role, entree_le) \
                VALUES ($1, $2, $3, 'participant', now())";
    essai(&ent, etab, part, &[etab, s1, Uuid::new_v4()]).await.unwrap();
    let ni_l_un_ni_l_autre = "INSERT INTO ent_visio_participation (etablissement_id, session_id, role, entree_le) \
                              VALUES ($1, $2, 'participant', now())";
    assert!(essai(&ent, etab, ni_l_un_ni_l_autre, &[etab, s1]).await.is_err());
    // Un invité ne reçoit que intervenant ou observateur.
    let invite = "INSERT INTO ent_visio_invite (etablissement_id, salle_id, nom_affiche, adresse_empreinte, empreinte_jeton, role, expire_le, invite_par) \
                  VALUES ($1, $2, 'Interprète', 'h1:a', 'h1:b', 'hote', now() + interval '1 day', $3)";
    assert!(essai(&ent, etab, invite, &[etab, salle, Uuid::new_v4()]).await.is_err());
}

#[tokio::test]
async fn journal_et_cloisonnement() {
    let Some((ent, cast)) = labo().await else {
        return;
    };
    let etab = cast.etablissement_id;
    let id = Uuid::new_v4();
    let ajout = "INSERT INTO ent_visio_journal (id, etablissement_id, action_code) VALUES ($1, $2, 'salle_creee')";
    essai(&ent, etab, ajout, &[id, etab]).await.unwrap();
    assert!(essai(
        &ent,
        etab,
        "INSERT INTO ent_visio_journal (id, etablissement_id, action_code) VALUES ($1, $2, 'ecoute_discrete')",
        &[Uuid::new_v4(), etab]
    )
    .await
    .is_err());
    assert!(essai(&ent, etab, "UPDATE ent_visio_journal SET action_code = 'sortie' WHERE id = $1", &[id])
        .await
        .is_err());
    assert!(essai(&ent, etab, "DELETE FROM ent_visio_journal WHERE id = $1", &[id]).await.is_err());
    // Une session ne peut pas désigner la salle d'un autre établissement (clé composite).
    let (salle, autre) = (Uuid::new_v4(), Uuid::new_v4());
    essai(&ent, etab, SALLE, &[salle, etab, Uuid::new_v4()]).await.unwrap();
    let sess = "INSERT INTO ent_visio_session (etablissement_id, salle_id, debut_prevu, fin_prevue, hote_personne_id) \
                VALUES ($1, $2, now(), now() + interval '1 hour', $3)";
    assert!(essai(&ent, autre, sess, &[autre, salle, Uuid::new_v4()]).await.is_err());
}
