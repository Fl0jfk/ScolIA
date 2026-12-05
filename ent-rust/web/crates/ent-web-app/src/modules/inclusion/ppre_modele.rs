//! Logique pure du PPRE (socle 35, W6) : validation d'un objectif, libellés, décompte des objectifs actifs.
//! Testée en natif ; le serveur reste l'autorité (échéance, plafonds, mots de diagnostic).

use chrono::{Duration, NaiveDate};
use ent_types::inclusion::{
    NouvelObjectifPpreDto, PpreDto, BILANS_OBJECTIF, COMPETENCE_OBJECTIF_MAX, OBJECTIFS_ACTIFS_MAX,
    TEXTE_OBJECTIF_MAX,
};

/// Erreurs par champ d'un objectif refusé avant l'envoi.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ErreursObjectif {
    pub texte: Option<String>,
    pub action: Option<String>,
    pub competence: Option<String>,
    pub echeance: Option<String>,
}

impl ErreursObjectif {
    fn vide(&self) -> bool {
        *self == Self::default()
    }
}

fn facultatif(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// Objectif saisi : texte 1 à 300, action et compétence facultatives (300 et 40), échéance entre aujourd'hui et un an.
pub fn verifier_objectif(
    competence: &str,
    texte: &str,
    action: &str,
    echeance: &str,
    aujourdhui: NaiveDate,
) -> Result<NouvelObjectifPpreDto, ErreursObjectif> {
    let mut e = ErreursObjectif::default();
    let texte = texte.trim();
    let n = texte.chars().count();
    if n == 0 || n > TEXTE_OBJECTIF_MAX {
        e.texte = Some(format!(
            "Décrivez l'objectif en {TEXTE_OBJECTIF_MAX} caractères au plus ({n} saisis)."
        ));
    }
    let action = facultatif(action);
    if action
        .as_deref()
        .is_some_and(|a| a.chars().count() > TEXTE_OBJECTIF_MAX)
    {
        e.action = Some(format!(
            "L'action tient en {TEXTE_OBJECTIF_MAX} caractères au plus."
        ));
    }
    let competence = facultatif(competence);
    if competence
        .as_deref()
        .is_some_and(|c| c.chars().count() > COMPETENCE_OBJECTIF_MAX)
    {
        e.competence = Some(format!(
            "La compétence tient en {COMPETENCE_OBJECTIF_MAX} caractères au plus."
        ));
    }
    let jour = match NaiveDate::parse_from_str(echeance.trim(), "%Y-%m-%d") {
        Ok(j) if j < aujourdhui => {
            e.echeance = Some("L'échéance ne peut pas être passée.".to_string());
            None
        }
        Ok(j) if j > aujourdhui + Duration::days(366) => {
            e.echeance = Some("L'échéance se place dans l'année qui vient.".to_string());
            None
        }
        Ok(j) => Some(j),
        Err(_) => {
            e.echeance = Some("Écrivez la date ainsi : 2027-03-31.".to_string());
            None
        }
    };
    match (e.vide(), jour) {
        (true, Some(echeance)) => Ok(NouvelObjectifPpreDto {
            competence,
            texte: texte.to_string(),
            action,
            echeance,
        }),
        _ => Err(e),
    }
}

pub fn libelle_bilan(code: &str) -> &'static str {
    match code {
        "atteint" => "Atteint",
        "en_progres" => "En progrès",
        "non_atteint" => "Non atteint",
        _ => "Bilan inconnu",
    }
}

/// Choix de bilan pour un sélecteur.
pub fn bilans() -> Vec<(String, String)> {
    BILANS_OBJECTIF
        .iter()
        .map(|c| (c.to_string(), libelle_bilan(c).to_string()))
        .collect()
}

/// Objectifs encore en cours : ni retirés ni déjà bilanés.
pub fn actifs(p: &PpreDto) -> usize {
    p.objectifs
        .iter()
        .filter(|o| !o.retire && o.bilan.is_none())
        .count()
}

/// Peut-on encore ajouter un objectif ? (PPRE ouvert et moins de huit objectifs actifs.)
pub fn peut_ajouter(p: &PpreDto) -> bool {
    !p.clos && actifs(p) < OBJECTIFS_ACTIFS_MAX
}

/// Un objectif sans bilan se retire (erreur de saisie) ou reçoit son bilan, tant que le PPRE est ouvert.
pub fn peut_evaluer(p: &PpreDto, o: &ent_types::inclusion::ObjectifPpreDto) -> bool {
    !p.clos && !o.retire && o.bilan.is_none()
}

/// Un PPRE ouvert d'abord, puis le plus récent (l'ordre du serveur est conservé pour les égaux).
pub fn ppre_ouverts(
    l: &[ent_types::inclusion::DossierDto],
) -> Vec<&ent_types::inclusion::DossierDto> {
    l.iter()
        .filter(|d| d.piste == "ppre" && d.etape != "clos")
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ent_types::inclusion::ObjectifPpreDto;
    use uuid::Uuid;

    fn jour() -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, 3, 1).unwrap()
    }

    fn objectif(retire: bool, bilan: Option<&str>) -> ObjectifPpreDto {
        ObjectifPpreDto {
            id: Uuid::from_u128(1),
            competence: None,
            texte: "Lire à voix haute".into(),
            action: None,
            echeance: jour(),
            bilan: bilan.map(String::from),
            bilan_le: None,
            retire,
        }
    }

    fn ppre(clos: bool, objectifs: Vec<ObjectifPpreDto>) -> PpreDto {
        PpreDto {
            dossier_id: Uuid::from_u128(2),
            clos,
            echeance: None,
            objectifs,
        }
    }

    #[test]
    fn un_objectif_valide_est_nettoye() {
        let o = verifier_objectif(" Lecture ", " Lire ", " ", "2027-04-01", jour()).unwrap();
        assert_eq!(o.texte, "Lire");
        assert_eq!(o.competence.as_deref(), Some("Lecture"));
        assert!(o.action.is_none());
    }

    #[test]
    fn les_champs_fautifs_sont_signales_ensemble() {
        let e = verifier_objectif(&"c".repeat(41), " ", &"a".repeat(301), "demain", jour())
            .unwrap_err();
        assert!(
            e.texte.is_some()
                && e.action.is_some()
                && e.competence.is_some()
                && e.echeance.is_some()
        );
    }

    #[test]
    fn l_echeance_reste_dans_l_annee() {
        assert!(verifier_objectif("", "x", "", "2027-02-28", jour()).is_err());
        assert!(verifier_objectif("", "x", "", "2027-03-01", jour()).is_ok());
        assert!(verifier_objectif("", "x", "", "2028-03-01", jour()).is_ok());
        assert!(verifier_objectif("", "x", "", "2028-03-02", jour()).is_err());
    }

    #[test]
    fn le_texte_compte_des_points_de_code() {
        assert!(verifier_objectif("", &"é".repeat(300), "", "2027-04-01", jour()).is_ok());
        assert!(verifier_objectif("", &"é".repeat(301), "", "2027-04-01", jour()).is_err());
    }

    #[test]
    fn les_objectifs_actifs_excluent_retires_et_bilans() {
        let p = ppre(
            false,
            vec![
                objectif(false, None),
                objectif(true, None),
                objectif(false, Some("atteint")),
            ],
        );
        assert_eq!(actifs(&p), 1);
        assert!(peut_ajouter(&p));
        assert!(peut_evaluer(&p, &p.objectifs[0]));
        assert!(!peut_evaluer(&p, &p.objectifs[1]));
        assert!(!peut_evaluer(&p, &p.objectifs[2]));
    }

    #[test]
    fn huit_actifs_ou_ppre_clos_bloquent_l_ajout() {
        let huit = ppre(false, (0..8).map(|_| objectif(false, None)).collect());
        assert!(!peut_ajouter(&huit));
        assert!(!peut_ajouter(&ppre(true, vec![])));
        assert!(!peut_evaluer(&ppre(true, vec![]), &objectif(false, None)));
    }

    #[test]
    fn les_bilans_ont_un_libelle() {
        assert_eq!(bilans().len(), 3);
        assert_eq!(libelle_bilan("en_progres"), "En progrès");
        assert_eq!(libelle_bilan("zzz"), "Bilan inconnu");
    }
}
