//! Socle 20, lot C10 : **exercices à correction automatique** (`20_CAHIER_DE_TEXTES.md` §15, §18.8, R-C20, R-C31, R-C43).
//!
//! * **Banque** du professeur : ses exercices, privés, ou partagés à sa discipline dans l'établissement (l'auteur reste
//!   affiché ; un collègue les lit et les copie dans sa propre banque, il ne les modifie pas).
//! * **Versions** : un exercice joint à un travail programmé ou publié est **figé** (déclencheurs de 713). Le modifier crée une
//!   nouvelle version ; les travaux déjà publiés gardent la leur. Corriger un **corrigé faux** sur une version figée
//!   recalcule les scores **proposés** des tentatives terminées, avec un journal (CC-64) ; rien de ce qui a pu être versé au
//!   socle 21 n'est touché ici.
//! * **Passation** (CDT-173) : l'élève du public du travail, publié et visible. Une seule tentative ouverte à la fois, tenue
//!   par un jeton d'appareil ; la reprise sur un second appareil lui transfère le jeton (CC-67). Réponses enregistrées au fil
//!   de l'eau ; une coupure est créditée au chronomètre, dans la limite de 10 minutes par tentative (CC-66). Le temps majoré
//!   d'un élève s'applique seul, sans motif (CC-65).
//! * **R-C31** : réponses attendues, `correct`, appariements et explications ne sortent qu'à l'heure de correction (après la
//!   question en mode « question », CC-85 ; à la remise ; à l'échéance ; jamais). La correction est faite **ici**, côté
//!   serveur, de façon déterministe (pas d'IA) ; un score est une **proposition** (R-C20), aucune note n'est produite.
//! * **Statistiques** (CDT-198) : par question (réussite, cinq réponses fréquentes sans nom) et par élève du public, pour les
//!   intervenants en saisie du cours seulement ; aucun indicateur cumulé dans le temps (R-C43).
//!
//! Versement d'un score au socle 21 (CDT-197, EVA-265) : non fait dans ce lot (le barème détaillé du 21 n'est pas encore
//! sur ENT) ; voir `docs/socles/20_CAHIER_C10_LIVRAISON.md`.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Duration, Utc};
use ent_auth::{Action, Role};
use ent_events::types;
use ent_types::cahier_c10::*;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use crate::cahier::publier_cdt;
use crate::cahier_c2::{conflit, exiger_annee_ouverte_tx, invalide, texte_borne};
use crate::cahier_c5::{charger_travail, echeances_de, eleve_dans_public, TravailC5};
use crate::ref_commun::{introuvable, Acteur};
use crate::service::{EntDbError, PgEnt};
use crate::tenant_tx::TenantTx;

const MAX_QUESTIONS: usize = 100;
const MAX_CHOIX: usize = 30;
const MAX_EXERCICES_TRAVAIL: usize = 20;
const MAX_BANQUE: i64 = 500;
/// CC-66 : crédit de coupure au plus, par tentative.
const CREDIT_COUPURE_MAX_S: i64 = 600;
/// Une interruption plus courte n'est pas une coupure (latence ordinaire entre deux enregistrements).
const SEUIL_COUPURE_S: i64 = 60;

/// Erreur base du lot : les gardes de 713 (« exercice … ») deviennent un conflit lisible ; le reste suit le cahier.
pub(crate) fn db(err: sqlx::Error) -> EntDbError {
    if let sqlx::Error::Database(d) = &err {
        if d.code().as_deref() == Some("23514") && d.message().starts_with("exercice") {
            return conflit("exercice figé ou tentative terminée : l'opération n'est plus permise");
        }
        if d.code().as_deref() == Some("23505")
            && d.constraint() == Some("ent_cdt_tentative_ouverte_uq")
        {
            return conflit("une tentative est déjà ouverte pour cet exercice : reprenez-la");
        }
    }
    crate::cahier_c8::db(err)
}

/// Points en centièmes (deux décimales, comme `NUMERIC(5,2)`).
fn centiemes(x: f64) -> i64 {
    (x * 100.0).round() as i64
}

fn decimal(c: i64) -> f64 {
    c as f64 / 100.0
}

// ───────────────────────────── modèle chargé ─────────────────────────────

#[derive(Debug, Clone, FromRow)]
struct ExerciceRow {
    id: Uuid,
    auteur_user_id: Uuid,
    titre: String,
    consigne: String,
    matiere_id: Option<Uuid>,
    partage: String,
    tentatives_max: i16,
    melange: bool,
    correction: String,
    duree_limite_min: Option<i16>,
    racine_id: Uuid,
    parent_id: Option<Uuid>,
    version: i32,
    copie_de_id: Option<Uuid>,
    fige: bool,
    version_corrige: i32,
    archivee: bool,
    modifie_le: DateTime<Utc>,
    auteur: String,
}

const SELECT_EXERCICE: &str = "SELECT e.id, e.auteur_user_id, e.titre, e.consigne, e.matiere_id, e.partage, e.tentatives_max,
        e.melange, e.correction, e.duree_limite_min, e.racine_id, e.parent_id, e.version, e.copie_de_id,
        e.fige_le IS NOT NULL AS fige, e.version_corrige, e.archivee_le IS NOT NULL AS archivee, e.modifie_le,
        ent_cdt_nom_affichage(e.etablissement_id, e.auteur_user_id) AS auteur
   FROM ent_cdt_exercice e
  WHERE e.etablissement_id = $1";

#[derive(Debug, Clone)]
struct ChoixM {
    id: Uuid,
    ordre: i16,
    libelle: String,
    correct: bool,
    apparie: Option<String>,
}

#[derive(Debug, Clone)]
struct QuestionM {
    id: Uuid,
    ordre: i16,
    type_question: String,
    enonce: String,
    points: i64,
    explication: Option<String>,
    facultative: bool,
    tolerance: Option<f64>,
    casse: bool,
    accents: bool,
    choix: Vec<ChoixM>,
    reponses: Vec<(i16, String)>,
}

impl QuestionM {
    fn nb_trous(&self) -> i16 {
        if self.type_question == "trous" {
            trous_de(&self.enonce).len() as i16
        } else {
            0
        }
    }
}

#[derive(Debug, Clone)]
struct ExerciceM {
    row: ExerciceRow,
    questions: Vec<QuestionM>,
}

impl ExerciceM {
    fn bareme(&self) -> i64 {
        self.questions.iter().map(|q| q.points).sum()
    }
}

/// Élément d'une réponse (saisie de l'élève).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Elem {
    rang: i16,
    choix_id: Option<Uuid>,
    valeur: Option<String>,
}

async fn charger_exercice(
    tx: &mut PgConnection,
    etab: Uuid,
    id: Uuid,
) -> Result<Option<ExerciceM>, EntDbError> {
    let row: Option<ExerciceRow> = sqlx::query_as(&format!("{SELECT_EXERCICE} AND e.id = $2"))
        .bind(etab)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
    let Some(row) = row else { return Ok(None) };
    let qs: Vec<(Uuid, i16, String, String, i64, Option<String>, bool, Option<f64>, bool, bool)> = sqlx::query_as(
        "SELECT id, ordre, type, enonce, (points * 100)::int8, explication, facultative, tolerance::float8, casse, accents
           FROM ent_cdt_question WHERE etablissement_id = $1 AND exercice_id = $2 ORDER BY ordre",
    )
    .bind(etab)
    .bind(id)
    .fetch_all(&mut *tx)
    .await
    .map_err(db)?;
    let choix: Vec<(Uuid, Uuid, i16, String, bool, Option<String>)> = sqlx::query_as(
        "SELECT c.question_id, c.id, c.ordre, c.libelle, c.correct, c.apparie
           FROM ent_cdt_choix c JOIN ent_cdt_question q ON q.etablissement_id = c.etablissement_id AND q.id = c.question_id
          WHERE c.etablissement_id = $1 AND q.exercice_id = $2 ORDER BY c.question_id, c.ordre",
    )
    .bind(etab)
    .bind(id)
    .fetch_all(&mut *tx)
    .await
    .map_err(db)?;
    let reps: Vec<(Uuid, i16, String)> = sqlx::query_as(
        "SELECT r.question_id, r.trou, r.valeur
           FROM ent_cdt_reponse_attendue r JOIN ent_cdt_question q ON q.etablissement_id = r.etablissement_id AND q.id = r.question_id
          WHERE r.etablissement_id = $1 AND q.exercice_id = $2 ORDER BY r.question_id, r.trou, r.cree_le, r.id",
    )
    .bind(etab)
    .bind(id)
    .fetch_all(&mut *tx)
    .await
    .map_err(db)?;
    let mut questions: Vec<QuestionM> = qs
        .into_iter()
        .map(
            |(
                id,
                ordre,
                type_question,
                enonce,
                points,
                explication,
                facultative,
                tolerance,
                casse,
                accents,
            )| QuestionM {
                id,
                ordre,
                type_question,
                enonce,
                points,
                explication,
                facultative,
                tolerance,
                casse,
                accents,
                choix: Vec::new(),
                reponses: Vec::new(),
            },
        )
        .collect();
    let index: HashMap<Uuid, usize> = questions
        .iter()
        .enumerate()
        .map(|(i, q)| (q.id, i))
        .collect();
    for (q, id, ordre, libelle, correct, apparie) in choix {
        if let Some(&i) = index.get(&q) {
            questions[i].choix.push(ChoixM {
                id,
                ordre,
                libelle,
                correct,
                apparie,
            });
        }
    }
    for (q, trou, valeur) in reps {
        if let Some(&i) = index.get(&q) {
            questions[i].reponses.push((trou, valeur));
        }
    }
    Ok(Some(ExerciceM { row, questions }))
}

// ───────────────────────────── correction déterministe ─────────────────────────────

/// Numéros des trous `[[n]]` d'un énoncé, dans l'ordre d'apparition.
fn trous_de(enonce: &str) -> Vec<i16> {
    let mut out = Vec::new();
    let mut reste = enonce;
    while let Some(debut) = reste.find("[[") {
        let apres = &reste[debut + 2..];
        match apres.find("]]") {
            Some(fin) => {
                if let Ok(n) = apres[..fin].trim().parse::<i16>() {
                    out.push(n);
                }
                reste = &apres[fin + 2..];
            }
            None => break,
        }
    }
    out
}

/// Lettre sans accent (alphabet latin, français d'abord).
fn sans_accent(c: char) -> &'static str {
    match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => "a",
        'À' | 'Â' | 'Ä' | 'Á' | 'Ã' | 'Å' => "A",
        'ç' => "c",
        'Ç' => "C",
        'é' | 'è' | 'ê' | 'ë' => "e",
        'É' | 'È' | 'Ê' | 'Ë' => "E",
        'í' | 'ì' | 'î' | 'ï' => "i",
        'Í' | 'Ì' | 'Î' | 'Ï' => "I",
        'ñ' => "n",
        'Ñ' => "N",
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => "o",
        'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' => "O",
        'ú' | 'ù' | 'û' | 'ü' => "u",
        'Ú' | 'Ù' | 'Û' | 'Ü' => "U",
        'ý' | 'ÿ' => "y",
        'Ý' | 'Ÿ' => "Y",
        'œ' => "oe",
        'Œ' => "OE",
        'æ' => "ae",
        'Æ' => "AE",
        _ => "",
    }
}

/// Forme comparable d'une réponse écrite : espaces réduits ; casse et accents ignorés sauf si la question les rend
/// significatifs. Les apostrophes typographiques valent l'apostrophe droite.
fn normaliser(texte: &str, casse: bool, accents: bool) -> String {
    let mut s = String::new();
    for mot in texte.split_whitespace() {
        if !s.is_empty() {
            s.push(' ');
        }
        for c in mot.chars() {
            let c = if c == '’' || c == '‘' { '\'' } else { c };
            if !accents {
                let r = sans_accent(c);
                if !r.is_empty() {
                    s.push_str(r);
                    continue;
                }
            }
            s.push(c);
        }
    }
    if casse {
        s
    } else {
        s.to_lowercase()
    }
}

fn nombre(texte: &str) -> Option<f64> {
    let t: String = texte
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{202f}')
        .collect();
    let t = t.replace(',', ".");
    t.parse::<f64>().ok().filter(|x| x.is_finite())
}

/// (correcte, points en centièmes) d'une réponse. Une question sans réponse vaut 0.
fn noter(q: &QuestionM, elems: &[Elem]) -> (bool, i64) {
    let plein = |ok: bool| if ok { (true, q.points) } else { (false, 0) };
    let prorata = |ok: usize, n: usize| -> (bool, i64) {
        if n == 0 {
            return (false, 0);
        }
        (ok == n, q.points * ok as i64 / n as i64)
    };
    match q.type_question.as_str() {
        "choix_unique" | "vrai_faux" => {
            let ok = elems.len() == 1
                && elems[0]
                    .choix_id
                    .is_some_and(|c| q.choix.iter().any(|x| x.id == c && x.correct));
            plein(ok)
        }
        "choix_multiple" => {
            let attendus: HashSet<Uuid> =
                q.choix.iter().filter(|c| c.correct).map(|c| c.id).collect();
            let donnes: HashSet<Uuid> = elems.iter().filter_map(|e| e.choix_id).collect();
            plein(!attendus.is_empty() && attendus == donnes && donnes.len() == elems.len())
        }
        "courte" => {
            let ok = elems
                .first()
                .and_then(|e| e.valeur.as_deref())
                .is_some_and(|v| {
                    let v = normaliser(v, q.casse, q.accents);
                    !v.is_empty()
                        && q.reponses
                            .iter()
                            .any(|(_, a)| normaliser(a, q.casse, q.accents) == v)
                });
            plein(ok)
        }
        "numerique" => {
            let tol = q.tolerance.unwrap_or(0.0).abs();
            let ok = elems
                .first()
                .and_then(|e| e.valeur.as_deref())
                .and_then(nombre)
                .is_some_and(|x| {
                    q.reponses
                        .iter()
                        .filter_map(|(_, a)| nombre(a))
                        .any(|v| (x - v).abs() <= tol + 1e-9)
                });
            plein(ok)
        }
        "trous" => {
            let trous = trous_de(&q.enonce);
            let ok = trous
                .iter()
                .filter(|t| {
                    elems
                        .iter()
                        .find(|e| e.rang == **t)
                        .and_then(|e| e.valeur.as_deref())
                        .is_some_and(|v| {
                            let v = normaliser(v, q.casse, q.accents);
                            !v.is_empty()
                                && q.reponses
                                    .iter()
                                    .filter(|(n, _)| n == *t)
                                    .any(|(_, a)| normaliser(a, q.casse, q.accents) == v)
                        })
                })
                .count();
            prorata(ok, trous.len())
        }
        "association" => {
            let ok = q
                .choix
                .iter()
                .filter(|c| {
                    c.apparie.as_deref().is_some_and(|attendu| {
                        elems
                            .iter()
                            .find(|e| e.choix_id == Some(c.id))
                            .and_then(|e| e.valeur.as_deref())
                            .is_some_and(|v| {
                                normaliser(v, true, true) == normaliser(attendu, true, true)
                            })
                    })
                })
                .count();
            prorata(ok, q.choix.len())
        }
        "ordre" => {
            let ok = q
                .choix
                .iter()
                .filter(|c| {
                    elems
                        .iter()
                        .any(|e| e.rang == c.ordre && e.choix_id == Some(c.id))
                })
                .count();
            prorata(ok, q.choix.len())
        }
        _ => (false, 0),
    }
}

/// Correction d'une question. `complet` faux (contre-revue M1) : le verdict seul (`correcte`, `points`), sans rien du
/// corrigé, tant que l'élève peut encore passer l'exercice (une autre tentative possible).
fn correction_dto(q: &QuestionM, elems: &[Elem], complet: bool) -> CorrectionQuestionDto {
    let (correcte, points) = noter(q, elems);
    if !complet {
        return CorrectionQuestionDto {
            question_id: q.id,
            correcte,
            points: decimal(points),
            choix_corrects: Vec::new(),
            appariements: Vec::new(),
            ordre_attendu: Vec::new(),
            reponses_acceptees: Vec::new(),
            explication: None,
            complete: false,
        };
    }
    let mut ordre: Vec<&ChoixM> = q.choix.iter().collect();
    ordre.sort_by_key(|c| c.ordre);
    CorrectionQuestionDto {
        question_id: q.id,
        correcte,
        points: decimal(points),
        choix_corrects: q.choix.iter().filter(|c| c.correct).map(|c| c.id).collect(),
        appariements: if q.type_question == "association" {
            q.choix
                .iter()
                .map(|c| ElementDto {
                    rang: c.ordre,
                    choix_id: Some(c.id),
                    valeur: c.apparie.clone(),
                })
                .collect()
        } else {
            Vec::new()
        },
        ordre_attendu: if q.type_question == "ordre" {
            ordre.iter().map(|c| c.id).collect()
        } else {
            Vec::new()
        },
        reponses_acceptees: q
            .reponses
            .iter()
            .map(|(trou, valeur)| ReponseAttendueDto {
                trou: *trou,
                valeur: valeur.clone(),
            })
            .collect(),
        explication: q.explication.clone(),
        complete: true,
    }
}

/// Clé de mélange stable d'un élément pour une tentative (sujet identique à chaque reprise, différent d'un élève à l'autre).
fn cle_melange(tentative: Uuid, element: Uuid) -> u64 {
    let mut h = Sha256::new();
    h.update(tentative.as_bytes());
    h.update(element.as_bytes());
    let d = h.finalize();
    u64::from_be_bytes([d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]])
}

/// Sujet servi à l'élève : sans `correct`, sans appariement, sans réponse attendue ni explication (R-C31).
fn sujet(ex: &ExerciceM, tentative: Uuid) -> Vec<QuestionSujetDto> {
    let mut qs: Vec<&QuestionM> = ex.questions.iter().collect();
    if ex.row.melange {
        qs.sort_by_key(|q| cle_melange(tentative, q.id));
    }
    qs.iter()
        .enumerate()
        .map(|(i, q)| {
            let mut choix: Vec<&ChoixM> = q.choix.iter().collect();
            let melanger = match q.type_question.as_str() {
                // L'ordre attendu ne se donne jamais : les éléments à ordonner sont toujours mélangés.
                "ordre" => true,
                "vrai_faux" => false,
                _ => ex.row.melange,
            };
            if melanger {
                choix.sort_by_key(|c| cle_melange(tentative, c.id));
                // Contre-revue M3 : à deux éléments, tourner l'ordre attendu servirait TOUJOURS l'inverse, donc la réponse ;
                // le hachage seul décide alors, sans rien apprendre à l'élève.
                if q.type_question == "ordre"
                    && choix.len() > 2
                    && choix
                        .iter()
                        .enumerate()
                        .all(|(k, c)| c.ordre as usize == k + 1)
                {
                    choix.rotate_left(1);
                }
            }
            let mut propositions: Vec<String> = if q.type_question == "association" {
                q.choix.iter().filter_map(|c| c.apparie.clone()).collect()
            } else {
                Vec::new()
            };
            propositions.sort();
            propositions.dedup();
            QuestionSujetDto {
                id: q.id,
                rang: i as i32 + 1,
                type_question: q.type_question.clone(),
                enonce: q.enonce.clone(),
                points: decimal(q.points),
                choix: choix
                    .iter()
                    .map(|c| ChoixSujetDto {
                        id: c.id,
                        libelle: c.libelle.clone(),
                    })
                    .collect(),
                propositions,
                nb_trous: q.nb_trous(),
            }
        })
        .collect()
}

// ───────────────────────────── validation de l'éditeur ─────────────────────────────

struct QuestionValide {
    type_question: String,
    enonce: String,
    points: i64,
    explication: Option<String>,
    facultative: bool,
    tolerance: Option<f64>,
    casse: bool,
    accents: bool,
    choix: Vec<(String, bool, Option<String>)>,
    reponses: Vec<(i16, String)>,
}

fn valider_reponses(
    type_question: &str,
    enonce: &str,
    reponses: &[(i16, String)],
) -> Result<(), EntDbError> {
    match type_question {
        "courte" => {
            if reponses.is_empty() || reponses.iter().any(|(t, _)| *t != 1) {
                return Err(invalide("réponse courte : au moins une réponse acceptée"));
            }
        }
        "numerique" => {
            if reponses.is_empty() || reponses.iter().any(|(t, v)| *t != 1 || nombre(v).is_none()) {
                return Err(invalide(
                    "question numérique : au moins une valeur attendue, écrite en chiffres",
                ));
            }
        }
        "trous" => {
            let trous = trous_de(enonce);
            let attendus: Vec<i16> = (1..=trous.len() as i16).collect();
            if trous.is_empty() || trous != attendus {
                return Err(invalide(
                    "texte à trous : numérotez les trous [[1]], [[2]]… dans l'ordre, sans doublon",
                ));
            }
            if trous.iter().any(|t| !reponses.iter().any(|(n, _)| n == t))
                || reponses.iter().any(|(n, _)| !trous.contains(n))
            {
                return Err(invalide(
                    "texte à trous : chaque trou a au moins une réponse acceptée",
                ));
            }
        }
        _ => {
            if !reponses.is_empty() {
                return Err(invalide(
                    "réponses acceptées : seulement pour une réponse courte, numérique ou à trous",
                ));
            }
        }
    }
    Ok(())
}

fn valider_choix(
    type_question: &str,
    choix: &[(String, bool, Option<String>)],
) -> Result<(), EntDbError> {
    let n_corrects = choix.iter().filter(|c| c.1).count();
    match type_question {
        "choix_unique" | "vrai_faux" => {
            if choix.len() < 2 || n_corrects != 1 {
                return Err(invalide(
                    "choix unique : au moins deux choix, exactement un bon",
                ));
            }
        }
        "choix_multiple" => {
            if choix.len() < 2 || n_corrects == 0 {
                return Err(invalide(
                    "choix multiple : au moins deux choix, au moins un bon",
                ));
            }
        }
        "association" => {
            if choix.len() < 2
                || choix
                    .iter()
                    .any(|c| c.2.as_deref().is_none_or(|a| a.trim().is_empty()))
            {
                return Err(invalide(
                    "association : au moins deux paires, chaque élément a son correspondant",
                ));
            }
        }
        "ordre" => {
            if choix.len() < 2 {
                return Err(invalide("ordre : au moins deux éléments à ordonner"));
            }
        }
        _ => {
            if !choix.is_empty() {
                return Err(invalide(
                    "choix : seulement pour un choix, une association ou un ordre",
                ));
            }
        }
    }
    Ok(())
}

fn valider_question(q: &QuestionBody) -> Result<QuestionValide, EntDbError> {
    if !TYPES_QUESTION.contains(&q.type_question.as_str()) {
        return Err(invalide("type de question inconnu"));
    }
    let enonce = texte_borne(
        &q.enonce,
        4000,
        true,
        "énoncé vide ou trop long (4 000 caractères au plus)",
    )?;
    if !(q.points > 0.0 && q.points <= 100.0) {
        return Err(invalide("points d'une question : plus de 0, 100 au plus"));
    }
    let explication = match q
        .explication
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        None => None,
        Some(e) => Some(texte_borne(
            e,
            4000,
            false,
            "explication trop longue (4 000 caractères au plus)",
        )?),
    };
    if q.choix.len() > MAX_CHOIX {
        return Err(invalide("30 choix au plus par question"));
    }
    let mut choix = Vec::new();
    if q.type_question == "vrai_faux" {
        let Some(vrai) = q.vrai else {
            return Err(invalide("vrai ou faux : indiquez la bonne réponse"));
        };
        choix.push(("Vrai".to_string(), vrai, None));
        choix.push(("Faux".to_string(), !vrai, None));
    } else {
        for c in &q.choix {
            let l = texte_borne(
                &c.libelle,
                500,
                true,
                "libellé de choix vide ou trop long (500 caractères au plus)",
            )?;
            let apparie = match c.apparie.as_deref() {
                Some(a) if q.type_question == "association" => Some(texte_borne(
                    a,
                    500,
                    true,
                    "élément apparié vide ou trop long (500 caractères au plus)",
                )?),
                _ => None,
            };
            let correct =
                matches!(q.type_question.as_str(), "choix_unique" | "choix_multiple") && c.correct;
            choix.push((l, correct, apparie));
        }
    }
    valider_choix(&q.type_question, &choix)?;
    if q.reponses.len() > 30 {
        return Err(invalide("30 réponses acceptées au plus par question"));
    }
    let mut reponses = Vec::new();
    for r in &q.reponses {
        let v = texte_borne(
            &r.valeur,
            500,
            true,
            "réponse acceptée vide ou trop longue (500 caractères au plus)",
        )?;
        reponses.push((r.trou, v));
    }
    valider_reponses(&q.type_question, &enonce, &reponses)?;
    let tolerance = match (q.type_question.as_str(), q.tolerance) {
        ("numerique", Some(t)) if t.is_finite() && (0.0..1e9).contains(&t) => Some(t),
        ("numerique", Some(_)) => return Err(invalide("tolérance : un nombre positif")),
        _ => None,
    };
    Ok(QuestionValide {
        type_question: q.type_question.clone(),
        enonce,
        points: centiemes(q.points),
        explication,
        facultative: q.facultative,
        tolerance,
        casse: q.casse,
        accents: q.accents,
        choix,
        reponses,
    })
}

struct ReglagesValides {
    titre: String,
    consigne: String,
    questions: Vec<QuestionValide>,
}

fn valider_exercice(b: &ExerciceBody) -> Result<ReglagesValides, EntDbError> {
    let titre = texte_borne(
        &b.titre,
        200,
        true,
        "titre vide ou trop long (200 caractères au plus)",
    )?;
    let consigne = texte_borne(
        &b.consigne,
        5000,
        false,
        "consigne trop longue (5 000 caractères au plus)",
    )?;
    if !["prive", "discipline"].contains(&b.partage.as_str()) {
        return Err(invalide("partage : « prive » ou « discipline »"));
    }
    if b.partage == "discipline" && b.matiere_id.is_none() {
        return Err(invalide(
            "un partage à la discipline exige la discipline de l'exercice",
        ));
    }
    if !(1..=10).contains(&b.tentatives_max) {
        return Err(invalide("nombre de tentatives : 1 à 10"));
    }
    if !MODES_CORRECTION.contains(&b.correction.as_str()) {
        return Err(invalide(
            "correction affichée : question, remise, echeance ou jamais",
        ));
    }
    if b.duree_limite_min.is_some_and(|d| !(1..=240).contains(&d)) {
        return Err(invalide("temps limité : 1 à 240 minutes"));
    }
    if b.questions.is_empty() || b.questions.len() > MAX_QUESTIONS {
        return Err(invalide("un exercice compte de 1 à 100 questions"));
    }
    let questions = b
        .questions
        .iter()
        .map(valider_question)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ReglagesValides {
        titre,
        consigne,
        questions,
    })
}

async fn inserer_questions(
    tx: &mut PgConnection,
    etab: Uuid,
    exercice: Uuid,
    qs: &[QuestionValide],
) -> Result<(), EntDbError> {
    for (i, q) in qs.iter().enumerate() {
        let qid = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO ent_cdt_question (id, etablissement_id, exercice_id, ordre, type, enonce, points, explication, facultative,
                                           tolerance, casse, accents)
             VALUES ($1, $2, $3, $4, $5, $6, $7::numeric / 100, $8, $9, $10::float8::numeric, $11, $12)",
        )
        .bind(qid)
        .bind(etab)
        .bind(exercice)
        .bind((i + 1) as i16)
        .bind(&q.type_question)
        .bind(&q.enonce)
        .bind(q.points)
        .bind(&q.explication)
        .bind(q.facultative)
        .bind(q.tolerance)
        .bind(q.casse)
        .bind(q.accents)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        for (k, (libelle, correct, apparie)) in q.choix.iter().enumerate() {
            sqlx::query(
                "INSERT INTO ent_cdt_choix (id, etablissement_id, question_id, ordre, libelle, correct, apparie)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(Uuid::new_v4())
            .bind(etab)
            .bind(qid)
            .bind((k + 1) as i16)
            .bind(libelle)
            .bind(correct)
            .bind(apparie)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        inserer_reponses(tx, etab, qid, &q.reponses).await?;
    }
    Ok(())
}

async fn inserer_reponses(
    tx: &mut PgConnection,
    etab: Uuid,
    question: Uuid,
    reponses: &[(i16, String)],
) -> Result<(), EntDbError> {
    for (trou, valeur) in reponses {
        sqlx::query("INSERT INTO ent_cdt_reponse_attendue (id, etablissement_id, question_id, trou, valeur) VALUES ($1, $2, $3, $4, $5)")
            .bind(Uuid::new_v4())
            .bind(etab)
            .bind(question)
            .bind(trou)
            .bind(valeur)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    Ok(())
}

fn resume_dto(ex: &ExerciceM, user: Uuid) -> ExerciceResumeDto {
    ExerciceResumeDto {
        id: ex.row.id,
        titre: ex.row.titre.clone(),
        matiere_id: ex.row.matiere_id,
        partage: ex.row.partage.clone(),
        version: ex.row.version,
        fige: ex.row.fige,
        nb_questions: ex.questions.len() as i32,
        bareme: decimal(ex.bareme()),
        mien: ex.row.auteur_user_id == user,
        auteur: ex.row.auteur.clone(),
        modifie_le: ex.row.modifie_le,
    }
}

fn exercice_dto(ex: &ExerciceM, user: Uuid, nouvelle_version: bool) -> ExerciceDto {
    ExerciceDto {
        resume: resume_dto(ex, user),
        consigne: ex.row.consigne.clone(),
        tentatives_max: ex.row.tentatives_max,
        melange: ex.row.melange,
        correction: ex.row.correction.clone(),
        duree_limite_min: ex.row.duree_limite_min,
        racine_id: ex.row.racine_id,
        parent_id: ex.row.parent_id,
        copie_de_id: ex.row.copie_de_id,
        version_corrige: ex.row.version_corrige,
        nouvelle_version,
        questions: ex
            .questions
            .iter()
            .map(|q| QuestionDto {
                id: q.id,
                ordre: q.ordre,
                type_question: q.type_question.clone(),
                enonce: q.enonce.clone(),
                points: decimal(q.points),
                explication: q.explication.clone(),
                facultative: q.facultative,
                choix: q
                    .choix
                    .iter()
                    .map(|c| ChoixDto {
                        id: c.id,
                        ordre: c.ordre,
                        libelle: c.libelle.clone(),
                        correct: c.correct,
                        apparie: c.apparie.clone(),
                    })
                    .collect(),
                reponses: q
                    .reponses
                    .iter()
                    .map(|(trou, valeur)| ReponseAttendueDto {
                        trou: *trou,
                        valeur: valeur.clone(),
                    })
                    .collect(),
                tolerance: q.tolerance,
                casse: q.casse,
                accents: q.accents,
            })
            .collect(),
    }
}

// ───────────────────────────── tentatives ─────────────────────────────

#[derive(Debug, Clone, FromRow)]
struct TentativeRow {
    id: Uuid,
    exercice_id: Uuid,
    travail_id: Uuid,
    numero: i16,
    commencee_le: DateTime<Utc>,
    duree_accordee_min: Option<i16>,
    fin_prevue_le: Option<DateTime<Utc>>,
    credit_coupure_s: i32,
    dernier_signe_le: DateTime<Utc>,
    appareil: Uuid,
    terminee_le: Option<DateTime<Utc>>,
    terminee_par: Option<String>,
    score_propose: Option<i64>,
    bareme: Option<i64>,
    version_corrige: Option<i32>,
}

const SELECT_TENTATIVE: &str = "SELECT id, exercice_id, travail_id, eleve_id, numero, commencee_le, duree_accordee_min, fin_prevue_le,
        credit_coupure_s, dernier_signe_le, appareil, terminee_le, terminee_par, (score_propose * 100)::int8 AS score_propose,
        (bareme * 100)::int8 AS bareme, version_corrige
   FROM ent_cdt_tentative WHERE etablissement_id = $1";

/// Réponses saisies d'une tentative, par question.
async fn reponses_de(
    tx: &mut PgConnection,
    etab: Uuid,
    tentative: Uuid,
) -> Result<BTreeMap<Uuid, Vec<Elem>>, EntDbError> {
    let repondues: Vec<(Uuid,)> = sqlx::query_as("SELECT question_id FROM ent_cdt_tentative_reponse WHERE etablissement_id = $1 AND tentative_id = $2")
        .bind(etab)
        .bind(tentative)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
    let mut out: BTreeMap<Uuid, Vec<Elem>> =
        repondues.into_iter().map(|(q,)| (q, Vec::new())).collect();
    let elems: Vec<(Uuid, i16, Option<Uuid>, Option<String>)> = sqlx::query_as(
        "SELECT r.question_id, x.rang, x.choix_id, x.valeur
           FROM ent_cdt_tentative_element x
           JOIN ent_cdt_tentative_reponse r ON r.etablissement_id = x.etablissement_id AND r.id = x.reponse_id
          WHERE x.etablissement_id = $1 AND r.tentative_id = $2 ORDER BY r.question_id, x.rang, x.choix_id",
    )
    .bind(etab)
    .bind(tentative)
    .fetch_all(&mut *tx)
    .await
    .map_err(db)?;
    for (q, rang, choix_id, valeur) in elems {
        out.entry(q).or_default().push(Elem {
            rang,
            choix_id,
            valeur,
        });
    }
    Ok(out)
}

fn saisies_dto(reps: &BTreeMap<Uuid, Vec<Elem>>) -> Vec<ReponseSaisieDto> {
    reps.iter()
        .map(|(q, es)| ReponseSaisieDto {
            question_id: *q,
            elements: es
                .iter()
                .map(|e| ElementDto {
                    rang: e.rang,
                    choix_id: e.choix_id,
                    valeur: e.valeur.clone(),
                })
                .collect(),
        })
        .collect()
}

/// Note une tentative (toutes ses réponses) et écrit points et score. Renvoie le score en centièmes.
async fn noter_tentative(
    tx: &mut PgConnection,
    etab: Uuid,
    ex: &ExerciceM,
    tentative: Uuid,
) -> Result<i64, EntDbError> {
    let reps = reponses_de(tx, etab, tentative).await?;
    let mut score = 0;
    for q in &ex.questions {
        let Some(es) = reps.get(&q.id) else { continue };
        let (ok, pts) = noter(q, es);
        score += pts;
        sqlx::query(
            "UPDATE ent_cdt_tentative_reponse SET correcte = $4, points = $5::numeric / 100
              WHERE etablissement_id = $1 AND tentative_id = $2 AND question_id = $3",
        )
        .bind(etab)
        .bind(tentative)
        .bind(q.id)
        .bind(ok)
        .bind(pts)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    }
    sqlx::query(
        "UPDATE ent_cdt_tentative SET score_propose = $3::numeric / 100, bareme = $4::numeric / 100, version_corrige = $5
          WHERE etablissement_id = $1 AND id = $2",
    )
    .bind(etab)
    .bind(tentative)
    .bind(score)
    .bind(ex.bareme())
    .bind(ex.row.version_corrige)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    Ok(score)
}

fn valider_elements(q: &QuestionM, elems: &[ElementBody]) -> Result<Vec<Elem>, EntDbError> {
    let mut out: Vec<Elem> = Vec::new();
    for e in elems {
        let valeur = match e.valeur.as_deref() {
            None => None,
            Some(v) if v.chars().count() > 500 => {
                return Err(invalide("réponse trop longue (500 caractères au plus)"))
            }
            Some(v) => Some(v.trim().to_string()).filter(|v| !v.is_empty()),
        };
        if let Some(c) = e.choix_id {
            if !q.choix.iter().any(|x| x.id == c) {
                return Err(invalide("choix inconnu pour cette question"));
            }
        }
        if !(1..=30).contains(&e.rang) {
            return Err(invalide("rang de réponse hors limites"));
        }
        out.push(Elem {
            rang: e.rang,
            choix_id: e.choix_id,
            valeur,
        });
    }
    let choix_distincts = out
        .iter()
        .filter_map(|e| e.choix_id)
        .collect::<HashSet<_>>()
        .len()
        == out.iter().filter(|e| e.choix_id.is_some()).count();
    let rangs_distincts = out.iter().map(|e| e.rang).collect::<HashSet<_>>().len() == out.len();
    let ok = match q.type_question.as_str() {
        "choix_unique" | "vrai_faux" => {
            out.len() <= 1
                && out
                    .iter()
                    .all(|e| e.choix_id.is_some() && e.valeur.is_none())
        }
        "choix_multiple" => {
            choix_distincts
                && out
                    .iter()
                    .all(|e| e.choix_id.is_some() && e.valeur.is_none())
        }
        "courte" | "numerique" => {
            out.len() <= 1
                && out
                    .iter()
                    .all(|e| e.choix_id.is_none() && e.valeur.is_some() && e.rang == 1)
        }
        "trous" => {
            let n = q.nb_trous();
            rangs_distincts
                && out
                    .iter()
                    .all(|e| e.choix_id.is_none() && e.valeur.is_some() && e.rang <= n)
        }
        "association" => {
            choix_distincts
                && out
                    .iter()
                    .all(|e| e.choix_id.is_some() && e.valeur.is_some())
        }
        "ordre" => {
            let n = q.choix.len() as i16;
            choix_distincts
                && rangs_distincts
                && out
                    .iter()
                    .all(|e| e.choix_id.is_some() && e.valeur.is_none() && e.rang <= n)
        }
        _ => false,
    };
    if !ok {
        return Err(invalide("réponse mal formée pour ce type de question"));
    }
    // Rangs canoniques pour les choix (le rang ne compte que pour l'ordre et les trous).
    if matches!(
        q.type_question.as_str(),
        "choix_unique" | "vrai_faux" | "choix_multiple" | "association"
    ) {
        for (i, e) in out.iter_mut().enumerate() {
            e.rang = (i + 1) as i16;
        }
    }
    Ok(out)
}

/// La correction de la tentative est-elle visible maintenant ? (`question` est traité à part : question par question.)
/// `echeance_passee` : la clôture du ramassage la plus tardive du travail est passée (contre-revue E1), pas la seule
/// échéance de l'élève.
fn correction_visible(mode: &str, terminee: bool, echeance_passee: bool) -> bool {
    match mode {
        "question" | "remise" => terminee,
        "echeance" => terminee && echeance_passee,
        _ => false,
    }
}

impl PgEnt {
    async fn c10_exiger_prof(&self, a: &Acteur<'_>) -> Result<(), EntDbError> {
        if self.cdt_droit_quelconque(a, Action::CahierEcrire).await? {
            Ok(())
        } else {
            Err(EntDbError::Forbidden)
        }
    }

    /// Exercice lisible du professeur : le sien, ou un exercice partagé à une discipline qu'il enseigne aujourd'hui. Sinon
    /// `None` (même réponse qu'un exercice inexistant : la banque privée d'un collègue ne se sonde pas).
    async fn c10_lisible(
        &self,
        a: &Acteur<'_>,
        tx: &mut PgConnection,
        id: Uuid,
    ) -> Result<Option<ExerciceM>, EntDbError> {
        let etab = a.etablissement_id;
        let (ok,): (bool,) = sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM ent_cdt_exercice e WHERE e.etablissement_id = $1 AND e.id = $2
                 AND (e.auteur_user_id = $3
                      OR (e.partage = 'discipline' AND e.archivee_le IS NULL AND EXISTS (
                            SELECT 1 FROM ent_cours c WHERE c.etablissement_id = e.etablissement_id AND c.matiere_id = e.matiere_id
                               AND ent_prof_sur_cours(e.etablissement_id, c.id, $3, ent_aujourdhui_etab($1), false)))))",
        )
        .bind(etab)
        .bind(id)
        .bind(a.user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        if !ok {
            return Ok(None);
        }
        charger_exercice(tx, etab, id).await
    }

    /// Exercice de l'appelant (auteur), non archivé, verrouillé pour l'écriture.
    async fn c10_mien(
        &self,
        a: &Acteur<'_>,
        tx: &mut PgConnection,
        id: Uuid,
    ) -> Result<ExerciceM, EntDbError> {
        let Some(ex) = self.c10_lisible(a, tx, id).await? else {
            return Err(introuvable());
        };
        if ex.row.auteur_user_id != a.user_id {
            return Err(EntDbError::Forbidden);
        }
        if ex.row.archivee {
            return Err(conflit("exercice archivé"));
        }
        sqlx::query(
            "SELECT 1 FROM ent_cdt_exercice WHERE etablissement_id = $1 AND id = $2 FOR UPDATE",
        )
        .bind(a.etablissement_id)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        Ok(ex)
    }

    /// Partage à la discipline : l'auteur doit enseigner la discipline aujourd'hui (même réponse qu'une discipline inconnue).
    async fn c10_controler_discipline(
        &self,
        a: &Acteur<'_>,
        tx: &mut PgConnection,
        b: &ExerciceBody,
    ) -> Result<(), EntDbError> {
        let Some(m) = b.matiere_id else { return Ok(()) };
        let (existe, enseigne): (bool, bool) = sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM ent_matiere WHERE etablissement_id = $1 AND id = $2),
                    EXISTS (SELECT 1 FROM ent_cours c WHERE c.etablissement_id = $1 AND c.matiere_id = $2
                               AND ent_prof_sur_cours($1, c.id, $3, ent_aujourdhui_etab($1), false))",
        )
        .bind(a.etablissement_id)
        .bind(m)
        .bind(a.user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        if !existe || (b.partage == "discipline" && !enseigne) {
            return Err(introuvable());
        }
        Ok(())
    }

    // ───────────────────────────── banque et éditeur ─────────────────────────────

    /// CDT-119 : ma banque, et les exercices partagés à mes disciplines (dernière version de chaque exercice seulement).
    pub async fn cdt_c10_banque(&self, a: &Acteur<'_>) -> Result<BanqueDto, EntDbError> {
        self.c10_exiger_prof(a).await?;
        let etab = a.etablissement_id;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let ids: Vec<(Uuid,)> = sqlx::query_as(
            "SELECT e.id FROM ent_cdt_exercice e
              WHERE e.etablissement_id = $1 AND e.archivee_le IS NULL
                AND NOT EXISTS (SELECT 1 FROM ent_cdt_exercice s WHERE s.etablissement_id = e.etablissement_id AND s.parent_id = e.id)
                AND (e.auteur_user_id = $2
                     OR (e.partage = 'discipline' AND EXISTS (
                           SELECT 1 FROM ent_cours c WHERE c.etablissement_id = e.etablissement_id AND c.matiere_id = e.matiere_id
                              AND ent_prof_sur_cours(e.etablissement_id, c.id, $2, ent_aujourdhui_etab($1), false))))
              ORDER BY e.modifie_le DESC, e.id LIMIT $3",
        )
        .bind(etab)
        .bind(a.user_id)
        .bind(MAX_BANQUE)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        let mut out = BanqueDto {
            mes: Vec::new(),
            discipline: Vec::new(),
        };
        for (id,) in ids {
            if let Some(ex) = charger_exercice(&mut tx, etab, id).await? {
                let r = resume_dto(&ex, a.user_id);
                if r.mien {
                    out.mes.push(r);
                } else {
                    out.discipline.push(r);
                }
            }
        }
        Ok(out)
    }

    pub async fn cdt_c10_exercice_lire(
        &self,
        a: &Acteur<'_>,
        id: Uuid,
    ) -> Result<ExerciceDto, EntDbError> {
        self.c10_exiger_prof(a).await?;
        let mut tx = TenantTx::begin(self.pool(), a.etablissement_id).await?;
        let ex = self
            .c10_lisible(a, &mut tx, id)
            .await?
            .ok_or_else(introuvable)?;
        Ok(exercice_dto(&ex, a.user_id, false))
    }

    pub async fn cdt_c10_exercice_creer(
        &self,
        a: &Acteur<'_>,
        b: ExerciceBody,
    ) -> Result<ExerciceDto, EntDbError> {
        self.c10_exiger_prof(a).await?;
        let v = valider_exercice(&b)?;
        let etab = a.etablissement_id;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        self.c10_controler_discipline(a, &mut tx, &b).await?;
        let agent = self.c8_agent_du_compte(a, &mut tx).await?;
        let id = Uuid::new_v4();
        self.c10_inserer(&mut tx, a, agent, id, id, None, 1, None, &b, &v)
            .await?;
        let ex = charger_exercice(&mut tx, etab, id)
            .await?
            .ok_or_else(introuvable)?;
        tx.commit().await.map_err(db)?;
        Ok(exercice_dto(&ex, a.user_id, false))
    }

    #[allow(clippy::too_many_arguments)]
    async fn c10_inserer(
        &self,
        tx: &mut PgConnection,
        a: &Acteur<'_>,
        agent: Option<Uuid>,
        id: Uuid,
        racine: Uuid,
        parent: Option<Uuid>,
        version: i32,
        copie_de: Option<Uuid>,
        b: &ExerciceBody,
        v: &ReglagesValides,
    ) -> Result<(), EntDbError> {
        sqlx::query(
            "INSERT INTO ent_cdt_exercice (id, etablissement_id, auteur_user_id, auteur_agent_id, titre, consigne, matiere_id, partage,
                                           tentatives_max, melange, correction, duree_limite_min, racine_id, parent_id, version, copie_de_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
        )
        .bind(id)
        .bind(a.etablissement_id)
        .bind(a.user_id)
        .bind(agent)
        .bind(&v.titre)
        .bind(&v.consigne)
        .bind(b.matiere_id)
        .bind(&b.partage)
        .bind(b.tentatives_max)
        .bind(b.melange)
        .bind(&b.correction)
        .bind(b.duree_limite_min)
        .bind(racine)
        .bind(parent)
        .bind(version)
        .bind(copie_de)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        inserer_questions(tx, a.etablissement_id, id, &v.questions).await
    }

    /// Modifie un exercice (auteur seulement). Figé : une **nouvelle version** est créée (dernière version seulement) et
    /// renvoyée ; les travaux publiés gardent la leur. Non figé : réécrit en place.
    pub async fn cdt_c10_exercice_modifier(
        &self,
        a: &Acteur<'_>,
        id: Uuid,
        b: ExerciceBody,
    ) -> Result<ExerciceDto, EntDbError> {
        self.c10_exiger_prof(a).await?;
        let v = valider_exercice(&b)?;
        let etab = a.etablissement_id;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let ex = self.c10_mien(a, &mut tx, id).await?;
        self.c10_controler_discipline(a, &mut tx, &b).await?;
        let (suivante,): (bool,) = sqlx::query_as("SELECT EXISTS (SELECT 1 FROM ent_cdt_exercice WHERE etablissement_id = $1 AND parent_id = $2)")
            .bind(etab)
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
        if suivante {
            return Err(conflit(
                "une version plus récente existe : modifiez la dernière version",
            ));
        }
        if ex.row.fige {
            let agent = self.c8_agent_du_compte(a, &mut tx).await?;
            let nouvel = Uuid::new_v4();
            self.c10_inserer(
                &mut tx,
                a,
                agent,
                nouvel,
                ex.row.racine_id,
                Some(id),
                ex.row.version + 1,
                ex.row.copie_de_id,
                &b,
                &v,
            )
            .await?;
            let nx = charger_exercice(&mut tx, etab, nouvel)
                .await?
                .ok_or_else(introuvable)?;
            tx.commit().await.map_err(db)?;
            return Ok(exercice_dto(&nx, a.user_id, true));
        }
        for sql in [
            "DELETE FROM ent_cdt_reponse_attendue r USING ent_cdt_question q
              WHERE r.etablissement_id = $1 AND q.etablissement_id = $1 AND q.id = r.question_id AND q.exercice_id = $2",
            "DELETE FROM ent_cdt_choix c USING ent_cdt_question q
              WHERE c.etablissement_id = $1 AND q.etablissement_id = $1 AND q.id = c.question_id AND q.exercice_id = $2",
            "DELETE FROM ent_cdt_question WHERE etablissement_id = $1 AND exercice_id = $2",
        ] {
            sqlx::query(sql).bind(etab).bind(id).execute(&mut *tx).await.map_err(db)?;
        }
        sqlx::query(
            "UPDATE ent_cdt_exercice SET titre = $3, consigne = $4, matiere_id = $5, partage = $6, tentatives_max = $7, melange = $8,
                    correction = $9, duree_limite_min = $10, modifie_le = now()
              WHERE etablissement_id = $1 AND id = $2",
        )
        .bind(etab)
        .bind(id)
        .bind(&v.titre)
        .bind(&v.consigne)
        .bind(b.matiere_id)
        .bind(&b.partage)
        .bind(b.tentatives_max)
        .bind(b.melange)
        .bind(&b.correction)
        .bind(b.duree_limite_min)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        inserer_questions(&mut tx, etab, id, &v.questions).await?;
        let nx = charger_exercice(&mut tx, etab, id)
            .await?
            .ok_or_else(introuvable)?;
        tx.commit().await.map_err(db)?;
        Ok(exercice_dto(&nx, a.user_id, false))
    }

    /// Archive un exercice (auteur) : il quitte la banque ; rien n'est supprimé, les travaux qui l'utilisent le gardent.
    pub async fn cdt_c10_exercice_archiver(
        &self,
        a: &Acteur<'_>,
        id: Uuid,
    ) -> Result<(), EntDbError> {
        self.c10_exiger_prof(a).await?;
        let etab = a.etablissement_id;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        self.c10_mien(a, &mut tx, id).await?;
        sqlx::query("UPDATE ent_cdt_exercice SET archivee_le = now() WHERE etablissement_id = $1 AND id = $2")
            .bind(etab)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(())
    }

    /// Copie un exercice lisible (le mien ou celui d'un collègue de ma discipline) dans ma banque, privé, en version 1.
    pub async fn cdt_c10_exercice_copier(
        &self,
        a: &Acteur<'_>,
        id: Uuid,
    ) -> Result<ExerciceDto, EntDbError> {
        self.c10_exiger_prof(a).await?;
        let etab = a.etablissement_id;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let src = self
            .c10_lisible(a, &mut tx, id)
            .await?
            .ok_or_else(introuvable)?;
        let b = ExerciceBody {
            titre: src.row.titre.clone(),
            consigne: src.row.consigne.clone(),
            matiere_id: src.row.matiere_id,
            partage: "prive".into(),
            tentatives_max: src.row.tentatives_max,
            melange: src.row.melange,
            correction: src.row.correction.clone(),
            duree_limite_min: src.row.duree_limite_min,
            questions: src
                .questions
                .iter()
                .map(|q| QuestionBody {
                    type_question: q.type_question.clone(),
                    enonce: q.enonce.clone(),
                    points: decimal(q.points),
                    explication: q.explication.clone(),
                    facultative: q.facultative,
                    choix: if q.type_question == "vrai_faux" {
                        Vec::new()
                    } else {
                        q.choix
                            .iter()
                            .map(|c| ChoixBody {
                                libelle: c.libelle.clone(),
                                correct: c.correct,
                                apparie: c.apparie.clone(),
                            })
                            .collect()
                    },
                    vrai: if q.type_question == "vrai_faux" {
                        Some(q.choix.iter().any(|c| c.libelle == "Vrai" && c.correct))
                    } else {
                        None
                    },
                    reponses: q
                        .reponses
                        .iter()
                        .map(|(trou, valeur)| ReponseAttendueBody {
                            trou: *trou,
                            valeur: valeur.clone(),
                        })
                        .collect(),
                    tolerance: q.tolerance,
                    casse: q.casse,
                    accents: q.accents,
                })
                .collect(),
        };
        let v = valider_exercice(&b)?;
        let agent = self.c8_agent_du_compte(a, &mut tx).await?;
        let nouvel = Uuid::new_v4();
        self.c10_inserer(&mut tx, a, agent, nouvel, nouvel, None, 1, Some(id), &b, &v)
            .await?;
        let nx = charger_exercice(&mut tx, etab, nouvel)
            .await?
            .ok_or_else(introuvable)?;
        tx.commit().await.map_err(db)?;
        Ok(exercice_dto(&nx, a.user_id, false))
    }

    // ───────────────────────────── CC-64 : corriger un corrigé faux ─────────────────────────────

    /// Rectifie le corrigé d'une version **figée** (auteur seulement) : choix corrects, appariements, réponses acceptées,
    /// tolérance, casse, accents, explication. Les scores **proposés** des tentatives terminées sont recalculés ; la
    /// correction est journalisée. Ce qui a été versé au socle 21 n'est pas touché (CE-82).
    pub async fn cdt_c10_corriger(
        &self,
        a: &Acteur<'_>,
        id: Uuid,
        b: CorrectionBody,
    ) -> Result<CorrectionDto, EntDbError> {
        self.c10_exiger_prof(a).await?;
        let motif = texte_borne(
            &b.motif,
            500,
            true,
            "motif de la correction : 3 à 500 caractères",
        )?;
        if motif.chars().count() < 3 {
            return Err(invalide("motif de la correction : 3 à 500 caractères"));
        }
        if b.questions.is_empty() || b.questions.len() > MAX_QUESTIONS {
            return Err(invalide("indiquez les questions à corriger"));
        }
        let etab = a.etablissement_id;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let ex = self.c10_mien(a, &mut tx, id).await?;
        if !ex.row.fige {
            return Err(conflit("exercice non figé : modifiez-le directement"));
        }
        let mut vues = HashSet::new();
        for c in &b.questions {
            if !vues.insert(c.question_id) {
                return Err(invalide("question citée deux fois"));
            }
            let Some(q) = ex.questions.iter().find(|q| q.id == c.question_id) else {
                return Err(invalide("question inconnue dans cet exercice"));
            };
            if q.type_question == "vrai_faux" {
                if let Some(vrai) = c.vrai {
                    for ch in &q.choix {
                        let correct = (ch.libelle == "Vrai") == vrai;
                        sqlx::query("UPDATE ent_cdt_choix SET correct = $3 WHERE etablissement_id = $1 AND id = $2")
                            .bind(etab)
                            .bind(ch.id)
                            .bind(correct)
                            .execute(&mut *tx)
                            .await
                            .map_err(db)?;
                    }
                }
            }
            for cc in &c.choix {
                if !q.choix.iter().any(|x| x.id == cc.choix_id) || q.type_question == "vrai_faux" {
                    return Err(invalide("choix inconnu pour cette question"));
                }
                let correct = matches!(q.type_question.as_str(), "choix_unique" | "choix_multiple")
                    && cc.correct;
                let apparie = match cc.apparie.as_deref() {
                    Some(x) if q.type_question == "association" => Some(texte_borne(
                        x,
                        500,
                        true,
                        "élément apparié vide ou trop long (500 caractères au plus)",
                    )?),
                    _ => q
                        .choix
                        .iter()
                        .find(|x| x.id == cc.choix_id)
                        .and_then(|x| x.apparie.clone()),
                };
                sqlx::query("UPDATE ent_cdt_choix SET correct = $3, apparie = $4 WHERE etablissement_id = $1 AND id = $2")
                    .bind(etab)
                    .bind(cc.choix_id)
                    .bind(correct)
                    .bind(apparie)
                    .execute(&mut *tx)
                    .await
                    .map_err(db)?;
            }
            if let Some(reps) = &c.reponses {
                let mut v = Vec::new();
                for r in reps {
                    v.push((
                        r.trou,
                        texte_borne(
                            &r.valeur,
                            500,
                            true,
                            "réponse acceptée vide ou trop longue (500 caractères au plus)",
                        )?,
                    ));
                }
                valider_reponses(&q.type_question, &q.enonce, &v)?;
                sqlx::query("DELETE FROM ent_cdt_reponse_attendue WHERE etablissement_id = $1 AND question_id = $2")
                    .bind(etab)
                    .bind(q.id)
                    .execute(&mut *tx)
                    .await
                    .map_err(db)?;
                inserer_reponses(&mut tx, etab, q.id, &v).await?;
            }
            let tolerance = match c.tolerance {
                Some(t)
                    if q.type_question == "numerique"
                        && t.is_finite()
                        && (0.0..1e9).contains(&t) =>
                {
                    Some(t)
                }
                Some(_) => {
                    return Err(invalide(
                        "tolérance : un nombre positif, pour une question numérique",
                    ))
                }
                None => q.tolerance,
            };
            let explication = match c.explication.as_deref() {
                Some(e) => Some(texte_borne(
                    e,
                    4000,
                    false,
                    "explication trop longue (4 000 caractères au plus)",
                )?)
                .filter(|e| !e.is_empty()),
                None => q.explication.clone(),
            };
            sqlx::query(
                "UPDATE ent_cdt_question SET tolerance = $3::float8::numeric, casse = $4, accents = $5, explication = $6
                  WHERE etablissement_id = $1 AND id = $2",
            )
            .bind(etab)
            .bind(q.id)
            .bind(tolerance)
            .bind(c.casse.unwrap_or(q.casse))
            .bind(c.accents.unwrap_or(q.accents))
            .bind(explication)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        // Le corrigé rectifié reste cohérent (un seul bon choix pour un choix unique, etc.).
        let corrige = charger_exercice(&mut tx, etab, id)
            .await?
            .ok_or_else(introuvable)?;
        for q in &corrige.questions {
            let choix: Vec<(String, bool, Option<String>)> = q
                .choix
                .iter()
                .map(|c| (c.libelle.clone(), c.correct, c.apparie.clone()))
                .collect();
            valider_choix(&q.type_question, &choix)?;
        }
        // Contre-revue F3 : numéro relu après le verrou de `c10_mien` (`corrige`, rechargé sous verrou) : deux rectifications
        // successives ne prennent pas le même numéro.
        let version_corrige = corrige.row.version_corrige + 1;
        sqlx::query("UPDATE ent_cdt_exercice SET version_corrige = $3, modifie_le = now() WHERE etablissement_id = $1 AND id = $2")
            .bind(etab)
            .bind(id)
            .bind(version_corrige)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        let mut corrige = corrige;
        corrige.row.version_corrige = version_corrige;
        let tentatives: Vec<(Uuid, Option<i64>)> = sqlx::query_as(
            // Contre-revue M4 (R-C28) : une tentative d'une année gelée (close, ou cahier figé) ne se réécrit pas ; elle garde
            // son score et le numéro du corrigé qui l'a notée. Seules les années ouvertes sont recalculées.
            "SELECT id, (score_propose * 100)::int8 FROM ent_cdt_tentative
              WHERE etablissement_id = $1 AND exercice_id = $2 AND terminee_le IS NOT NULL
                AND NOT ent_cdt_annee_gelee(etablissement_id, ent_cdt_annee_de_travail(etablissement_id, travail_id))
              ORDER BY id FOR UPDATE",
        )
        .bind(etab)
        .bind(id)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        let mut changes = 0;
        for (t, avant) in &tentatives {
            let apres = noter_tentative(&mut tx, etab, &corrige, *t).await?;
            if *avant != Some(apres) {
                changes += 1;
            }
        }
        sqlx::query(
            "INSERT INTO ent_cdt_exercice_correction (id, etablissement_id, exercice_id, version_corrige, motif, par_user_id, tentatives_recalculees)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(Uuid::new_v4())
        .bind(etab)
        .bind(id)
        .bind(version_corrige)
        .bind(&motif)
        .bind(a.user_id)
        .bind(tentatives.len() as i32)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        publier_cdt(
            &mut tx,
            a,
            types::CAHIER_EXERCICE_CORRIGE,
            id,
            None,
            json!({ "exercice_id": id, "version_corrige": version_corrige }),
        )
        .await?;
        tx.commit().await.map_err(db)?;
        Ok(CorrectionDto {
            exercice_id: id,
            version_corrige,
            tentatives_recalculees: tentatives.len() as i32,
            scores_changes: changes,
        })
    }

    // ───────────────────────────── CDT-138 : joindre à un travail ─────────────────────────────

    async fn c10_travail_saisie(
        &self,
        a: &Acteur<'_>,
        travail: Uuid,
    ) -> Result<TravailC5, EntDbError> {
        let etab = a.etablissement_id;
        let t = charger_travail(
            &mut *TenantTx::begin(self.pool(), etab).await?,
            etab,
            travail,
        )
        .await?;
        self.cdt_exiger_saisie(a, t.cours_id, None).await?;
        Ok(t)
    }

    async fn c10_joints(
        &self,
        tx: &mut PgConnection,
        etab: Uuid,
        travail: Uuid,
    ) -> Result<Vec<ExerciceJointDto>, EntDbError> {
        let rows: Vec<(Uuid, i16, String, i32, bool, i64)> = sqlx::query_as(
            "SELECT te.exercice_id, te.ordre, e.titre, e.version, e.fige_le IS NOT NULL,
                    (SELECT count(*) FROM ent_cdt_tentative t WHERE t.etablissement_id = te.etablissement_id
                        AND t.travail_id = te.travail_id AND t.exercice_id = te.exercice_id)
               FROM ent_cdt_travail_exercice te
               JOIN ent_cdt_exercice e ON e.etablissement_id = te.etablissement_id AND e.id = te.exercice_id
              WHERE te.etablissement_id = $1 AND te.travail_id = $2 ORDER BY te.ordre, te.exercice_id",
        )
        .bind(etab)
        .bind(travail)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        Ok(rows
            .into_iter()
            .map(
                |(exercice_id, ordre, titre, version, fige, n)| ExerciceJointDto {
                    exercice_id,
                    ordre,
                    titre,
                    version,
                    fige,
                    nb_tentatives: n as i32,
                },
            )
            .collect())
    }

    /// Exercices joints à un travail (intervenant en saisie du cours).
    pub async fn cdt_c10_joints(
        &self,
        a: &Acteur<'_>,
        travail: Uuid,
    ) -> Result<Vec<ExerciceJointDto>, EntDbError> {
        self.c10_exiger_prof(a).await?;
        let t = self.c10_travail_saisie(a, travail).await?;
        let mut tx = TenantTx::begin(self.pool(), a.etablissement_id).await?;
        self.c10_joints(&mut tx, a.etablissement_id, t.id).await
    }

    /// CDT-138 : fixe la liste ordonnée des exercices d'un travail. On ne joint que ses propres exercices (copier d'abord
    /// celui d'un collègue) ; un exercice déjà passé par un élève ne se retire plus. Joindre à un travail programmé ou publié
    /// fige l'exercice (713).
    pub async fn cdt_c10_joindre(
        &self,
        a: &Acteur<'_>,
        travail: Uuid,
        b: JoindreBody,
    ) -> Result<Vec<ExerciceJointDto>, EntDbError> {
        self.c10_exiger_prof(a).await?;
        if b.exercice_ids.len() > MAX_EXERCICES_TRAVAIL {
            return Err(invalide("20 exercices au plus par travail"));
        }
        if b.exercice_ids.iter().collect::<HashSet<_>>().len() != b.exercice_ids.len() {
            return Err(invalide("exercice cité deux fois"));
        }
        let t = self.c10_travail_saisie(a, travail).await?;
        if t.etat == "retire" {
            return Err(conflit("ce travail a été retiré de la diffusion"));
        }
        let etab = a.etablissement_id;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        exiger_annee_ouverte_tx(&mut tx, etab, t.annee_id).await?;
        sqlx::query(
            "SELECT 1 FROM ent_cdt_travail WHERE etablissement_id = $1 AND id = $2 FOR UPDATE",
        )
        .bind(etab)
        .bind(t.id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        let actuels: Vec<(Uuid, i64)> = sqlx::query_as(
            "SELECT te.exercice_id, (SELECT count(*) FROM ent_cdt_tentative x WHERE x.etablissement_id = te.etablissement_id
                                        AND x.travail_id = te.travail_id AND x.exercice_id = te.exercice_id)
               FROM ent_cdt_travail_exercice te WHERE te.etablissement_id = $1 AND te.travail_id = $2",
        )
        .bind(etab)
        .bind(t.id)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        for (e, n) in &actuels {
            if !b.exercice_ids.contains(e) {
                if *n > 0 {
                    return Err(conflit(
                        "un exercice déjà passé par un élève ne se retire pas du travail",
                    ));
                }
                sqlx::query("DELETE FROM ent_cdt_travail_exercice WHERE etablissement_id = $1 AND travail_id = $2 AND exercice_id = $3")
                    .bind(etab)
                    .bind(t.id)
                    .bind(e)
                    .execute(&mut *tx)
                    .await
                    .map_err(db)?;
            }
        }
        for (i, e) in b.exercice_ids.iter().enumerate() {
            let ordre = (i + 1) as i16;
            if actuels.iter().any(|(x, _)| x == e) {
                sqlx::query("UPDATE ent_cdt_travail_exercice SET ordre = $4 WHERE etablissement_id = $1 AND travail_id = $2 AND exercice_id = $3")
                    .bind(etab)
                    .bind(t.id)
                    .bind(e)
                    .bind(ordre)
                    .execute(&mut *tx)
                    .await
                    .map_err(db)?;
                continue;
            }
            let ex = self
                .c10_lisible(a, &mut tx, *e)
                .await?
                .ok_or_else(introuvable)?;
            if ex.row.auteur_user_id != a.user_id {
                return Err(conflit("joignez votre propre exercice : copiez d'abord celui d'un collègue dans votre banque"));
            }
            if ex.row.archivee {
                return Err(conflit("exercice archivé"));
            }
            sqlx::query(
                "INSERT INTO ent_cdt_travail_exercice (etablissement_id, travail_id, exercice_id, ordre, par_user_id) VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(etab)
            .bind(t.id)
            .bind(e)
            .bind(ordre)
            .bind(a.user_id)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        let out = self.c10_joints(&mut tx, etab, t.id).await?;
        tx.commit().await.map_err(db)?;
        Ok(out)
    }

    // ───────────────────────────── CDT-198 : statistiques ─────────────────────────────

    pub async fn cdt_c10_statistiques(
        &self,
        a: &Acteur<'_>,
        travail: Uuid,
        exercice: Uuid,
    ) -> Result<StatistiquesDto, EntDbError> {
        self.c10_exiger_prof(a).await?;
        let t = self.c10_travail_saisie(a, travail).await?;
        let etab = a.etablissement_id;
        let jour = self.jour_etab(etab).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let ex = self
            .c10_exercice_du_travail(&mut tx, etab, t.id, exercice)
            .await?;
        let tentatives: Vec<(Uuid, Uuid, Option<DateTime<Utc>>, Option<i64>)> = sqlx::query_as(
            "SELECT id, eleve_id, terminee_le, (score_propose * 100)::int8 FROM ent_cdt_tentative
              WHERE etablissement_id = $1 AND travail_id = $2 AND exercice_id = $3 ORDER BY eleve_id, numero",
        )
        .bind(etab)
        .bind(t.id)
        .bind(exercice)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        let terminees: Vec<&(Uuid, Uuid, Option<DateTime<Utc>>, Option<i64>)> =
            tentatives.iter().filter(|x| x.2.is_some()).collect();
        let mut par_question: HashMap<Uuid, (i32, i32, BTreeMap<String, i32>)> = HashMap::new();
        for (tid, ..) in &terminees {
            let reps = reponses_de(&mut tx, etab, *tid).await?;
            for q in &ex.questions {
                let Some(es) = reps.get(&q.id) else { continue };
                let (ok, _) = noter(q, es);
                let entree = par_question.entry(q.id).or_default();
                entree.0 += 1;
                if ok {
                    entree.1 += 1;
                }
                let texte = rendu_reponse(q, es);
                if !texte.is_empty() {
                    *entree.2.entry(texte).or_default() += 1;
                }
            }
        }
        let questions = ex
            .questions
            .iter()
            .map(|q| {
                let (rep, reu, freq) = par_question.remove(&q.id).unwrap_or_default();
                let mut frequentes: Vec<ReponseFrequenteDto> = freq
                    .into_iter()
                    .map(|(reponse, nombre)| ReponseFrequenteDto { reponse, nombre })
                    .collect();
                frequentes.sort_by(|x, y| {
                    y.nombre
                        .cmp(&x.nombre)
                        .then_with(|| x.reponse.cmp(&y.reponse))
                });
                frequentes.truncate(5);
                StatQuestionDto {
                    question_id: q.id,
                    ordre: q.ordre,
                    enonce: q.enonce.clone(),
                    repondues: rep,
                    reussies: reu,
                    taux_reussite: if rep > 0 {
                        Some((reu as f64 * 1000.0 / rep as f64).round() / 10.0)
                    } else {
                        None
                    },
                    frequentes,
                }
            })
            .collect();
        let eleves: Vec<(Uuid, String, String)> = sqlx::query_as(
            "SELECT e.id, e.nom, e.prenom FROM ent_eleve e
              WHERE e.etablissement_id = $1
                AND (EXISTS (SELECT 1 FROM ent_public_cours_jour($1, $3, $2, NULL, e.id, false))
                         AND ($4 = 'cours' OR EXISTS (SELECT 1 FROM ent_cdt_travail_cible k WHERE k.etablissement_id = $1 AND k.travail_id = $5 AND k.eleve_id = e.id))
                     OR EXISTS (SELECT 1 FROM ent_cdt_tentative x WHERE x.etablissement_id = $1 AND x.travail_id = $5 AND x.exercice_id = $6 AND x.eleve_id = e.id))
              ORDER BY e.nom, e.prenom, e.id",
        )
        .bind(etab)
        .bind(t.cours_id)
        .bind(jour)
        .bind(&t.public)
        .bind(t.id)
        .bind(exercice)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        let eleves = eleves
            .into_iter()
            .map(|(eleve_id, nom, prenom)| {
                let siennes: Vec<_> = tentatives.iter().filter(|x| x.1 == eleve_id).collect();
                let scores: Vec<i64> = siennes
                    .iter()
                    .filter(|x| x.2.is_some())
                    .filter_map(|x| x.3)
                    .collect();
                StatEleveDto {
                    eleve_id,
                    nom,
                    prenom,
                    tentatives: siennes.len() as i32,
                    en_cours: siennes.iter().any(|x| x.2.is_none()),
                    meilleur_score: scores.iter().max().map(|s| decimal(*s)),
                    dernier_score: scores.last().map(|s| decimal(*s)),
                }
            })
            .collect();
        let scores: Vec<i64> = terminees.iter().filter_map(|x| x.3).collect();
        Ok(StatistiquesDto {
            travail_id: t.id,
            exercice_id: exercice,
            bareme: decimal(ex.bareme()),
            tentatives_terminees: terminees.len() as i32,
            score_moyen: if scores.is_empty() {
                None
            } else {
                Some((scores.iter().sum::<i64>() as f64 / scores.len() as f64).round() / 100.0)
            },
            questions,
            eleves,
        })
    }

    /// Les tentatives d'un élève à un exercice d'un travail, avec ses réponses et leur correction (intervenant en saisie).
    pub async fn cdt_c10_tentatives_eleve(
        &self,
        a: &Acteur<'_>,
        travail: Uuid,
        exercice: Uuid,
        eleve: Uuid,
    ) -> Result<Vec<TentativeProfDto>, EntDbError> {
        self.c10_exiger_prof(a).await?;
        let t = self.c10_travail_saisie(a, travail).await?;
        let etab = a.etablissement_id;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let ex = self
            .c10_exercice_du_travail(&mut tx, etab, t.id, exercice)
            .await?;
        let rows: Vec<TentativeRow> = sqlx::query_as(&format!(
            "{SELECT_TENTATIVE} AND travail_id = $2 AND exercice_id = $3 AND eleve_id = $4 ORDER BY numero"
        ))
        .bind(etab)
        .bind(t.id)
        .bind(exercice)
        .bind(eleve)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        let mut out = Vec::new();
        for r in rows {
            let reps = reponses_de(&mut tx, etab, r.id).await?;
            let corrections = ex
                .questions
                .iter()
                .filter_map(|q| reps.get(&q.id).map(|es| correction_dto(q, es, true)))
                .collect();
            out.push(TentativeProfDto {
                id: r.id,
                numero: r.numero,
                commencee_le: r.commencee_le,
                terminee_le: r.terminee_le,
                terminee_par: r.terminee_par.clone(),
                duree_accordee_min: r.duree_accordee_min,
                score_propose: r.score_propose.map(decimal),
                bareme: r.bareme.map(decimal),
                version_corrige: r.version_corrige,
                reponses: saisies_dto(&reps),
                corrections,
            });
        }
        Ok(out)
    }

    async fn c10_exercice_du_travail(
        &self,
        tx: &mut PgConnection,
        etab: Uuid,
        travail: Uuid,
        exercice: Uuid,
    ) -> Result<ExerciceM, EntDbError> {
        let (joint,): (bool,) = sqlx::query_as(
            "SELECT EXISTS (SELECT 1 FROM ent_cdt_travail_exercice WHERE etablissement_id = $1 AND travail_id = $2 AND exercice_id = $3)",
        )
        .bind(etab)
        .bind(travail)
        .bind(exercice)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        if !joint {
            return Err(introuvable());
        }
        charger_exercice(tx, etab, exercice)
            .await?
            .ok_or_else(introuvable)
    }

    // ───────────────────────────── CDT-173 : passation (élève) ─────────────────────────────

    /// L'élève du compte (seul un élève passe un exercice : ni la famille, ni un personnel).
    async fn c10_eleve(&self, a: &Acteur<'_>) -> Result<Uuid, EntDbError> {
        if Role::parse(a.role) != Some(Role::Eleve) {
            return Err(EntDbError::Forbidden);
        }
        self.eleve_du_compte(a).await?.ok_or(EntDbError::Forbidden)
    }

    /// Le travail existe pour cet élève : publié, visible à `maintenant`, dans son public. Sinon introuvable (pas de sondage).
    async fn c10_travail_eleve(
        &self,
        tx: &mut PgConnection,
        etab: Uuid,
        travail: Uuid,
        eleve: Uuid,
        maintenant: DateTime<Utc>,
    ) -> Result<TravailC5, EntDbError> {
        let t = charger_travail(tx, etab, travail).await?;
        let jour: chrono::NaiveDate = sqlx::query_scalar("SELECT ent_aujourdhui_etab($1)")
            .bind(etab)
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
        let visible = t.etat == "publie" && t.visible_a.is_some_and(|v| v <= maintenant);
        if !visible || !eleve_dans_public(tx, etab, &t, eleve, jour).await? {
            return Err(introuvable());
        }
        Ok(t)
    }

    /// Exercices d'un travail, côté élève : titre, barème, tentatives faites, durée accordée (sans motif).
    pub async fn cdt_c10_passation(
        &self,
        a: &Acteur<'_>,
        travail: Uuid,
        maintenant: DateTime<Utc>,
    ) -> Result<Vec<ExerciceEleveDto>, EntDbError> {
        let eleve = self.c10_eleve(a).await?;
        let etab = a.etablissement_id;
        let jour = self.jour_etab(etab).await?;
        let amenagements = self.cdt_amenagements_utiles(etab, &[eleve], jour).await?;
        let pct = majoration(&amenagements, eleve);
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let t = self
            .c10_travail_eleve(&mut tx, etab, travail, eleve, maintenant)
            .await?;
        let (_, cloture, _) = echeances_de(&mut tx, etab, &t, eleve).await?;
        let joints: Vec<(Uuid, i16)> = sqlx::query_as(
            "SELECT exercice_id, ordre FROM ent_cdt_travail_exercice WHERE etablissement_id = $1 AND travail_id = $2 ORDER BY ordre, exercice_id",
        )
        .bind(etab)
        .bind(t.id)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        let mut out = Vec::new();
        for (e, ordre) in joints {
            let ex = charger_exercice(&mut tx, etab, e)
                .await?
                .ok_or_else(introuvable)?;
            let rows: Vec<TentativeRow> = sqlx::query_as(&format!("{SELECT_TENTATIVE} AND travail_id = $2 AND exercice_id = $3 AND eleve_id = $4 ORDER BY numero"))
                .bind(etab)
                .bind(t.id)
                .bind(e)
                .bind(eleve)
                .fetch_all(&mut *tx)
                .await
                .map_err(db)?;
            let ouverte = rows.iter().find(|r| r.terminee_le.is_none()).map(|r| r.id);
            let faites = rows.len() as i32;
            out.push(ExerciceEleveDto {
                exercice_id: e,
                ordre,
                titre: ex.row.titre.clone(),
                consigne: ex.row.consigne.clone(),
                nb_questions: ex.questions.len() as i32,
                bareme: decimal(ex.bareme()),
                tentatives_max: ex.row.tentatives_max,
                tentatives_faites: faites,
                duree_accordee_min: duree_accordee(ex.row.duree_limite_min, pct),
                correction: ex.row.correction.clone(),
                tentative_ouverte_id: ouverte,
                dernier_score: rows
                    .iter()
                    .rev()
                    .find(|r| r.terminee_le.is_some())
                    .and_then(|r| r.score_propose)
                    .map(decimal),
                peut_commencer: ouverte.is_some()
                    || (faites < i32::from(ex.row.tentatives_max) && maintenant <= cloture),
            });
        }
        Ok(out)
    }

    /// Commence une tentative, ou reprend la tentative ouverte (CC-66, CC-67). Une tentative dont le temps est écoulé est
    /// d'abord close.
    pub async fn cdt_c10_commencer(
        &self,
        a: &Acteur<'_>,
        travail: Uuid,
        exercice: Uuid,
        appareil: Uuid,
        maintenant: DateTime<Utc>,
    ) -> Result<TentativeEleveDto, EntDbError> {
        let eleve = self.c10_eleve(a).await?;
        let etab = a.etablissement_id;
        let jour = self.jour_etab(etab).await?;
        let amenagements = self.cdt_amenagements_utiles(etab, &[eleve], jour).await?;
        let pct = majoration(&amenagements, eleve);
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let t = self
            .c10_travail_eleve(&mut tx, etab, travail, eleve, maintenant)
            .await?;
        exiger_annee_ouverte_tx(&mut tx, etab, t.annee_id).await?;
        let ex = self
            .c10_exercice_du_travail(&mut tx, etab, t.id, exercice)
            .await?;
        // CC-67 : une seule tentative ouverte ; le verrou du lien sérialise deux appareils qui commencent en même temps.
        sqlx::query("SELECT 1 FROM ent_cdt_travail_exercice WHERE etablissement_id = $1 AND travail_id = $2 AND exercice_id = $3 FOR UPDATE")
            .bind(etab)
            .bind(t.id)
            .bind(exercice)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        let (_, cloture, _) = echeances_de(&mut tx, etab, &t, eleve).await?;
        let ouverte: Option<TentativeRow> = sqlx::query_as(&format!(
            "{SELECT_TENTATIVE} AND travail_id = $2 AND exercice_id = $3 AND eleve_id = $4 AND terminee_le IS NULL FOR UPDATE"
        ))
        .bind(etab)
        .bind(t.id)
        .bind(exercice)
        .bind(eleve)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        if let Some(o) = ouverte {
            if self
                .c10_expirer(&mut tx, a, eleve, etab, &ex, &o, cloture, maintenant)
                .await?
                .is_none()
            {
                // Reprise : crédit de coupure (CC-66), jeton transféré au nouvel appareil (CC-67).
                let reprise = o.appareil != appareil;
                let credit = if o.fin_prevue_le.is_some() {
                    credit_coupure(
                        (maintenant - o.dernier_signe_le).num_seconds(),
                        i64::from(o.credit_coupure_s),
                        reprise,
                        o.duree_accordee_min,
                    )
                } else {
                    0
                };
                sqlx::query(
                    "UPDATE ent_cdt_tentative SET appareil = $3, reprises = reprises + CASE WHEN $4 THEN 1 ELSE 0 END,
                            credit_coupure_s = credit_coupure_s + $5, fin_prevue_le = fin_prevue_le + make_interval(secs => $5),
                            dernier_signe_le = $6
                      WHERE etablissement_id = $1 AND id = $2",
                )
                .bind(etab)
                .bind(o.id)
                .bind(appareil)
                .bind(reprise)
                .bind(credit as i32)
                .bind(maintenant)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
                let dto = self
                    .c10_tentative_dto(&mut tx, etab, &t, &ex, o.id, eleve, reprise, maintenant)
                    .await?;
                tx.commit().await.map_err(db)?;
                return Ok(dto);
            }
        }
        if maintenant > cloture {
            return Err(conflit(
                "le ramassage de ce travail est clos : l'exercice ne se passe plus",
            ));
        }
        let (faites,): (i64,) = sqlx::query_as("SELECT count(*) FROM ent_cdt_tentative WHERE etablissement_id = $1 AND travail_id = $2 AND exercice_id = $3 AND eleve_id = $4")
            .bind(etab)
            .bind(t.id)
            .bind(exercice)
            .bind(eleve)
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
        if faites >= i64::from(ex.row.tentatives_max) {
            return Err(conflit("toutes les tentatives permises ont été faites"));
        }
        let duree = duree_accordee(ex.row.duree_limite_min, pct);
        let fin = duree.map(|d| maintenant + Duration::minutes(i64::from(d)));
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO ent_cdt_tentative (id, etablissement_id, exercice_id, travail_id, eleve_id, numero, commencee_le, duree_accordee_min,
                                            fin_prevue_le, dernier_signe_le, appareil)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $7, $10)",
        )
        .bind(id)
        .bind(etab)
        .bind(exercice)
        .bind(t.id)
        .bind(eleve)
        .bind((faites + 1) as i16)
        .bind(maintenant)
        .bind(duree)
        .bind(fin)
        .bind(appareil)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        let dto = self
            .c10_tentative_dto(&mut tx, etab, &t, &ex, id, eleve, false, maintenant)
            .await?;
        tx.commit().await.map_err(db)?;
        Ok(dto)
    }

    /// Clôt une tentative ouverte dont le temps (ou le ramassage) est écoulé. Renvoie la fin retenue si elle a été close.
    #[allow(clippy::too_many_arguments)]
    async fn c10_expirer(
        &self,
        tx: &mut PgConnection,
        a: &Acteur<'_>,
        eleve: Uuid,
        etab: Uuid,
        ex: &ExerciceM,
        o: &TentativeRow,
        cloture: DateTime<Utc>,
        maintenant: DateTime<Utc>,
    ) -> Result<Option<DateTime<Utc>>, EntDbError> {
        if o.terminee_le.is_some() {
            return Ok(o.terminee_le);
        }
        let (fin, par) = match o.fin_prevue_le {
            Some(f) if f <= maintenant && f <= cloture => (f, "temps"),
            _ if cloture < maintenant => (cloture, "echeance"),
            _ => return Ok(None),
        };
        let fin = fin.max(o.commencee_le);
        sqlx::query("UPDATE ent_cdt_tentative SET terminee_le = $3, terminee_par = $4 WHERE etablissement_id = $1 AND id = $2")
            .bind(etab)
            .bind(o.id)
            .bind(fin)
            .bind(par)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        noter_tentative(tx, etab, ex, o.id).await?;
        // Contre-revue F2 : la clôture par le temps ou le ramassage publie le même événement qu'une remise.
        publier_cdt(
            tx,
            a,
            types::CAHIER_TENTATIVE_TERMINEE,
            o.id,
            Some(eleve),
            json!({ "travail_id": o.travail_id, "exercice_id": o.exercice_id, "tentative_id": o.id }),
        )
        .await?;
        Ok(Some(fin))
    }

    /// Tentative de l'élève du compte, verrouillée, avec son travail et son exercice. Introuvable sinon.
    async fn c10_tentative_eleve(
        &self,
        tx: &mut PgConnection,
        etab: Uuid,
        eleve: Uuid,
        id: Uuid,
    ) -> Result<(TentativeRow, TravailC5, ExerciceM), EntDbError> {
        let r: TentativeRow = sqlx::query_as(&format!(
            "{SELECT_TENTATIVE} AND id = $2 AND eleve_id = $3 FOR UPDATE"
        ))
        .bind(etab)
        .bind(id)
        .bind(eleve)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?
        .ok_or_else(introuvable)?;
        let t = charger_travail(tx, etab, r.travail_id).await?;
        let ex = charger_exercice(tx, etab, r.exercice_id)
            .await?
            .ok_or_else(introuvable)?;
        Ok((r, t, ex))
    }

    /// Lecture d'une tentative par son élève (sujet, réponses, temps restant, score et corrections permises). Une tentative
    /// dont le temps est écoulé est close à cette occasion.
    pub async fn cdt_c10_tentative_lire(
        &self,
        a: &Acteur<'_>,
        id: Uuid,
        maintenant: DateTime<Utc>,
    ) -> Result<TentativeEleveDto, EntDbError> {
        let eleve = self.c10_eleve(a).await?;
        let etab = a.etablissement_id;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let (r, t, ex) = self.c10_tentative_eleve(&mut tx, etab, eleve, id).await?;
        if r.terminee_le.is_none() {
            let (_, cloture, _) = echeances_de(&mut tx, etab, &t, eleve).await?;
            self.c10_expirer(&mut tx, a, eleve, etab, &ex, &r, cloture, maintenant)
                .await?;
        }
        let dto = self
            .c10_tentative_dto(&mut tx, etab, &t, &ex, r.id, eleve, false, maintenant)
            .await?;
        tx.commit().await.map_err(db)?;
        Ok(dto)
    }

    /// Enregistre la réponse à une question (au fil de l'eau, CC-66). Seul l'appareil qui tient la tentative écrit (CC-67).
    /// En mode « après chaque question », la correction de cette question est rendue, et la réponse ne se change plus (CC-85).
    pub async fn cdt_c10_repondre(
        &self,
        a: &Acteur<'_>,
        id: Uuid,
        question: Uuid,
        b: ReponseBody,
        maintenant: DateTime<Utc>,
    ) -> Result<ReponseEnregistreeDto, EntDbError> {
        let eleve = self.c10_eleve(a).await?;
        let etab = a.etablissement_id;
        let jour = self.jour_etab(etab).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let (r, t, ex) = self.c10_tentative_eleve(&mut tx, etab, eleve, id).await?;
        if r.terminee_le.is_some() {
            return Err(conflit(
                "tentative terminée : les réponses ne changent plus",
            ));
        }
        let (_, cloture, _) = echeances_de(&mut tx, etab, &t, eleve).await?;
        if self
            .c10_expirer(&mut tx, a, eleve, etab, &ex, &r, cloture, maintenant)
            .await?
            .is_some()
        {
            tx.commit().await.map_err(db)?;
            return Err(conflit(
                "le temps est écoulé : la tentative est close avec les réponses déjà enregistrées",
            ));
        }
        if r.appareil != b.appareil {
            return Err(conflit("tentative reprise sur un autre appareil : continuez sur celui-ci ou reprenez-la ici"));
        }
        // Contre-revue F1 : un travail retiré de la diffusion, ou un élève sorti de son public, ne s'écrit plus (la lecture
        // de ses propres réponses reste ; la remise aussi, qui ne fait que clore).
        if t.etat != "publie" || !eleve_dans_public(&mut tx, etab, &t, eleve, jour).await? {
            return Err(conflit(
                "ce travail n'est plus diffusé pour vous : l'exercice ne se passe plus",
            ));
        }
        let q = ex
            .questions
            .iter()
            .find(|q| q.id == question)
            .ok_or_else(introuvable)?;
        let elems = valider_elements(q, &b.elements)?;
        let existante: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM ent_cdt_tentative_reponse WHERE etablissement_id = $1 AND tentative_id = $2 AND question_id = $3")
            .bind(etab)
            .bind(r.id)
            .bind(q.id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
        if ex.row.correction == "question" && existante.is_some() {
            return Err(conflit(
                "cette question est déjà corrigée : sa réponse ne change plus",
            ));
        }
        let reponse = match existante {
            Some((rid,)) => {
                sqlx::query("UPDATE ent_cdt_tentative_reponse SET repondue_le = $3 WHERE etablissement_id = $1 AND id = $2")
                    .bind(etab)
                    .bind(rid)
                    .bind(maintenant)
                    .execute(&mut *tx)
                    .await
                    .map_err(db)?;
                sqlx::query("DELETE FROM ent_cdt_tentative_element WHERE etablissement_id = $1 AND reponse_id = $2")
                    .bind(etab)
                    .bind(rid)
                    .execute(&mut *tx)
                    .await
                    .map_err(db)?;
                rid
            }
            None => {
                let rid = Uuid::new_v4();
                sqlx::query(
                    "INSERT INTO ent_cdt_tentative_reponse (id, etablissement_id, tentative_id, question_id, repondue_le) VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(rid)
                .bind(etab)
                .bind(r.id)
                .bind(q.id)
                .bind(maintenant)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
                rid
            }
        };
        for e in &elems {
            sqlx::query(
                "INSERT INTO ent_cdt_tentative_element (id, etablissement_id, reponse_id, rang, choix_id, valeur) VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(Uuid::new_v4())
            .bind(etab)
            .bind(reponse)
            .bind(e.rang)
            .bind(e.choix_id)
            .bind(&e.valeur)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        sqlx::query("UPDATE ent_cdt_tentative SET dernier_signe_le = $3 WHERE etablissement_id = $1 AND id = $2")
            .bind(etab)
            .bind(r.id)
            .bind(maintenant)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(ReponseEnregistreeDto {
            question_id: q.id,
            enregistree_le: maintenant,
            // CC-85, et contre-revue M1 : le corrigé de la question n'accompagne son verdict qu'à la dernière tentative.
            correction: (ex.row.correction == "question")
                .then(|| correction_dto(q, &elems, r.numero >= ex.row.tentatives_max)),
        })
    }

    /// Termine la tentative (l'élève remet) : correction par le serveur, score proposé.
    pub async fn cdt_c10_terminer(
        &self,
        a: &Acteur<'_>,
        id: Uuid,
        appareil: Uuid,
        maintenant: DateTime<Utc>,
    ) -> Result<TentativeEleveDto, EntDbError> {
        let eleve = self.c10_eleve(a).await?;
        let etab = a.etablissement_id;
        let mut tx = TenantTx::begin(self.pool(), etab).await?;
        let (r, t, ex) = self.c10_tentative_eleve(&mut tx, etab, eleve, id).await?;
        if r.terminee_le.is_some() {
            return Err(conflit("tentative déjà terminée"));
        }
        let (_, cloture, _) = echeances_de(&mut tx, etab, &t, eleve).await?;
        let expiree = self
            .c10_expirer(&mut tx, a, eleve, etab, &ex, &r, cloture, maintenant)
            .await?
            .is_some();
        if !expiree {
            if r.appareil != appareil {
                return Err(conflit("tentative reprise sur un autre appareil : terminez-la sur celui-ci ou reprenez-la ici"));
            }
            sqlx::query("UPDATE ent_cdt_tentative SET terminee_le = $3, terminee_par = 'eleve', dernier_signe_le = $3 WHERE etablissement_id = $1 AND id = $2")
                .bind(etab)
                .bind(r.id)
                .bind(maintenant)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
            noter_tentative(&mut tx, etab, &ex, r.id).await?;
            // (Close par le temps : l'événement est déjà parti de `c10_expirer`.)
            publier_cdt(
                &mut tx,
                a,
                types::CAHIER_TENTATIVE_TERMINEE,
                r.id,
                Some(eleve),
                json!({ "travail_id": t.id, "exercice_id": ex.row.id, "tentative_id": r.id }),
            )
            .await?;
        }
        let dto = self
            .c10_tentative_dto(&mut tx, etab, &t, &ex, r.id, eleve, false, maintenant)
            .await?;
        tx.commit().await.map_err(db)?;
        Ok(dto)
    }

    #[allow(clippy::too_many_arguments)]
    async fn c10_tentative_dto(
        &self,
        tx: &mut PgConnection,
        etab: Uuid,
        t: &TravailC5,
        ex: &ExerciceM,
        id: Uuid,
        eleve: Uuid,
        reprise: bool,
        maintenant: DateTime<Utc>,
    ) -> Result<TentativeEleveDto, EntDbError> {
        let r: TentativeRow = sqlx::query_as(&format!("{SELECT_TENTATIVE} AND id = $2"))
            .bind(etab)
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
        let reps = reponses_de(tx, etab, id).await?;
        let (_, cloture, _) = echeances_de(tx, etab, t, eleve).await?;
        let terminee = r.terminee_le.is_some();
        // Contre-revue M1 : le corrigé complet ne sort que lorsque l'élève ne peut plus rien passer de cet exercice (toutes
        // ses tentatives faites et closes, ou ramassage clos) ; avant, le verdict seul (`correcte`, `points`).
        let (faites, ouvertes): (i64, i64) = sqlx::query_as(
            "SELECT count(*), count(*) FILTER (WHERE terminee_le IS NULL) FROM ent_cdt_tentative
              WHERE etablissement_id = $1 AND travail_id = $2 AND exercice_id = $3 AND eleve_id = $4",
        )
        .bind(etab)
        .bind(r.travail_id)
        .bind(r.exercice_id)
        .bind(eleve)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        let plus_rien_a_passer =
            maintenant > cloture || (faites >= i64::from(ex.row.tentatives_max) && ouvertes == 0);
        // Contre-revue E1 : en mode « après l'échéance », le corrigé attend la clôture du ramassage la plus tardive du
        // travail (délais individuels compris) : plus personne ne peut alors commencer ni écrire.
        let echeance_passee = if ex.row.correction == "echeance" {
            maintenant > cloture_la_plus_tardive(tx, etab, t).await?
        } else {
            false
        };
        let corrections: Vec<CorrectionQuestionDto> =
            if ex.row.correction == "question" && !terminee {
                // CC-85 : la correction d'une question n'est servie qu'une fois l'élève y a répondu ; son corrigé, à la
                // dernière tentative seulement (M1).
                let derniere = r.numero >= ex.row.tentatives_max;
                ex.questions
                    .iter()
                    .filter_map(|q| reps.get(&q.id).map(|es| correction_dto(q, es, derniere)))
                    .collect()
            } else if correction_visible(&ex.row.correction, terminee, echeance_passee) {
                // (Mode « echeance » : la clôture la plus tardive passée, celle de l'élève l'est aussi.)
                ex.questions
                    .iter()
                    .map(|q| {
                        correction_dto(
                            q,
                            reps.get(&q.id).map(Vec::as_slice).unwrap_or(&[]),
                            plus_rien_a_passer,
                        )
                    })
                    .collect()
            } else {
                Vec::new()
            };
        Ok(TentativeEleveDto {
            id: r.id,
            travail_id: r.travail_id,
            exercice_id: r.exercice_id,
            titre: ex.row.titre.clone(),
            consigne: ex.row.consigne.clone(),
            numero: r.numero,
            commencee_le: r.commencee_le,
            terminee_le: r.terminee_le,
            terminee_par: r.terminee_par.clone(),
            fin_prevue_le: r.fin_prevue_le,
            secondes_restantes: if terminee {
                None
            } else {
                r.fin_prevue_le
                    .map(|f| (f - maintenant).num_seconds().max(0))
            },
            reprise,
            questions: sujet(ex, r.id),
            reponses: saisies_dto(&reps),
            score_propose: if terminee {
                r.score_propose.map(decimal)
            } else {
                None
            },
            bareme: decimal(ex.bareme()),
            correction: ex.row.correction.clone(),
            corrections,
        })
    }
}

/// Clôture du ramassage la plus tardive d'un travail, tous élèves confondus : la clôture fixée du travail, sinon l'échéance
/// effective la plus tardive (échéance du travail ou dernier délai individuel de chaque élève) plus le délai de ramassage de
/// l'année (S20-09, 14 jours par défaut). Contre-revue E1 : un élève à délai prolongé peut encore commencer jusque-là.
async fn cloture_la_plus_tardive(
    tx: &mut PgConnection,
    etab: Uuid,
    t: &TravailC5,
) -> Result<DateTime<Utc>, EntDbError> {
    sqlx::query_scalar(
        "SELECT COALESCE($3::timestamptz,
                GREATEST($5::timestamptz,
                         COALESCE((SELECT max(d.echeance_le) FROM (
                                     SELECT DISTINCT ON (x.eleve_id) x.echeance_le FROM ent_cdt_echeance_eleve x
                                      WHERE x.etablissement_id = $1 AND x.travail_id = $2
                                      ORDER BY x.eleve_id, x.cree_le DESC, x.id DESC) d), $5::timestamptz))
                + make_interval(days => COALESCE(
                    (SELECT r.cloture_ramassage_jours FROM ent_cdt_reglage r
                      WHERE r.etablissement_id = $1 AND r.annee_id = $4), 14)))",
    )
    .bind(etab)
    .bind(t.id)
    .bind(t.cloture_ramassage_le)
    .bind(t.annee_id)
    .bind(t.echeance_le)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)
}

/// Crédit de coupure d'une reprise (CC-66), en secondes. Contre-revue M2, défaut prudent (D-069) en attendant un vrai signe
/// de vie de l'écran (C11) : `dernier_signe_le` n'avance qu'aux enregistrements, un silence sur le même appareil n'est donc
/// pas une coupure démontrée. Seule une reprise sur un **autre** appareil est créditée, au-delà du seuil, dans la limite de
/// 10 minutes par tentative et de la moitié de la durée accordée.
fn credit_coupure(ecart_s: i64, deja_s: i64, autre_appareil: bool, duree_min: Option<i16>) -> i64 {
    if !autre_appareil || ecart_s <= SEUIL_COUPURE_S {
        return 0;
    }
    let plafond = duree_min.map_or(CREDIT_COUPURE_MAX_S, |d| {
        CREDIT_COUPURE_MAX_S.min(i64::from(d) * 60 / 2)
    });
    ecart_s.min(plafond - deja_s).max(0)
}

/// Pourcentage de temps majoré de l'élève (fait utile du socle 35, jamais le motif). `None` (contre-revue M5) : temps
/// majoré sans pourcentage connu, aucun temps limité ne lui est imposé (§15 : jamais de chronomètre sans la majoration).
fn majoration(
    amenagements: &HashMap<Uuid, Vec<crate::cahier_amenagements::AmenagementUtile>>,
    eleve: Uuid,
) -> Option<i16> {
    match amenagements
        .get(&eleve)
        .and_then(|l| l.iter().find(|x| x.code == "temps_majore"))
    {
        None => Some(0),
        Some(x) => x.valeur_pct.map(|p| p.max(0)),
    }
}

/// Durée accordée : le temps limité majoré du pourcentage de l'élève, arrondi à la minute supérieure (CC-65). Sans
/// pourcentage connu (`None`), pas de temps limité.
fn duree_accordee(limite: Option<i16>, pct: Option<i16>) -> Option<i16> {
    limite.zip(pct).map(|(d, pct)| {
        let d = i32::from(d);
        let m = (d * (100 + i32::from(pct)) + 99) / 100;
        m.clamp(1, 720) as i16
    })
}

/// Rendu textuel d'une réponse (statistiques : réponses fréquentes, sans nom).
fn rendu_reponse(q: &QuestionM, es: &[Elem]) -> String {
    let libelle = |c: Option<Uuid>| {
        c.and_then(|c| q.choix.iter().find(|x| x.id == c))
            .map(|x| x.libelle.clone())
            .unwrap_or_default()
    };
    match q.type_question.as_str() {
        "choix_unique" | "vrai_faux" | "choix_multiple" => {
            let mut l: Vec<String> = es.iter().map(|e| libelle(e.choix_id)).collect();
            l.sort();
            l.join(" ; ")
        }
        "ordre" => {
            let mut v: Vec<&Elem> = es.iter().collect();
            v.sort_by_key(|e| e.rang);
            v.iter()
                .map(|e| libelle(e.choix_id))
                .collect::<Vec<_>>()
                .join(" → ")
        }
        "association" => {
            let mut l: Vec<String> = es
                .iter()
                .map(|e| {
                    format!(
                        "{} ↔ {}",
                        libelle(e.choix_id),
                        e.valeur.clone().unwrap_or_default()
                    )
                })
                .collect();
            l.sort();
            l.join(" ; ")
        }
        _ => {
            let mut v: Vec<&Elem> = es.iter().collect();
            v.sort_by_key(|e| e.rang);
            v.iter()
                .filter_map(|e| e.valeur.as_deref())
                .map(|s| normaliser(s, q.casse, q.accents))
                .collect::<Vec<_>>()
                .join(" | ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(type_question: &str, enonce: &str, points: i64) -> QuestionM {
        QuestionM {
            id: Uuid::new_v4(),
            ordre: 1,
            type_question: type_question.into(),
            enonce: enonce.into(),
            points,
            explication: None,
            facultative: false,
            tolerance: None,
            casse: false,
            accents: false,
            choix: Vec::new(),
            reponses: Vec::new(),
        }
    }

    fn choix(ordre: i16, libelle: &str, correct: bool, apparie: Option<&str>) -> ChoixM {
        ChoixM {
            id: Uuid::new_v4(),
            ordre,
            libelle: libelle.into(),
            correct,
            apparie: apparie.map(str::to_string),
        }
    }

    fn val(rang: i16, v: &str) -> Elem {
        Elem {
            rang,
            choix_id: None,
            valeur: Some(v.into()),
        }
    }

    fn ch(rang: i16, c: Uuid) -> Elem {
        Elem {
            rang,
            choix_id: Some(c),
            valeur: None,
        }
    }

    #[test]
    fn normalisation_casse_accents_espaces_apostrophes() {
        assert_eq!(normaliser("  Élève   d’Été ", false, false), "eleve d'ete");
        assert_eq!(normaliser("Élève", true, false), "Eleve");
        assert_eq!(normaliser("Élève", false, true), "élève");
        assert_eq!(normaliser("Cœur", false, false), "coeur");
    }

    #[test]
    fn reponse_courte_et_numerique() {
        let mut c = q("courte", "Capitale ?", 200);
        c.reponses = vec![(1, "Paris".into()), (1, "Lutèce".into())];
        assert_eq!(noter(&c, &[val(1, " paris ")]), (true, 200));
        assert_eq!(noter(&c, &[val(1, "lutece")]), (true, 200));
        assert_eq!(noter(&c, &[val(1, "Lyon")]), (false, 0));
        assert_eq!(noter(&c, &[]), (false, 0));
        c.accents = true;
        assert_eq!(noter(&c, &[val(1, "lutece")]), (false, 0));
        let mut n = q("numerique", "π ?", 100);
        n.reponses = vec![(1, "3,14".into())];
        n.tolerance = Some(0.01);
        assert_eq!(noter(&n, &[val(1, "3.15")]), (true, 100));
        assert_eq!(noter(&n, &[val(1, "3,1")]), (false, 0));
        assert_eq!(noter(&n, &[val(1, "trois")]), (false, 0));
    }

    #[test]
    fn choix_unique_multiple_et_vrai_faux() {
        let mut u = q("choix_unique", "?", 100);
        u.choix = vec![choix(1, "A", false, None), choix(2, "B", true, None)];
        assert_eq!(noter(&u, &[ch(1, u.choix[1].id)]), (true, 100));
        assert_eq!(noter(&u, &[ch(1, u.choix[0].id)]), (false, 0));
        let mut m = q("choix_multiple", "?", 300);
        m.choix = vec![
            choix(1, "A", true, None),
            choix(2, "B", true, None),
            choix(3, "C", false, None),
        ];
        assert_eq!(
            noter(&m, &[ch(1, m.choix[0].id), ch(2, m.choix[1].id)]),
            (true, 300)
        );
        // Tout ou rien : un bon choix oublié, ou un mauvais ajouté, vaut 0.
        assert_eq!(noter(&m, &[ch(1, m.choix[0].id)]), (false, 0));
        assert_eq!(
            noter(
                &m,
                &[
                    ch(1, m.choix[0].id),
                    ch(2, m.choix[1].id),
                    ch(3, m.choix[2].id)
                ]
            ),
            (false, 0)
        );
    }

    #[test]
    fn trous_association_ordre_au_prorata() {
        let mut t = q("trous", "Le [[1]] boit du [[2]].", 200);
        t.reponses = vec![(1, "chat".into()), (2, "lait".into())];
        assert_eq!(trous_de(&t.enonce), vec![1, 2]);
        assert_eq!(noter(&t, &[val(1, "Chat"), val(2, "lait")]), (true, 200));
        assert_eq!(noter(&t, &[val(1, "chat"), val(2, "eau")]), (false, 100));
        let mut a = q("association", "?", 300);
        a.choix = vec![
            choix(1, "France", false, Some("Paris")),
            choix(2, "Italie", false, Some("Rome")),
            choix(3, "Espagne", false, Some("Madrid")),
        ];
        let e = vec![
            Elem {
                rang: 1,
                choix_id: Some(a.choix[0].id),
                valeur: Some("Paris".into()),
            },
            Elem {
                rang: 2,
                choix_id: Some(a.choix[1].id),
                valeur: Some("Madrid".into()),
            },
        ];
        assert_eq!(noter(&a, &e), (false, 100));
        let mut o = q("ordre", "?", 100);
        o.choix = vec![choix(1, "un", false, None), choix(2, "deux", false, None)];
        assert_eq!(
            noter(&o, &[ch(1, o.choix[0].id), ch(2, o.choix[1].id)]),
            (true, 100)
        );
        assert_eq!(
            noter(&o, &[ch(1, o.choix[1].id), ch(2, o.choix[0].id)]),
            (false, 0)
        );
    }

    #[test]
    fn le_sujet_ne_porte_jamais_le_corrige_et_l_ordre_est_toujours_melange() {
        let mut o = q("ordre", "Rangez", 100);
        o.choix = vec![
            choix(1, "un", false, None),
            choix(2, "deux", false, None),
            choix(3, "trois", false, None),
        ];
        let mut a = q("association", "Associez", 100);
        a.choix = vec![
            choix(1, "France", false, Some("Paris")),
            choix(2, "Italie", false, Some("Rome")),
        ];
        let ex = ExerciceM {
            row: ExerciceRow {
                id: Uuid::new_v4(),
                auteur_user_id: Uuid::new_v4(),
                titre: "t".into(),
                consigne: String::new(),
                matiere_id: None,
                partage: "prive".into(),
                tentatives_max: 1,
                melange: false,
                correction: "remise".into(),
                duree_limite_min: None,
                racine_id: Uuid::new_v4(),
                parent_id: None,
                version: 1,
                copie_de_id: None,
                fige: true,
                version_corrige: 1,
                archivee: false,
                modifie_le: Utc::now(),
                auteur: "x".into(),
            },
            questions: vec![o.clone(), a],
        };
        for _ in 0..20 {
            let s = sujet(&ex, Uuid::new_v4());
            let ordre: Vec<Uuid> = s[0].choix.iter().map(|c| c.id).collect();
            assert_ne!(ordre, o.choix.iter().map(|c| c.id).collect::<Vec<_>>());
            assert_eq!(
                s[1].propositions,
                vec!["Paris".to_string(), "Rome".to_string()]
            );
            let json = serde_json::to_string(&s).unwrap();
            assert!(
                !json.contains("correct") && !json.contains("apparie"),
                "{json}"
            );
        }
    }

    #[test]
    fn temps_majore_arrondi_a_la_minute_superieure() {
        assert_eq!(duree_accordee(Some(20), Some(33)), Some(27));
        assert_eq!(duree_accordee(Some(30), Some(0)), Some(30));
        assert_eq!(duree_accordee(None, Some(33)), None);
    }

    /// Contre-revue M5 : un temps majoré sans pourcentage connu supprime le chronomètre (§15), il ne vaut pas 0 %.
    #[test]
    fn temps_majore_sans_pourcentage_pas_de_chronometre() {
        use crate::cahier_amenagements::AmenagementUtile;
        let (x, y, z) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let mut am = HashMap::new();
        am.insert(
            x,
            vec![AmenagementUtile {
                code: "temps_majore".into(),
                valeur_pct: None,
            }],
        );
        am.insert(
            y,
            vec![AmenagementUtile {
                code: "temps_majore".into(),
                valeur_pct: Some(33),
            }],
        );
        assert_eq!(majoration(&am, x), None);
        assert_eq!(majoration(&am, y), Some(33));
        assert_eq!(majoration(&am, z), Some(0));
        assert_eq!(
            duree_accordee(Some(20), majoration(&am, x)),
            None,
            "temps majoré sans pourcentage : pas de chronomètre"
        );
        assert_eq!(duree_accordee(Some(20), majoration(&am, z)), Some(20));
    }

    /// Contre-revue M3 : à deux éléments, le sujet ne sert pas toujours l'inverse de l'ordre attendu.
    #[test]
    fn ordre_a_deux_elements_les_deux_ordres_sont_servis() {
        let mut o = q("ordre", "Rangez", 100);
        o.choix = vec![choix(1, "un", false, None), choix(2, "deux", false, None)];
        let ex = ExerciceM {
            row: ExerciceRow {
                id: Uuid::new_v4(),
                auteur_user_id: Uuid::new_v4(),
                titre: "t".into(),
                consigne: String::new(),
                matiere_id: None,
                partage: "prive".into(),
                tentatives_max: 1,
                melange: false,
                correction: "remise".into(),
                duree_limite_min: None,
                racine_id: Uuid::new_v4(),
                parent_id: None,
                version: 1,
                copie_de_id: None,
                fige: true,
                version_corrige: 1,
                archivee: false,
                modifie_le: Utc::now(),
                auteur: "x".into(),
            },
            questions: vec![o.clone()],
        };
        let attendu: Vec<Uuid> = o.choix.iter().map(|c| c.id).collect();
        let (mut droit, mut inverse) = (0, 0);
        for _ in 0..40 {
            let s = sujet(&ex, Uuid::new_v4());
            let servi: Vec<Uuid> = s[0].choix.iter().map(|c| c.id).collect();
            if servi == attendu {
                droit += 1;
            } else {
                inverse += 1;
            }
        }
        assert!(droit > 0 && inverse > 0, "droit {droit}, inverse {inverse}");
    }

    /// Contre-revue M2 : seule une reprise sur un autre appareil est créditée, plafonnée à 10 minutes et à la moitié de la
    /// durée accordée.
    #[test]
    fn credit_de_coupure_seulement_sur_un_autre_appareil_et_plafonne() {
        assert_eq!(
            credit_coupure(9 * 60, 0, false, Some(10)),
            0,
            "même appareil"
        );
        assert_eq!(credit_coupure(30, 0, true, Some(10)), 0, "sous le seuil");
        assert_eq!(credit_coupure(4 * 60, 0, true, Some(10)), 4 * 60);
        assert_eq!(
            credit_coupure(9 * 60, 0, true, Some(10)),
            5 * 60,
            "moitié de la durée"
        );
        assert_eq!(credit_coupure(7 * 60, 4 * 60, true, Some(10)), 60);
        assert_eq!(credit_coupure(30 * 60, 0, true, Some(60)), 600);
        assert_eq!(credit_coupure(30 * 60, 600, true, Some(60)), 0);
    }

    /// Contre-revue M1 : une correction incomplète ne porte que le verdict.
    #[test]
    fn correction_incomplete_sans_rien_du_corrige() {
        let mut u = q("choix_unique", "?", 100);
        u.explication = Some("Parce que.".into());
        u.choix = vec![choix(1, "A", false, None), choix(2, "B", true, None)];
        let c = correction_dto(&u, &[ch(1, u.choix[0].id)], false);
        assert!(!c.correcte && !c.complete);
        assert!(c.choix_corrects.is_empty() && c.explication.is_none());
        let json = serde_json::to_string(&c).unwrap();
        assert!(!json.contains(&u.choix[1].id.to_string()) && !json.contains("Parce que"));
        let c = correction_dto(&u, &[ch(1, u.choix[0].id)], true);
        assert_eq!(
            (c.complete, c.choix_corrects.clone()),
            (true, vec![u.choix[1].id])
        );
    }
}
