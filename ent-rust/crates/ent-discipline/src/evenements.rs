//! Événements de la brique (§22), déclarés **dans la brique** (D-026) et non dans le catalogue partagé. Charge utile :
//! identifiants et codes seulement, jamais un texte libre ni un nom (E14).
//!
//! **Chronologie neutre** (DV-21) : la chronologie de l'élève consomme ces événements avec un titre neutre, le même
//! pour tous les rôles (un élève victime et un élève auteur présumé lisent « Fait de vie scolaire ») ; un témoin ou un
//! signalant n'a aucun événement rattaché à son dossier (le fait n'entre pas dans sa chronologie).

/// Une observation a été faite sur un élève. Charge : `observation_id`, `sens`, `famille` (visible de la famille).
pub const OBSERVATION_FAITE: &str = "discipline.observation_faite";
/// Une observation a été retirée par son auteur ou par la vie scolaire.
pub const OBSERVATION_RETIREE: &str = "discipline.observation_retiree";
/// Un incident a été déclaré (sans élève : agrégat incident). Charge : `gravite`, `lieu_type`, `fait_constate`.
pub const INCIDENT_DECLARE: &str = "discipline.incident_declare";
/// Un élève est rattaché à un incident (un événement par élève dont le rôle entre au dossier). Charge :
/// `incident_id`, `famille` (vrai).
pub const ELEVE_CONCERNE: &str = "discipline.eleve_concerne";
/// Incident de gravité immédiate : avis à la direction (consommé par le socle 8, U2).
pub const INCIDENT_GRAVE: &str = "discipline.incident_grave";
pub const INCIDENT_PRIS_EN_CHARGE: &str = "discipline.incident_pris_en_charge";
pub const IMPLIQUE_MODIFIE: &str = "discipline.implique_modifie";
/// Suite décidée pour un élève. Charge : `incident_id`, `implique_id`, `nature`.
pub const SUITE_DECIDEE: &str = "discipline.suite_decidee";
pub const RAPPORT_DEMANDE: &str = "discipline.rapport_demande";
pub const RAPPORT_RENDU: &str = "discipline.rapport_rendu";
pub const TEXTE_FAMILLE_VALIDE: &str = "discipline.texte_famille_valide";
pub const INCIDENT_CLOS: &str = "discipline.incident_clos";
pub const INCIDENT_FUSIONNE: &str = "discipline.incident_fusionne";
pub const PROFIL_MODIFIE: &str = "discipline.profil_modifie";
pub const CATEGORIE_MODIFIEE: &str = "discipline.categorie_modifiee";

// ── Lot D2 : punitions, retenues, exclusions de cours, confiscations (§22) ──
/// Punition donnée à un élève (une par élève, R-DS1). Charge : `punition_id`, `nature`, `famille` (avis dû, sauf
/// inscription au carnet). Consommée par le socle 8 (avis `discipline.punition`), la chronologie, le socle 12 (retenue).
pub const PUNITION_DONNEE: &str = "discipline.punition_donnee";
/// Punition annulée (erreur) : l'avis initial est corrigé (VD-11) ; la punition sort de la chronologie.
pub const PUNITION_ANNULEE: &str = "discipline.punition_annulee";
/// Punition levée par la vie scolaire.
pub const PUNITION_LEVEE: &str = "discipline.punition_levee";
pub const PUNITION_EFFECTUEE: &str = "discipline.punition_effectuee";
/// Retenue non faite : suite PROPOSÉE à la vie scolaire (R-DS15), jamais automatique.
pub const RETENUE_MANQUEE: &str = "discipline.retenue_manquee";
/// Absence excusée à une retenue : la punition revient « à planifier » (elle n'est ni faite ni manquée).
pub const RETENUE_EXCUSEE: &str = "discipline.retenue_excusee";
/// Retenue affectée à une séance : la famille est prévenue de la date et de l'heure (avis U1, DIS-153).
pub const RETENUE_PLANIFIEE: &str = "discipline.retenue_planifiee";
/// Rappel de la veille (S-1318) : un par affectation, idempotent.
pub const RETENUE_RAPPEL: &str = "discipline.retenue_rappel";
pub const SEANCE_RETENUE_CREEE: &str = "discipline.seance_retenue_creee";
pub const SEANCE_RETENUE_MODIFIEE: &str = "discipline.seance_retenue_modifiee";
/// Séance annulée ou reportée : les familles concernées sont prévenues en une fois.
pub const SEANCE_RETENUE_ANNULEE: &str = "discipline.seance_retenue_annulee";
pub const SEANCE_RETENUE_TENUE: &str = "discipline.seance_retenue_tenue";
/// Élève exclu ponctuellement d'un cours (§8.5) : socle 12 (état « exclu de cours »), 14 (sûreté), 8 (avis famille).
pub const EXCLUSION_COURS: &str = "discipline.exclusion_cours";
pub const EXCLUSION_COURS_ARRIVEE: &str = "discipline.exclusion_cours_arrivee";
pub const EXCLUSION_COURS_RAPPORT: &str = "discipline.exclusion_cours_rapport";
pub const OBJET_CONFISQUE: &str = "discipline.objet_confisque";
pub const OBJET_RENDU: &str = "discipline.objet_rendu";
/// Contestation d'une punition par la famille (DIS-292) ; avis interne à la direction.
pub const PUNITION_CONTESTEE: &str = "discipline.punition_contestee";
pub const CONTESTATION_REPONDUE: &str = "discipline.contestation_repondue";
pub const TYPE_PUNITION_MODIFIE: &str = "discipline.type_punition_modifie";

// ── Lot D3 : procédure du chef d'établissement et sanctions (§22) ──
/// La vie scolaire demande l'engagement d'une procédure (DIS-160) : tâche pour la direction.
pub const PROCEDURE_DEMANDEE: &str = "discipline.procedure_demandee";
/// La direction renonce motivément à engager (DIS-162).
pub const ENGAGEMENT_RENONCE: &str = "discipline.engagement_renonce";
/// Procédure engagée (DIS-161). Charge : `procedure_id`, `instance`, `engagement_obligatoire`, `saisine_obligatoire`.
/// N'entre pas dans la chronologie de la famille : la famille l'apprend par l'information préalable.
pub const PROCEDURE_ENGAGEE: &str = "discipline.procedure_engagee";
/// Information préalable émise (DIS-163) : la famille est informée. Charge : `procedure_id`, `piece_id`.
pub const INFORMATION_EMISE: &str = "discipline.information_emise";
/// Une pièce de procédure est émise (toute nature). Charge : `procedure_id`, `piece_id`, `nature`.
pub const PIECE_EMISE: &str = "discipline.piece_emise";
/// Un exemplaire change d'état de remise (R-DS35). Charge : `procedure_id`, `exemplaire_id`, `etat`.
pub const PIECE_REMISE: &str = "discipline.piece_remise";
/// Tous les destinataires dus ont reçu l'information : le délai de défense court (R-DS10).
pub const NOTIFICATION_EFFECTIVE: &str = "discipline.notification_effective";
pub const DESTINATAIRE_AJOUTE: &str = "discipline.destinataire_ajoute";
/// Élément de défense reçu ou enregistré (DIS-165). Charge : `procedure_id`, `nature`, `famille` (dépôt par elle).
pub const DEFENSE_RECUE: &str = "discipline.defense_recue";
/// Mesure conservatoire prononcée (DIS-167). Charge : `procedure_id`, `mesure_id`, `debut`, `fin` (socles 12, 14, 40, 41).
pub const MESURE_CONSERVATOIRE: &str = "discipline.mesure_conservatoire";
pub const MESURE_CONSERVATOIRE_LEVEE: &str = "discipline.mesure_conservatoire_levee";
/// Sanction prononcée (DIS-168). Charge : `sanction_id`, `procedure_id`, `categorie`, `debut`, `fin`.
pub const SANCTION_PRONONCEE: &str = "discipline.sanction_prononcee";
/// Sanction notifiée à tous ses destinataires dus (DIS-171) : la sanction entre au dossier de la famille.
pub const SANCTION_NOTIFIEE: &str = "discipline.sanction_notifiee";
pub const SANCTION_ANNULEE: &str = "discipline.sanction_annulee";
pub const SANCTION_EFFACEE: &str = "discipline.sanction_effacee";
pub const PROCEDURE_CLASSEE: &str = "discipline.procedure_classee";
pub const PROCEDURE_ABANDONNEE: &str = "discipline.procedure_abandonnee";
pub const PROCEDURE_SUSPENDUE: &str = "discipline.procedure_suspendue";
pub const PROCEDURE_REPRISE: &str = "discipline.procedure_reprise";
/// Demande écrite de saisine du conseil (D511-30, DIS-321) et sa réponse.
pub const SAISINE_DEMANDEE: &str = "discipline.saisine_demandee";
pub const SAISINE_REPONDUE: &str = "discipline.saisine_repondue";
/// Élève avec PPS : enseignant référent informé, ESS proposée (R-DS43, DIS-309).
pub const REFERENT_PPS_INFORME: &str = "discipline.referent_pps_informe";
/// Droit de se taire expliqué oralement (DIS-310).
pub const SILENCE_EXPLIQUE: &str = "discipline.silence_explique";
/// Protection fonctionnelle proposée à un personnel victime (DIS-285) : tâche pour le socle 6, sans contenu.
pub const PROTECTION_FONCTIONNELLE_PROPOSEE: &str = "discipline.protection_fonctionnelle_proposee";
/// Choix de l'élève majeur d'informer (ou non) ses parents (R-DS44, DIS-311).
pub const CHOIX_PARENTS_MAJEUR: &str = "discipline.choix_parents_majeur";
pub const PIECE_OCCULTEE: &str = "discipline.piece_occultee";
pub const BORDEREAU_DEPOSE: &str = "discipline.bordereau_depose";

// ── Lot D4 : exécution (§8.9, §10, §22) ──
/// Effets d'une exclusion publiés ou retirés (DIS-180) : identifiants, état attendu et plages, **jamais un motif**.
pub const EXCLUSION_EFFET: &str = "discipline.exclusion_effet";
/// Jours d'exclusion reprogrammés (alternative refusée ou non respectée, exécution reportée).
pub const EXECUTION_PROGRAMMEE: &str = "discipline.execution_programmee";
pub const STRUCTURE_ENREGISTREE: &str = "discipline.structure_enregistree";
pub const RESPONSABILISATION_PREVUE: &str = "discipline.responsabilisation_prevue";
pub const RESPONSABILISATION_ACCORD: &str = "discipline.responsabilisation_accord";
pub const RESPONSABILISATION_CONVENTION: &str = "discipline.responsabilisation_convention";
pub const RESPONSABILISATION_COMMENCEE: &str = "discipline.responsabilisation_commencee";
pub const RESPONSABILISATION_HEURES: &str = "discipline.responsabilisation_heures";
pub const RESPONSABILISATION_REALISEE: &str = "discipline.responsabilisation_realisee";
/// Non-exécution : retour au décideur (§8.9), jamais une sanction automatique (R-DS15).
pub const RESPONSABILISATION_NON_REALISEE: &str = "discipline.responsabilisation_non_realisee";
pub const ALTERNATIVE_ACCEPTEE: &str = "discipline.alternative_acceptee";
pub const ALTERNATIVE_REFUSEE: &str = "discipline.alternative_refusee";
pub const ALTERNATIVE_RESPECTEE: &str = "discipline.alternative_respectee";
pub const ALTERNATIVE_NON_RESPECTEE: &str = "discipline.alternative_non_respectee";
pub const SURSIS_REVOQUE: &str = "discipline.sursis_revoque";
/// Fin de la durée de révocabilité (DIS-186) : rappel au décideur.
pub const SURSIS_ECHU: &str = "discipline.sursis_echu";
pub const SUSPENSION_ACCES: &str = "discipline.suspension_acces";
pub const SUSPENSION_ACCES_LEVEE: &str = "discipline.suspension_acces_levee";
pub const ACCUEIL_EXCLUSION_PLANIFIE: &str = "discipline.accueil_exclusion_planifie";
pub const ACCUEIL_EXCLUSION_POINTE: &str = "discipline.accueil_exclusion_pointe";
/// Élève remis à une personne autorisée (R-DS41, DIS-296), retour anticipé d'un séjour compris (DIS-297).
pub const ELEVE_REMIS: &str = "discipline.eleve_remis";
pub const RETOUR_ANTICIPE: &str = "discipline.retour_anticipe";
/// Lecture de la liste du jour par l'accueil (DIS-279, DIS-323) : journal, sans contenu.
pub const LISTE_ACCUEIL_LUE: &str = "discipline.liste_accueil_lue";

// ── Lot D7 : effacement, gel, archives, droits (§19.7, §22) ──
/// Dossier gelé (recours, contentieux, réquisition) : l'effacement est reporté. Charge : `gel_id`, `motif`.
pub const GEL_POSE: &str = "discipline.gel_pose";
pub const GEL_REVU: &str = "discipline.gel_revu";
pub const GEL_LEVE: &str = "discipline.gel_leve";
/// Demande d'effacement au changement d'établissement enregistrée ; avis de réception à la famille (`famille: true`).
pub const DEMANDE_EFFACEMENT: &str = "discipline.demande_effacement";
/// Demande décidée (acceptée, refusée motivée, acceptée par le silence). Charge : `demande_id`, `decision`.
pub const DEMANDE_EFFACEMENT_DECIDEE: &str = "discipline.demande_effacement_decidee";
/// Terme de la scolarité dans le second degré constaté : toutes les sanctions s'effacent (sauf gel).
pub const FIN_SCOLARITE_CONSTATEE: &str = "discipline.fin_scolarite_constatee";
/// Consultation de l'archive des textes effacés : motif codé, jamais le texte.
pub const ARCHIVE_CONSULTEE: &str = "discipline.archive_consultee";
/// Extraction du dossier disciplinaire pour un droit d'accès (RGPD 15), sans les tiers.
pub const DOSSIER_EXTRAIT: &str = "discipline.dossier_extrait";
/// Contestation des faits jointe par la famille ou l'élève majeur (DIS-316) : annexée, les faits ne changent pas.
pub const CONTESTATION_JOINTE: &str = "discipline.contestation_jointe";
/// Purge à durée (observations, punitions) : événement agrégé par établissement, sans élève.
pub const PURGE_EFFECTUEE: &str = "discipline.purge_effectuee";

// ── Lot D5 : conseil de discipline (§12, §19.6, §22) ──
/// Procédure portée devant le conseil de discipline (DIS-200). Charge : `procedure_id`.
pub const CONSEIL_SAISI: &str = "discipline.conseil_saisi";
/// Séance planifiée (date, lieu, président). Charge : `seance_id`, `instance`.
pub const CONSEIL_PLANIFIE: &str = "discipline.conseil_planifie";
/// Séance délocalisée ou portée au conseil départemental (DIS-205).
pub const CONSEIL_DELOCALISE: &str = "discipline.conseil_delocalise";
/// Composition arrêtée pour une séance (sièges, suppléants, déports ; DIS-201).
pub const COMPOSITION_ARRETEE: &str = "discipline.composition_arretee";
/// Convocations émises pour une procédure (DIS-202). Charge : `seance_id`, `procedure_id`, `piece_id`.
pub const CONVOCATION_EMISE: &str = "discipline.convocation_emise";
/// Séance ouverte, quorum constaté (DIS-206).
pub const SEANCE_OUVERTE: &str = "discipline.seance_ouverte";
/// Séance reportée (quorum non atteint, demande de la famille ; DIS-210). Charge : `seance_id`, `vers`.
pub const SEANCE_REPORTEE: &str = "discipline.seance_reportee";
pub const SEANCE_ANNULEE: &str = "discipline.seance_annulee";
pub const SEANCE_TENUE: &str = "discipline.seance_tenue";
/// Résultat d'un vote enregistré (comptes seulement, jamais nominatif ; DIS-207).
pub const CONSEIL_VOTE: &str = "discipline.conseil_vote";
/// Décision du conseil (sanction ou aucune sanction). Charge : `procedure_id`, `sanction_id`.
pub const CONSEIL_DECIDE: &str = "discipline.conseil_decide";
/// Procès-verbal signé par le président et le secrétaire de séance (DIS-208).
pub const PV_SIGNE: &str = "discipline.pv_signe";
/// Copie du procès-verbal adressée au recteur (D511-42, sous cinq jours).
pub const COPIE_RECTEUR: &str = "discipline.copie_recteur";
/// Exclusion définitive prononcée (DIS-191) : l'autorité est informée le jour même si l'élève est soumis à
/// l'obligation scolaire. Charge : `sanction_id`, `obligation_scolaire`.
pub const EXCLUSION_DEFINITIVE_PRONONCEE: &str = "discipline.exclusion_definitive_prononcee";
/// Dossier d'une procédure consulté par un membre du conseil (accès temporaire, DIS-204).
pub const DOSSIER_MEMBRE_CONSULTE: &str = "discipline.dossier_membre_consulte";
/// Recours enregistré (DIS-187) ; le dossier est gelé tant qu'il court. Charge : `recours_id`, `nature`.
pub const RECOURS_FORME: &str = "discipline.recours_forme";
/// Recours tranché (DIS-189). Charge : `recours_id`, `issue`.
pub const RECOURS_TRANCHE: &str = "discipline.recours_tranche";
/// Sanction réformée sur recours : l'ancienne est annulée, la nouvelle notifiée à la date de la décision.
pub const SANCTION_REFORMEE: &str = "discipline.sanction_reformee";
/// Lot D6 : avis du conseil de discipline du privé (consultatif, §27.1). Charge : `procedure_id`, `seance_id`,
/// `avec_sanction` ; jamais le sens nominatif des voix.
pub const CONSEIL_AVIS: &str = "discipline.conseil_avis_rendu";
/// Dossier d'appel exporté (DIS-188).
pub const DOSSIER_APPEL_EXPORTE: &str = "discipline.dossier_appel_exporte";

// ── Lot D8 : suivi éducatif, mesures, commission éducative (§10, §11, §13.1) ──
/// Suivi éducatif ouvert (DIS-230). Charge : `suivi_id`, `motif`, `referent_id`.
pub const SUIVI_OUVERT: &str = "discipline.suivi_ouvert";
/// Entrée ajoutée à un suivi ; `famille: true` seulement pour une entrée rédigée pour elle (DIS-231).
pub const SUIVI_ENTREE: &str = "discipline.suivi_entree";
/// Engagement signé par l'élève ou un représentant (DIS-232).
pub const ENGAGEMENT_SIGNE: &str = "discipline.engagement_signe";
/// Suivi clos avec son bilan (DIS-233).
pub const SUIVI_CLOS: &str = "discipline.suivi_clos";
/// Mesure éducative prévue (§10). Charge : `mesure_id`, `origine`.
pub const MESURE_PREVUE: &str = "discipline.mesure_prevue";
/// Mesure éducative réalisée ou abandonnée (DIS-237).
pub const MESURE_TERMINEE: &str = "discipline.mesure_terminee";
/// Cas proposé à la commission éducative (CPE, professeur par la CPE).
pub const COMMISSION_PROPOSEE: &str = "discipline.commission_proposee";
/// Commission éducative saisie pour un élève par la direction (DIS-235) ; elle ne sanctionne pas (R-DS17).
pub const COMMISSION_SAISIE: &str = "discipline.commission_saisie";
/// Séance de commission planifiée.
pub const COMMISSION_PLANIFIEE: &str = "discipline.commission_planifiee";
/// Invitation de la famille à son horaire (convocation simple, §11).
pub const COMMISSION_INVITATION: &str = "discipline.commission_invitation";
/// Cas examiné : présents, propositions, mesures (DIS-236).
pub const COMMISSION_CAS_EXAMINE: &str = "discipline.commission_cas_examine";
/// Séance de commission tenue (DIS-236).
pub const COMMISSION_TENUE: &str = "discipline.commission_tenue";
/// Dossier de l'ancienne commission « vie scolaire » requalifié (DV-10), sans reprendre de sanction ni de points.
pub const ANCIEN_DOSSIER_REQUALIFIE: &str = "discipline.ancien_dossier_requalifie";

// Lot D9 : harcèlement (§22). Charges sans nom ni récit ; destinataires : référents (8) et, pour une transmission, 36.
/// Signalement reçu (recueil R470-1) : accusé de réception, rien d'autre.
pub const SITUATION_SIGNALEE: &str = "discipline.situation_signalee";
/// Situation ouverte.
pub const SITUATION_OUVERTE: &str = "discipline.situation_ouverte";
/// Étape du protocole faite.
pub const SITUATION_ETAPE: &str = "discipline.situation_etape";
/// Faits établis : la tâche « engager contre chaque auteur » s'ouvre (R-DS36).
pub const SITUATION_FAITS_ETABLIS: &str = "discipline.situation_faits_etablis";
/// Éloignement posé ou levé, publié sans motif aux socles 5, 10, 16, 41, 42.
pub const ELOIGNEMENT_POSE: &str = "discipline.eloignement_pose";
pub const ELOIGNEMENT_LEVE: &str = "discipline.eloignement_leve";
/// Mesure de protection de l'élève cible.
pub const PROTECTION_POSEE: &str = "discipline.protection_posee";
/// Transmission tracée (information préoccupante, procureur) : jamais envoyée par ScolIA.
pub const SITUATION_TRANSMISE: &str = "discipline.situation_transmise";
/// Situation close.
pub const SITUATION_CLOSE: &str = "discipline.situation_close";
/// Lot D10 : alerte de vigilance constatée (avis interne au référent, jamais à la famille ; R-DS14).
pub const VIGILANCE_ALERTE: &str = "discipline.vigilance_alerte";
/// Alerte de vigilance close.
pub const VIGILANCE_ALERTE_CLOSE: &str = "discipline.vigilance_alerte_close";
/// Signalement externe tracé (Faits établissement, procureur…) : ScolIA n'envoie rien.
pub const SIGNALEMENT_EXTERNE: &str = "discipline.signalement_externe";
/// Lot D13 : sanction prononcée hors ScolIA, enregistrée (DIS-274) ; aucun courrier.
pub const SANCTION_ENREGISTREE: &str = "discipline.sanction_enregistree";
/// Reprise de l'ancienne génération exécutée (comptes seulement).
pub const REPRISE_EXECUTEE: &str = "discipline.reprise_executee";

/// Événements de l'ancienne génération S2-4 (`vs.*`), désormais consommés par la chronologie (DV-21).
pub mod vs {
    pub const PUNITION_DONNEE: &str = "vs.punition_donnee";
    pub const PROCEDURE_ENGAGEE: &str = "vs.procedure_engagee";
    pub const PROCEDURE_DECIDEE: &str = "vs.procedure_decidee";
    pub const CONSEIL_DISCIPLINE_DECIDE: &str = "vs.conseil_discipline_decide";
}

/// Titre neutre d'un événement dans la chronologie de l'élève, ou `None` s'il n'y entre pas (liste blanche).
/// Les événements sans élève (déclaration de l'incident, paramétrage) n'y entrent jamais ; une suite décidée n'y entre
/// pas non plus (elle est lue dans la vue de l'incident, selon les droits du lecteur).
pub fn titre_chronologie(type_name: &str) -> Option<&'static str> {
    Some(match type_name {
        OBSERVATION_FAITE => "Observation",
        ELEVE_CONCERNE => "Fait de vie scolaire",
        vs::PUNITION_DONNEE | PUNITION_DONNEE => "Punition",
        PUNITION_EFFECTUEE => "Punition faite",
        RETENUE_PLANIFIEE => "Retenue prévue",
        INFORMATION_EMISE => "Procédure disciplinaire engagée",
        MESURE_CONSERVATOIRE => "Mesure conservatoire",
        SANCTION_NOTIFIEE => "Décision disciplinaire",
        SURSIS_REVOQUE => "Décision disciplinaire",
        ALTERNATIVE_RESPECTEE => "Mesure alternative respectée",
        PROCEDURE_CLASSEE => "Procédure disciplinaire close sans sanction",
        vs::PROCEDURE_ENGAGEE => "Procédure disciplinaire engagée",
        vs::PROCEDURE_DECIDEE => "Décision disciplinaire",
        vs::CONSEIL_DISCIPLINE_DECIDE => "Décision du conseil de discipline",
        SANCTION_REFORMEE => "Décision disciplinaire réformée",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titres_neutres() {
        for t in [
            OBSERVATION_FAITE,
            ELEVE_CONCERNE,
            vs::PUNITION_DONNEE,
            vs::PROCEDURE_ENGAGEE,
        ] {
            let titre = titre_chronologie(t).unwrap();
            for interdit in ["auteur", "victime", "témoin", "harcèlement", "violence"] {
                assert!(!titre.to_lowercase().contains(interdit), "{titre}");
            }
        }
        assert_eq!(
            titre_chronologie(INCIDENT_DECLARE),
            None,
            "l'incident sans élève n'entre pas au dossier"
        );
        assert_eq!(titre_chronologie(SUITE_DECIDEE), None);
        assert_eq!(titre_chronologie(INCIDENT_GRAVE), None);
        // Lot D2 : la punition entre au dossier, son annulation non (elle n'a jamais existé pour la famille) ; une
        // retenue manquée, une confiscation ou une contestation ne s'y affichent pas.
        assert_eq!(titre_chronologie(PUNITION_DONNEE), Some("Punition"));
        // Lot D3 : l'engagement et la décision non notifiée n'y entrent pas ; l'information préalable et la notification oui.
        assert_eq!(
            titre_chronologie(SANCTION_NOTIFIEE),
            Some("Décision disciplinaire")
        );
        for t in [
            PROCEDURE_ENGAGEE,
            SANCTION_PRONONCEE,
            PROCEDURE_DEMANDEE,
            DEFENSE_RECUE,
            PIECE_REMISE,
        ] {
            assert_eq!(titre_chronologie(t), None, "{t}");
        }
        for t in [
            PUNITION_ANNULEE,
            RETENUE_MANQUEE,
            OBJET_CONFISQUE,
            PUNITION_CONTESTEE,
            EXCLUSION_COURS,
        ] {
            assert_eq!(titre_chronologie(t), None, "{t}");
        }
        // Lot D4 : les effets publiés, la remise, la suspension d'un parent et l'accueil n'entrent pas au dossier.
        for t in [
            EXCLUSION_EFFET,
            ELEVE_REMIS,
            SUSPENSION_ACCES,
            ACCUEIL_EXCLUSION_POINTE,
            RESPONSABILISATION_HEURES,
            SURSIS_ECHU,
            LISTE_ACCUEIL_LUE,
        ] {
            assert_eq!(titre_chronologie(t), None, "{t}");
        }
        assert_eq!(
            titre_chronologie(SURSIS_REVOQUE),
            Some("Décision disciplinaire")
        );
        // Lot D5 : le travail du conseil (séance, votes, PV) n'entre pas au dossier ; la décision y entre par sa
        // notification, et une réforme sur recours aussi.
        for t in [
            CONSEIL_SAISI,
            CONSEIL_PLANIFIE,
            CONVOCATION_EMISE,
            CONSEIL_VOTE,
            CONSEIL_DECIDE,
            PV_SIGNE,
            RECOURS_FORME,
            DOSSIER_MEMBRE_CONSULTE,
            CONSEIL_AVIS,
            SUIVI_OUVERT,
            SUIVI_ENTREE,
            ENGAGEMENT_SIGNE,
            SUIVI_CLOS,
            MESURE_PREVUE,
            MESURE_TERMINEE,
            COMMISSION_PROPOSEE,
            COMMISSION_SAISIE,
            COMMISSION_PLANIFIEE,
            COMMISSION_INVITATION,
            COMMISSION_CAS_EXAMINE,
            COMMISSION_TENUE,
            ANCIEN_DOSSIER_REQUALIFIE,
            SITUATION_SIGNALEE,
            SITUATION_OUVERTE,
            SITUATION_ETAPE,
            SITUATION_FAITS_ETABLIS,
            ELOIGNEMENT_POSE,
            ELOIGNEMENT_LEVE,
            PROTECTION_POSEE,
            SITUATION_TRANSMISE,
            SITUATION_CLOSE,
            VIGILANCE_ALERTE,
            VIGILANCE_ALERTE_CLOSE,
            SIGNALEMENT_EXTERNE,
            SANCTION_ENREGISTREE,
            REPRISE_EXECUTEE,
        ] {
            assert_eq!(titre_chronologie(t), None, "{t}");
        }
        assert!(titre_chronologie(SANCTION_REFORMEE).is_some());
    }
}
