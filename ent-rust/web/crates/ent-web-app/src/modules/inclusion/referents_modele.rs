//! Logique d'écran pure des référents de l'inclusion (sans Leptos ni réseau). Le serveur reste l'autorité (direction
//! seule, jamais soi-même, agent fusionné, déjà référent) ; l'écran propose seulement des candidats plausibles.

use ent_types::inclusion::ReferentInclusionDto;
use ent_types::personnels::AgentResumeDto;
use uuid::Uuid;

/// « Prénom Nom » (ou le nom seul).
pub fn nom_referent(r: &ReferentInclusionDto) -> String {
    match r.prenom.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) => format!("{p} {}", r.nom),
        None => r.nom.clone(),
    }
}

/// Référents en fonction, puis anciens (le serveur les renvoie déjà dans cet ordre ; l'écran ne s'y fie pas).
pub fn separer(
    l: &[ReferentInclusionDto],
) -> (Vec<&ReferentInclusionDto>, Vec<&ReferentInclusionDto>) {
    let mut en_fonction: Vec<&ReferentInclusionDto> = l.iter().filter(|r| r.actif).collect();
    let mut anciens: Vec<&ReferentInclusionDto> = l.iter().filter(|r| !r.actif).collect();
    en_fonction.sort_by(|a, b| a.nom.cmp(&b.nom));
    anciens.sort_by(|a, b| b.au.cmp(&a.au).then_with(|| a.nom.cmp(&b.nom)));
    (en_fonction, anciens)
}

fn sans_accent(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            autre => autre,
        })
        .collect()
}

/// Candidats à la désignation parmi les agents de l'annuaire : un compte de connexion (le serveur l'exige), en poste
/// (`actif`), identité non restreinte, pas déjà référent en fonction ; filtre local sur le nom (sans accent ni casse).
/// Au plus `limite` résultats, triés par nom.
pub fn candidats<'a>(
    agents: &'a [AgentResumeDto],
    referents: &[ReferentInclusionDto],
    recherche: &str,
    limite: usize,
) -> Vec<&'a AgentResumeDto> {
    let deja: Vec<Uuid> = referents
        .iter()
        .filter(|r| r.actif)
        .map(|r| r.agent_id)
        .collect();
    let q = sans_accent(recherche.trim());
    let mut v: Vec<&AgentResumeDto> = agents
        .iter()
        .filter(|a| {
            a.user_id.is_some()
                && a.etat == "actif"
                && !a.identite_restreinte
                && !deja.contains(&a.agent_id)
        })
        .filter(|a| q.is_empty() || sans_accent(&a.nom_affiche).contains(&q))
        .collect();
    v.sort_by(|a, b| a.nom_affiche.cmp(&b.nom_affiche));
    v.truncate(limite);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn jour(m: u32, j: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, j).unwrap()
    }

    fn referent(n: u128, nom: &str, actif: bool, au: Option<NaiveDate>) -> ReferentInclusionDto {
        ReferentInclusionDto {
            id: id(n),
            agent_id: id(100 + n),
            nom: nom.into(),
            prenom: Some("Alex".into()),
            du: jour(9, 1),
            au,
            actif,
        }
    }

    fn agent(n: u128, nom: &str, etat: &str, compte: bool, restreint: bool) -> AgentResumeDto {
        AgentResumeDto {
            agent_id: id(100 + n),
            nom_affiche: nom.into(),
            fonction_code: None,
            fonction_libelle: None,
            famille: None,
            etat: etat.into(),
            email: None,
            user_id: compte.then(|| id(900 + n)),
            identite_restreinte: restreint,
        }
    }

    #[test]
    fn nom_avec_ou_sans_prenom() {
        let mut r = referent(1, "Martin", true, None);
        assert_eq!(nom_referent(&r), "Alex Martin");
        r.prenom = Some("  ".into());
        assert_eq!(nom_referent(&r), "Martin");
        r.prenom = None;
        assert_eq!(nom_referent(&r), "Martin");
    }

    #[test]
    fn en_fonction_puis_anciens_du_plus_recent() {
        let l = vec![
            referent(1, "Zola", true, None),
            referent(2, "Berg", false, Some(jour(10, 1))),
            referent(3, "Aubert", true, None),
            referent(4, "Cohen", false, Some(jour(11, 1))),
        ];
        let (en, anciens) = separer(&l);
        assert_eq!(
            en.iter().map(|r| r.nom.as_str()).collect::<Vec<_>>(),
            vec!["Aubert", "Zola"]
        );
        assert_eq!(
            anciens.iter().map(|r| r.nom.as_str()).collect::<Vec<_>>(),
            vec!["Cohen", "Berg"]
        );
    }

    #[test]
    fn candidats_avec_compte_en_poste_et_pas_deja_referent() {
        let agents = vec![
            agent(1, "Dupont Léa", "actif", true, false),
            agent(2, "Sans compte", "actif", false, false),
            agent(3, "Parti Paul", "parti", true, false),
            agent(4, "Restreint", "actif", true, true),
            agent(5, "Déjà Référent", "actif", true, false),
            agent(6, "Évrard Zoé", "actif", true, false),
        ];
        let refs = vec![referent(5, "Déjà", true, None)];
        let c = candidats(&agents, &refs, "", 50);
        assert_eq!(
            c.iter().map(|a| a.nom_affiche.as_str()).collect::<Vec<_>>(),
            vec!["Dupont Léa", "Évrard Zoé"]
        );
        // Un ancien référent (retiré) peut être redésigné.
        let anciens = vec![referent(5, "Déjà", false, Some(jour(10, 1)))];
        assert_eq!(candidats(&agents, &anciens, "", 50).len(), 3);
    }

    #[test]
    fn filtre_sans_accent_ni_casse_et_limite() {
        let agents = vec![
            agent(1, "Évrard Zoé", "actif", true, false),
            agent(2, "Dupont Léa", "actif", true, false),
        ];
        assert_eq!(candidats(&agents, &[], "evrard", 50).len(), 1);
        assert_eq!(candidats(&agents, &[], "  LEA ", 50).len(), 1);
        assert_eq!(candidats(&agents, &[], "", 1).len(), 1);
        assert!(candidats(&agents, &[], "inconnu", 50).is_empty());
    }
}
