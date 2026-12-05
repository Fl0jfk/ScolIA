//! Logique d'écran pure des inaptitudes à l'EPS (socle 34, S4 ; sans Leptos ni réseau). Les contrôles sont alignés
//! sur `ent-db::sante_s3::inaptitudes` ; le serveur reste l'autorité (non-rétroactivité, chevauchement, fin d'année).

use chrono::{Duration, NaiveDate};
use ent_types::sante::{
    EnregistrerInaptitudeBody, InaptitudeDto, INCAPACITES_INAPTITUDE, NATURES_INAPTITUDE,
};
use uuid::Uuid;

pub fn libelle_nature(c: &str) -> &'static str {
    match c {
        "totale" => "Inaptitude totale",
        "partielle" => "Inaptitude partielle",
        _ => "Nature inconnue",
    }
}

pub fn natures() -> Vec<(String, String)> {
    NATURES_INAPTITUDE
        .iter()
        .map(|c| (c.to_string(), libelle_nature(c).to_string()))
        .collect()
}

pub fn libelle_incapacite(c: &str) -> &'static str {
    match c {
        "course" => "Course",
        "saut" => "Saut",
        "lancer" => "Lancer",
        "port_de_charge" => "Port de charge",
        "effort_prolonge" => "Effort prolongé",
        "effort_intense" => "Effort intense",
        "contact" => "Contact",
        "natation" => "Natation",
        "sport_collectif" => "Sport collectif",
        "gymnastique" => "Gymnastique",
        "station_debout_prolongee" => "Station debout prolongée",
        "exposition_chaleur_froid" => "Exposition à la chaleur ou au froid",
        _ => "Incapacité inconnue",
    }
}

pub fn incapacites() -> Vec<(String, String)> {
    INCAPACITES_INAPTITUDE
        .iter()
        .map(|c| (c.to_string(), libelle_incapacite(c).to_string()))
        .collect()
}

pub fn libelle_etat(c: &str) -> &'static str {
    match c {
        "a_venir" => "À venir",
        "en_cours" => "En cours",
        "terminee" => "Terminée",
        "levee" => "Levée",
        _ => "État inconnu",
    }
}

/// Une inaptitude à venir ou en cours peut être levée ; le serveur refuse le reste.
pub fn levable(i: &InaptitudeDto) -> bool {
    matches!(i.etat.as_str(), "a_venir" | "en_cours")
}

pub fn nom_eleve(i: &InaptitudeDto) -> String {
    format!(
        "{} {}",
        i.prenom.as_deref().unwrap_or("").trim(),
        i.nom.as_deref().unwrap_or("").trim()
    )
    .trim()
    .to_string()
}

/// Filtre local par état (`""` = tous) puis par nom (sans casse, deux sens) ; ordre du serveur conservé.
pub fn filtrer<'a>(l: &'a [InaptitudeDto], etat: &str, recherche: &str) -> Vec<&'a InaptitudeDto> {
    let q = recherche.trim().to_lowercase();
    l.iter()
        .filter(|i| etat.is_empty() || i.etat == etat)
        .filter(|i| {
            q.is_empty()
                || nom_eleve(i).to_lowercase().contains(&q)
                || format!(
                    "{} {}",
                    i.nom.as_deref().unwrap_or(""),
                    i.prenom.as_deref().unwrap_or("")
                )
                .to_lowercase()
                .contains(&q)
        })
        .collect()
}

/// Phrase lue par un lecteur d'écran, sans motif : nature, période, état.
pub fn phrase(i: &InaptitudeDto) -> String {
    format!(
        "{} : {}, du {} au {}, {}",
        nom_eleve(i),
        libelle_nature(&i.nature).to_lowercase(),
        i.du.format("%d/%m/%Y"),
        i.au.format("%d/%m/%Y"),
        libelle_etat(&i.etat).to_lowercase()
    )
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ErreursSaisie {
    pub eleve: Option<String>,
    pub nature: Option<String>,
    pub incapacites: Option<String>,
    pub du: Option<String>,
    pub au: Option<String>,
    pub remise: Option<String>,
}

impl ErreursSaisie {
    pub fn vide(&self) -> bool {
        *self == Self::default()
    }
}

fn date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

/// Contrôle de la saisie d'un certificat, aligné sur le serveur : nature fermée ; une partielle nomme au moins une
/// incapacité, une totale n'en nomme aucune ; fin non avant début ; remise (facultative) d'aujourd'hui ou de sept
/// jours au plus, jamais future. Les incapacités sont envoyées dans l'ordre de la liste fermée.
pub fn composer(
    eleve: Option<Uuid>,
    nature: &str,
    choisies: &[String],
    du: &str,
    au: &str,
    remise: &str,
    aujourdhui: NaiveDate,
) -> Result<EnregistrerInaptitudeBody, Box<ErreursSaisie>> {
    let mut e = ErreursSaisie::default();
    if eleve.is_none() {
        e.eleve = Some("Choisissez un élève.".into());
    }
    if !NATURES_INAPTITUDE.contains(&nature) {
        e.nature = Some("Choisissez la nature de l'inaptitude.".into());
    }
    let ordre: Vec<String> = INCAPACITES_INAPTITUDE
        .iter()
        .filter(|c| choisies.iter().any(|x| x == *c))
        .map(|c| c.to_string())
        .collect();
    if nature == "partielle" && ordre.is_empty() {
        e.incapacites = Some("Une inaptitude partielle nomme au moins une incapacité.".into());
    }
    if nature == "totale" && !ordre.is_empty() {
        e.incapacites = Some("Une inaptitude totale ne nomme aucune incapacité.".into());
    }
    let d = date(du);
    let a = date(au);
    if d.is_none() {
        e.du = Some("Écrivez la date ainsi : 2026-12-05.".into());
    }
    if a.is_none() {
        e.au = Some("Écrivez la date ainsi : 2027-01-15.".into());
    }
    if let (Some(d), Some(a)) = (d, a) {
        if a < d {
            e.au = Some("La fin ne précède pas le début.".into());
        }
    }
    let r = if remise.trim().is_empty() {
        None
    } else {
        match date(remise) {
            Some(r) if r <= aujourdhui && r >= aujourdhui - Duration::days(7) => Some(r),
            Some(_) => {
                e.remise = Some("La remise date d'aujourd'hui, ou de sept jours au plus.".into());
                None
            }
            None => {
                e.remise = Some("Écrivez la date ainsi : 2026-12-05.".into());
                None
            }
        }
    };
    if !e.vide() {
        return Err(Box::new(e));
    }
    Ok(EnregistrerInaptitudeBody {
        eleve_id: eleve.unwrap_or_default(),
        nature: nature.into(),
        incapacites: ordre,
        du: d.unwrap_or_default(),
        au: a.unwrap_or_default(),
        remise_le: r,
        remplace_id: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jour() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 5).unwrap()
    }

    fn inapt(nom: &str, prenom: &str, etat: &str) -> InaptitudeDto {
        InaptitudeDto {
            id: Uuid::from_u128(1),
            eleve_id: Uuid::from_u128(2),
            nom: Some(nom.into()),
            prenom: Some(prenom.into()),
            classe: None,
            nature: "partielle".into(),
            incapacites: None,
            du: jour(),
            au: jour() + Duration::days(10),
            etat: etat.into(),
            remise_le: None,
            origine: None,
            a_regulariser: None,
            avis_demande: None,
            avis_donne: None,
        }
    }

    #[test]
    fn listes_fermees_sans_libelle_inconnu() {
        assert!(natures().iter().all(|(_, l)| l != "Nature inconnue"));
        assert_eq!(incapacites().len(), 12);
        assert!(incapacites()
            .iter()
            .all(|(_, l)| l != "Incapacité inconnue"));
    }

    #[test]
    fn partielle_et_totale_comme_le_serveur() {
        let e = Some(Uuid::from_u128(1));
        let ok = composer(
            e,
            "partielle",
            &["saut".into(), "course".into()],
            "2026-12-05",
            "2027-01-15",
            "",
            jour(),
        )
        .unwrap();
        assert_eq!(
            ok.incapacites,
            vec!["course".to_string(), "saut".to_string()]
        );
        assert!(composer(e, "partielle", &[], "2026-12-05", "2027-01-15", "", jour()).is_err());
        assert!(composer(
            e,
            "totale",
            &["saut".into()],
            "2026-12-05",
            "2027-01-15",
            "",
            jour()
        )
        .is_err());
        let t = composer(e, "totale", &[], "2026-12-05", "2027-01-15", "", jour()).unwrap();
        assert!(t.incapacites.is_empty() && t.remise_le.is_none());
        assert!(
            composer(None, "totale", &[], "2026-12-05", "2027-01-15", "", jour())
                .unwrap_err()
                .eleve
                .is_some()
        );
        assert!(
            composer(e, "autre", &[], "2026-12-05", "2027-01-15", "", jour())
                .unwrap_err()
                .nature
                .is_some()
        );
    }

    #[test]
    fn dates_et_remise() {
        let e = Some(Uuid::from_u128(1));
        assert!(
            composer(e, "totale", &[], "2026-12-05", "2026-12-04", "", jour())
                .unwrap_err()
                .au
                .is_some()
        );
        assert!(
            composer(e, "totale", &[], "05/12/2026", "2027-01-15", "", jour())
                .unwrap_err()
                .du
                .is_some()
        );
        let r = |s: &str| composer(e, "totale", &[], "2026-12-05", "2027-01-15", s, jour());
        assert!(r("2026-12-05").is_ok());
        assert!(r("2026-11-28").is_ok());
        assert!(r("2026-11-27").unwrap_err().remise.is_some());
        assert!(r("2026-12-06").unwrap_err().remise.is_some());
        assert!(r("hier").unwrap_err().remise.is_some());
    }

    #[test]
    fn filtres_phrase_et_levee() {
        let l = vec![
            inapt("Martin", "Léa", "en_cours"),
            inapt("Durand", "Paul", "levee"),
        ];
        assert_eq!(filtrer(&l, "levee", "").len(), 1);
        assert_eq!(filtrer(&l, "", "martin léa").len(), 1);
        assert_eq!(filtrer(&l, "", "léa martin").len(), 1);
        assert!(levable(&l[0]) && !levable(&l[1]));
        assert_eq!(
            phrase(&l[0]),
            "Léa Martin : inaptitude partielle, du 05/12/2026 au 15/12/2026, en cours"
        );
    }
}
