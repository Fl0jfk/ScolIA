//! Règles pures du lot **D3** « procédure du chef d'établissement et sanctions » (`13_DISCIPLINE.md` §5, §8.6, §8.7,
//! §9, §16, §20, §32.4) : obligations d'engager calculées par élève (R-DS36), machine d'états de la procédure, preuve
//! de notification et date retenue pour faire courir un délai (R-DS10, R-DS33 à R-DS35), délai de défense, liste
//! « avant de pouvoir décider », contrôles de la sanction structurée (échelle, compétence, durée, sursis,
//! alternative, motivation), date d'effacement (R511-13 IV), voies de recours, textes des pièces (mentions
//! obligatoires, droit de se taire) et aide « vos droits » (DIS-277).
//!
//! Aucune base : le calendrier de l'établissement est passé en fonction (`ouvrable`), l'horloge est celle du serveur.

use crate::regles::Refus;
use crate::vocab::{
    CadreProcedure, CategorieSanction, CodeFait, EtatProcedure, EtatRemise, ModeRemise,
    MotifEngagement, MotifSaisine, NaturePieceProcedure, Sursis,
};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};

/// Bornes des textes libres du lot (en caractères), reprises par les `CHECK` des migrations 2265 et 2275.
pub mod bornes {
    pub const FAITS_REPROCHES: usize = 4000;
    pub const MOTIVATION_MIN: usize = 20;
    pub const MOTIVATION: usize = 4000;
    pub const MOTIF: usize = 1000;
    pub const DEFENSE_ECRITE: usize = 8000;
    pub const COMPTE_RENDU: usize = 4000;
    pub const PRESENTS: usize = 300;
    pub const ASSISTANT_LIBELLE: usize = 120;
    pub const ASSISTANT_QUALITE: usize = 80;
    pub const INTERPRETE: usize = 80;
    pub const LANGUE: usize = 40;
    pub const NUMERO_ENVOI: usize = 40;
    pub const BUREAU: usize = 80;
    pub const CONTENU_PIECE: usize = 12000;
    pub const DEMANDE_SAISINE: usize = 2000;
    /// Incidents rattachés au plus à une même procédure (jonction, RG-29).
    pub const INCIDENTS_PAR_PROCEDURE: usize = 10;
    /// Exclusion temporaire : 8 jours au plus (RG-01).
    pub const DUREE_EXCLUSION_MAX: i16 = 8;
    /// Mesure de responsabilisation : 20 heures au plus (RG-03).
    pub const HEURES_RESPONSABILISATION_MAX: i16 = 20;
}

/// Une date saisie après coup (« remis hier ») est **déclarée** au-delà de cette tolérance (R-DS10, R-DS34).
pub const TOLERANCE_DATE_DECLAREE_MINUTES: i64 = 60;
/// Une demande écrite de saisine (D511-30) appelle une réponse motivée sous ce délai (choix prudent, D-069).
pub const REPONSE_SAISINE_JOURS: i64 = 15;

/// Mention obligatoire du droit de se taire (R511-12-1, RG-08), reprise mot pour mot de D0.
pub const MENTION_DROIT_DE_SE_TAIRE: &str = "Vous disposez du droit de garder le silence pendant toute la procédure : \
     vous pouvez répondre aux questions, présenter des observations, ou vous taire. Votre silence ne peut pas vous \
     être reproché.";

// ---------------------------------------------------------------------------------------------------------------
// Obligations d'engager (R421-10, RG-11, RG-12, R-DS11, R-DS36)
// ---------------------------------------------------------------------------------------------------------------

/// Motif d'engagement obligatoire porté par une catégorie de fait, s'il y en a un. Plus large que le drapeau de D1
/// (`CodeFait::engagement_obligatoire`) : il ajoute l'atteinte aux principes de la République (R421-10 c).
pub fn motif_engagement(code: CodeFait) -> Option<MotifEngagement> {
    match code {
        CodeFait::ViolenceVerbalePersonnel => Some(MotifEngagement::A),
        CodeFait::ActeGrave | CodeFait::ViolencePhysiquePersonnel | CodeFait::Arme => {
            Some(MotifEngagement::B)
        }
        CodeFait::PrincipesRepublique => Some(MotifEngagement::C),
        CodeFait::Harcelement => Some(MotifEngagement::D),
        _ => None,
    }
}

/// Saisine du conseil imposée par une catégorie de fait (RG-12).
pub fn motif_saisine(code: CodeFait) -> Option<MotifSaisine> {
    match code {
        CodeFait::ViolencePhysiquePersonnel => Some(MotifSaisine::ViolencePhysiquePersonnel),
        CodeFait::Arme => Some(MotifSaisine::Arme),
        _ => None,
    }
}

/// Obligations calculées pour **un** élève à partir des catégories des faits qui lui sont reprochés (R-DS36).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Obligations {
    pub engagement: Option<MotifEngagement>,
    pub saisine: Option<MotifSaisine>,
}

impl Obligations {
    pub fn de(codes: &[CodeFait]) -> Self {
        let mut engagement = codes
            .iter()
            .filter_map(|c| motif_engagement(*c))
            .collect::<Vec<_>>();
        engagement.sort();
        Self {
            engagement: engagement.first().copied(),
            saisine: codes.iter().find_map(|c| motif_saisine(*c)),
        }
    }

    /// Renoncer à engager (DIS-162) n'est jamais possible quand le texte impose l'engagement ou la saisine.
    pub fn renoncement_possible(self) -> bool {
        self.engagement.is_none() && self.saisine.is_none()
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Machine d'états
// ---------------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GesteProcedure {
    EmettreInformation,
    RecevoirDefense,
    PrononcerMesure,
    Decider,
    Notifier,
    Classer,
    Abandonner,
    Suspendre,
    SaisirConseil,
    AjouterDestinataire,
    /// Lot D5 : décision du conseil de discipline (sanction) ou fin sans sanction décidée par lui.
    DeciderConseil,
    ClasserConseil,
}

/// État atteint par un geste, ou refus. Une procédure notifiée, classée ou abandonnée ne bouge plus.
pub fn transition(etat: EtatProcedure, geste: GesteProcedure) -> Result<EtatProcedure, Refus> {
    use EtatProcedure::*;
    use GesteProcedure as G;
    match (etat, geste) {
        (Engagee | InformationEmise, G::EmettreInformation) => Ok(InformationEmise),
        (InformationEmise | ConseilSaisi, G::RecevoirDefense) => Ok(etat),
        (Engagee | InformationEmise, G::PrononcerMesure) => Ok(etat),
        (InformationEmise, G::Decider) => Ok(Decidee),
        (Decidee, G::Notifier) => Ok(Notifiee),
        (Engagee | InformationEmise | Suspendue, G::Classer) => Ok(Classee),
        (Engagee | InformationEmise | Suspendue | ConseilSaisi, G::Abandonner) => Ok(Abandonnee),
        (Engagee | InformationEmise, G::Suspendre) => Ok(Suspendue),
        (Engagee | InformationEmise, G::SaisirConseil) => Ok(ConseilSaisi),
        (Engagee | InformationEmise | ConseilSaisi | Decidee, G::AjouterDestinataire) => Ok(etat),
        (ConseilSaisi, G::DeciderConseil) => Ok(Decidee),
        (ConseilSaisi, G::ClasserConseil) => Ok(Classee),
        _ => Err(Refus::TransitionInterdite),
    }
}

/// État à la reprise d'une procédure suspendue (RG-29) : elle reprend où elle en était.
pub fn reprise(information_emise: bool) -> EtatProcedure {
    if information_emise {
        EtatProcedure::InformationEmise
    } else {
        EtatProcedure::Engagee
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Preuve de notification (R-DS33 à R-DS35, Q-DS2)
// ---------------------------------------------------------------------------------------------------------------

/// Mode admis pour une pièce (R-DS33) : une information préalable, une notification ou un classement passent par le
/// coffre (ouvert après authentification forte), la remise contre signature ou le recommandé ; une **exclusion** et
/// une **mesure conservatoire** jamais par le coffre seul ; le courrier simple et le courriel ne servent qu'à
/// l'information d'un parent et à la réponse au demandeur d'une saisine.
pub fn mode_admis(
    nature: NaturePieceProcedure,
    mode: ModeRemise,
    exclusion: bool,
) -> Result<(), Refus> {
    use ModeRemise::*;
    use NaturePieceProcedure as N;
    let ok = match nature {
        N::InformationParent | N::RefusSaisine | N::LeveeMesure => true,
        // Convocation devant le conseil : le mode selon la qualité du destinataire est contrôlé par
        // `conseil::mode_convocation` (parties : recommandé ou remise ; membres et témoins : tout moyen).
        N::ConvocationConseil => true,
        N::MesureConservatoire => matches!(mode, RemiseMainPropre | Recommande),
        N::NotificationSanction if exclusion => matches!(mode, RemiseMainPropre | Recommande),
        N::InformationPrealable | N::NotificationSanction | N::Classement => {
            matches!(mode, Coffre | RemiseMainPropre | Recommande)
        }
    };
    if ok {
        Ok(())
    } else {
        Err(Refus::ModeNonAdmis)
    }
}

/// Un mode qui vaut notification par lui-même dès l'émission (pièces sans délai : information, réponse au demandeur).
pub fn notifie_a_l_emission(nature: NaturePieceProcedure, mode: ModeRemise) -> bool {
    matches!(
        nature,
        NaturePieceProcedure::InformationParent
            | NaturePieceProcedure::RefusSaisine
            | NaturePieceProcedure::LeveeMesure
            | NaturePieceProcedure::ConvocationConseil
    ) && matches!(mode, ModeRemise::CourrierSimple | ModeRemise::Courriel)
}

/// Transitions d'un exemplaire remis (R-DS35). Un exemplaire distribué, non réclamé, retourné ou refusé est clos.
pub fn transition_remise(
    mode: ModeRemise,
    avant: EtatRemise,
    apres: EtatRemise,
) -> Result<(), Refus> {
    use EtatRemise::*;
    let ok = match mode {
        ModeRemise::Recommande => matches!(
            (avant, apres),
            (Emise, Presentee | Avisee | Distribuee | Retournee)
                | (Presentee, Avisee | Distribuee | NonReclamee | Retournee)
                | (Avisee, Distribuee | NonReclamee | Retournee)
        ),
        ModeRemise::RemiseMainPropre => matches!((avant, apres), (Emise, Distribuee | Refusee)),
        ModeRemise::Coffre => matches!((avant, apres), (Emise, Distribuee)),
        ModeRemise::CourrierSimple | ModeRemise::Courriel => {
            matches!((avant, apres), (Emise, Distribuee | Retournee))
        }
    };
    if ok {
        Ok(())
    } else {
        Err(Refus::TransitionInterdite)
    }
}

/// Faits connus d'un exemplaire pour calculer sa date retenue.
#[derive(Debug, Clone, Copy)]
pub struct FaitsRemise {
    pub mode: ModeRemise,
    pub etat: EtatRemise,
    pub presentee_le: Option<DateTime<Utc>>,
    pub distribuee_le: Option<DateTime<Utc>>,
    /// Une pièce justifie la date (AR scanné, suivi joint, signature de remise) (R-DS34).
    pub preuve: bool,
    /// Instant serveur de la saisie qui a fait connaître la date.
    pub saisie_le: Option<DateTime<Utc>>,
    /// Ouverture du coffre après authentification forte (R-DS33).
    pub authentification_forte: bool,
}

/// Date retenue d'un exemplaire pour faire courir un délai, ou `None` s'il ne vaut pas (encore) notification.
/// Recommandé non réclamé : date de première présentation (Q-DS2). Une date déclarée sans pièce ne fait courir le
/// délai qu'à partir de la saisie (R-DS34) : jamais contre l'élève.
pub fn date_retenue(f: FaitsRemise) -> Option<DateTime<Utc>> {
    let brute = match (f.mode, f.etat) {
        (ModeRemise::Coffre, EtatRemise::Distribuee) if f.authentification_forte => f.distribuee_le,
        (ModeRemise::RemiseMainPropre | ModeRemise::Recommande, EtatRemise::Distribuee) => {
            f.distribuee_le
        }
        (ModeRemise::Recommande, EtatRemise::NonReclamee) => f.presentee_le,
        _ => None,
    }?;
    match f.saisie_le {
        Some(s) if !f.preuve && brute < s - Duration::minutes(TOLERANCE_DATE_DECLAREE_MINUTES) => {
            Some(s)
        }
        _ => Some(brute),
    }
}

/// Date déclarée (saisie après coup, au-delà de la tolérance) ?
pub fn date_declaree(date: DateTime<Utc>, saisie_le: DateTime<Utc>) -> bool {
    date < saisie_le - Duration::minutes(TOLERANCE_DATE_DECLAREE_MINUTES)
}

/// Notification effective de la procédure : **tous** les destinataires dus (élève, et ses représentants légaux s'il
/// est mineur, R-DS12) ont un exemplaire de l'information préalable qui vaut notification ; la plus tardive fait foi.
pub fn notification_effective(dates_des_dus: &[Option<DateTime<Utc>>]) -> Option<DateTime<Utc>> {
    if dates_des_dus.is_empty() || dates_des_dus.iter().any(Option::is_none) {
        return None;
    }
    dates_des_dus.iter().flatten().max().copied()
}

// ---------------------------------------------------------------------------------------------------------------
// Délais (§9, R-DS10)
// ---------------------------------------------------------------------------------------------------------------

/// Le `n`-ième jour du calendrier `ouvrable` strictement après `depart`.
pub fn plus_jours(depart: NaiveDate, n: u32, ouvrable: impl Fn(NaiveDate) -> bool) -> NaiveDate {
    let mut d = depart;
    let mut restants = n;
    while restants > 0 {
        d += Duration::days(1);
        if ouvrable(d) {
            restants -= 1;
        }
    }
    d
}

/// Dernier jour du délai de défense ouvert par une notification effective le `notifiee` (R421-10-1 : au moins deux
/// jours ouvrables ; la procédure fige son délai et son calendrier à l'engagement, R-DS34).
pub fn fin_delai_defense(
    notifiee: NaiveDate,
    jours: u32,
    ouvrable: impl Fn(NaiveDate) -> bool,
) -> NaiveDate {
    plus_jours(notifiee, jours.max(2), ouvrable)
}

/// Première date de décision : le lendemain de la fin du délai de défense (même lecture prudente que D0).
pub fn decision_possible_le(
    notifiee: NaiveDate,
    jours: u32,
    ouvrable: impl Fn(NaiveDate) -> bool,
) -> NaiveDate {
    fin_delai_defense(notifiee, jours, ouvrable) + Duration::days(1)
}

/// Ce qui manque avant de pouvoir décider (§8.7) ; vide = la décision du chef est possible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Manque {
    InformationNonEmise,
    NotificationNonEffective,
    DelaiDefenseEnCours,
    SaisineConseilImposee,
    ProcedureSuspendue,
}

impl Manque {
    pub fn message(self) -> &'static str {
        match self {
            Self::InformationNonEmise => "l'information préalable n'a pas été émise",
            Self::NotificationNonEffective => {
                "l'information préalable n'est pas encore notifiée à tous ses destinataires"
            }
            Self::DelaiDefenseEnCours => {
                "le délai laissé pour présenter la défense n'est pas écoulé"
            }
            Self::SaisineConseilImposee => "les faits imposent la saisine du conseil de discipline",
            Self::ProcedureSuspendue => "la procédure est suspendue",
        }
    }
}

/// Liste « avant de pouvoir décider » (§8.7, R-DS10, R-DS11).
pub fn avant_de_decider(
    etat: EtatProcedure,
    information_emise: bool,
    decision_possible: Option<NaiveDate>,
    aujourdhui: NaiveDate,
    saisine_imposee: bool,
) -> Vec<Manque> {
    let mut v = Vec::new();
    if etat == EtatProcedure::Suspendue {
        v.push(Manque::ProcedureSuspendue);
    }
    if !information_emise {
        v.push(Manque::InformationNonEmise);
    }
    match decision_possible {
        None if information_emise => v.push(Manque::NotificationNonEffective),
        Some(d) if aujourdhui < d => v.push(Manque::DelaiDefenseEnCours),
        _ => {}
    }
    if saisine_imposee {
        v.push(Manque::SaisineConseilImposee);
    }
    v
}

// ---------------------------------------------------------------------------------------------------------------
// Sanction structurée (§8.7, RG-01 à RG-05, R-DS4, R-DS8, R-DS9)
// ---------------------------------------------------------------------------------------------------------------

/// Décision soumise au contrôle.
#[derive(Debug, Clone)]
pub struct DecisionSanction {
    pub categorie: CategorieSanction,
    pub service: bool,
    pub duree_jours: Option<i16>,
    pub debut: Option<NaiveDate>,
    pub heures: Option<i16>,
    pub sursis: Sursis,
    pub sursis_jours: Option<i16>,
    pub alternative_proposee: bool,
}

/// Contrôle d'une sanction prononcée par le chef d'établissement seul.
pub fn controler_sanction(d: &DecisionSanction, decision_le: NaiveDate) -> Result<(), Refus> {
    controler(d, decision_le, false)
}

/// Contrôle d'une sanction prononcée par le conseil de discipline (lot D5) : toute l'échelle, exclusion définitive
/// comprise (R511-14), avec les mêmes bornes que pour le chef.
pub fn controler_sanction_conseil(
    d: &DecisionSanction,
    decision_le: NaiveDate,
) -> Result<(), Refus> {
    controler(d, decision_le, true)
}

fn controler(d: &DecisionSanction, decision_le: NaiveDate, conseil: bool) -> Result<(), Refus> {
    let c = d.categorie;
    if !conseil && !c.competence_du_chef() {
        return Err(Refus::HorsCompetence);
    }
    if c.exige_service() != d.service {
        return Err(Refus::ServiceAnnexe);
    }
    if c.exclusion_temporaire() {
        match d.duree_jours {
            Some(n) if (1..=bornes::DUREE_EXCLUSION_MAX).contains(&n) => {}
            _ => return Err(Refus::DureeExclusion),
        }
        match d.debut {
            Some(debut) if debut >= decision_le && debut <= decision_le + Duration::days(120) => {}
            _ => return Err(Refus::DebutExclusion),
        }
    } else if d.duree_jours.is_some() || d.debut.is_some() {
        return Err(Refus::DureeExclusion);
    }
    match (c, d.heures) {
        (CategorieSanction::Responsabilisation, Some(h))
            if (1..=bornes::HEURES_RESPONSABILISATION_MAX).contains(&h) => {}
        (CategorieSanction::Responsabilisation, _) => return Err(Refus::HeuresResponsabilisation),
        (_, Some(_)) => return Err(Refus::HeuresResponsabilisation),
        _ => {}
    }
    match d.sursis {
        Sursis::Aucun if d.sursis_jours.is_none() => {}
        Sursis::Aucun => return Err(Refus::SursisNonAdmis),
        _ if !c.sursis_admis() => return Err(Refus::SursisNonAdmis),
        Sursis::Total if d.sursis_jours.is_none() => {}
        Sursis::Partiel => match (d.duree_jours, d.sursis_jours) {
            (Some(n), Some(s)) if s >= 1 && s < n => {}
            _ => return Err(Refus::SursisNonAdmis),
        },
        _ => return Err(Refus::SursisNonAdmis),
    }
    if d.alternative_proposee && !c.alternative_admise() {
        return Err(Refus::AlternativeNonAdmise);
    }
    Ok(())
}

/// Motivation obligatoire, faits et droit (R-DS8, RG-32).
pub fn motivation(texte: &str) -> Result<String, Refus> {
    let t = crate::regles::texte(texte, bornes::MOTIVATION)?;
    if t.chars().count() < bornes::MOTIVATION_MIN {
        return Err(Refus::MotivationTropCourte);
    }
    Ok(t)
}

/// 1ᵉʳ septembre qui suit la fin de la `k`-ième année scolaire à compter de celle de `jour` (convention de D0 :
/// l'année scolaire finit le 31 août, Q-DS3).
pub(crate) fn rentree_apres(jour: NaiveDate, k: i32) -> NaiveDate {
    let debut = if jour.month() >= 9 {
        jour.year()
    } else {
        jour.year() - 1
    };
    NaiveDate::from_ymd_opt(debut + k, 9, 1).expect("1er septembre")
}

/// Fin de l'année scolaire en cours (31 août).
pub fn fin_annee_scolaire(jour: NaiveDate) -> NaiveDate {
    rentree_apres(jour, 1) - Duration::days(1)
}

/// Premier jour où la sanction est effacée (R511-13 IV, même table que D0), ou `None` pour l'exclusion définitive
/// (effacée au terme de la scolarité dans le second degré, lot D7).
pub fn echeance_effacement(c: CategorieSanction, decision_le: NaiveDate) -> Option<NaiveDate> {
    match c {
        CategorieSanction::Avertissement => Some(rentree_apres(decision_le, 1)),
        CategorieSanction::Blame | CategorieSanction::Responsabilisation => {
            Some(rentree_apres(decision_le, 2))
        }
        CategorieSanction::ExclusionClasse
        | CategorieSanction::ExclusionEtablissement
        | CategorieSanction::ExclusionService => Some(rentree_apres(decision_le, 3)),
        CategorieSanction::ExclusionDefinitive | CategorieSanction::ExclusionDefinitiveService => {
            None
        }
    }
}

/// Durée de révocabilité d'un sursis (RG-02) : au moins l'année en cours, au plus la durée d'inscription au dossier.
/// Sans choix, la fin de l'année scolaire en cours.
pub fn revocable_jusqu_au(
    choisi: Option<NaiveDate>,
    decision_le: NaiveDate,
    efface_le: Option<NaiveDate>,
) -> Result<NaiveDate, Refus> {
    let min = fin_annee_scolaire(decision_le);
    let d = choisi.unwrap_or(min);
    if d < min || efface_le.is_some_and(|e| d >= e) {
        return Err(Refus::SursisNonAdmis);
    }
    Ok(d)
}

/// Dernier jour d'une exclusion de `duree` jours de classe à partir de `debut` (jour de classe compris). Lecture
/// prudente en jours de classe (Q-DS28 au juriste) ; l'exécution jour par jour vient avec le lot D4.
pub fn fin_exclusion(
    debut: NaiveDate,
    duree: i16,
    jour_de_classe: impl Fn(NaiveDate) -> bool,
) -> NaiveDate {
    let mut d = debut;
    while !jour_de_classe(d) {
        d += Duration::days(1);
    }
    if duree <= 1 {
        return d;
    }
    plus_jours(d, (duree - 1) as u32, jour_de_classe)
}

/// Appel d'une décision du conseil de discipline au recteur, dans les huit jours de sa notification écrite (RG-31,
/// R511-49) ; dans le privé, les voies du règlement intérieur (lot D6), sans échéance calculée.
pub fn appel_conseil_jusqu_au(cadre: CadreProcedure, notifiee: NaiveDate) -> Option<NaiveDate> {
    match cadre {
        CadreProcedure::Eple => Some(notifiee + Duration::days(8)),
        _ => None,
    }
}

/// Dernier jour de révocabilité d'un sursis assorti à une exclusion définitive : la fin de la deuxième année scolaire
/// qui suit la décision (RG-02).
pub fn revocable_exclusion_definitive_max(decision_le: NaiveDate) -> NaiveDate {
    rentree_apres(decision_le, 3) - Duration::days(1)
}

/// Recours contentieux possible jusqu'au (EPLE : deux mois après la notification, RG-32) ; dans le privé, les voies
/// du règlement intérieur, sans échéance calculée.
pub fn recours_jusqu_au(cadre: CadreProcedure, notifiee: NaiveDate) -> Option<NaiveDate> {
    match cadre {
        CadreProcedure::Eple => notifiee.checked_add_months(chrono::Months::new(2)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Pièces (§16) et « vos droits » (DIS-277)
// ---------------------------------------------------------------------------------------------------------------

fn jj(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

/// Information préalable (R421-10-1, R511-12-1) : faits, délai, assistance, consultation, droit de se taire.
pub fn texte_information_prealable(
    numero: &str,
    faits: &str,
    delai_jours: u32,
    jours_mode: &str,
    mineur: bool,
) -> String {
    let jours = if jours_mode == "ouvres" {
        "jours ouvrés"
    } else {
        "jours ouvrables"
    };
    let representant = if mineur {
        " Vos représentants légaux reçoivent la même information et peuvent, comme vous, consulter le dossier."
    } else {
        ""
    };
    format!(
        "Information préalable à une procédure disciplinaire (procédure {numero}).\n\n\
         Faits qui vous sont reprochés :\n{faits}\n\n\
         Vous disposez d'un délai de {delai_jours} {jours}, à compter de la réception de ce document, pour présenter \
         votre défense oralement, par écrit, ou en vous faisant assister par une personne de votre choix. Vous pouvez \
         consulter le dossier.{representant}\n\nAucune décision ne sera prise avant la fin de ce délai.\n\n{silence}",
        silence = MENTION_DROIT_DE_SE_TAIRE,
    )
}

/// Mesure conservatoire (RG-15) : ce n'est pas une sanction.
pub fn texte_mesure_conservatoire(
    numero: &str,
    debut: NaiveDate,
    fin: NaiveDate,
    motif: &str,
) -> String {
    format!(
        "Mesure conservatoire (procédure {numero}).\n\nL'accès à l'établissement vous est interdit du {} au {} \
         inclus, pendant le délai laissé pour présenter votre défense.\n\nRaison de cette mesure : {motif}\n\n\
         Cette mesure n'est pas une sanction. Un élève mineur est remis à son représentant légal.\n\n{silence}",
        jj(debut),
        jj(fin),
        silence = MENTION_DROIT_DE_SE_TAIRE,
    )
}

pub fn texte_levee_mesure(numero: &str, le: NaiveDate) -> String {
    format!("Levée de la mesure conservatoire (procédure {numero}).\n\nLa mesure conservatoire prend fin le {}.", jj(le))
}

/// Éléments de la notification d'une sanction.
#[derive(Debug, Clone)]
pub struct Notification<'a> {
    pub numero: &'a str,
    pub categorie: CategorieSanction,
    pub service: Option<&'a str>,
    pub duree_jours: Option<i16>,
    pub debut: Option<NaiveDate>,
    pub fin: Option<NaiveDate>,
    pub heures: Option<i16>,
    pub sursis: Sursis,
    pub sursis_jours: Option<i16>,
    pub revocable_jusqu_au: Option<NaiveDate>,
    pub alternative_proposee: bool,
    pub motivation: &'a str,
    pub decision_le: NaiveDate,
    pub efface_le: Option<NaiveDate>,
    pub cadre: CadreProcedure,
    /// Décision du conseil de discipline (lot D5) : appel au recteur dans les huit jours.
    pub conseil: bool,
    /// Privé (lot D6, DIS-211) : décision du chef prise après l'avis du conseil de discipline rendu ce jour-là.
    pub apres_avis: Option<NaiveDate>,
    /// Notification protégée (R-DS40) : ni dates d'exécution ni lieu d'accueil.
    pub protegee: bool,
}

/// Voies et délais de recours d'une décision du conseil de discipline (RG-31) ; privé : lot D6.
pub fn voies_de_recours_conseil(cadre: CadreProcedure) -> &'static str {
    match cadre {
        CadreProcedure::Eple => "Voies et délais de recours : cette décision du conseil de discipline peut faire \
            l'objet d'un appel auprès du recteur d'académie dans un délai de huit jours à compter de sa notification \
            écrite, par le représentant légal de l'élève ou par l'élève s'il est majeur. L'appel ne suspend pas la \
            décision, qui s'applique immédiatement. Le recteur décide dans un délai d'un mois. Ce recours préalable \
            est obligatoire avant tout recours devant le tribunal administratif.",
        _ => voies_de_recours(cadre),
    }
}

/// Voies et délais de recours (RG-32 ; privé : règlement intérieur, §5.4) et voies amiables (RG-47).
pub fn voies_de_recours(cadre: CadreProcedure) -> &'static str {
    match cadre {
        CadreProcedure::Eple => "Voies et délais de recours : cette décision peut faire l'objet d'un recours gracieux \
            auprès du chef d'établissement ou d'un recours hiérarchique auprès du recteur d'académie, puis d'un recours \
            devant le tribunal administratif dans un délai de deux mois à compter de sa notification. La décision \
            s'applique pendant le recours. Vous pouvez aussi solliciter le médiateur académique ou le Défenseur des \
            droits.",
        _ => "Voies de recours : celles prévues par le règlement intérieur de l'établissement (recours interne, \
            médiation de la tutelle), puis le juge judiciaire. Vous pouvez aussi solliciter le Défenseur des droits.",
    }
}

pub fn texte_notification(n: &Notification<'_>) -> String {
    let mut s = format!(
        "Notification d'une sanction disciplinaire (procédure {}, décision {}du {}).\n\nSanction : {}",
        n.numero,
        if n.conseil { "du conseil de discipline " } else { "" },
        jj(n.decision_le),
        n.categorie.libelle()
    );
    if let Some(sv) = n.service {
        s.push_str(&format!(" ({sv})"));
    }
    if let Some(d) = n.duree_jours {
        s.push_str(&format!(", {d} jour{}", if d > 1 { "s" } else { "" }));
    }
    if let Some(h) = n.heures {
        s.push_str(&format!(", {h} heure{}", if h > 1 { "s" } else { "" }));
    }
    s.push('.');
    if !n.protegee {
        if let (Some(d), Some(f)) = (n.debut, n.fin) {
            s.push_str(&format!(
                "\nDates d'exécution : du {} au {} inclus.",
                jj(d),
                jj(f)
            ));
        }
    }
    match n.sursis {
        Sursis::Aucun => {}
        Sursis::Total => s.push_str("\nCette sanction est assortie d'un sursis total."),
        Sursis::Partiel => s.push_str(&format!(
            "\nCette sanction est assortie d'un sursis partiel de {} jour(s).",
            n.sursis_jours.unwrap_or(0)
        )),
    }
    if n.sursis != Sursis::Aucun {
        if let Some(r) = n.revocable_jusqu_au {
            s.push_str(&format!(
                "\nLe sursis peut être révoqué jusqu'au {} si un nouveau manquement passible d'une sanction de même \
                 niveau ou plus grave est commis ; la révocation est une décision nouvelle, après une procédure.",
                jj(r)
            ));
        }
    }
    if n.alternative_proposee {
        s.push_str(
            "\nUne mesure de responsabilisation vous est proposée à la place de l'exclusion : elle suppose votre \
             engagement écrit. Si elle est respectée, seule la mesure est inscrite au dossier.",
        );
    }
    if let Some(a) = n.apres_avis {
        s.push_str(&format!(
            "\nLa décision est prise par le chef d'établissement après avoir recueilli, le {}, l'avis du conseil de \
             discipline prévu par le règlement intérieur.",
            jj(a)
        ));
    }
    if n.cadre != CadreProcedure::Eple
        && matches!(
            n.categorie,
            CategorieSanction::ExclusionDefinitive | CategorieSanction::ExclusionDefinitiveService
        )
    {
        s.push_str(
            "\nSi l'élève a moins de seize ans, il reste soumis à l'obligation scolaire et doit être inscrit dans un \
             autre établissement : l'établissement vous accompagne dans cette démarche.",
        );
    }
    s.push_str(&format!("\n\nMotifs de la décision :\n{}", n.motivation));
    match n.efface_le {
        Some(e) => s.push_str(&format!(
            "\n\nCette sanction est inscrite au dossier administratif de l'élève et en sera effacée le {}.",
            jj(e)
        )),
        None => s.push_str(
            "\n\nCette sanction est inscrite au dossier administratif de l'élève jusqu'au terme de sa scolarité dans \
             le second degré.",
        ),
    }
    s.push_str("\n\n");
    s.push_str(if n.conseil {
        voies_de_recours_conseil(n.cadre)
    } else {
        voies_de_recours(n.cadre)
    });
    s
}

pub fn texte_classement(numero: &str) -> String {
    format!(
        "Fin de la procédure disciplinaire {numero}.\n\nAprès examen, aucune sanction n'est prononcée. Cette \
         procédure n'est pas inscrite au dossier administratif."
    )
}

/// Information du parent sans exercice de l'autorité parentale, sur sa demande (DIS-304) : la décision, sans pièce
/// de défense ni motivation.
pub fn texte_information_parent(
    numero: &str,
    categorie: CategorieSanction,
    decision_le: NaiveDate,
) -> String {
    format!(
        "Information sur une décision disciplinaire (procédure {numero}).\n\nLe {} , le chef d'établissement a \
         prononcé la sanction suivante : {}.",
        jj(decision_le),
        categorie.libelle()
    )
    .replace(" ,", ",")
}

pub fn texte_refus_saisine(motivation: &str) -> String {
    format!(
        "Réponse à votre demande écrite de saisine du conseil de discipline (article D511-30 du code de \
         l'éducation).\n\nLe chef d'établissement ne saisit pas le conseil de discipline, pour les raisons \
         suivantes :\n{motivation}"
    )
}

/// « Vos droits » en langage simple, à chaque pièce (DIS-277).
pub fn vos_droits(nature: NaturePieceProcedure, cadre: CadreProcedure) -> &'static str {
    match nature {
        NaturePieceProcedure::InformationPrealable => {
            "Ce que vous pouvez faire : expliquer ce qui s'est passé (en rendez-vous ou par écrit, ici dans l'ENT), \
             venir avec une personne de votre choix, consulter le dossier, ou ne rien dire : votre silence ne peut pas \
             vous être reproché. Aucune décision n'est prise avant la fin du délai indiqué."
        }
        NaturePieceProcedure::MesureConservatoire => {
            "Cette mesure n'est pas une punition : elle protège le temps de la procédure. Elle s'arrête au plus tard à \
             la fin du délai de défense. Vous gardez tous vos droits de défense."
        }
        NaturePieceProcedure::NotificationSanction => match cadre {
            CadreProcedure::Eple => {
                "Vous pouvez contester cette décision : d'abord auprès du chef d'établissement ou du recteur, puis \
                 devant le tribunal administratif dans les deux mois. La sanction disparaît de votre dossier à la date \
                 indiquée."
            }
            _ => {
                "Vous pouvez contester cette décision selon le règlement intérieur de l'établissement. La sanction \
                 disparaît de votre dossier à la date indiquée."
            }
        },
        NaturePieceProcedure::Classement => "Aucune sanction n'est prononcée : rien n'est inscrit à votre dossier.",
        NaturePieceProcedure::LeveeMesure => "Vous pouvez revenir dans l'établissement à la date indiquée.",
        NaturePieceProcedure::InformationParent => {
            "Vous êtes informé de cette décision ; les pièces de la procédure sont adressées aux titulaires de \
             l'autorité parentale."
        }
        NaturePieceProcedure::RefusSaisine => {
            "Cette réponse motivée est inscrite au bilan annuel présenté au conseil d'administration."
        }
        NaturePieceProcedure::ConvocationConseil => match cadre {
            CadreProcedure::Eple => {
                "Vous pouvez consulter le dossier avant la séance, venir avec une personne de votre choix, être \
                 entendu, ou ne rien dire : votre silence ne peut pas vous être reproché. La décision vous sera \
                 notifiée le jour même."
            }
            _ => {
                "Vous pouvez consulter le dossier avant la séance, venir avec une personne de votre choix, être \
                 entendu, ou ne rien dire : votre silence ne peut pas vous être reproché. Le conseil donne un avis ; \
                 le chef d'établissement décide ensuite et vous notifie sa décision."
            }
        },
    }
}

/// Le texte d'une pièce de procédure porte les mentions obligatoires (contrôle bloquant de la trame, RG-08).
pub fn mentions_obligatoires(nature: NaturePieceProcedure, texte: &str) -> Result<(), Refus> {
    let manque = match nature {
        NaturePieceProcedure::InformationPrealable | NaturePieceProcedure::MesureConservatoire => {
            !texte.contains(MENTION_DROIT_DE_SE_TAIRE)
        }
        NaturePieceProcedure::NotificationSanction => !texte.contains("recours"),
        NaturePieceProcedure::ConvocationConseil => !texte.contains("conseil de discipline"),
        _ => false,
    };
    if manque {
        Err(Refus::MentionManquante)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Weekday};

    fn d(y: i32, m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, j).unwrap()
    }
    fn lundi_samedi(x: NaiveDate) -> bool {
        x.weekday() != Weekday::Sun
    }
    fn semaine(x: NaiveDate) -> bool {
        !matches!(x.weekday(), Weekday::Sat | Weekday::Sun)
    }

    #[test]
    fn obligations_par_eleve() {
        let o = Obligations::de(&[CodeFait::Comportement, CodeFait::Arme]);
        assert_eq!(o.saisine, Some(MotifSaisine::Arme));
        assert_eq!(o.engagement, Some(MotifEngagement::B));
        assert!(!o.renoncement_possible());
        let o = Obligations::de(&[CodeFait::PrincipesRepublique]);
        assert_eq!(
            o.engagement,
            Some(MotifEngagement::C),
            "R421-10 c, absent du drapeau de D1"
        );
        assert!(Obligations::de(&[CodeFait::Telephone]).renoncement_possible());
        // CD-64 : celui qui insulte un professeur doit être poursuivi, sans saisine imposée.
        let o = Obligations::de(&[CodeFait::ViolenceVerbalePersonnel]);
        assert_eq!((o.engagement, o.saisine), (Some(MotifEngagement::A), None));
    }

    #[test]
    fn machine_d_etats() {
        use EtatProcedure::*;
        use GesteProcedure as G;
        assert_eq!(
            transition(Engagee, G::Decider),
            Err(Refus::TransitionInterdite),
            "pas sans information"
        );
        assert_eq!(transition(InformationEmise, G::Decider), Ok(Decidee));
        assert_eq!(
            transition(Decidee, G::Classer),
            Err(Refus::TransitionInterdite)
        );
        for fini in [Notifiee, Classee, Abandonnee] {
            for g in [
                G::EmettreInformation,
                G::Decider,
                G::Classer,
                G::Abandonner,
                G::RecevoirDefense,
            ] {
                assert_eq!(transition(fini, g), Err(Refus::TransitionInterdite));
            }
        }
        assert_eq!(reprise(true), InformationEmise);
    }

    #[test]
    fn modes_de_remise() {
        use NaturePieceProcedure as N;
        assert!(mode_admis(N::InformationPrealable, ModeRemise::Coffre, false).is_ok());
        assert!(mode_admis(N::InformationPrealable, ModeRemise::CourrierSimple, false).is_err());
        assert!(
            mode_admis(N::NotificationSanction, ModeRemise::Coffre, true).is_err(),
            "R-DS33 : exclusion"
        );
        assert!(mode_admis(N::NotificationSanction, ModeRemise::Coffre, false).is_ok());
        assert!(mode_admis(N::MesureConservatoire, ModeRemise::Coffre, false).is_err());
        assert!(transition_remise(
            ModeRemise::Recommande,
            EtatRemise::Avisee,
            EtatRemise::NonReclamee
        )
        .is_ok());
        assert!(
            transition_remise(ModeRemise::Coffre, EtatRemise::Emise, EtatRemise::Refusee).is_err()
        );
        assert!(transition_remise(
            ModeRemise::RemiseMainPropre,
            EtatRemise::Distribuee,
            EtatRemise::Refusee
        )
        .is_err());
    }

    #[test]
    fn date_retenue_et_preuve() {
        let t = |j: u32, h: u32| Utc.with_ymd_and_hms(2026, 11, j, h, 0, 0).unwrap();
        let base = FaitsRemise {
            mode: ModeRemise::Coffre,
            etat: EtatRemise::Distribuee,
            presentee_le: None,
            distribuee_le: Some(t(20, 17)),
            preuve: true,
            saisie_le: Some(t(20, 17)),
            authentification_forte: false,
        };
        assert_eq!(
            date_retenue(base),
            None,
            "CD-61 : coffre ouvert sans authentification forte"
        );
        assert_eq!(
            date_retenue(FaitsRemise {
                authentification_forte: true,
                ..base
            }),
            Some(t(20, 17))
        );
        // Recommandé non réclamé : première présentation (Q-DS2).
        let rec = FaitsRemise {
            mode: ModeRemise::Recommande,
            etat: EtatRemise::NonReclamee,
            presentee_le: Some(t(18, 10)),
            distribuee_le: None,
            preuve: true,
            saisie_le: Some(t(25, 9)),
            authentification_forte: false,
        };
        assert_eq!(date_retenue(rec), Some(t(18, 10)));
        // Date déclarée sans pièce : le délai part de la saisie (R-DS34).
        assert_eq!(
            date_retenue(FaitsRemise {
                preuve: false,
                ..rec
            }),
            Some(t(25, 9))
        );
        assert_eq!(
            date_retenue(FaitsRemise {
                etat: EtatRemise::Retournee,
                ..rec
            }),
            None
        );
        assert_eq!(
            notification_effective(&[Some(t(18, 10)), None]),
            None,
            "R-DS12 : tous les dus"
        );
        assert_eq!(
            notification_effective(&[Some(t(18, 10)), Some(t(19, 8))]),
            Some(t(19, 8))
        );
        assert_eq!(notification_effective(&[]), None);
    }

    #[test]
    fn delai_de_defense() {
        // CD-16 : ouverte le vendredi 20 novembre 2026 ; samedi compté : fin le lundi 23, décision le mardi 24.
        let v = d(2026, 11, 20);
        assert_eq!(fin_delai_defense(v, 2, lundi_samedi), d(2026, 11, 23));
        assert_eq!(decision_possible_le(v, 2, lundi_samedi), d(2026, 11, 24));
        assert_eq!(
            decision_possible_le(v, 2, semaine),
            d(2026, 11, 25),
            "jours ouvrés du privé"
        );
        assert_eq!(
            fin_delai_defense(v, 0, lundi_samedi),
            d(2026, 11, 23),
            "jamais moins de deux jours"
        );
        let m = avant_de_decider(
            EtatProcedure::InformationEmise,
            true,
            Some(d(2026, 11, 24)),
            d(2026, 11, 23),
            false,
        );
        assert_eq!(m, vec![Manque::DelaiDefenseEnCours]);
        let m = avant_de_decider(
            EtatProcedure::InformationEmise,
            true,
            Some(d(2026, 11, 24)),
            d(2026, 11, 24),
            true,
        );
        assert_eq!(m, vec![Manque::SaisineConseilImposee]);
        let m = avant_de_decider(EtatProcedure::Engagee, false, None, d(2026, 11, 24), false);
        assert_eq!(m, vec![Manque::InformationNonEmise]);
    }

    fn dec(c: CategorieSanction) -> DecisionSanction {
        DecisionSanction {
            categorie: c,
            service: false,
            duree_jours: None,
            debut: None,
            heures: None,
            sursis: Sursis::Aucun,
            sursis_jours: None,
            alternative_proposee: false,
        }
    }

    #[test]
    fn echelle_et_sursis() {
        let j = d(2026, 11, 30);
        assert!(controler_sanction(&dec(CategorieSanction::Avertissement), j).is_ok());
        assert_eq!(
            controler_sanction(&dec(CategorieSanction::ExclusionDefinitive), j),
            Err(Refus::HorsCompetence)
        );
        let mut e = dec(CategorieSanction::ExclusionEtablissement);
        assert_eq!(controler_sanction(&e, j), Err(Refus::DureeExclusion));
        e.duree_jours = Some(9);
        e.debut = Some(d(2026, 12, 1));
        assert_eq!(
            controler_sanction(&e, j),
            Err(Refus::DureeExclusion),
            "9 jours refusés"
        );
        e.duree_jours = Some(3);
        assert!(controler_sanction(&e, j).is_ok());
        e.sursis = Sursis::Partiel;
        e.sursis_jours = Some(3);
        assert_eq!(
            controler_sanction(&e, j),
            Err(Refus::SursisNonAdmis),
            "sursis partiel < durée"
        );
        e.sursis_jours = Some(1);
        assert!(controler_sanction(&e, j).is_ok());
        let mut b = dec(CategorieSanction::Blame);
        b.sursis = Sursis::Total;
        assert_eq!(
            controler_sanction(&b, j),
            Err(Refus::SursisNonAdmis),
            "pas de sursis sur un blâme"
        );
        b.sursis = Sursis::Aucun;
        b.alternative_proposee = true;
        assert_eq!(controler_sanction(&b, j), Err(Refus::AlternativeNonAdmise));
        let mut r = dec(CategorieSanction::Responsabilisation);
        assert_eq!(
            controler_sanction(&r, j),
            Err(Refus::HeuresResponsabilisation)
        );
        r.heures = Some(21);
        assert_eq!(
            controler_sanction(&r, j),
            Err(Refus::HeuresResponsabilisation)
        );
        r.heures = Some(12);
        assert!(controler_sanction(&r, j).is_ok());
        let s = dec(CategorieSanction::ExclusionService);
        let s = DecisionSanction {
            duree_jours: Some(2),
            debut: Some(j),
            ..s
        };
        assert_eq!(controler_sanction(&s, j), Err(Refus::ServiceAnnexe));
        assert_eq!(motivation("trop court"), Err(Refus::MotivationTropCourte));
    }

    #[test]
    fn effacement_et_recours() {
        let j = d(2026, 11, 30);
        assert_eq!(
            echeance_effacement(CategorieSanction::Avertissement, j),
            Some(d(2027, 9, 1))
        );
        assert_eq!(
            echeance_effacement(CategorieSanction::Blame, j),
            Some(d(2028, 9, 1))
        );
        assert_eq!(
            echeance_effacement(CategorieSanction::ExclusionClasse, j),
            Some(d(2029, 9, 1))
        );
        assert_eq!(
            echeance_effacement(CategorieSanction::ExclusionDefinitive, j),
            None
        );
        // CD-44 : avertissement du 30 juin, effacé à la rentrée.
        assert_eq!(
            echeance_effacement(CategorieSanction::Avertissement, d(2027, 6, 30)),
            Some(d(2027, 9, 1))
        );
        assert_eq!(
            revocable_jusqu_au(None, j, Some(d(2029, 9, 1))),
            Ok(d(2027, 8, 31))
        );
        assert!(
            revocable_jusqu_au(Some(d(2027, 1, 1)), j, None).is_err(),
            "au moins l'année en cours"
        );
        assert!(revocable_jusqu_au(Some(d(2029, 9, 1)), j, Some(d(2029, 9, 1))).is_err());
        assert_eq!(
            recours_jusqu_au(CadreProcedure::Eple, j),
            Some(d(2027, 1, 30))
        );
        assert_eq!(recours_jusqu_au(CadreProcedure::PriveSousContrat, j), None);
        // Exclusion de 3 jours de classe à partir d'un vendredi : vendredi, lundi, mardi.
        assert_eq!(fin_exclusion(d(2026, 12, 4), 3, semaine), d(2026, 12, 8));
        assert_eq!(
            fin_exclusion(d(2026, 12, 5), 1, semaine),
            d(2026, 12, 7),
            "commence au jour de classe suivant"
        );
    }

    #[test]
    fn pieces_et_mentions() {
        let info = texte_information_prealable(
            "PROC-2026-0001",
            "Insulte envers un surveillant.",
            2,
            "ouvrables",
            true,
        );
        assert!(mentions_obligatoires(NaturePieceProcedure::InformationPrealable, &info).is_ok());
        assert!(info.contains("représentants légaux"));
        assert_eq!(
            mentions_obligatoires(NaturePieceProcedure::InformationPrealable, "Faits."),
            Err(Refus::MentionManquante)
        );
        let n = Notification {
            numero: "PROC-2026-0001",
            categorie: CategorieSanction::ExclusionEtablissement,
            service: None,
            duree_jours: Some(2),
            debut: Some(d(2026, 12, 7)),
            fin: Some(d(2026, 12, 8)),
            heures: None,
            sursis: Sursis::Aucun,
            sursis_jours: None,
            revocable_jusqu_au: None,
            alternative_proposee: false,
            motivation: "Insultes répétées envers un surveillant le 20 novembre.",
            decision_le: d(2026, 11, 30),
            efface_le: Some(d(2029, 9, 1)),
            cadre: CadreProcedure::Eple,
            conseil: false,
            apres_avis: None,
            protegee: false,
        };
        let t = texte_notification(&n);
        assert!(t.contains("07/12/2026") && t.contains("01/09/2029") && t.contains("deux mois"));
        assert!(mentions_obligatoires(NaturePieceProcedure::NotificationSanction, &t).is_ok());
        let p = texte_notification(&Notification {
            protegee: true,
            ..n
        });
        assert!(
            !p.contains("07/12/2026"),
            "R-DS40 : notification protégée sans dates d'exécution"
        );
        let c = texte_notification(&Notification {
            conseil: true,
            ..n.clone()
        });
        assert!(
            c.contains("conseil de discipline")
                && c.contains("huit jours")
                && !c.contains("deux mois")
        );
        assert_eq!(
            appel_conseil_jusqu_au(CadreProcedure::Eple, d(2026, 11, 30)),
            Some(d(2026, 12, 8))
        );
        assert!(
            texte_information_parent("P", CategorieSanction::Blame, d(2026, 11, 30))
                .contains("Blâme")
        );
        // Privé (D6) : décision du chef après l'avis, voies du règlement intérieur, obligation scolaire rappelée.
        let pr = texte_notification(&Notification {
            cadre: CadreProcedure::PriveSousContrat,
            categorie: CategorieSanction::ExclusionDefinitive,
            duree_jours: None,
            debut: None,
            fin: None,
            efface_le: None,
            apres_avis: Some(d(2026, 11, 27)),
            ..n.clone()
        });
        assert!(
            pr.contains("avis du conseil")
                && pr.contains("27/11/2026")
                && pr.contains("règlement intérieur")
        );
        assert!(pr.contains("obligation scolaire") && !pr.contains("recteur"));
        assert!(mentions_obligatoires(NaturePieceProcedure::NotificationSanction, &pr).is_ok());
        assert!(vos_droits(
            NaturePieceProcedure::ConvocationConseil,
            CadreProcedure::PriveSousContrat
        )
        .contains("avis"));
    }
}
