//! Écriture en base du jeu de démonstration, **par les services métier** d'`ent-db` (jamais de SQL brut) : journal,
//! historique et contrôles de droits sont ceux de l'application. Un palier par groupe de fichiers, dans l'ordre de
//! `MAPPING_TABLES.md`. Ce palier : établissement, compte administrateur, année scolaire, matières, classes.
//!
//! Le chargement vise **une base vide** : un établissement de démonstration déjà présent arrête le chargeur (aucune
//! écriture partielle sur un établissement existant). La garde « base locale ou labo » reste à la charge de l'appelant.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use ent_db::structure_offre::MatiereSaisie;
use ent_db::{Acteur, PgEnt};
use uuid::Uuid;

use crate::{ErreurDemo, Jeu};

/// Identifiant court (slug) de l'établissement de démonstration.
pub const SLUG_DEMO: &str = "demo-sainte-aurore";

/// Ce que le palier a écrit, et les identifiants créés (clé du CSV → identifiant en base) pour les paliers suivants.
#[derive(Debug, Default)]
pub struct RapportStructure {
    pub etablissement_id: Uuid,
    pub admin_id: Uuid,
    pub annee_id: Uuid,
    pub matieres: BTreeMap<String, Uuid>,
    pub classes: BTreeMap<String, Uuid>,
}

fn echec(etape: &str, e: impl std::fmt::Display) -> ErreurDemo {
    ErreurDemo::Ecriture(format!("{etape} : {e}"))
}

fn date(texte: &str, ou: &str) -> Result<NaiveDate, ErreurDemo> {
    NaiveDate::parse_from_str(texte, "%Y-%m-%d").map_err(|_| echec(ou, "date illisible"))
}

/// Une ligne du fichier, par nom de colonne.
fn champ<'a>(t: &'a crate::Table, ligne: &'a [String], col: &str) -> Result<&'a str, ErreurDemo> {
    t.colonnes
        .iter()
        .position(|c| c == col)
        .map(|i| ligne[i].as_str())
        .ok_or_else(|| echec("colonne", format!("« {col} » absente")))
}

fn table<'a>(jeu: &'a Jeu, nom: &str) -> Result<&'a crate::Table, ErreurDemo> {
    jeu.tables
        .get(nom)
        .ok_or_else(|| ErreurDemo::Lecture(nom.to_string()))
}

/// Libellé de l'année et ses bornes : le 1er jour ouvré du calendrier jusqu'à son dernier jour.
fn annee_du_jeu(jeu: &Jeu) -> Result<(String, NaiveDate, NaiveDate), ErreurDemo> {
    let t = table(jeu, "02_annees_periodes")?;
    let libelle = t
        .lignes
        .first()
        .map(|l| champ(t, l, "annee").map(str::to_string))
        .transpose()?
        .ok_or_else(|| echec("année", "aucune ligne"))?;
    let cal = table(jeu, "02b_calendrier")?;
    let jours: Vec<NaiveDate> = cal
        .lignes
        .iter()
        .map(|l| champ(cal, l, "jour").and_then(|j| date(j, "calendrier")))
        .collect::<Result<_, _>>()?;
    let debut = jours
        .iter()
        .min()
        .copied()
        .ok_or_else(|| echec("calendrier", "vide"))?;
    let fin = jours
        .iter()
        .max()
        .copied()
        .ok_or_else(|| echec("calendrier", "vide"))?;
    Ok((libelle, debut, fin))
}

/// Écrit l'établissement, son administrateur, l'année scolaire (en préparation), les matières et les classes.
pub async fn charger_structure(ent: &PgEnt, jeu: &Jeu) -> Result<RapportStructure, ErreurDemo> {
    // 1. Établissement : le nom vient du fichier, l'identifiant est celui de la plateforme.
    let et = table(jeu, "01_etablissement")?;
    let ligne = et
        .lignes
        .first()
        .ok_or_else(|| echec("établissement", "aucune ligne"))?;
    let nom = champ(et, ligne, "nom")?;
    let etab = ent
        .creer_etablissement_plateforme(SLUG_DEMO, nom)
        .await
        .map_err(|e| match e {
            ent_db::EntDbError::Domain(_) => ErreurDemo::DejaCharge,
            e => echec("établissement", e),
        })?;

    // 2. Administrateur : le seul compte nécessaire pour poser la structure (les autres : palier « personnes »).
    let comptes = table(jeu, "14_comptes")?;
    let admin = comptes
        .lignes
        .iter()
        .find(|l| champ(comptes, l, "profil").is_ok_and(|p| p == "admin"))
        .ok_or_else(|| echec("compte administrateur", "absent du fichier 14_comptes"))?;
    let courriel = champ(comptes, admin, "courriel")?;
    let mot_de_passe = champ(comptes, admin, "mot_de_passe_demo")?;
    let u = ent
        .register_user(
            courriel,
            mot_de_passe,
            Some("Administrateur de démonstration"),
            etab.id,
            "admin",
        )
        .await
        .map_err(|e| echec("compte administrateur", e))?;
    let acteur = Acteur {
        etablissement_id: etab.id,
        user_id: u.id,
        role: "admin",
    };

    // 3. Année scolaire (en préparation : son ouverture exige périodes et classes, palier suivant).
    let (libelle, debut, fin) = annee_du_jeu(jeu)?;
    let annee = ent
        .ref_creer_annee(&acteur, &libelle, debut, fin)
        .await
        .map_err(|e| echec("année scolaire", e))?;

    let mut r = RapportStructure {
        etablissement_id: etab.id,
        admin_id: u.id,
        annee_id: annee.id,
        ..Default::default()
    };

    // 4. Matières.
    let mt = table(jeu, "05_matieres")?;
    for l in &mt.lignes {
        let code = champ(mt, l, "code")?;
        let m = ent
            .structure_matiere_creer(
                &acteur,
                MatiereSaisie {
                    code: code.to_string(),
                    libelle: champ(mt, l, "libelle")?.to_string(),
                    libelle_court: None,
                    couleur: None,
                    famille: None,
                    parent_id: None,
                    code_national: None,
                },
            )
            .await
            .map_err(|e| echec(&format!("matière {code}"), e))?;
        r.matieres.insert(code.to_string(), m.id);
    }

    // 5. Classes de l'année.
    let ct = table(jeu, "03_classes")?;
    for l in &ct.lignes {
        let code = champ(ct, l, "code")?;
        let niveau = champ(ct, l, "niveau")?;
        let c = ent
            .referentiel_creer_classe("admin", etab.id, Some(annee.id), code, None, Some(niveau))
            .await
            .map_err(|e| echec(&format!("classe {code}"), e))?;
        r.classes.insert(code.to_string(), c.id);
    }
    Ok(r)
}
