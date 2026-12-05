//! Logique d'écran des publications (pure, sans Leptos ni réseau).
//!
//! Règle d'interface : **aucune publication sans confirmation humaine de l'aperçu**. L'aperçu est calculé par le
//! serveur (droit et portée de l'auteur, liens des responsables) ; la confirmation renvoie son empreinte, que le
//! serveur recalcule. Le bouton de publication n'est proposé que pour un aperçu qui atteint quelqu'un.

use ent_types::publications::{
    ApercuPublicationDto, ConfirmationPublicationBody, CritereAudienceDto, NouvellePublicationBody,
};
use ent_web_ui::TonEtat;
use uuid::Uuid;

pub const TITRE_MAX: usize = 120;
pub const CHAPEAU_MAX: usize = 300;
pub const CORPS_MAX: usize = 8000;
pub const JUSTIFICATION_MAX: usize = 300;
pub const MOTIF_MAX: usize = 300;

/// Saisie du formulaire de publication.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaisiePublication {
    pub nature: String,
    pub titre: String,
    pub chapeau: String,
    pub corps: String,
    pub public_vise: String,
    pub importante: bool,
    pub justification: String,
    /// `etablissement` ou `classe`.
    pub cible: String,
    pub classe_id: String,
}

/// Natures ouvertes dans ce lot (les autres arrivent avec leurs lots).
pub fn natures_ouvertes() -> Vec<(String, String)> {
    [
        "annonce",
        "actualite",
        "lettre",
        "campagne",
        "avis_organisation",
    ]
    .iter()
    .map(|n| (n.to_string(), libelle_nature(n).to_string()))
    .collect()
}

pub fn publics_ouverts() -> Vec<(String, String)> {
    ["responsables", "eleves", "responsables_et_eleves"]
        .iter()
        .map(|n| (n.to_string(), libelle_public(n).to_string()))
        .collect()
}

pub fn composer(s: &SaisiePublication) -> Result<NouvellePublicationBody, String> {
    let titre = s.titre.trim();
    let chapeau = s.chapeau.trim();
    let corps = s.corps.trim();
    if titre.is_empty() || titre.chars().count() > TITRE_MAX {
        return Err(format!(
            "Le titre est obligatoire ({TITRE_MAX} caractères au plus)."
        ));
    }
    if chapeau.chars().count() > CHAPEAU_MAX {
        return Err(format!(
            "Le chapeau tient en {CHAPEAU_MAX} caractères au plus."
        ));
    }
    if corps.is_empty() || corps.chars().count() > CORPS_MAX {
        return Err(format!(
            "Le texte est obligatoire ({CORPS_MAX} caractères au plus)."
        ));
    }
    if titre.contains('<') || corps.contains("</") {
        return Err("Le texte ne peut pas contenir de balisage HTML.".into());
    }
    let justification = s.justification.trim();
    if s.importante
        && (justification.is_empty() || justification.chars().count() > JUSTIFICATION_MAX)
    {
        return Err(
            "Une publication importante se justifie en une phrase (300 caractères au plus).".into(),
        );
    }
    let critere = match s.cible.as_str() {
        "etablissement" => CritereAudienceDto {
            sens: "inclure".into(),
            type_: "etablissement".into(),
            cible_id: None,
        },
        "classe" => CritereAudienceDto {
            sens: "inclure".into(),
            type_: "classe".into(),
            cible_id: Some(
                Uuid::parse_str(s.classe_id.trim())
                    .map_err(|_| "Choisissez une classe.".to_string())?,
            ),
        },
        _ => return Err("Destinataires inconnus.".into()),
    };
    Ok(NouvellePublicationBody {
        nature: s.nature.clone(),
        rubrique: None,
        titre: titre.to_string(),
        chapeau: (!chapeau.is_empty()).then(|| chapeau.to_string()),
        corps: corps.to_string(),
        public_vise: s.public_vise.clone(),
        importance: if s.importante {
            "importante".into()
        } else {
            "normale".into()
        },
        justification_importance: s.importante.then(|| justification.to_string()),
        affiche_jusqu_au: None,
        criteres: vec![critere],
    })
}

pub fn libelle_nature(n: &str) -> &'static str {
    match n {
        "annonce" => "Annonce",
        "actualite" => "Actualité",
        "lettre" => "Lettre aux familles",
        "campagne" => "Campagne d'information",
        "avis_organisation" => "Avis d'organisation",
        "note_service" => "Note de service",
        "representants" => "Information des représentants",
        "partenaire" => "Information d'un partenaire",
        _ => "Publication",
    }
}

pub fn libelle_public(p: &str) -> &'static str {
    match p {
        "responsables" => "Responsables légaux",
        "eleves" => "Élèves",
        "responsables_et_eleves" => "Responsables et élèves",
        "personnels" => "Personnels",
        _ => "Public",
    }
}

pub fn libelle_statut(s: &str) -> &'static str {
    match s {
        "brouillon" => "Brouillon",
        "soumise" => "À valider",
        "validee" => "Validée",
        "renvoyee" => "Renvoyée",
        "programmee" => "Programmée",
        "publiee" => "Publiée",
        "expiree" => "Expirée",
        "retiree" => "Retirée",
        "archivee" => "Archivée",
        _ => "Inconnu",
    }
}

pub fn ton_statut(s: &str) -> TonEtat {
    match s {
        "publiee" => TonEtat::Ok,
        "brouillon" | "programmee" | "validee" => TonEtat::Info,
        "retiree" | "archivee" | "expiree" => TonEtat::Neutre,
        _ => TonEtat::Avertissement,
    }
}

/// Un aperçu se confirme s'il atteint au moins une personne.
pub fn peut_confirmer(a: &ApercuPublicationDto) -> bool {
    a.nb_destinataires > 0
}

pub fn obstacle(a: &ApercuPublicationDto) -> Option<String> {
    (!peut_confirmer(a))
        .then(|| "Personne ne recevrait cette publication : revoyez les destinataires.".to_string())
}

/// Les chiffres de l'aperçu, en phrases.
pub fn lignes_apercu(a: &ApercuPublicationDto) -> Vec<String> {
    let mut l = vec![
        format!("{} élève(s) concerné(s)", a.nb_eleves),
        format!("{} personne(s) informée(s)", a.nb_destinataires),
    ];
    if a.nb_eleves_sans_destinataire > 0 {
        l.push(format!(
            "{} élève(s) sans destinataire joignable (aucun responsable avec lien actif ou compte)",
            a.nb_eleves_sans_destinataire
        ));
    }
    l
}

pub fn message_confirmation(a: &ApercuPublicationDto) -> String {
    format!(
        "{} personne(s) vont être informées. Le texte reste dans l'ENT : e-mail et notification ne contiennent aucun contenu.",
        a.nb_destinataires
    )
}

pub fn corps_publication(a: &ApercuPublicationDto) -> ConfirmationPublicationBody {
    ConfirmationPublicationBody {
        empreinte: a.empreinte.clone(),
        nb_destinataires: a.nb_destinataires,
    }
}

/// Motif de retrait valide : non vide, 300 caractères au plus.
pub fn motif_valide(m: &str) -> Result<String, String> {
    let m = m.trim();
    if m.is_empty() || m.chars().count() > MOTIF_MAX {
        return Err("Le motif du retrait est obligatoire (300 caractères au plus).".into());
    }
    Ok(m.to_string())
}

/// Libellé du bouton principal du panneau d'aperçu : publier, ou demander la validation d'une autre personne.
pub fn libelle_action_apercu(a: &ApercuPublicationDto) -> &'static str {
    if a.validation_requise {
        "Demander la validation…"
    } else {
        "Publier…"
    }
}

pub fn message_validation(a: &ApercuPublicationDto) -> String {
    format!(
        "Une autre personne relira ce texte et ses {} destinataire(s) avant publication. Rien n'est diffusé d'ici là.",
        a.nb_destinataires
    )
}

/// Commentaire de renvoi valide : non vide, 300 caractères au plus.
pub fn commentaire_valide(c: &str) -> Result<String, String> {
    let c = c.trim();
    if c.is_empty() || c.chars().count() > MOTIF_MAX {
        return Err("Le commentaire du renvoi est obligatoire (300 caractères au plus).".into());
    }
    Ok(c.to_string())
}

/// Les publications se retirent tant qu'elles sont brouillon ou publiées ; les brouillons se publient après aperçu.
pub fn retirable(statut: &str) -> bool {
    matches!(
        statut,
        "brouillon" | "publiee" | "soumise" | "renvoyee" | "validee"
    )
}

/// Un brouillon ou une publication validée se revoit puis se publie (ou se soumet).
pub fn a_publier(statut: &str) -> bool {
    statut == "brouillon" || statut == "validee"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saisie() -> SaisiePublication {
        SaisiePublication {
            nature: "annonce".into(),
            titre: "Sortie".into(),
            chapeau: String::new(),
            corps: "Jeudi matin.".into(),
            public_vise: "responsables".into(),
            importante: false,
            justification: String::new(),
            cible: "etablissement".into(),
            classe_id: String::new(),
        }
    }

    #[test]
    fn saisie_valide_et_normalisee() {
        let b = composer(&saisie()).unwrap();
        assert_eq!(b.importance, "normale");
        assert!(b.chapeau.is_none() && b.justification_importance.is_none());
        assert_eq!(b.criteres.len(), 1);
    }

    #[test]
    fn refus_de_forme() {
        let mut s = saisie();
        s.titre = "  ".into();
        assert!(composer(&s).is_err());
        let mut s = saisie();
        s.titre = "é".repeat(121);
        assert!(composer(&s).is_err());
        let mut s = saisie();
        s.corps = "<script>x</script>".into();
        assert!(composer(&s).is_err());
        let mut s = saisie();
        s.importante = true;
        assert!(composer(&s).is_err(), "importante sans justification");
        s.justification = "Changement d'horaire".into();
        assert_eq!(composer(&s).unwrap().importance, "importante");
        let mut s = saisie();
        s.cible = "classe".into();
        assert!(composer(&s).is_err(), "classe non choisie");
        s.classe_id = Uuid::nil().to_string();
        assert!(composer(&s).is_ok());
    }

    #[test]
    fn apercu_vide_non_confirmable() {
        let a = ApercuPublicationDto {
            publication_id: Uuid::nil(),
            nb_eleves: 3,
            nb_destinataires: 0,
            nb_eleves_sans_destinataire: 3,
            empreinte: "e".into(),
            validation_requise: false,
            avertissements: vec![],
        };
        assert!(!peut_confirmer(&a) && obstacle(&a).is_some());
        assert_eq!(lignes_apercu(&a).len(), 3);
        let b = ApercuPublicationDto {
            nb_destinataires: 2,
            nb_eleves_sans_destinataire: 0,
            ..a
        };
        assert!(peut_confirmer(&b) && obstacle(&b).is_none());
        assert_eq!(corps_publication(&b).nb_destinataires, 2);
        assert_eq!(libelle_action_apercu(&b), "Publier…");
        let c = ApercuPublicationDto {
            validation_requise: true,
            ..b
        };
        assert_eq!(libelle_action_apercu(&c), "Demander la validation…");
        assert!(commentaire_valide(" ").is_err() && commentaire_valide("à reformuler").is_ok());
    }

    #[test]
    fn retrait_exige_un_motif() {
        assert!(motif_valide("  ").is_err());
        assert!(motif_valide(&"x".repeat(301)).is_err());
        assert_eq!(motif_valide(" erreur de date ").unwrap(), "erreur de date");
        assert!(retirable("publiee") && retirable("brouillon") && !retirable("retiree"));
    }
}
