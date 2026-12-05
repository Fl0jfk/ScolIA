//! Socle 40 (restauration), lot R5, première tranche — les 14 allergènes déclarés par ligne de menu.
//!
//! * règlement (UE) 1169/2011, annexe II : information écrite des 14 allergènes pour les repas servis ;
//! * une déclaration par ligne (entrée, plat, dessert) : allergènes **présents** et **traces possibles** ;
//! * une ligne sans déclaration se lit « non renseigné » (`declare = false`) : jamais « sans allergène » ;
//! * la famille et l'élève ne lisent que les menus **publiés** ; le filtre personnel des familles reste sur
//!   l'appareil (R-RS17) : le serveur ne sait pas ce qu'une famille filtre ;
//! * aucune donnée d'élève ici : ce sont des faits du menu, pas des données de santé.
//!
//! Reste du lot R5 (non fait ici) : plats réutilisables, blocage de la publication tant qu'un allergène est « non
//! renseigné » (R-RS20), contrôles végétarien et fréquences, avis aux familles quand un plat change.

use std::collections::{BTreeMap, HashSet};

use chrono::NaiveDate;
use ent_auth::Role;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::service::{EntDbError, PgEnt, RefusMetier};
use crate::TenantTx;

/// Les 14 allergènes de l'annexe II, par code stable.
pub const ALLERGENES: [&str; 14] = [
    "gluten", "crustaces", "oeufs", "poissons", "arachides", "soja", "lait", "fruits_a_coque", "celeri", "moutarde",
    "sesame", "sulfites", "lupin", "mollusques",
];

pub const LIGNES_MENU: [&str; 3] = ["entree", "plat", "dessert"];

/// Plus longue période demandée en une fois.
const PERIODE_MAX_JOURS: i64 = 93;

fn invalide(msg: &'static str) -> EntDbError {
    EntDbError::Refus(RefusMetier::Invalide, msg)
}

fn db(e: sqlx::Error) -> EntDbError {
    EntDbError::Domain(crate::pg_err::map_sqlx("restauration_r5", e))
}

/// Déclaration saisie pour une ligne.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AllergenesSaisis {
    pub ligne: String,
    #[serde(default)]
    pub presents: Vec<String>,
    #[serde(default)]
    pub traces: Vec<String>,
}

/// Une ligne du menu telle qu'on la lit : `declare = false` veut dire « non renseigné ».
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AllergenesLigne {
    pub ligne: &'static str,
    pub declare: bool,
    pub presents: Vec<String>,
    pub traces: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AllergenesMenu {
    pub menu_id: Uuid,
    pub jour: NaiveDate,
    pub publie: bool,
    pub lignes: Vec<AllergenesLigne>,
}

fn ligne_statique(l: &str) -> &'static str {
    LIGNES_MENU.iter().copied().find(|x| *x == l).unwrap_or("plat")
}

fn controler(s: &AllergenesSaisis) -> Result<(Vec<String>, Vec<String>), EntDbError> {
    if !LIGNES_MENU.contains(&s.ligne.as_str()) {
        return Err(invalide("ligne de menu inconnue (entree, plat ou dessert)"));
    }
    let mut p: Vec<String> = s.presents.clone();
    let mut t: Vec<String> = s.traces.clone();
    p.sort();
    p.dedup();
    t.sort();
    t.dedup();
    if p.iter().chain(t.iter()).any(|a| !ALLERGENES.contains(&a.as_str())) {
        return Err(invalide("allergène inconnu : seuls les 14 allergènes réglementaires se déclarent"));
    }
    if p.iter().any(|a| t.contains(a)) {
        return Err(invalide("un allergène est présent ou en traces, pas les deux"));
    }
    Ok((p, t))
}

impl PgEnt {
    /// Déclare les allergènes des lignes d'un menu (remplace la déclaration des lignes envoyées ; les autres lignes
    /// ne bougent pas). Réservé à la gestion de la restauration. Une ligne vide du menu ne se déclare pas.
    pub async fn menu_allergenes_declarer_for_actor(
        &self,
        etablissement_id: Uuid,
        role: &str,
        acteur: Uuid,
        menu_id: Uuid,
        lignes: Vec<AllergenesSaisis>,
    ) -> Result<AllergenesMenu, EntDbError> {
        if !Self::role_can_manage_repas(role) {
            return Err(EntDbError::Forbidden);
        }
        if lignes.is_empty() || lignes.len() > LIGNES_MENU.len() {
            return Err(invalide("une à trois lignes de menu à déclarer"));
        }
        let mut vus = HashSet::new();
        let mut controlees = Vec::new();
        for s in &lignes {
            if !vus.insert(s.ligne.clone()) {
                return Err(invalide("une même ligne de menu ne se déclare qu'une fois"));
            }
            let (p, t) = controler(s)?;
            controlees.push((s.ligne.clone(), p, t));
        }
        let mut tx = TenantTx::begin(self.pool(), etablissement_id).await.map_err(db)?;
        let menu = sqlx::query(
            "SELECT entree, plat, dessert FROM ent_menu_cantine WHERE etablissement_id = $1 AND id = $2 FOR UPDATE",
        )
        .bind(etablissement_id)
        .bind(menu_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?
        .ok_or(EntDbError::Domain(domain_eleve::DomainError::NotFound))?;
        for (ligne, p, t) in &controlees {
            let texte: String = menu.get(ligne.as_str());
            if texte.trim().is_empty() {
                return Err(invalide("cette ligne du menu est vide : rien à déclarer"));
            }
            sqlx::query(
                "INSERT INTO ent_menu_cantine_allergenes (etablissement_id, menu_id, ligne, presents, traces, declare_par)
                 VALUES ($1, $2, $3, $4, $5, $6)
                 ON CONFLICT (etablissement_id, menu_id, ligne)
                 DO UPDATE SET presents = EXCLUDED.presents, traces = EXCLUDED.traces,
                               declare_par = EXCLUDED.declare_par, declare_le = now()",
            )
            .bind(etablissement_id)
            .bind(menu_id)
            .bind(ligne)
            .bind(p)
            .bind(t)
            .bind(acteur)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        tx.commit().await.map_err(db)?;
        let jour: NaiveDate = {
            let mut tx = TenantTx::begin(self.pool(), etablissement_id).await.map_err(db)?;
            sqlx::query_scalar("SELECT jour FROM ent_menu_cantine WHERE etablissement_id = $1 AND id = $2")
                .bind(etablissement_id)
                .bind(menu_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(db)?
        };
        let mut v = self.menus_allergenes_lire(etablissement_id, jour, jour, false).await?;
        v.retain(|m| m.menu_id == menu_id);
        v.pop().ok_or(EntDbError::Domain(domain_eleve::DomainError::NotFound))
    }

    /// Allergènes des menus d'une période. Le personnel de restauration et de lecture générale lit tout ; une famille
    /// ou un élève ne lit que les menus publiés (même règle que `GET /menus-cantine`).
    pub async fn menus_allergenes_for_actor(
        &self,
        etablissement_id: Uuid,
        role: &str,
        debut: NaiveDate,
        fin: NaiveDate,
    ) -> Result<Vec<AllergenesMenu>, EntDbError> {
        let parsed = Role::parse(role).ok_or(EntDbError::Forbidden)?;
        let staff = Self::role_can_manage_repas(role) || parsed.can_read_all_eleves();
        let famille = matches!(parsed, Role::Parent | Role::Eleve);
        if !staff && !famille {
            return Err(EntDbError::Forbidden);
        }
        if fin < debut || (fin - debut).num_days() > PERIODE_MAX_JOURS {
            return Err(invalide("période : de 1 à 93 jours"));
        }
        self.menus_allergenes_lire(etablissement_id, debut, fin, famille).await
    }

    async fn menus_allergenes_lire(
        &self,
        etablissement_id: Uuid,
        debut: NaiveDate,
        fin: NaiveDate,
        publies_seulement: bool,
    ) -> Result<Vec<AllergenesMenu>, EntDbError> {
        let mut tx = TenantTx::begin(self.pool(), etablissement_id).await.map_err(db)?;
        let menus = sqlx::query(
            "SELECT id, jour, publie, entree, plat, dessert FROM ent_menu_cantine
              WHERE etablissement_id = $1 AND jour BETWEEN $2 AND $3 AND (NOT $4 OR publie)
              ORDER BY jour",
        )
        .bind(etablissement_id)
        .bind(debut)
        .bind(fin)
        .bind(publies_seulement)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        let decl = sqlx::query(
            "SELECT a.menu_id, a.ligne, a.presents, a.traces
               FROM ent_menu_cantine_allergenes a
               JOIN ent_menu_cantine m ON m.etablissement_id = a.etablissement_id AND m.id = a.menu_id
              WHERE a.etablissement_id = $1 AND m.jour BETWEEN $2 AND $3",
        )
        .bind(etablissement_id)
        .bind(debut)
        .bind(fin)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        let mut par_menu: BTreeMap<(Uuid, String), (Vec<String>, Vec<String>)> = BTreeMap::new();
        for r in &decl {
            par_menu.insert((r.get("menu_id"), r.get("ligne")), (r.get("presents"), r.get("traces")));
        }
        let mut out = Vec::new();
        for m in &menus {
            let id: Uuid = m.get("id");
            let mut lignes = Vec::new();
            for l in LIGNES_MENU {
                let texte: String = m.get(l);
                if texte.trim().is_empty() {
                    continue;
                }
                let d = par_menu.get(&(id, l.to_string()));
                lignes.push(AllergenesLigne {
                    ligne: ligne_statique(l),
                    declare: d.is_some(),
                    presents: d.map(|x| x.0.clone()).unwrap_or_default(),
                    traces: d.map(|x| x.1.clone()).unwrap_or_default(),
                });
            }
            out.push(AllergenesMenu { menu_id: id, jour: m.get("jour"), publie: m.get("publie"), lignes });
        }
        Ok(out)
    }
}
