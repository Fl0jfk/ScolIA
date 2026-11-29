//! Vocabulaire fixé du socle 13 (`13_DISCIPLINE.md` §7.1, §25) : listes fermées, codées en base par des `CHECK`.
//! Chaque valeur a un code stable (celui de la base et de l'API) et un libellé neutre pour les écrans.

use serde::{Deserialize, Serialize};

/// Déclare une énumération à codes : `code()`, `parse()`, `TOUS`, sérialisation par le code.
macro_rules! liste_fermee {
    ($(#[$m:meta])* $nom:ident { $($(#[$vm:meta])* $var:ident => $code:literal, $lib:literal;)+ }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $nom { $($(#[$vm])* $var,)+ }

        impl $nom {
            pub const TOUS: &'static [$nom] = &[$($nom::$var,)+];
            pub fn code(self) -> &'static str { match self { $($nom::$var => $code,)+ } }
            pub fn libelle(self) -> &'static str { match self { $($nom::$var => $lib,)+ } }
            pub fn parse(s: &str) -> Option<Self> { match s { $($code => Some($nom::$var),)+ _ => None } }
        }
    };
}

liste_fermee! {
    /// Rôle d'une personne dans un incident (§7.1). Un rôle se **clôt**, il ne s'efface pas (DIS-124).
    RoleImplique {
        AuteurPresume => "auteur_presume", "Auteur présumé";
        Victime => "victime", "Victime";
        Temoin => "temoin", "Témoin";
        Signalant => "signalant", "Signalant";
        /// Rôle non qualifié (« impliqué »).
        Implique => "implique", "Impliqué";
    }
}

impl RoleImplique {
    /// Un élève qui a ce rôle a **sa** suite à décider (R-DS1). Le témoin et le signalant n'en ont pas par défaut.
    pub fn attend_une_suite(self) -> bool {
        matches!(self, Self::AuteurPresume | Self::Victime | Self::Implique)
    }

    /// Le fait entre dans la chronologie de l'élève et dans la vue de sa famille. Jamais pour un témoin ni un
    /// signalant : sa famille n'apprend pas par l'ENT qu'il a témoigné (protection du témoin, §12.4).
    pub fn visible_dans_le_dossier(self) -> bool {
        self.attend_une_suite()
    }
}

liste_fermee! {
    /// Lieu du fait (§25 `ent_dis_incident.lieu_type`).
    LieuType {
        Salle => "salle", "Salle de cours";
        Cour => "cour", "Cour";
        Couloir => "couloir", "Couloir";
        Cantine => "cantine", "Restauration";
        Internat => "internat", "Internat";
        Sortie => "sortie", "Sortie ou voyage";
        Transport => "transport", "Transport";
        Abords => "abords", "Abords de l'établissement";
        EnLigne => "en_ligne", "En ligne";
        Stage => "stage", "Stage";
        Autre => "autre", "Autre lieu";
    }
}

liste_fermee! {
    /// Précision de l'heure du fait (un fait rapporté le lendemain n'a souvent qu'une demi-journée).
    Precision {
        Minute => "minute", "à la minute";
        Heure => "heure", "à l'heure près";
        DemiJournee => "demi_journee", "dans la demi-journée";
        Jour => "jour", "dans la journée";
    }
}

liste_fermee! {
    /// Gravité déclarée. `immediate` prévient la direction (DIS-135).
    Gravite {
        Ordinaire => "ordinaire", "Ordinaire";
        Importante => "importante", "Importante";
        Immediate => "immediate", "Immédiate (direction prévenue)";
    }
}

liste_fermee! {
    /// État d'un incident (§25). `fusionne` : déclaré en double, rattaché à un autre (DIS-133).
    EtatIncident {
        Declare => "declare", "Déclaré";
        PrisEnCharge => "pris_en_charge", "Pris en charge";
        Clos => "clos", "Clos";
        ClasseSansSuite => "classe_sans_suite", "Classé sans suite";
        Fusionne => "fusionne", "Rattaché à un autre incident";
    }
}

impl EtatIncident {
    /// L'incident est encore dans la file de traitement de la vie scolaire.
    pub fn ouvert(self) -> bool {
        matches!(self, Self::Declare | Self::PrisEnCharge)
    }
}

liste_fermee! {
    /// Suite décidée pour **un** élève impliqué (DIS-129, R-DS1).
    NatureSuite {
        Aucune => "aucune", "Aucune suite";
        Observation => "observation", "Observation";
        Entretien => "entretien", "Entretien";
        Mesure => "mesure", "Mesure éducative";
        Punition => "punition", "Punition";
        Commission => "commission", "Commission éducative";
        DemandeProcedure => "demande_procedure", "Demande de procédure à la direction";
        Procedure => "procedure", "Procédure disciplinaire";
        Protection => "protection", "Mesure de protection";
        Transmission => "transmission", "Transmission";
    }
}

impl NatureSuite {
    /// Une suite disciplinaire ne vise que l'auteur présumé (ou l'impliqué) ; une victime reçoit protection ou
    /// accompagnement, jamais une punition (§8.2).
    pub fn admise_pour(self, role: RoleImplique) -> bool {
        match role {
            RoleImplique::AuteurPresume | RoleImplique::Implique => {
                !matches!(self, Self::Protection)
            }
            RoleImplique::Victime => matches!(
                self,
                Self::Aucune
                    | Self::Entretien
                    | Self::Mesure
                    | Self::Protection
                    | Self::Transmission
            ),
            RoleImplique::Temoin | RoleImplique::Signalant => {
                matches!(self, Self::Aucune | Self::Entretien | Self::Protection)
            }
        }
    }

    /// Engagement ou demande de procédure : décision de la direction seule.
    pub fn reservee_direction(self) -> bool {
        matches!(self, Self::Procedure)
    }

    /// Le mot rendu au **déclarant** (R-DS21) : l'état du traitement en un mot, jamais le détail d'une procédure.
    pub fn mot_declarant(self) -> &'static str {
        match self {
            Self::Aucune => "sans suite",
            Self::Observation | Self::Entretien => "entretien ou observation",
            Self::Mesure | Self::Commission | Self::Protection => "mesure éducative",
            Self::Punition => "punition",
            Self::DemandeProcedure | Self::Procedure => "suite donnée par la direction",
            Self::Transmission => "transmis",
        }
    }

    /// Le mot rendu à la **famille** de l'élève concerné (sa propre suite seulement).
    pub fn mot_famille(self) -> &'static str {
        match self {
            Self::Aucune => "Sans suite",
            Self::Observation => "Observation",
            Self::Entretien => "Entretien avec la vie scolaire",
            Self::Mesure | Self::Commission => "Mesure éducative",
            Self::Punition => "Punition",
            // La famille est informée de la procédure par l'information préalable, pas par l'incident.
            Self::DemandeProcedure | Self::Procedure => "Suite donnée par la direction",
            Self::Protection => "Mesure de protection",
            Self::Transmission => "Suivi par l'établissement",
        }
    }
}

liste_fermee! {
    /// Catégories ScolIA des faits (§25 `ent_dis_categorie_fait.code_scolia`). Codes fixes ; l'établissement règle
    /// les libellés, l'ordre et l'activation (DIS-101). Les drapeaux légaux sont **déduits** du code (R-DS11).
    CodeFait {
        Comportement => "comportement", "Comportement";
        ViolenceVerbalePersonnel => "violence_verbale_personnel", "Violence verbale envers un personnel";
        ViolenceVerbaleEleve => "violence_verbale_eleve", "Violence verbale envers un élève";
        ViolencePhysiquePersonnel => "violence_physique_personnel", "Violence physique envers un personnel";
        ViolencePhysiqueEleve => "violence_physique_eleve", "Violence physique envers un élève";
        ActeGrave => "acte_grave", "Acte grave";
        PrincipesRepublique => "principes_republique", "Atteinte aux principes de la République";
        Harcelement => "harcelement", "Harcèlement ou cyberharcèlement";
        Arme => "arme", "Port ou introduction d'une arme";
        AtteinteBiens => "atteinte_biens", "Atteinte aux biens";
        Vol => "vol", "Vol";
        Telephone => "telephone", "Usage du téléphone";
        Fraude => "fraude", "Fraude";
        Substances => "substances", "Substances";
        Intrusion => "intrusion", "Intrusion";
        Autre => "autre", "Autre";
    }
}

impl CodeFait {
    /// Engagement de la procédure **obligatoire** (R421-10 : violence verbale ou physique envers un personnel,
    /// acte grave, harcèlement ; §5, RG-11). La direction reçoit une tâche bloquante (lot D3) ; D1 la signale.
    pub fn engagement_obligatoire(self) -> bool {
        matches!(
            self,
            Self::ViolenceVerbalePersonnel
                | Self::ViolencePhysiquePersonnel
                | Self::ActeGrave
                | Self::Harcelement
                | Self::Arme
        )
    }

    /// Saisine du conseil de discipline obligatoire (violence physique envers un personnel, arme ; RG-12).
    pub fn saisine_conseil_obligatoire(self) -> bool {
        matches!(self, Self::ViolencePhysiquePersonnel | Self::Arme)
    }

    /// Gravité minimale imposée : une arme, une intrusion, une violence physique prévient la direction (DIS-135).
    pub fn impose_gravite_immediate(self) -> bool {
        matches!(
            self,
            Self::Arme
                | Self::Intrusion
                | Self::ViolencePhysiquePersonnel
                | Self::ViolencePhysiqueEleve
        )
    }
}

liste_fermee! {
    /// Nature d'une pièce jointe à un incident (document du socle 7, domaine disciplinaire).
    NaturePiece {
        Rapport => "rapport", "Rapport";
        Temoignage => "temoignage", "Témoignage";
        Capture => "capture", "Capture d'écran";
        Photo => "photo", "Photo";
        Autre => "autre", "Autre pièce";
    }
}

impl NaturePiece {
    /// Une capture d'écran est gelée dès son dépôt (preuve, DIS-125).
    pub fn gelee_au_depot(self) -> bool {
        matches!(self, Self::Capture)
    }
}

liste_fermee! {
    /// Profil de procédure de l'établissement (§7.1, DIS-100).
    CadreProcedure {
        Eple => "eple", "Établissement public (code de l'éducation)";
        PriveSousContrat => "prive_sous_contrat", "Privé sous contrat (règlement intérieur)";
        PriveHorsContrat => "prive_hors_contrat", "Privé hors contrat";
        PremierDegre => "premier_degre", "Premier degré";
    }
}

liste_fermee! {
    /// Origine d'une commande au journal du socle (R-DS30).
    Origine {
        Ecran => "ecran", "Écran";
        Mobile => "mobile", "Application mobile";
        Ia => "ia", "Brouillon de l'IA relu";
        Systeme => "systeme", "Système";
    }
}

liste_fermee! {
    /// Sens d'une observation (DIS-120).
    SensObservation {
        Positive => "positive", "Positive";
        Negative => "negative", "Négative";
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_aller_retour() {
        for r in RoleImplique::TOUS {
            assert_eq!(RoleImplique::parse(r.code()), Some(*r));
        }
        for c in CodeFait::TOUS {
            assert_eq!(CodeFait::parse(c.code()), Some(*c));
        }
        assert_eq!(CodeFait::TOUS.len(), 16);
        assert_eq!(NatureSuite::parse("inconnue"), None);
    }

    #[test]
    fn suites_admises_selon_le_role() {
        assert!(NatureSuite::Punition.admise_pour(RoleImplique::AuteurPresume));
        assert!(
            !NatureSuite::Punition.admise_pour(RoleImplique::Victime),
            "une victime n'est jamais punie"
        );
        assert!(!NatureSuite::Procedure.admise_pour(RoleImplique::Temoin));
        assert!(NatureSuite::Protection.admise_pour(RoleImplique::Victime));
        assert!(!NatureSuite::Protection.admise_pour(RoleImplique::AuteurPresume));
    }

    #[test]
    fn drapeaux_legaux_deduits_du_code() {
        assert!(
            CodeFait::Arme.engagement_obligatoire() && CodeFait::Arme.saisine_conseil_obligatoire()
        );
        assert!(CodeFait::Harcelement.engagement_obligatoire());
        assert!(!CodeFait::Telephone.engagement_obligatoire());
        assert!(CodeFait::Intrusion.impose_gravite_immediate());
    }

    #[test]
    fn le_mot_du_declarant_ne_dit_rien_de_la_procedure() {
        for n in NatureSuite::TOUS {
            let m = n.mot_declarant();
            assert!(
                !m.contains("exclusion") && !m.contains("blâme") && !m.contains("conseil"),
                "{m}"
            );
        }
        assert_eq!(
            NatureSuite::Procedure.mot_declarant(),
            NatureSuite::DemandeProcedure.mot_declarant()
        );
    }

    #[test]
    fn temoin_et_signalant_hors_du_dossier() {
        assert!(!RoleImplique::Temoin.visible_dans_le_dossier());
        assert!(!RoleImplique::Signalant.visible_dans_le_dossier());
        assert!(RoleImplique::Victime.visible_dans_le_dossier());
    }
}
