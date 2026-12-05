//! Socle 17 (annonces), lot AN1c : élèves choisis, exclusions, « pourquoi », période d'affichage, duplication et
//! avertissements de minimisation, contre la base locale (feature `labo`).

use super::*;
use crate::publications::ConfirmationPublication;
use crate::tests_evaluations::labo;
use domain_eleve::publication::{CreerPublication, CritereAudience, SensCritere, TypeCritere};
use ent_auth::Role;
use uuid::Uuid;

fn crit(sens: SensCritere, type_: TypeCritere, id: Option<Uuid>) -> CritereAudience {
    CritereAudience {
        sens,
        type_,
        cible_id: id,
    }
}

fn cmd(corps: &str, criteres: Vec<CritereAudience>) -> CreerPublication {
    CreerPublication {
        etablissement_id: Uuid::nil(),
        auteur_user_id: Uuid::nil(),
        nature: "annonce".into(),
        rubrique_code: None,
        titre: "Information".into(),
        chapeau: None,
        corps: corps.into(),
        public_vise: "responsables".into(),
        importance: "normale".into(),
        justification_importance: None,
        affiche_jusqu_au: None,
        criteres,
    }
}

async fn classe_4b(ent: &PgEnt, etab: Uuid) -> Uuid {
    let (id,): (Uuid,) = sqlx::query_as(
        "SELECT c.id FROM ent_classe c
          WHERE c.etablissement_id = $1 AND lower(btrim(c.libelle)) = '4b'
            AND EXISTS (SELECT 1 FROM ent_affectation a WHERE a.etablissement_id = c.etablissement_id AND a.classe_id = c.id)
          ORDER BY c.id LIMIT 1",
    )
    .bind(etab)
    .fetch_one(ent.pool())
    .await
    .unwrap();
    id
}

async fn solder(ent: &PgEnt, etab: Uuid) {
    sqlx::query("UPDATE ent_notification_envoi SET statut = 'annule' WHERE etablissement_id = $1 AND statut = 'en_attente'")
        .bind(etab)
        .execute(ent.pool())
        .await
        .unwrap();
}

#[tokio::test]
async fn eleves_choisis_exclusion_pourquoi_et_duplication() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let (etab, dir) = (cast.etablissement_id, cast.direction.user_id);
    let rd = Role::Direction.as_str();
    let (harry, lily, tom) = (
        cast.eleve_lea_id,
        cast.parent_lea.user_id,
        cast.parent_tom.user_id,
    );
    let rp = Role::Parent.as_str();
    // Un élève choisi, seul : son responsable reçoit, l'autre non.
    let v = ent
        .pub_creer_for_actor(
            etab,
            dir,
            rd,
            cmd(
                "Rendez-vous demain.",
                vec![crit(SensCritere::Inclure, TypeCritere::Eleve, Some(harry))],
            ),
        )
        .await
        .unwrap();
    let ap = ent.pub_apercu_for_actor(etab, dir, rd, v.id).await.unwrap();
    assert_eq!(ap.nb_eleves, 1);
    assert!(ap.avertissements.is_empty(), "{:?}", ap.avertissements);
    let pubd = ent
        .pub_publier_for_actor(
            etab,
            dir,
            rd,
            v.id,
            ConfirmationPublication {
                empreinte: ap.empreinte,
                nb_destinataires: ap.nb_destinataires,
            },
        )
        .await
        .unwrap();
    assert!(ent
        .pub_fil_for_actor(etab, lily, rp)
        .await
        .unwrap()
        .iter()
        .any(|f| f.id == pubd.id));
    assert!(ent
        .pub_fil_for_actor(etab, tom, rp)
        .await
        .unwrap()
        .iter()
        .all(|f| f.id != pubd.id));
    // Un élève inconnu de l'établissement est refusé.
    assert!(ent
        .pub_creer_for_actor(
            etab,
            dir,
            rd,
            cmd(
                "x",
                vec![crit(
                    SensCritere::Inclure,
                    TypeCritere::Eleve,
                    Some(Uuid::new_v4())
                )]
            )
        )
        .await
        .is_err());
    // Duplication : nouveau brouillon, mêmes critères, rien d'envoyé.
    let copie = ent
        .pub_dupliquer_for_actor(etab, dir, rd, pubd.id)
        .await
        .unwrap();
    assert_eq!((copie.statut.as_str(), copie.version), ("brouillon", 1));
    assert_eq!(copie.criteres, pubd.criteres);
    assert_ne!(copie.id, pubd.id);
    // Une classe moins un élève : « pourquoi » rend les deux critères et le verdict.
    let c4b = classe_4b(&ent, etab).await;
    let v2 = ent
        .pub_creer_for_actor(
            etab,
            dir,
            rd,
            cmd(
                "Sortie de la classe.",
                vec![
                    crit(SensCritere::Inclure, TypeCritere::Classe, Some(c4b)),
                    crit(SensCritere::Exclure, TypeCritere::Eleve, Some(harry)),
                ],
            ),
        )
        .await
        .unwrap();
    let ex = ent
        .pub_pourquoi_for_actor(etab, dir, rd, v2.id, harry)
        .await
        .unwrap();
    assert!(!ex.retenu, "exclu par l'exclusion");
    assert_eq!(ex.raisons.len(), 2);
    assert!(ex.raisons.iter().all(|r| r.correspond));
    assert!(ex.nb_destinataires >= 1);
    // Un autre que l'auteur ne lit pas l'explication d'un brouillon (PD-04).
    assert!(ent
        .pub_pourquoi_for_actor(
            etab,
            cast.administratif.user_id,
            Role::Administratif.as_str(),
            v2.id,
            harry
        )
        .await
        .is_err());
    // Retrait de la publication d'essai.
    ent.pub_retirer_for_actor(etab, dir, rd, pubd.id, "essai")
        .await
        .unwrap();
    solder(&ent, etab).await;
}

#[tokio::test]
async fn periode_d_affichage_et_avertissements() {
    let Some((ent, cast)) = labo().await else {
        return eprintln!("skip: ENT_DATABASE_URL");
    };
    let (etab, dir) = (cast.etablissement_id, cast.direction.user_id);
    let rd = Role::Direction.as_str();
    let (harry, lily) = (cast.eleve_lea_id, cast.parent_lea.user_id);
    let rp = Role::Parent.as_str();
    // Date de fin déjà passée ou trop lointaine : refus.
    let aujourdhui = domain_eleve::horloge::jour_paris();
    let mut c = cmd(
        "Texte.",
        vec![crit(SensCritere::Inclure, TypeCritere::Eleve, Some(harry))],
    );
    c.affiche_jusqu_au = Some(aujourdhui - chrono::Duration::days(1));
    assert!(ent.pub_creer_for_actor(etab, dir, rd, c).await.is_err());
    let mut c = cmd(
        "Texte.",
        vec![crit(SensCritere::Inclure, TypeCritere::Eleve, Some(harry))],
    );
    c.affiche_jusqu_au = Some(aujourdhui + chrono::Duration::days(400));
    assert!(ent.pub_creer_for_actor(etab, dir, rd, c).await.is_err());
    // Affichée jusqu'à aujourd'hui : visible ; une fois la date dépassée : sortie du fil sans retrait.
    let mut c = cmd(
        "Texte.",
        vec![crit(SensCritere::Inclure, TypeCritere::Eleve, Some(harry))],
    );
    c.affiche_jusqu_au = Some(aujourdhui);
    let v = ent.pub_creer_for_actor(etab, dir, rd, c).await.unwrap();
    assert_eq!(v.affiche_jusqu_au, Some(aujourdhui));
    let ap = ent.pub_apercu_for_actor(etab, dir, rd, v.id).await.unwrap();
    ent.pub_publier_for_actor(
        etab,
        dir,
        rd,
        v.id,
        ConfirmationPublication {
            empreinte: ap.empreinte,
            nb_destinataires: ap.nb_destinataires,
        },
    )
    .await
    .unwrap();
    assert!(ent
        .pub_fil_for_actor(etab, lily, rp)
        .await
        .unwrap()
        .iter()
        .any(|f| f.id == v.id));
    sqlx::query("UPDATE ent_pub_publication SET affiche_jusqu_au = $2 WHERE id = $1")
        .bind(v.id)
        .bind(aujourdhui - chrono::Duration::days(1))
        .execute(ent.pool())
        .await
        .unwrap();
    assert!(ent
        .pub_fil_for_actor(etab, lily, rp)
        .await
        .unwrap()
        .iter()
        .all(|f| f.id != v.id));
    // Avertissements : montant, nom de l'élève cité.
    let (prenom, nom): (String, String) =
        sqlx::query_as("SELECT prenom, nom FROM ent_eleve WHERE id = $1")
            .bind(harry)
            .fetch_one(ent.pool())
            .await
            .unwrap();
    let w = ent
        .pub_creer_for_actor(
            etab,
            dir,
            rd,
            cmd(
                &format!("Apportez 12 € pour {prenom} {nom}."),
                vec![crit(SensCritere::Inclure, TypeCritere::Eleve, Some(harry))],
            ),
        )
        .await
        .unwrap();
    let ap = ent.pub_apercu_for_actor(etab, dir, rd, w.id).await.unwrap();
    assert!(ap.avertissements.len() >= 2, "{:?}", ap.avertissements);
    solder(&ent, etab).await;
}
