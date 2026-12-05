//! Publications de l'établissement (socle 17, lot AN1a) : annonces, actualités, lettres, notes de service…
//!
//! Règles pures, sans base : natures, états, public visé, critères d'audience typés (jamais de JSON), bornes de
//! longueur **en caractères**, texte sans balisage, empreinte d'une version. La persistance, les droits et la
//! résolution de l'audience sont dans `ent-db` (`publications.rs`).
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Refus métier lisible (message affichable tel quel).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicationRefus(pub &'static str);

impl std::fmt::Display for PublicationRefus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

pub const TITRE_MAX: usize = 120;
pub const CHAPEAU_MAX: usize = 300;
pub const CORPS_MAX: usize = 8000;
pub const JUSTIFICATION_MAX: usize = 300;
pub const MOTIF_MAX: usize = 300;
pub const CRITERES_MAX: usize = 20;
/// Élèves choisis un à un (ANN-126).
pub const ELEVES_CHOISIS_MAX: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NaturePublication {
    Annonce,
    Actualite,
    Lettre,
    Campagne,
    AvisOrganisation,
    NoteService,
    Representants,
    Partenaire,
}

impl NaturePublication {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Annonce => "annonce",
            Self::Actualite => "actualite",
            Self::Lettre => "lettre",
            Self::Campagne => "campagne",
            Self::AvisOrganisation => "avis_organisation",
            Self::NoteService => "note_service",
            Self::Representants => "representants",
            Self::Partenaire => "partenaire",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "annonce" => Self::Annonce,
            "actualite" => Self::Actualite,
            "lettre" => Self::Lettre,
            "campagne" => Self::Campagne,
            "avis_organisation" => Self::AvisOrganisation,
            "note_service" => Self::NoteService,
            "representants" => Self::Representants,
            "partenaire" => Self::Partenaire,
            _ => return None,
        })
    }

    /// Trame par défaut de la nature (catalogue `ent_pub_trame`).
    pub fn trame_par_defaut(self) -> &'static str {
        match self {
            Self::Annonce => "annonce_simple",
            Self::Actualite => "actualite_standard",
            Self::Lettre => "lettre_standard",
            Self::Campagne => "campagne_standard",
            Self::AvisOrganisation => "avis_organisation",
            Self::NoteService => "note_service",
            Self::Representants => "representants",
            Self::Partenaire => "partenaire",
        }
    }

    /// Natures ouvertes dans ce lot : les autres (représentants, partenaires, notes de service) arrivent
    /// avec leurs lots (AN8, AN9) et leurs règles propres.
    pub fn ouverte_an1a(self) -> bool {
        matches!(
            self,
            Self::Annonce
                | Self::Actualite
                | Self::Lettre
                | Self::Campagne
                | Self::AvisOrganisation
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatutPublication {
    Brouillon,
    Soumise,
    Validee,
    Renvoyee,
    Programmee,
    Publiee,
    Expiree,
    Retiree,
    Archivee,
}

impl StatutPublication {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Brouillon => "brouillon",
            Self::Soumise => "soumise",
            Self::Validee => "validee",
            Self::Renvoyee => "renvoyee",
            Self::Programmee => "programmee",
            Self::Publiee => "publiee",
            Self::Expiree => "expiree",
            Self::Retiree => "retiree",
            Self::Archivee => "archivee",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "brouillon" => Self::Brouillon,
            "soumise" => Self::Soumise,
            "validee" => Self::Validee,
            "renvoyee" => Self::Renvoyee,
            "programmee" => Self::Programmee,
            "publiee" => Self::Publiee,
            "expiree" => Self::Expiree,
            "retiree" => Self::Retiree,
            "archivee" => Self::Archivee,
            _ => return None,
        })
    }

    /// Transitions permises dans ce lot (la validation, la programmation et l'expiration viennent en AN2).
    pub fn peut_passer_a(self, cible: Self) -> bool {
        matches!(
            (self, cible),
            (Self::Brouillon, Self::Publiee)
                | (Self::Publiee, Self::Retiree)
                | (Self::Brouillon, Self::Retiree)
                // Validation à quatre yeux (AN2a).
                | (Self::Brouillon, Self::Soumise)
                | (Self::Soumise, Self::Validee)
                | (Self::Soumise, Self::Renvoyee)
                | (Self::Soumise, Self::Retiree)
                | (Self::Renvoyee, Self::Brouillon)
                | (Self::Renvoyee, Self::Soumise)
                | (Self::Renvoyee, Self::Retiree)
                | (Self::Validee, Self::Publiee)
                | (Self::Validee, Self::Retiree)
                // Programmation, expiration (AN2b).
                | (Self::Brouillon, Self::Programmee)
                | (Self::Validee, Self::Programmee)
                | (Self::Programmee, Self::Publiee)
                | (Self::Programmee, Self::Brouillon)
                | (Self::Programmee, Self::Validee)
                | (Self::Programmee, Self::Retiree)
                | (Self::Publiee, Self::Expiree)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublicVise {
    Responsables,
    Eleves,
    ResponsablesEtEleves,
    Personnels,
}

impl PublicVise {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Responsables => "responsables",
            Self::Eleves => "eleves",
            Self::ResponsablesEtEleves => "responsables_et_eleves",
            Self::Personnels => "personnels",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "responsables" => Self::Responsables,
            "eleves" => Self::Eleves,
            "responsables_et_eleves" => Self::ResponsablesEtEleves,
            "personnels" => Self::Personnels,
            _ => return None,
        })
    }

    pub fn touche_responsables(self) -> bool {
        matches!(self, Self::Responsables | Self::ResponsablesEtEleves)
    }

    pub fn touche_eleves(self) -> bool {
        matches!(self, Self::Eleves | Self::ResponsablesEtEleves)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Importance {
    Normale,
    Importante,
}

impl Importance {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normale => "normale",
            Self::Importante => "importante",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "normale" => Some(Self::Normale),
            "importante" => Some(Self::Importante),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SensCritere {
    Inclure,
    Exclure,
}

impl SensCritere {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inclure => "inclure",
            Self::Exclure => "exclure",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "inclure" => Some(Self::Inclure),
            "exclure" => Some(Self::Exclure),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeCritere {
    Etablissement,
    Niveau,
    Classe,
    Groupe,
    /// Un élève choisi (liste de 200 au plus, AN1c).
    Eleve,
}

impl TypeCritere {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Etablissement => "etablissement",
            Self::Niveau => "niveau",
            Self::Classe => "classe",
            Self::Groupe => "groupe",
            Self::Eleve => "eleve",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "eleve" => Some(Self::Eleve),
            "etablissement" => Some(Self::Etablissement),
            "niveau" => Some(Self::Niveau),
            "classe" => Some(Self::Classe),
            "groupe" => Some(Self::Groupe),
            _ => None,
        }
    }
}

/// Un critère d'audience : inclure ou exclure l'établissement entier, un niveau, une classe ou un groupe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CritereAudience {
    pub sens: SensCritere,
    #[serde(rename = "type")]
    pub type_: TypeCritere,
    /// Identifiant du niveau, de la classe ou du groupe ; absent pour l'établissement entier.
    #[serde(default)]
    pub cible_id: Option<Uuid>,
}

/// Vérifie la forme des critères (sans base) : au moins une inclusion, pas de doublon, la cible attendue.
pub fn valider_criteres(criteres: &[CritereAudience]) -> Result<(), PublicationRefus> {
    if criteres.is_empty() || !criteres.iter().any(|c| c.sens == SensCritere::Inclure) {
        return Err(PublicationRefus(
            "au moins un critère d'inclusion est nécessaire",
        ));
    }
    let choisis = criteres
        .iter()
        .filter(|c| c.type_ == TypeCritere::Eleve)
        .count();
    if criteres.len() - choisis > CRITERES_MAX {
        return Err(PublicationRefus("trop de critères"));
    }
    if choisis > ELEVES_CHOISIS_MAX {
        return Err(PublicationRefus(
            "200 élèves choisis au plus : visez une classe ou un groupe",
        ));
    }
    for c in criteres {
        match (c.type_, c.cible_id) {
            (TypeCritere::Etablissement, None) => {}
            (TypeCritere::Etablissement, Some(_)) => {
                return Err(PublicationRefus("l'établissement entier n'a pas de cible"))
            }
            (_, None) => return Err(PublicationRefus("ce critère exige une cible")),
            (_, Some(id)) if id.is_nil() => return Err(PublicationRefus("cible invalide")),
            _ => {}
        }
    }
    for (i, a) in criteres.iter().enumerate() {
        if criteres[i + 1..].iter().any(|b| b == a) {
            return Err(PublicationRefus("critère en double"));
        }
    }
    Ok(())
}

/// Au-delà de ce nombre de personnes informées, une publication se valide à quatre yeux (S17-01).
pub const SEUIL_VALIDATION: usize = 200;

/// Validation exigée : tout l'établissement visé, ou plus de [`SEUIL_VALIDATION`] personnes (R-PB10).
pub fn validation_requise(criteres: &[CritereAudience], nb_destinataires: usize) -> bool {
    nb_destinataires > SEUIL_VALIDATION
        || criteres
            .iter()
            .any(|c| c.sens == SensCritere::Inclure && c.type_ == TypeCritere::Etablissement)
}

/// Épingles : au plus 2 par public, 30 jours au plus (§9.3).
pub const EPINGLES_MAX: i64 = 2;

/// Programmation : dans au moins 5 minutes, dans 90 jours au plus.
pub fn valider_programmation(
    quand: DateTime<Utc>,
    maintenant: DateTime<Utc>,
) -> Result<(), PublicationRefus> {
    if quand < maintenant + chrono::Duration::minutes(5) {
        return Err(PublicationRefus(
            "la programmation se place au moins 5 minutes plus tard",
        ));
    }
    if quand > maintenant + chrono::Duration::days(90) {
        return Err(PublicationRefus("la programmation ne dépasse pas 90 jours"));
    }
    Ok(())
}

/// Épingle : de aujourd'hui à 30 jours au plus.
pub fn valider_epingle(jusqu_au: NaiveDate, aujourdhui: NaiveDate) -> Result<(), PublicationRefus> {
    if jusqu_au < aujourdhui {
        return Err(PublicationRefus("la fin d'épingle est déjà passée"));
    }
    if jusqu_au > aujourdhui + chrono::Duration::days(30) {
        return Err(PublicationRefus(
            "une publication s'épingle 30 jours au plus",
        ));
    }
    Ok(())
}

/// À l'heure dite, l'audience peut avoir varié de 5 % au plus (et rester non vide) sans nouvelle confirmation.
pub fn variation_acceptable(confirme: usize, maintenant: usize) -> bool {
    maintenant > 0 && confirme > 0 && maintenant.abs_diff(confirme) * 20 <= confirme
}

/// Nature d'une correction après publication (§9.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeCorrection {
    /// Coquille, mise en forme : rien n'est renvoyé.
    Forme,
    /// Le sens change : le correctif est notifié aux lecteurs et notifiés.
    Fond,
}

impl TypeCorrection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Forme => "forme",
            Self::Fond => "fond",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "forme" => Some(Self::Forme),
            "fond" => Some(Self::Fond),
            _ => None,
        }
    }
}

/// Correction validée : nouveau contenu, empreinte, motif. Refuse une correction qui ne change rien.
pub fn plan_correction(
    titre: &str,
    chapeau: Option<&str>,
    corps: &str,
    motif: &str,
    empreinte_actuelle: &str,
) -> Result<(String, Option<String>, String, String, String), PublicationRefus> {
    let (titre, chapeau, corps) = plan_contenu(titre, chapeau, corps)?;
    let motif = assainir_texte(motif, false)?;
    if motif.is_empty() || motif.chars().count() > MOTIF_MAX {
        return Err(PublicationRefus(
            "motif de la correction : 1 à 300 caractères",
        ));
    }
    let empreinte = empreinte_version(&titre, chapeau.as_deref(), &corps);
    if empreinte == empreinte_actuelle {
        return Err(PublicationRefus("la correction ne change rien au texte"));
    }
    Ok((titre, chapeau, corps, empreinte, motif))
}

/// Période d'affichage : ni dans le passé, ni au-delà d'un an.
pub fn valider_affichage(
    jusqu_au: Option<NaiveDate>,
    aujourdhui: NaiveDate,
) -> Result<(), PublicationRefus> {
    match jusqu_au {
        None => Ok(()),
        Some(j) if j < aujourdhui => Err(PublicationRefus(
            "la date de fin d'affichage est déjà passée",
        )),
        Some(j) if j > aujourdhui + chrono::Duration::days(366) => {
            Err(PublicationRefus("l'affichage dure un an au plus"))
        }
        Some(_) => Ok(()),
    }
}

/// Avertissements de minimisation (ANN-135) : jamais bloquants, ils invitent l'auteur à relire. Cherche dans le texte
/// ce qui n'a pas sa place dans une information diffusée à beaucoup de familles. Les noms d'élèves se contrôlent
/// côté service (ils demandent la base).
pub fn lint_minimisation(titre: &str, chapeau: Option<&str>, corps: &str) -> Vec<&'static str> {
    let tout = format!("{titre}\n{}\n{corps}", chapeau.unwrap_or("")).to_lowercase();
    let mut out = Vec::new();
    let chiffres: String = tout.chars().filter(|c| c.is_ascii_digit()).collect();
    if tout.contains("iban")
        || tout.contains("fr76")
        || (chiffres.len() >= 23 && tout.contains("fr"))
    {
        out.push("un numéro de compte bancaire semble figurer dans le texte");
    }
    if tout.contains('€') || tout.contains(" euros") {
        out.push("un montant figure dans le texte : préférez la facture ou le message individuel");
    }
    let mut serie = 0;
    let mut tel = false;
    for c in tout.chars() {
        if c.is_ascii_digit() {
            serie += 1;
        } else if c != ' ' && c != '.' && c != '-' {
            serie = 0;
        }
        if serie >= 10 {
            tel = true;
        }
    }
    if tel {
        out.push("un numéro (téléphone, sécurité sociale ou autre) semble figurer dans le texte");
    }
    const SENSIBLES: [&str; 12] = [
        "handicap",
        "pai ",
        "médicament",
        "divorce",
        "garde alternée",
        "signalement",
        "exclusion",
        "conseil de discipline",
        "tdah",
        "dys",
        "protection de l'enfance",
        "décision de justice",
    ];
    if SENSIBLES.iter().any(|m| {
        let m = m.trim();
        tout.split(|c: char| !c.is_alphanumeric() && c != '\'')
            .any(|w| w == m)
            || (m.contains(' ') && tout.contains(m))
    }) {
        out.push("un terme sensible figure dans le texte : une information diffusée à beaucoup de familles n'est pas le bon canal");
    }
    out
}

/// Texte d'une publication : nettoyé (espaces, caractères de contrôle) et **sans balisage** (`<balise>`).
pub fn assainir_texte(brut: &str, multiligne: bool) -> Result<String, PublicationRefus> {
    let mut propre = String::with_capacity(brut.len());
    for c in brut.chars() {
        match c {
            '\n' | '\r' if multiligne => propre.push('\n'),
            '\t' => propre.push(' '),
            c if c.is_control() => {}
            c => propre.push(c),
        }
    }
    let propre = propre.trim().to_string();
    let mut chars = propre.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            if let Some(n) = chars.peek() {
                if n.is_ascii_alphabetic() || *n == '/' || *n == '!' || *n == '?' {
                    return Err(PublicationRefus(
                        "le texte ne peut pas contenir de balisage HTML",
                    ));
                }
            }
        }
    }
    Ok(propre)
}

/// Empreinte SHA-256 d'une version : titre, chapeau et corps encodés avec leur longueur (pas de collage ambigu).
pub fn empreinte_version(titre: &str, chapeau: Option<&str>, corps: &str) -> String {
    let mut h = Sha256::new();
    for part in [titre, chapeau.unwrap_or(""), corps] {
        h.update((part.len() as u64).to_be_bytes());
        h.update(part.as_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Empreinte de ce qui partira : version + critères + destinataires résolus (confirmation sans surprise).
pub fn empreinte_diffusion(
    empreinte_version: &str,
    criteres: &[CritereAudience],
    destinataires: &[(Uuid, Option<Uuid>)],
) -> String {
    let mut crit: Vec<String> = criteres
        .iter()
        .map(|c| {
            format!(
                "{}:{}:{}",
                c.sens.as_str(),
                c.type_.as_str(),
                c.cible_id.map(|i| i.to_string()).unwrap_or_default()
            )
        })
        .collect();
    crit.sort();
    let mut dest: Vec<String> = destinataires
        .iter()
        .map(|(u, e)| format!("{u}:{}", e.map(|i| i.to_string()).unwrap_or_default()))
        .collect();
    dest.sort();
    let mut h = Sha256::new();
    h.update(empreinte_version.as_bytes());
    h.update(b"|");
    h.update(crit.join(";").as_bytes());
    h.update(b"|");
    h.update(dest.join(";").as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Debug, Clone)]
pub struct CreerPublication {
    pub etablissement_id: Uuid,
    pub auteur_user_id: Uuid,
    pub nature: String,
    pub rubrique_code: Option<String>,
    pub titre: String,
    pub chapeau: Option<String>,
    pub corps: String,
    pub public_vise: String,
    pub importance: String,
    pub justification_importance: Option<String>,
    /// Dernier jour d'affichage dans le fil (ANN-140) ; `None` = jusqu'au retrait.
    pub affiche_jusqu_au: Option<NaiveDate>,
    pub criteres: Vec<CritereAudience>,
}

/// Brouillon planifié : valeurs validées, prêtes à écrire.
#[derive(Debug, Clone)]
pub struct PublicationPlanifiee {
    pub id: Uuid,
    pub nature: NaturePublication,
    pub rubrique_code: Option<String>,
    pub trame_code: &'static str,
    pub titre: String,
    pub chapeau: Option<String>,
    pub corps: String,
    pub empreinte: String,
    pub public_vise: PublicVise,
    pub importance: Importance,
    pub justification_importance: Option<String>,
    pub affiche_jusqu_au: Option<NaiveDate>,
    pub criteres: Vec<CritereAudience>,
    pub cree_le: DateTime<Utc>,
}

/// Contenu d'une version (titre, chapeau, corps) validé.
pub fn plan_contenu(
    titre: &str,
    chapeau: Option<&str>,
    corps: &str,
) -> Result<(String, Option<String>, String), PublicationRefus> {
    let titre = assainir_texte(titre, false)?;
    let corps = assainir_texte(corps, true)?;
    let chapeau = match chapeau {
        Some(c) => Some(assainir_texte(c, false)?).filter(|c| !c.is_empty()),
        None => None,
    };
    if titre.is_empty() || titre.chars().count() > TITRE_MAX {
        return Err(PublicationRefus("titre : 1 à 120 caractères"));
    }
    if corps.is_empty() || corps.chars().count() > CORPS_MAX {
        return Err(PublicationRefus("texte : 1 à 8 000 caractères"));
    }
    if chapeau
        .as_ref()
        .is_some_and(|c| c.chars().count() > CHAPEAU_MAX)
    {
        return Err(PublicationRefus("chapeau : 300 caractères au plus"));
    }
    Ok((titre, chapeau, corps))
}

pub fn plan_creer_publication(
    cmd: CreerPublication,
) -> Result<PublicationPlanifiee, PublicationRefus> {
    if cmd.etablissement_id.is_nil() || cmd.auteur_user_id.is_nil() {
        return Err(PublicationRefus("établissement ou auteur manquant"));
    }
    let nature =
        NaturePublication::parse(&cmd.nature).ok_or(PublicationRefus("nature inconnue"))?;
    if !nature.ouverte_an1a() {
        return Err(PublicationRefus(
            "cette nature de publication n'est pas encore ouverte",
        ));
    }
    let public_vise =
        PublicVise::parse(&cmd.public_vise).ok_or(PublicationRefus("public inconnu"))?;
    if public_vise == PublicVise::Personnels {
        return Err(PublicationRefus(
            "la publication aux personnels n'est pas encore ouverte",
        ));
    }
    let importance =
        Importance::parse(&cmd.importance).ok_or(PublicationRefus("importance inconnue"))?;
    let justification = match (importance, cmd.justification_importance) {
        (Importance::Normale, _) => None,
        (Importance::Importante, Some(j)) => {
            let j = assainir_texte(&j, false)?;
            if j.is_empty() || j.chars().count() > JUSTIFICATION_MAX {
                return Err(PublicationRefus(
                    "justification de l'importance : 1 à 300 caractères",
                ));
            }
            Some(j)
        }
        (Importance::Importante, None) => {
            return Err(PublicationRefus(
                "une publication importante se justifie en une phrase",
            ))
        }
    };
    valider_criteres(&cmd.criteres)?;
    valider_affichage(cmd.affiche_jusqu_au, crate::horloge::jour_paris())?;
    let (titre, chapeau, corps) = plan_contenu(&cmd.titre, cmd.chapeau.as_deref(), &cmd.corps)?;
    let empreinte = empreinte_version(&titre, chapeau.as_deref(), &corps);
    Ok(PublicationPlanifiee {
        id: Uuid::new_v4(),
        nature,
        rubrique_code: cmd
            .rubrique_code
            .map(|c| c.trim().to_ascii_lowercase())
            .filter(|c| !c.is_empty()),
        trame_code: nature.trame_par_defaut(),
        titre,
        chapeau,
        corps,
        empreinte,
        public_vise,
        importance,
        justification_importance: justification,
        affiche_jusqu_au: cmd.affiche_jusqu_au,
        criteres: cmd.criteres,
        cree_le: Utc::now(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd() -> CreerPublication {
        CreerPublication {
            etablissement_id: Uuid::from_u128(1),
            auteur_user_id: Uuid::from_u128(2),
            nature: "annonce".into(),
            rubrique_code: None,
            titre: "Sortie au musée".into(),
            chapeau: Some("Jeudi 12 mars".into()),
            corps: "Rendez-vous à 8 h devant le portail.".into(),
            public_vise: "responsables".into(),
            importance: "normale".into(),
            justification_importance: None,
            affiche_jusqu_au: None,
            criteres: vec![CritereAudience {
                sens: SensCritere::Inclure,
                type_: TypeCritere::Etablissement,
                cible_id: None,
            }],
        }
    }

    #[test]
    fn creation_valide_et_empreinte_stable() {
        let a = plan_creer_publication(cmd()).unwrap();
        let b = plan_creer_publication(cmd()).unwrap();
        assert_eq!(a.empreinte, b.empreinte);
        assert_eq!(a.empreinte.len(), 64);
        assert_eq!(a.trame_code, "annonce_simple");
    }

    #[test]
    fn longueurs_en_caracteres_et_sans_balisage() {
        let mut c = cmd();
        c.titre = "é".repeat(120);
        assert!(plan_creer_publication(c).is_ok());
        let mut c = cmd();
        c.titre = "é".repeat(121);
        assert!(plan_creer_publication(c).is_err());
        let mut c = cmd();
        c.corps = "Bonjour <script>alert(1)</script>".into();
        assert!(plan_creer_publication(c).is_err());
        let mut c = cmd();
        c.corps = "3 < 5 et 7 > 2".into();
        assert!(
            plan_creer_publication(c).is_ok(),
            "une comparaison n'est pas du balisage"
        );
    }

    #[test]
    fn importance_se_justifie_et_criteres_bien_formes() {
        let mut c = cmd();
        c.importance = "importante".into();
        assert!(plan_creer_publication(c.clone()).is_err());
        c.justification_importance = Some("Changement d'horaire demain".into());
        assert!(plan_creer_publication(c).is_ok());
        let seul_exclure = vec![CritereAudience {
            sens: SensCritere::Exclure,
            type_: TypeCritere::Etablissement,
            cible_id: None,
        }];
        assert!(valider_criteres(&seul_exclure).is_err());
        let sans_cible = vec![CritereAudience {
            sens: SensCritere::Inclure,
            type_: TypeCritere::Classe,
            cible_id: None,
        }];
        assert!(valider_criteres(&sans_cible).is_err());
        let doublon = vec![
            CritereAudience {
                sens: SensCritere::Inclure,
                type_: TypeCritere::Niveau,
                cible_id: Some(Uuid::from_u128(9)),
            },
            CritereAudience {
                sens: SensCritere::Inclure,
                type_: TypeCritere::Niveau,
                cible_id: Some(Uuid::from_u128(9)),
            },
        ];
        assert!(valider_criteres(&doublon).is_err());
    }

    #[test]
    fn natures_et_publics_non_ouverts_refuses() {
        for nature in ["note_service", "representants", "partenaire"] {
            let mut c = cmd();
            c.nature = nature.into();
            assert!(plan_creer_publication(c).is_err(), "{nature}");
        }
        let mut c = cmd();
        c.public_vise = "personnels".into();
        assert!(plan_creer_publication(c).is_err());
    }

    #[test]
    fn transitions_de_ce_lot() {
        use StatutPublication::*;
        assert!(Brouillon.peut_passer_a(Publiee));
        assert!(Publiee.peut_passer_a(Retiree));
        assert!(!Retiree.peut_passer_a(Publiee));
        assert!(!Publiee.peut_passer_a(Brouillon));
    }

    #[test]
    fn empreinte_diffusion_depend_des_destinataires() {
        let crit = valider_criteres(&cmd().criteres)
            .map(|_| cmd().criteres)
            .unwrap();
        let u = Uuid::from_u128(5);
        let a = empreinte_diffusion("x", &crit, &[(u, None)]);
        let b = empreinte_diffusion("x", &crit, &[(u, None), (Uuid::from_u128(6), None)]);
        assert_ne!(a, b);
        assert_eq!(a, empreinte_diffusion("x", &crit, &[(u, None)]));
    }

    #[test]
    fn affichage_borne_et_lint() {
        let j = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        assert!(valider_affichage(None, j).is_ok());
        assert!(valider_affichage(Some(j), j).is_ok());
        assert!(valider_affichage(Some(j - chrono::Duration::days(1)), j).is_err());
        assert!(valider_affichage(Some(j + chrono::Duration::days(400)), j).is_err());
        assert!(lint_minimisation("Sortie", None, "Prévoir une carte.").is_empty());
        assert!(!lint_minimisation("Coût", None, "Apporter 12 €").is_empty());
        assert!(!lint_minimisation("X", None, "Appeler le 06 12 34 56 78").is_empty());
        assert!(!lint_minimisation("X", None, "Un élève en situation de handicap").is_empty());
        assert!(!lint_minimisation("X", None, "IBAN FR76 3000").is_empty());
        // « pai » dans un mot courant ne déclenche rien.
        assert!(lint_minimisation("Le paiement", None, "Une paire de chaussures").is_empty());
    }

    #[test]
    fn eleves_choisis_bornes() {
        let mut c: Vec<CritereAudience> = (0..201u128)
            .map(|i| CritereAudience {
                sens: SensCritere::Inclure,
                type_: TypeCritere::Eleve,
                cible_id: Some(Uuid::from_u128(i + 1)),
            })
            .collect();
        assert!(valider_criteres(&c).is_err());
        c.truncate(200);
        assert!(valider_criteres(&c).is_ok());
    }

    #[test]
    fn validation_a_quatre_yeux_et_seuil() {
        use StatutPublication::*;
        assert!(
            Brouillon.peut_passer_a(Soumise)
                && Soumise.peut_passer_a(Validee)
                && Validee.peut_passer_a(Publiee)
        );
        assert!(Soumise.peut_passer_a(Renvoyee) && Renvoyee.peut_passer_a(Brouillon));
        assert!(
            !Soumise.peut_passer_a(Publiee),
            "pas de publication sans validation une fois soumise"
        );
        assert!(!Validee.peut_passer_a(Brouillon) && !Retiree.peut_passer_a(Soumise));
        let tout = vec![CritereAudience {
            sens: SensCritere::Inclure,
            type_: TypeCritere::Etablissement,
            cible_id: None,
        }];
        let classe = vec![CritereAudience {
            sens: SensCritere::Inclure,
            type_: TypeCritere::Classe,
            cible_id: Some(Uuid::from_u128(1)),
        }];
        assert!(validation_requise(&tout, 3));
        assert!(!validation_requise(&classe, 200));
        assert!(validation_requise(&classe, 201));
    }

    #[test]
    fn programmation_epingle_et_variation() {
        let t = Utc::now();
        assert!(valider_programmation(t + chrono::Duration::minutes(2), t).is_err());
        assert!(valider_programmation(t + chrono::Duration::hours(2), t).is_ok());
        assert!(valider_programmation(t + chrono::Duration::days(91), t).is_err());
        let j = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        assert!(valider_epingle(j + chrono::Duration::days(30), j).is_ok());
        assert!(valider_epingle(j + chrono::Duration::days(31), j).is_err());
        assert!(valider_epingle(j - chrono::Duration::days(1), j).is_err());
        assert!(variation_acceptable(100, 105) && variation_acceptable(100, 95));
        assert!(
            !variation_acceptable(100, 106)
                && !variation_acceptable(100, 0)
                && !variation_acceptable(0, 5)
        );
        use StatutPublication::*;
        assert!(
            Validee.peut_passer_a(Programmee)
                && Programmee.peut_passer_a(Publiee)
                && Publiee.peut_passer_a(Expiree)
        );
        assert!(!Soumise.peut_passer_a(Programmee) && !Expiree.peut_passer_a(Retiree));
    }

    #[test]
    fn correction_exige_un_changement_et_un_motif() {
        let e0 = empreinte_version("Titre", None, "Texte");
        assert!(
            plan_correction("Titre", None, "Texte", "coquille", &e0).is_err(),
            "rien ne change"
        );
        assert!(
            plan_correction("Titre", None, "Texte corrigé", " ", &e0).is_err(),
            "motif obligatoire"
        );
        let (t, _, c, e, m) =
            plan_correction(" Titre ", None, "Texte corrigé", "date erronée", &e0).unwrap();
        assert_eq!(
            (t.as_str(), c.as_str(), m.as_str()),
            ("Titre", "Texte corrigé", "date erronée")
        );
        assert_ne!(e, e0);
        assert_eq!(TypeCorrection::parse("fond"), Some(TypeCorrection::Fond));
        assert!(TypeCorrection::parse("autre").is_none());
    }
}
