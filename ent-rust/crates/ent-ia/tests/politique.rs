//! Politique d'autorisation de l'assistant (socle 30, CH1) : un refus pour chaque condition manquante.

use std::collections::HashSet;

use ent_auth::{modele_par_defaut, Action, Role};
use ent_ia::{decider, Decision, Motif, Profil, Reglage};

fn droits_de(role: Role) -> HashSet<Action> {
    modele_par_defaut(role).into_iter().map(|(a, _)| a).collect()
}

fn reglage_actif() -> Reglage {
    let mut r = Reglage { actif: true, ..Reglage::default() };
    r.ouvrir("question.frequente", Profil::Personnel);
    r
}

fn decider_pour(role: Role, reglage: &Reglage, tache: &str) -> Decision {
    let d = droits_de(role);
    decider(reglage, tache, Profil::Personnel, |a| d.contains(&a))
}

#[test]
fn assistant_inactif_par_defaut_et_coupe_circuit() {
    // Défaut : rien n'est actif.
    assert_eq!(
        decider_pour(Role::Direction, &Reglage::default(), "question.frequente"),
        Decision::Refusee(Motif::AssistantInactif)
    );
    // Coupe-circuit : même ouvert, un réglage coupé refuse tout, instantanément.
    let mut r = reglage_actif();
    assert!(decider_pour(Role::Direction, &r, "question.frequente").est_autorisee());
    r.actif = false;
    assert_eq!(
        decider_pour(Role::Direction, &r, "question.frequente"),
        Decision::Refusee(Motif::AssistantInactif)
    );
}

#[test]
fn tache_inconnue_fermee_ou_non_ouverte() {
    let r = reglage_actif();
    assert_eq!(decider_pour(Role::Direction, &r, "n.importe.quoi"), Decision::Refusee(Motif::TacheInconnue));
    // Fermée par ScolIA : même « ouverte » par l'établissement, elle reste fermée.
    let mut r2 = reglage_actif();
    r2.ouvrir("appreciation.rediger", Profil::Personnel);
    assert_eq!(decider_pour(Role::Prof, &r2, "appreciation.rediger"), Decision::Refusee(Motif::TacheFermee));
    // Non ouverte par l'établissement.
    let r3 = Reglage { actif: true, ..Reglage::default() };
    assert_eq!(decider_pour(Role::Direction, &r3, "question.frequente"), Decision::Refusee(Motif::TacheNonOuverte));
}

#[test]
fn l_usage_est_necessaire_jamais_suffisant() {
    let r = reglage_actif();
    // Un professeur a ia.utiliser mais pas la facturation : la tâche exige TOUS les droits de TOUTES ses capacités.
    let prof = droits_de(Role::Prof);
    assert!(prof.contains(&Action::IaUtiliser));
    match decider_pour(Role::Prof, &r, "question.frequente") {
        Decision::Refusee(Motif::DroitManquant(code)) => assert!(!code.is_empty()),
        autre => panic!("le professeur n'a pas tous les droits de la tâche : {autre:?}"),
    }
    // Sans ia.utiliser, rien, même avec tous les droits de données.
    let mut tous: HashSet<Action> = Action::TOUTES.iter().copied().collect();
    tous.remove(&Action::IaUtiliser);
    assert_eq!(
        decider(&r, "question.frequente", Profil::Personnel, |a| tous.contains(&a)),
        Decision::Refusee(Motif::DroitUsageManquant)
    );
    // Avec tout : autorisée.
    let tous: HashSet<Action> = Action::TOUTES.iter().copied().collect();
    assert!(decider(&r, "question.frequente", Profil::Personnel, |a| tous.contains(&a)).est_autorisee());
}

#[test]
fn familles_et_eleves_fermes_par_defaut() {
    let mut r = reglage_actif();
    // ScolIA ne permet pas aux familles cette tâche (profil non admis), quel que soit le réglage.
    r.ouvrir("question.frequente", Profil::Responsable);
    let tous: HashSet<Action> = Action::TOUTES.iter().copied().collect();
    for p in [Profil::Responsable, Profil::EleveMajeur, Profil::EleveMineur] {
        assert_eq!(
            decider(&r, "question.frequente", p, |a| tous.contains(&a)),
            Decision::Refusee(Motif::ProfilNonAdmis),
            "{p:?}"
        );
    }
}

#[test]
fn la_donnee_de_sante_n_est_jamais_donnee_par_un_modele_par_defaut() {
    for role in [Role::Admin, Role::Direction, Role::Cpe, Role::Prof, Role::Infirmerie, Role::Psy] {
        assert!(!droits_de(role).contains(&Action::IaDonneesSensibles), "{role:?}");
    }
}
