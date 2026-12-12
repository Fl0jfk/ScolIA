//! Logique d'écran pure de l'annuaire du personnel et de la fiche agent (socle 6, lots P1 et P11a) : libellés, tons,
//! filtres d'état, lignes de la fiche. Aucune règle métier : le serveur décide ce qui est lisible (téléphone jamais
//! rendu, motif d'identité restreinte, contacts d'urgence réservés).

use chrono::NaiveDate;
use ent_types::personnels::{AgentResumeDto, EngagementDto, InvitationDto, QualificationDto};
use ent_web_ui::TonEtat;

/// Filtres d'état de l'annuaire : (valeur du `<select>`, états demandés au serveur, libellé).
pub const FILTRES_ETAT: [(&str, &str, &str); 4] = [
    ("actifs", "actif", "Agents en poste"),
    ("presents", "actif,suspendu", "En poste ou suspendus"),
    ("prevus", "prevu", "Arrivées prévues"),
    ("partis", "parti", "Anciens agents"),
];

pub fn options_filtres() -> Vec<(String, String)> {
    FILTRES_ETAT
        .iter()
        .map(|(v, _, l)| (v.to_string(), l.to_string()))
        .collect()
}

/// États à envoyer au serveur pour une valeur de filtre (défaut : agents en poste).
pub fn etats_du_filtre(valeur: &str) -> &'static str {
    FILTRES_ETAT
        .iter()
        .find(|(v, _, _)| *v == valeur)
        .map(|(_, e, _)| *e)
        .unwrap_or("actif")
}

pub fn libelle_etat(etat: &str) -> &'static str {
    match etat {
        "prevu" => "Arrivée prévue",
        "actif" => "En poste",
        "suspendu" => "Suspendu",
        "parti" => "Parti",
        _ => "État inconnu",
    }
}

pub fn ton_etat(etat: &str) -> TonEtat {
    match etat {
        "actif" => TonEtat::Ok,
        "prevu" => TonEtat::Info,
        "suspendu" => TonEtat::Avertissement,
        _ => TonEtat::Neutre,
    }
}

pub fn libelle_nature(code: &str) -> &'static str {
    match code {
        "titulaire" => "Titulaire",
        "stagiaire" => "Stagiaire",
        "contractuel" => "Contractuel",
        "vacataire" => "Vacataire",
        "maitre_contractuel" => "Maître contractuel",
        "maitre_agree" => "Maître agréé",
        "delegue_auxiliaire" => "Délégué auxiliaire",
        "aed" => "Assistant d'éducation",
        "aesh" => "AESH",
        "assistant_langue" => "Assistant de langue",
        "salarie_organisme" => "Salarié d'un organisme",
        "agent_collectivite" => "Agent de collectivité",
        "mis_a_disposition" => "Mis à disposition",
        "intervenant" => "Intervenant",
        "benevole" => "Bénévole",
        "service_civique" => "Service civique",
        "apprenti" => "Apprenti",
        "stagiaire_ecole" => "Stagiaire d'école",
        "a_preciser" => "Nature à préciser",
        _ => "Nature inconnue",
    }
}

pub fn libelle_alerte(code: &str) -> &'static str {
    match code {
        "nature_a_preciser" => "Nature à préciser",
        "meme_employeur_simultane" => "Deux engagements simultanés chez le même employeur",
        "fin_a_saisir" => "Date de fin à saisir",
        _ => "Alerte inconnue",
    }
}

pub fn libelle_motif_fin(code: &str) -> &'static str {
    match code {
        "fin_contrat" => "Fin de contrat",
        "fin_periode_essai" => "Fin de période d'essai",
        "demission" => "Démission",
        "rupture_conventionnelle" => "Rupture conventionnelle",
        "licenciement" => "Licenciement",
        "abandon_de_poste" => "Abandon de poste",
        "retraite" => "Départ à la retraite",
        "mutation" => "Mutation",
        "detachement" => "Détachement",
        "fin_mission" => "Fin de mission",
        "radiation" => "Radiation",
        "deces" => "Décès",
        "autre" => "Autre motif",
        _ => "Motif inconnu",
    }
}

pub fn libelle_systeme(code: &str) -> &'static str {
    match code {
        "sts" => "STS",
        "aaf_jointure" => "AAF (jointure)",
        "guichet_agents" => "Guichet agents",
        "gar" => "GAR",
        "edt_logiciel" => "Logiciel d'emploi du temps",
        "ancien_logiciel" => "Ancien logiciel",
        "annuaire_entreprise" => "Annuaire d'entreprise",
        _ => "Système inconnu",
    }
}

/// « 01/09/2026 → 31/08/2027 » ou « depuis le 01/09/2026 » (période ouverte).
pub fn periode(du: NaiveDate, au: Option<NaiveDate>) -> String {
    match au {
        Some(fin) => format!("{} → {}", du.format("%d/%m/%Y"), fin.format("%d/%m/%Y")),
        None => format!("depuis le {}", du.format("%d/%m/%Y")),
    }
}

/// Résumé d'un engagement pour la fiche : nature, quotité, période.
pub fn phrase_engagement(e: &EngagementDto) -> String {
    let quotite = e
        .quotite_pct
        .map(|q| format!(", {q:.0} %"))
        .unwrap_or_default();
    format!(
        "{}{quotite} — {}",
        libelle_nature(&e.nature),
        periode(e.du, e.au)
    )
}

/// Un engagement est « en cours » s'il a commencé et n'est pas terminé à `jour`.
pub fn engagement_en_cours(e: &EngagementDto, jour: NaiveDate) -> bool {
    e.du <= jour && e.au.is_none_or(|fin| fin >= jour)
}

pub fn phrase_qualification(q: &QualificationDto) -> String {
    let base = q.precision.clone().unwrap_or_else(|| q.code.clone());
    match q.valable_jusqu_au {
        Some(d) if q.expiree => format!("{base} (expirée depuis le {})", d.format("%d/%m/%Y")),
        Some(d) => format!("{base} (valable jusqu'au {})", d.format("%d/%m/%Y")),
        None => base,
    }
}

/// Ligne d'annuaire : nom puis fonction. L'identité restreinte est annoncée sans dire pourquoi.
pub fn sous_titre(a: &AgentResumeDto) -> String {
    a.fonction_libelle
        .clone()
        .unwrap_or_else(|| "Fonction non renseignée".to_string())
}

/// Profils de base que l'accès peut recevoir à l'invitation (la hiérarchie des comptes reste jugée par le serveur).
pub const PROFILS_INVITATION: [(&str, &str); 8] = [
    ("prof", "Enseignant"),
    ("cpe", "Vie scolaire (CPE)"),
    ("accueil", "Accueil"),
    ("infirmerie", "Infirmerie"),
    ("psy", "Psychologue"),
    ("administratif", "Administratif"),
    ("direction", "Direction"),
    ("admin", "Administration"),
];

pub fn options_profils() -> Vec<(String, String)> {
    PROFILS_INVITATION
        .iter()
        .map(|(v, l)| (v.to_string(), l.to_string()))
        .collect()
}

pub fn libelle_profil(code: &str) -> &'static str {
    PROFILS_INVITATION
        .iter()
        .find(|(v, _)| *v == code)
        .map(|(_, l)| *l)
        .unwrap_or("Profil inconnu")
}

pub fn libelle_canal(code: &str) -> &'static str {
    match code {
        "email" => "Par e-mail",
        "qr" => "Au guichet (QR code)",
        _ => "Canal inconnu",
    }
}

pub fn libelle_etat_invitation(etat: &str) -> &'static str {
    match etat {
        "en_attente" => "En attente",
        "expiree" => "Expirée",
        "utilisee" => "Acceptée",
        "annulee" => "Annulée",
        _ => "État inconnu",
    }
}

pub fn ton_etat_invitation(etat: &str) -> TonEtat {
    match etat {
        "en_attente" => TonEtat::Info,
        "utilisee" => TonEtat::Ok,
        "expiree" => TonEtat::Avertissement,
        _ => TonEtat::Neutre,
    }
}

/// On annule une invitation encore en attente.
pub fn peut_annuler(i: &InvitationDto) -> bool {
    i.etat == "en_attente"
}

/// La relance renvoie un e-mail : seulement pour une invitation par e-mail, en attente ou expirée.
pub fn peut_relancer(i: &InvitationDto) -> bool {
    i.canal == "email" && matches!(i.etat.as_str(), "en_attente" | "expiree")
}

/// L'invitation par e-mail n'est possible que si une adresse est connue de la fiche.
pub fn peut_inviter_par_email(email: Option<&str>) -> bool {
    email.is_some_and(|m| !m.trim().is_empty())
}

pub fn phrase_invitation(i: &InvitationDto) -> String {
    let adresse = i
        .email_masque
        .as_deref()
        .map(|m| format!(" à {m}"))
        .unwrap_or_default();
    format!(
        "{}{adresse} — profil {} — expire le {}",
        libelle_canal(&i.canal),
        libelle_profil(&i.profil).to_lowercase(),
        i.expire_le.format("%d/%m/%Y")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn jour(m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, d).unwrap()
    }

    fn engagement(du: NaiveDate, au: Option<NaiveDate>, quotite: Option<f64>) -> EngagementDto {
        EngagementDto {
            id: Uuid::nil(),
            agent_id: Uuid::nil(),
            du,
            au,
            nature: "contractuel".into(),
            employeur_type: "etat".into(),
            employeur_organisme_id: None,
            quotite_pct: quotite,
            jours_travailles: None,
            heures_dues_hebdo: None,
            motif_arrivee: None,
            motif_fin: None,
            referent_agent_id: None,
            remplace_agent_id: None,
            installe_le: None,
            suspendu: false,
            suspensions: vec![],
            alertes: vec![],
        }
    }

    #[test]
    fn chaque_filtre_demande_les_bons_etats() {
        assert_eq!(etats_du_filtre("actifs"), "actif");
        assert_eq!(etats_du_filtre("presents"), "actif,suspendu");
        assert_eq!(etats_du_filtre("partis"), "parti");
        assert_eq!(etats_du_filtre("n'importe quoi"), "actif");
        assert_eq!(options_filtres().len(), FILTRES_ETAT.len());
    }

    #[test]
    fn etats_natures_alertes_ont_un_libelle() {
        for e in ["prevu", "actif", "suspendu", "parti"] {
            assert_ne!(libelle_etat(e), "État inconnu", "{e}");
        }
        assert_eq!(ton_etat("actif"), TonEtat::Ok);
        assert_eq!(ton_etat("suspendu"), TonEtat::Avertissement);
        for n in ["titulaire", "aed", "aesh", "a_preciser", "service_civique"] {
            assert_ne!(libelle_nature(n), "Nature inconnue", "{n}");
        }
        for a in [
            "nature_a_preciser",
            "meme_employeur_simultane",
            "fin_a_saisir",
        ] {
            assert_ne!(libelle_alerte(a), "Alerte inconnue", "{a}");
        }
        assert_eq!(libelle_systeme("gar"), "GAR");
        assert_eq!(libelle_motif_fin("retraite"), "Départ à la retraite");
        assert_eq!(libelle_motif_fin("x"), "Motif inconnu");
    }

    #[test]
    fn la_periode_dit_si_elle_est_ouverte() {
        assert_eq!(periode(jour(9, 1), None), "depuis le 01/09/2026");
        assert_eq!(
            periode(jour(9, 1), Some(jour(12, 31))),
            "01/09/2026 → 31/12/2026"
        );
    }

    #[test]
    fn un_engagement_se_resume_avec_sa_quotite() {
        let e = engagement(jour(9, 1), None, Some(80.0));
        assert_eq!(
            phrase_engagement(&e),
            "Contractuel, 80 % — depuis le 01/09/2026"
        );
        let sans = engagement(jour(9, 1), Some(jour(12, 31)), None);
        assert!(phrase_engagement(&sans).starts_with("Contractuel — 01/09/2026"));
    }

    #[test]
    fn un_engagement_est_en_cours_entre_ses_bornes() {
        let e = engagement(jour(9, 1), Some(jour(12, 31)), None);
        assert!(engagement_en_cours(&e, jour(9, 1)));
        assert!(engagement_en_cours(&e, jour(12, 31)));
        assert!(!engagement_en_cours(&e, jour(8, 31)));
        assert!(!engagement_en_cours(
            &e,
            NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
        ));
        assert!(engagement_en_cours(
            &engagement(jour(9, 1), None, None),
            jour(11, 1)
        ));
    }

    #[test]
    fn une_qualification_dit_si_elle_est_expiree() {
        let mut q = QualificationDto {
            id: Uuid::nil(),
            code: "sst".into(),
            precision: Some("Secourisme (SST)".into()),
            obtenue_le: None,
            valable_jusqu_au: Some(jour(6, 30)),
            expiree: true,
        };
        assert_eq!(
            phrase_qualification(&q),
            "Secourisme (SST) (expirée depuis le 30/06/2026)"
        );
        q.expiree = false;
        assert!(phrase_qualification(&q).contains("valable jusqu'au 30/06/2026"));
        q.valable_jusqu_au = None;
        q.precision = None;
        assert_eq!(phrase_qualification(&q), "sst");
    }

    fn invitation(canal: &str, etat: &str) -> InvitationDto {
        InvitationDto {
            id: Uuid::nil(),
            agent_id: Uuid::nil(),
            canal: canal.into(),
            profil: "prof".into(),
            etat: etat.into(),
            email_masque: Some("a***@ecole.fr".into()),
            cree_le: chrono::Utc::now(),
            expire_le: chrono::DateTime::parse_from_rfc3339("2026-12-11T10:00:00Z")
                .unwrap()
                .to_utc(),
            utilisee_le: None,
            annulee_le: None,
            rattachement_identite_existante: false,
        }
    }

    #[test]
    fn une_invitation_s_annule_en_attente_et_se_relance_par_email() {
        assert!(peut_annuler(&invitation("email", "en_attente")));
        assert!(!peut_annuler(&invitation("email", "expiree")));
        assert!(peut_relancer(&invitation("email", "expiree")));
        assert!(peut_relancer(&invitation("email", "en_attente")));
        assert!(!peut_relancer(&invitation("qr", "expiree")));
        assert!(!peut_relancer(&invitation("email", "utilisee")));
        assert!(!peut_relancer(&invitation("email", "annulee")));
    }

    #[test]
    fn l_invitation_par_email_exige_une_adresse() {
        assert!(peut_inviter_par_email(Some("a@ecole.fr")));
        assert!(!peut_inviter_par_email(Some("  ")));
        assert!(!peut_inviter_par_email(None));
    }

    #[test]
    fn profils_canaux_et_etats_d_invitation_ont_un_libelle() {
        assert_eq!(options_profils().len(), PROFILS_INVITATION.len());
        assert_eq!(libelle_profil("accueil"), "Accueil");
        assert_eq!(libelle_profil("x"), "Profil inconnu");
        assert_eq!(libelle_canal("qr"), "Au guichet (QR code)");
        for e in ["en_attente", "expiree", "utilisee", "annulee"] {
            assert_ne!(libelle_etat_invitation(e), "État inconnu", "{e}");
        }
        assert_eq!(ton_etat_invitation("utilisee"), TonEtat::Ok);
        assert_eq!(
            phrase_invitation(&invitation("email", "en_attente")),
            "Par e-mail à a***@ecole.fr — profil enseignant — expire le 11/12/2026"
        );
    }
}
