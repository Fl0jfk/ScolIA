//! Accueil, sorties et sûreté (socle 14), lot AC4a « alerte de mise en sûreté et appel d'urgence » : déclencher et lever
//! une alerte (confinement, évacuation, intrusion ; réelle ou exercice), l'appel d'urgence de chaque adulte, la situation
//! en direct, et le port `PortAlerte` que l'accueil des portails consomme (socle 29).
//!
//! Règles (`docs/socles/14_ACCUEIL_SURETE.md` §5) :
//! * **R-AC9** une seule alerte ouverte à la fois par établissement ; la consigne officielle est fixée par le serveur
//!   selon le type (« EXERCICE » en tête pour un exercice) ; la précision de la direction est visible de tous ;
//! * **R-AC10** une alerte ne se supprime jamais ; la levée (une fois, avec un bilan sans nom) est la seule modification ;
//! * **R-AC11** tout adulte du personnel signale l'effectif de son groupe, les élèves manquants (identifiants), les
//!   blessés et son besoin ; son dernier appel fait foi, les précédents restent (ajout seul) ;
//! * **R-AC12** la situation (appels, totaux, visiteurs, internat) est réservée à `accueil.alerte` ; la liste nominative
//!   des visiteurs exige en plus `accueil.visiteurs` ; la lecture est journalisée ;
//! * **R-AC13** les événements portent des codes et des effectifs, jamais un nom, un lieu ni un identifiant d'élève.
//!
//! Chaque fonction `*_a` reçoit l'instant : aucun test ne dépend de l'heure réelle.

use crate::finances::publier;
use crate::internat_nuit::{conflit, db, refus};
use crate::outbox::Causalite;
use crate::portail_modes::{AlerteEnCours, Futur, PortAlerte};
use crate::service::{EntDbError, PgEnt};
use crate::tenant_tx::TenantTx;
use chrono::{DateTime, Utc};
use ent_auth::Action;
use ent_events::{types, AggregateKind};
use ent_types::accueil_alerte::*;
use ent_types::portail::EleveEnCharge;
use serde_json::json;
use uuid::Uuid;

pub const TYPES_ALERTE: [&str; 3] = ["confinement", "evacuation", "intrusion"];
pub const BESOINS: [&str; 3] = ["rien", "aide", "secours"];
/// Nombre maximal d'alertes rendues par l'historique.
pub const HISTORIQUE_MAX: i64 = 50;
const EFFECTIF_MAX: i16 = 500;

/// Consigne officielle d'un type d'alerte (texte fixe : jamais saisi, donc jamais détourné).
pub fn consigne_officielle(type_alerte: &str, exercice: bool) -> Option<String> {
    let c = match type_alerte {
        "confinement" => {
            "Mise en sûreté : restez à l'intérieur, fermez portes et fenêtres, éloignez-vous des ouvertures, gardez le calme \
             et suivez les consignes de l'établissement."
        }
        "evacuation" => {
            "Évacuation : quittez les locaux dans le calme avec votre groupe et rejoignez le point de rassemblement."
        }
        "intrusion" => {
            "Alerte intrusion : échappez-vous si le chemin est sûr, sinon enfermez-vous et barricadez-vous, éteignez les \
             lumières, silence et téléphones muets ; attendez les forces de l'ordre."
        }
        _ => return None,
    };
    Some(if exercice { format!("EXERCICE. {c}") } else { c.to_string() })
}

fn texte_opt(v: &Option<String>, max: usize, msg: &'static str) -> Result<Option<String>, EntDbError> {
    match v.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(t) if t.chars().count() > max || t.chars().any(|c| c.is_control() && c != '\n') => Err(refus(msg)),
        Some(t) => Ok(Some(t.to_string())),
    }
}

/// Totaux de derniers appels (un par adulte).
pub fn totaux(appels: &[AppelUrgenceDto]) -> AppelsTotauxDto {
    let mut t = AppelsTotauxDto { adultes_ayant_signale: i32::try_from(appels.len()).unwrap_or(i32::MAX), ..Default::default() };
    for a in appels {
        t.presents += i32::from(a.nb_presents);
        t.manquants += i32::from(a.nb_manquants);
        t.blesses += i32::from(a.nb_blesses);
        match a.besoin.as_str() {
            "secours" => t.besoin_secours += 1,
            "aide" => t.besoin_aide += 1,
            _ => {}
        }
    }
    t
}

#[derive(sqlx::FromRow)]
struct LigneAlerte {
    id: Uuid,
    #[sqlx(rename = "type")]
    type_alerte: String,
    exercice: bool,
    consigne: String,
    precision_texte: Option<String>,
    declenchee_le: DateTime<Utc>,
    declenchee_par: Uuid,
    levee_le: Option<DateTime<Utc>>,
    levee_par: Option<Uuid>,
    bilan: Option<String>,
}

const COLONNES_ALERTE: &str =
    "id, type, exercice, consigne, precision_texte, declenchee_le, declenchee_par, levee_le, levee_par, bilan";

impl From<LigneAlerte> for AlerteDto {
    fn from(l: LigneAlerte) -> Self {
        AlerteDto {
            id: l.id,
            type_alerte: l.type_alerte,
            exercice: l.exercice,
            consigne: l.consigne,
            precision: l.precision_texte,
            declenchee_le: l.declenchee_le,
            declenchee_par: l.declenchee_par,
            levee_le: l.levee_le,
            levee_par: l.levee_par,
            bilan: l.bilan,
        }
    }
}

#[derive(sqlx::FromRow)]
struct LigneAppel {
    id: Uuid,
    user_id: Uuid,
    lieu: String,
    nb_presents: i16,
    nb_manquants: i16,
    nb_blesses: i16,
    besoin: String,
    signale_le: DateTime<Utc>,
}

async fn appels_derniers(
    tx: &mut TenantTx<'_>,
    etab: Uuid,
    alerte: Uuid,
    user: Option<Uuid>,
) -> Result<Vec<AppelUrgenceDto>, EntDbError> {
    let lignes: Vec<LigneAppel> = sqlx::query_as(
        "SELECT DISTINCT ON (user_id) id, user_id, lieu, nb_presents, nb_manquants, nb_blesses, besoin, signale_le \
           FROM ent_accueil_alerte_appel WHERE etablissement_id = $1 AND alerte_id = $2 \
            AND ($3::uuid IS NULL OR user_id = $3) \
          ORDER BY user_id, signale_le DESC, cree_le DESC, id",
    )
    .bind(etab)
    .bind(alerte)
    .bind(user)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let ids: Vec<Uuid> = lignes.iter().map(|l| l.id).collect();
    let manquants: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT appel_id, eleve_id FROM ent_accueil_alerte_manquant WHERE etablissement_id = $1 \
            AND appel_id = ANY($2) ORDER BY cree_le, id",
    )
    .bind(etab)
    .bind(&ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut res: Vec<AppelUrgenceDto> = lignes
        .into_iter()
        .map(|l| AppelUrgenceDto {
            id: l.id,
            user_id: l.user_id,
            lieu: l.lieu,
            nb_presents: l.nb_presents,
            nb_manquants: l.nb_manquants,
            manquants: manquants.iter().filter(|(a, _)| *a == l.id).map(|(_, e)| *e).collect(),
            nb_blesses: l.nb_blesses,
            besoin: l.besoin,
            signale_le: l.signale_le,
        })
        .collect();
    // Les groupes qui demandent du secours d'abord, puis ceux qui ont des manquants, puis l'ordre d'arrivée.
    res.sort_by_key(|a| {
        let rang = match a.besoin.as_str() {
            "secours" => 0,
            "aide" => 1,
            _ => 2,
        };
        (rang, std::cmp::Reverse(a.nb_manquants > 0), a.signale_le)
    });
    Ok(res)
}

/// `verrou` : `""` (lecture), `" FOR SHARE"` (un appel : plusieurs adultes en même temps, mais jamais pendant la levée) ou
/// `" FOR UPDATE"` (déclenchement, levée).
async fn alerte_ouverte(tx: &mut TenantTx<'_>, etab: Uuid, verrou: &str) -> Result<Option<LigneAlerte>, EntDbError> {
    sqlx::query_as(&format!(
        "SELECT {COLONNES_ALERTE} FROM ent_accueil_alerte WHERE etablissement_id = $1 AND levee_le IS NULL{verrou}"
    ))
    .bind(etab)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)
}

impl PgEnt {
    /// Déclenche une alerte (R-AC9). Refusée si une alerte est déjà ouverte.
    pub async fn declencher_alerte_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        b: &AlerteDeclenchementDto,
        maintenant: DateTime<Utc>,
    ) -> Result<AlerteDto, EntDbError> {
        self.fin_exiger(etab, actor, role, Action::AccueilAlerte).await?;
        if !TYPES_ALERTE.contains(&b.type_alerte.as_str()) {
            return Err(refus("type d'alerte inconnu (confinement, evacuation, intrusion)"));
        }
        let consigne = consigne_officielle(&b.type_alerte, b.exercice).ok_or_else(|| refus("type d'alerte inconnu"))?;
        let precision = texte_opt(&b.precision, 200, "précision invalide (200 caractères au plus, sans caractère de contrôle)")?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        if alerte_ouverte(&mut tx, etab, " FOR UPDATE").await?.is_some() {
            return Err(conflit("une alerte est déjà en cours : la lever avant d'en déclencher une autre"));
        }
        let id = Uuid::new_v4();
        let ligne: LigneAlerte = sqlx::query_as(&format!(
            "INSERT INTO ent_accueil_alerte (id, etablissement_id, type, exercice, consigne, precision_texte, \
               declenchee_le, declenchee_par) VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING {COLONNES_ALERTE}"
        ))
        .bind(id)
        .bind(etab)
        .bind(&b.type_alerte)
        .bind(b.exercice)
        .bind(&consigne)
        .bind(&precision)
        .bind(maintenant)
        .bind(actor)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| {
            // Deux déclenchements simultanés : le second heurte l'index unique des alertes ouvertes.
            if e.as_database_error().and_then(|d| d.constraint()) == Some("ent_accueil_alerte_ouverte_uq") {
                conflit("une alerte est déjà en cours : la lever avant d'en déclencher une autre")
            } else {
                db(e)
            }
        })?;
        publier(
            &mut tx,
            etab,
            types::ACCUEIL_ALERTE_DECLENCHEE,
            AggregateKind::Accueil,
            id,
            None,
            json!({ "type": b.type_alerte, "exercice": b.exercice, "precision": precision.is_some() }),
            Some(actor),
            Causalite::default(),
        )
        .await?;
        tx.commit().await.map_err(db)?;
        Ok(ligne.into())
    }

    /// Lève l'alerte en cours (R-AC10), avec un bilan facultatif sans nom.
    pub async fn lever_alerte_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        b: &AlerteLeveeDto,
        maintenant: DateTime<Utc>,
    ) -> Result<AlerteDto, EntDbError> {
        self.fin_exiger(etab, actor, role, Action::AccueilAlerte).await?;
        let bilan = texte_opt(&b.bilan, 2000, "bilan invalide (2000 caractères au plus)")?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let ouverte = alerte_ouverte(&mut tx, etab, " FOR UPDATE")
            .await?
            .ok_or_else(|| conflit("aucune alerte en cours"))?;
        if maintenant < ouverte.declenchee_le {
            return Err(refus("la levée ne peut pas précéder le déclenchement"));
        }
        let nb_adultes: i64 = sqlx::query_scalar(
            "SELECT count(DISTINCT user_id) FROM ent_accueil_alerte_appel WHERE etablissement_id = $1 AND alerte_id = $2",
        )
        .bind(etab)
        .bind(ouverte.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        let ligne: LigneAlerte = sqlx::query_as(&format!(
            "UPDATE ent_accueil_alerte SET levee_le = $3, levee_par = $4, bilan = $5 \
              WHERE etablissement_id = $1 AND id = $2 RETURNING {COLONNES_ALERTE}"
        ))
        .bind(etab)
        .bind(ouverte.id)
        .bind(maintenant)
        .bind(actor)
        .bind(&bilan)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        publier(
            &mut tx,
            etab,
            types::ACCUEIL_ALERTE_LEVEE,
            AggregateKind::Accueil,
            ouverte.id,
            None,
            json!({
                "type": ouverte.type_alerte, "exercice": ouverte.exercice,
                "duree_minutes": (maintenant - ouverte.declenchee_le).num_minutes(), "adultes_ayant_signale": nb_adultes,
            }),
            Some(actor),
            Causalite::default(),
        )
        .await?;
        tx.commit().await.map_err(db)?;
        Ok(ligne.into())
    }

    /// Appel d'urgence d'un adulte sur l'alerte en cours (R-AC11). Les élèves manquants doivent être de l'établissement.
    pub async fn signaler_appel_urgence_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        b: &AppelUrgenceSaisieDto,
        maintenant: DateTime<Utc>,
    ) -> Result<AppelUrgenceDto, EntDbError> {
        self.fin_exiger(etab, actor, role, Action::AccueilAppelUrgence).await?;
        let lieu = b.lieu.trim();
        if lieu.is_empty() || lieu.chars().count() > 80 || lieu.chars().any(char::is_control) {
            return Err(refus("lieu invalide (1 à 80 caractères)"));
        }
        for n in [b.nb_presents, b.nb_manquants, b.nb_blesses] {
            if !(0..=EFFECTIF_MAX).contains(&n) {
                return Err(refus("effectif invalide (0 à 500)"));
            }
        }
        if !BESOINS.contains(&b.besoin.as_str()) {
            return Err(refus("besoin inconnu (rien, aide, secours)"));
        }
        let mut ids = b.manquants.clone();
        ids.sort();
        ids.dedup();
        if ids.len() != b.manquants.len() {
            return Err(refus("un élève manquant est indiqué deux fois"));
        }
        if i64::try_from(ids.len()).unwrap_or(i64::MAX) > i64::from(b.nb_manquants) {
            return Err(refus("plus d'élèves manquants identifiés que de manquants annoncés"));
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let ouverte = alerte_ouverte(&mut tx, etab, " FOR SHARE")
            .await?
            .ok_or_else(|| conflit("aucune alerte en cours"))?;
        if !ids.is_empty() {
            let connus: i64 = sqlx::query_scalar("SELECT count(*) FROM ent_eleve WHERE etablissement_id = $1 AND id = ANY($2)")
                .bind(etab)
                .bind(&ids)
                .fetch_one(&mut *tx)
                .await
                .map_err(db)?;
            if usize::try_from(connus).ok() != Some(ids.len()) {
                return Err(refus("élève manquant inconnu de l'établissement"));
            }
        }
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO ent_accueil_alerte_appel (id, etablissement_id, alerte_id, user_id, lieu, nb_presents, \
               nb_manquants, nb_blesses, besoin, signale_le) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
        )
        .bind(id)
        .bind(etab)
        .bind(ouverte.id)
        .bind(actor)
        .bind(lieu)
        .bind(b.nb_presents)
        .bind(b.nb_manquants)
        .bind(b.nb_blesses)
        .bind(&b.besoin)
        .bind(maintenant)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        for e in &ids {
            sqlx::query("INSERT INTO ent_accueil_alerte_manquant (id, etablissement_id, appel_id, eleve_id) VALUES ($1,$2,$3,$4)")
                .bind(Uuid::new_v4())
                .bind(etab)
                .bind(id)
                .bind(e)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
        }
        publier(
            &mut tx,
            etab,
            types::ACCUEIL_ALERTE_APPEL,
            AggregateKind::Accueil,
            ouverte.id,
            None,
            json!({
                "presents": b.nb_presents, "manquants": b.nb_manquants, "blesses": b.nb_blesses, "besoin": b.besoin,
            }),
            Some(actor),
            Causalite::default(),
        )
        .await?;
        tx.commit().await.map_err(db)?;
        Ok(AppelUrgenceDto {
            id,
            user_id: actor,
            lieu: lieu.to_string(),
            nb_presents: b.nb_presents,
            nb_manquants: b.nb_manquants,
            manquants: ids,
            nb_blesses: b.nb_blesses,
            besoin: b.besoin.clone(),
            signale_le: maintenant,
        })
    }

    /// Ce que voit tout adulte : la consigne de l'alerte en cours et son propre dernier appel. `None` sans alerte.
    pub async fn mon_appel_urgence_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
    ) -> Result<Option<MonAppelDto>, EntDbError> {
        self.fin_exiger(etab, actor, role, Action::AccueilAppelUrgence).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let Some(a) = alerte_ouverte(&mut tx, etab, "").await? else {
            return Ok(None);
        };
        let mon = appels_derniers(&mut tx, etab, a.id, Some(actor)).await?.into_iter().next();
        tx.commit().await.map_err(db)?;
        Ok(Some(MonAppelDto { alerte: a.into(), mon_appel: mon }))
    }

    /// Situation en direct de l'alerte ouverte (R-AC12). Lecture journalisée. `None` sans alerte.
    pub async fn situation_alerte_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        maintenant: DateTime<Utc>,
    ) -> Result<Option<AlerteSituationDto>, EntDbError> {
        self.fin_exiger(etab, actor, role, Action::AccueilAlerte).await?;
        let liste_visiteurs = self.a_action_etablissement(etab, actor, role, Action::AccueilVisiteurs).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let Some(a) = alerte_ouverte(&mut tx, etab, "").await? else {
            return Ok(None);
        };
        let appels = appels_derniers(&mut tx, etab, a.id, None).await?;
        // R-AC6 : visiteurs et accompagnants sur site (même règle que le registre : moins de 18 h, départ non enregistré).
        let sur_site: Vec<(i16,)> = sqlx::query_as(
            "SELECT nb_accompagnants FROM ent_accueil_visite WHERE etablissement_id = $1 AND depart_le IS NULL \
                AND arrivee_le <= $2 AND arrivee_le > $2 - make_interval(hours => $3)",
        )
        .bind(etab)
        .bind(maintenant)
        .bind(i32::try_from(crate::accueil_ac0::VISITE_OUVERTE_MAX_HEURES).unwrap_or(18))
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        let visiteurs_personnes: i32 = sur_site.iter().map(|(n,)| 1 + i32::from(*n)).sum();
        sqlx::query("INSERT INTO ent_accueil_lecture (id, etablissement_id, user_id, objet, a) VALUES ($1,$2,$3,'alerte',$4)")
            .bind(Uuid::new_v4())
            .bind(etab)
            .bind(actor)
            .bind(maintenant)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)?;
        let visiteurs = if liste_visiteurs && visiteurs_personnes > 0 {
            self.visiteurs_presents_a(etab, actor, role, maintenant).await?.visites
        } else {
            Vec::new()
        };
        // Internat : le port est celui du socle 41 (identifiants seulement). Une panne ne bloque pas la situation.
        let internat = match self.presents_par_zone_ppms_a(etab, maintenant).await {
            Ok(zones) => {
                let n = |f: fn(&ent_types::internat_securite::PresentsZonePpmsDto) -> usize| -> i32 {
                    i32::try_from(zones.iter().map(f).sum::<usize>()).unwrap_or(i32::MAX)
                };
                Some(InternatSituationDto {
                    presents: n(|z| z.presents.len()),
                    a_chercher: n(|z| z.a_chercher.len()),
                    infirmerie: n(|z| z.infirmerie.len()),
                })
            }
            Err(_) => None,
        };
        Ok(Some(AlerteSituationDto {
            produite_le: maintenant,
            alerte: a.into(),
            totaux: totaux(&appels),
            appels,
            visiteurs_personnes,
            visiteurs,
            internat,
        }))
    }

    /// Historique des alertes (les plus récentes d'abord) : sert de base aux comptes rendus d'exercice (AC5).
    pub async fn lister_alertes_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
    ) -> Result<Vec<AlerteDto>, EntDbError> {
        self.fin_exiger(etab, actor, role, Action::AccueilAlerte).await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let l: Vec<LigneAlerte> = sqlx::query_as(&format!(
            "SELECT {COLONNES_ALERTE} FROM ent_accueil_alerte WHERE etablissement_id = $1 \
             ORDER BY declenchee_le DESC LIMIT {HISTORIQUE_MAX}"
        ))
        .bind(etab)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        tx.commit().await.map_err(db)?;
        Ok(l.into_iter().map(AlerteDto::from).collect())
    }
}

/// Le port du socle 29 : l'accueil des portails lit la consigne de l'alerte en cours (R-AC9). La liste « élèves en
/// charge » viendra de l'appel du socle 12 (lot suivant) : vide ici.
impl PortAlerte for PgEnt {
    fn alerte_en_cours(&self, etab: Uuid) -> Futur<'_, Result<Option<AlerteEnCours>, EntDbError>> {
        Box::pin(async move {
            let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
            let l = alerte_ouverte(&mut tx, etab, "").await?;
            tx.commit().await.map_err(db)?;
            Ok(l.map(|l| AlerteEnCours {
                consigne: match l.precision_texte {
                    Some(p) => format!("{} {p}", l.consigne),
                    None => l.consigne,
                },
            }))
        })
    }

    fn eleves_en_charge(&self, _: Uuid, _: Uuid) -> Futur<'_, Result<Vec<EleveEnCharge>, EntDbError>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consignes() {
        assert!(consigne_officielle("confinement", false).unwrap().starts_with("Mise en sûreté"));
        assert!(consigne_officielle("evacuation", true).unwrap().starts_with("EXERCICE. Évacuation"));
        assert!(consigne_officielle("incendie", false).is_none());
        for t in TYPES_ALERTE {
            assert!(consigne_officielle(t, false).is_some_and(|c| c.chars().count() <= 400));
        }
    }

    #[test]
    fn totaux_derniers_appels() {
        let a = |presents, manquants, blesses, besoin: &str| AppelUrgenceDto {
            id: Uuid::nil(),
            user_id: Uuid::nil(),
            lieu: "x".into(),
            nb_presents: presents,
            nb_manquants: manquants,
            manquants: vec![],
            nb_blesses: blesses,
            besoin: besoin.into(),
            signale_le: chrono::DateTime::UNIX_EPOCH,
        };
        let t = totaux(&[a(25, 1, 0, "rien"), a(10, 0, 2, "secours"), a(12, 0, 0, "aide")]);
        assert_eq!(
            (t.adultes_ayant_signale, t.presents, t.manquants, t.blesses, t.besoin_secours, t.besoin_aide),
            (3, 47, 1, 2, 1, 1)
        );
    }
}
