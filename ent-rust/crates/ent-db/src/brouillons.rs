//! Socle 30 (assistant IA), lot CH3 : brouillons d'action, table partagée par l'assistant, la palette (29) et les règles (31)
//! (`30_ASSISTANT_IA.md` §11, §26.2 ; IA_COEUR §6.1). Migration 2602.
//!
//! Cycle : **préparer** (commande, paramètres typés, aperçu rédigé par le socle) → **confirmer** par un geste humain → exécuter
//! par la commande métier. Garanties, toutes vérifiées ici ou par la base :
//! - la confirmation s'applique à l'**empreinte** exacte vue par la personne : un autre état ne se confirme pas (DI-17) ;
//! - seul l'auteur (ou le destinataire d'un brouillon de règle) lit, décoche, confirme ou abandonne ; un autre, même de la
//!   direction, reçoit « introuvable » ;
//! - un brouillon expiré, rejoué ou déjà décidé ne s'exécute pas ; les droits sont **revérifiés** à la confirmation ;
//! - niveau N3 : ré-authentification récente exigée (tant que le témoin n'est pas branché, N3 ne se confirme pas) ;
//! - **aucune commande n'est branchée en CH3** : confirmer un brouillon dont la commande n'a pas d'exécuteur est refusé sans
//!   rien changer. Les socles branchent leurs commandes dans [`executeur`] avec leur simulation.
//! - paramètres, aperçu et empreinte sont figés par la base ; chaque changement d'état laisse un événement (ajout seul).

use chrono::{DateTime, Duration, Utc};
use ent_auth::Action;
use ent_ia::brouillon::{self, Element, Parametre, Valeur, ELEMENTS_MAX, EXPIRATION_MINUTES};
use serde::Serialize;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use crate::champs_chiffres::ChampsSensibles;
use crate::pg_err::map_sqlx;
use crate::sante_s1::{introuvable, refus};
use crate::service::{EntDbError, PgEnt, RefusMetier};
use crate::tenant_tx::TenantTx;

const T_ACTION: &str = "ent_brouillon_action";

fn db(e: sqlx::Error) -> EntDbError {
    EntDbError::Domain(map_sqlx("brouillon", e))
}

fn sceller(c: &ChampsSensibles, table: &str, col: &str, id: Uuid, v: &str) -> Result<String, EntDbError> {
    c.sceller(table, col, id, v).map_err(EntDbError::Domain)
}

fn ouvrir(c: &ChampsSensibles, table: &str, col: &str, id: Uuid, v: &str) -> Result<String, EntDbError> {
    c.ouvrir(table, col, id, v).map_err(EntDbError::Domain)
}

/// Brouillon à préparer. `apercu` est rédigé par le socle propriétaire de la commande, jamais par le modèle.
#[derive(Debug, Clone)]
pub struct NouveauBrouillon {
    /// `assistant` ou `palette` (les règles et contrôles passent par le socle 31).
    pub origine: &'static str,
    pub commande_code: String,
    /// `N1`, `N2` ou `N3`.
    pub niveau: &'static str,
    pub parametres: Vec<Parametre>,
    /// (type, identifiant, aperçu de la ligne) pour un lot décochable.
    pub elements: Vec<(String, Uuid, String)>,
    pub apercu: String,
    pub commentaire_ia: Option<String>,
    pub cle_idempotence: String,
    pub conversation_id: Option<Uuid>,
    pub session_id: Option<Uuid>,
    pub expiration_minutes: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ElementVue {
    pub rang: i16,
    pub objet_type: String,
    pub objet_id: Uuid,
    pub retenu: bool,
    pub motif_ecart: Option<String>,
    pub apercu: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BrouillonVue {
    pub id: Uuid,
    pub origine: String,
    pub commande_code: String,
    pub niveau: String,
    pub etat: String,
    pub empreinte: String,
    pub apercu: String,
    /// Commentaire de l'assistant : affiché à part, marqué comme tel.
    pub commentaire_ia: Option<String>,
    pub expire_le: DateTime<Utc>,
    pub elements: Vec<ElementVue>,
}

/// Commande métier branchée sur les brouillons : `None` tant qu'un socle ne l'a pas branchée.
///
/// Un exécuteur reçoit l'acteur **réel**, son rôle et les éléments retenus ; il refait ses propres contrôles de droits comme
/// la route de l'écran. Les socles ajoutent ici leurs commandes (avec leur simulation) ; rien n'est branché en CH3.
pub(crate) enum Executeur {
    #[cfg(all(test, feature = "labo"))]
    Essai,
}

pub(crate) fn executeur(commande_code: &str) -> Option<Executeur> {
    match commande_code {
        #[cfg(all(test, feature = "labo"))]
        "essai.noop" => Some(Executeur::Essai),
        _ => None,
    }
}

async fn evenement(
    conn: &mut PgConnection,
    etab: Uuid,
    id: Uuid,
    avant: Option<&str>,
    apres: &str,
    par: Option<Uuid>,
    motif: &str,
) -> Result<(), EntDbError> {
    sqlx::query(
        "INSERT INTO ent_brouillon_evenement (id, etablissement_id, brouillon_id, etat_avant, etat_apres, par_user_id, motif)
         VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(Uuid::new_v4())
    .bind(etab)
    .bind(id)
    .bind(avant)
    .bind(apres)
    .bind(par)
    .bind(motif)
    .execute(conn)
    .await
    .map_err(db)?;
    Ok(())
}

async fn changer_etat(
    conn: &mut PgConnection,
    etab: Uuid,
    id: Uuid,
    avant: &str,
    apres: &str,
    par: Option<Uuid>,
    motif: &str,
) -> Result<(), EntDbError> {
    sqlx::query("UPDATE ent_brouillon_action SET etat = $3, modifie_le = now() WHERE etablissement_id = $1 AND id = $2")
        .bind(etab)
        .bind(id)
        .bind(apres)
        .execute(&mut *conn)
        .await
        .map_err(db)?;
    evenement(conn, etab, id, Some(avant), apres, par, motif).await
}

struct Ligne {
    origine: String,
    commande_code: String,
    niveau: String,
    etat: String,
    empreinte: String,
    apercu: String,
    commentaire: Option<String>,
    expire_le: DateTime<Utc>,
    auteur: Option<Uuid>,
    #[allow(dead_code)]
    destinataire: Option<Uuid>,
}

/// Charge un brouillon **que la personne a le droit de voir** (auteur, ou destinataire désigné) ; sinon « introuvable ».
async fn charger(
    conn: &mut PgConnection,
    etab: Uuid,
    id: Uuid,
    user: Uuid,
    verrou: bool,
    c: &ChampsSensibles,
) -> Result<Ligne, EntDbError> {
    let sql = format!(
        "SELECT origine, commande_code, niveau, etat, empreinte, apercu_texte_scelle, commentaire_ia_scelle, expire_le,
                auteur_user_id, destinataire_user_id
           FROM {T_ACTION} WHERE etablissement_id = $1 AND id = $2 {}",
        if verrou { "FOR UPDATE" } else { "" }
    );
    let r = sqlx::query(&sql).bind(etab).bind(id).fetch_optional(&mut *conn).await.map_err(db)?.ok_or_else(introuvable)?;
    let auteur: Option<Uuid> = r.get("auteur_user_id");
    let destinataire: Option<Uuid> = r.get("destinataire_user_id");
    if auteur != Some(user) && destinataire != Some(user) {
        return Err(introuvable());
    }
    let apercu: String = r.get("apercu_texte_scelle");
    let commentaire: Option<String> = r.get("commentaire_ia_scelle");
    Ok(Ligne {
        origine: r.get("origine"),
        commande_code: r.get("commande_code"),
        niveau: r.get("niveau"),
        etat: r.get("etat"),
        empreinte: r.get("empreinte"),
        apercu: ouvrir(c, T_ACTION, "apercu_texte_scelle", id, &apercu)?,
        commentaire: commentaire.map(|v| ouvrir(c, T_ACTION, "commentaire_ia_scelle", id, &v)).transpose()?,
        expire_le: r.get("expire_le"),
        auteur,
        destinataire,
    })
}

async fn elements_de(conn: &mut PgConnection, etab: Uuid, id: Uuid, c: &ChampsSensibles) -> Result<Vec<ElementVue>, EntDbError> {
    let rows = sqlx::query(
        "SELECT id, rang, objet_type, objet_id, retenu, motif_ecart, apercu_ligne_scelle
           FROM ent_brouillon_element WHERE etablissement_id = $1 AND brouillon_id = $2 ORDER BY rang",
    )
    .bind(etab)
    .bind(id)
    .fetch_all(conn)
    .await
    .map_err(db)?;
    rows.iter()
        .map(|r| {
            let eid: Uuid = r.get("id");
            let ap: Option<String> = r.get("apercu_ligne_scelle");
            Ok(ElementVue {
                rang: r.get("rang"),
                objet_type: r.get("objet_type"),
                objet_id: r.get("objet_id"),
                retenu: r.get("retenu"),
                motif_ecart: r.get("motif_ecart"),
                apercu: ap.map(|v| ouvrir(c, "ent_brouillon_element", "apercu_ligne_scelle", eid, &v)).transpose()?,
            })
        })
        .collect()
}

async fn vue(conn: &mut PgConnection, etab: Uuid, id: Uuid, l: Ligne, c: &ChampsSensibles) -> Result<BrouillonVue, EntDbError> {
    Ok(BrouillonVue {
        id,
        origine: l.origine,
        commande_code: l.commande_code,
        niveau: l.niveau,
        etat: l.etat,
        empreinte: l.empreinte,
        apercu: l.apercu,
        commentaire_ia: l.commentaire,
        expire_le: l.expire_le,
        elements: elements_de(conn, etab, id, c).await?,
    })
}

/// Un brouillon proposé dont l'échéance est passée devient `expire` (paresseusement, à la lecture ou à la confirmation).
async fn expirer_si_besoin(conn: &mut PgConnection, etab: Uuid, id: Uuid, l: &mut Ligne) -> Result<(), EntDbError> {
    if l.etat == "propose" && l.expire_le <= Utc::now() {
        changer_etat(conn, etab, id, "propose", "expire", None, "expiration").await?;
        l.etat = "expire".into();
    }
    Ok(())
}

impl PgEnt {
    /// Prépare un brouillon (origine `assistant` ou `palette`), pour l'acteur. Idempotent par clé : rejouer la même demande
    /// rend le brouillon déjà préparé.
    pub async fn brouillon_preparer(
        &self,
        etab: Uuid,
        acteur: Uuid,
        role: &str,
        n: NouveauBrouillon,
    ) -> Result<BrouillonVue, EntDbError> {
        self.exiger_action_etab(etab, acteur, role, Action::IaUtiliser).await?;
        if !matches!(n.origine, "assistant" | "palette") {
            return Err(refus(RefusMetier::Invalide, "Origine de brouillon non permise ici."));
        }
        if !matches!(n.niveau, "N1" | "N2" | "N3") {
            return Err(refus(RefusMetier::Invalide, "Niveau de confirmation inconnu."));
        }
        if n.elements.len() > ELEMENTS_MAX {
            return Err(refus(RefusMetier::Invalide, "Un lot compte 50 éléments au plus."));
        }
        if n.apercu.trim().is_empty() || n.commande_code.trim().is_empty() || n.cle_idempotence.trim().is_empty() {
            return Err(refus(RefusMetier::Invalide, "Commande, aperçu et clé d'idempotence sont obligatoires."));
        }
        let c = ChampsSensibles::depuis_env();
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        // Idempotence : la même clé, pour le même auteur, rend le brouillon existant.
        let existant: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
            "SELECT id, auteur_user_id FROM ent_brouillon_action WHERE etablissement_id = $1 AND cle_idempotence = $2",
        )
        .bind(etab)
        .bind(&n.cle_idempotence)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        if let Some((id, auteur)) = existant {
            if auteur != Some(acteur) {
                return Err(introuvable());
            }
            let mut l = charger(&mut tx, etab, id, acteur, false, &c).await?;
            expirer_si_besoin(&mut tx, etab, id, &mut l).await?;
            let v = vue(&mut tx, etab, id, l, &c).await?;
            tx.commit().await.map_err(db)?;
            return Ok(v);
        }
        let id = Uuid::new_v4();
        let elements: Vec<Element> = n
            .elements
            .iter()
            .map(|(t, i, _)| Element { objet_type: t.clone(), objet_id: i.to_string() })
            .collect();
        let empreinte = brouillon::empreinte(&etab.to_string(), &acteur.to_string(), &n.commande_code, &n.parametres, &elements);
        let ttl = n.expiration_minutes.unwrap_or(EXPIRATION_MINUTES).clamp(1, 60);
        let expire = Utc::now() + Duration::minutes(ttl);
        let apercu = sceller(&c, T_ACTION, "apercu_texte_scelle", id, &n.apercu)?;
        let comm = n.commentaire_ia.as_deref().map(|v| sceller(&c, T_ACTION, "commentaire_ia_scelle", id, v)).transpose()?;
        sqlx::query(
            "INSERT INTO ent_brouillon_action (id, etablissement_id, origine, commande_code, auteur_user_id, conversation_id, niveau,
                 empreinte, apercu_texte_scelle, commentaire_ia_scelle, expire_le, session_creation_id, cle_idempotence)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)",
        )
        .bind(id)
        .bind(etab)
        .bind(n.origine)
        .bind(&n.commande_code)
        .bind(acteur)
        .bind(n.conversation_id)
        .bind(n.niveau)
        .bind(&empreinte)
        .bind(&apercu)
        .bind(&comm)
        .bind(expire)
        .bind(n.session_id)
        .bind(&n.cle_idempotence)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
        for p in &n.parametres {
            ecrire_parametre(&mut tx, &c, etab, id, p).await?;
        }
        for (i, (t, oid, ap)) in n.elements.iter().enumerate() {
            let eid = Uuid::new_v4();
            let ap = sceller(&c, "ent_brouillon_element", "apercu_ligne_scelle", eid, ap)?;
            sqlx::query(
                "INSERT INTO ent_brouillon_element (id, etablissement_id, brouillon_id, rang, objet_type, objet_id, apercu_ligne_scelle)
                 VALUES ($1,$2,$3,$4,$5,$6,$7)",
            )
            .bind(eid)
            .bind(etab)
            .bind(id)
            .bind((i + 1) as i16)
            .bind(t)
            .bind(oid)
            .bind(ap)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        }
        evenement(&mut tx, etab, id, None, "propose", Some(acteur), "preparation").await?;
        let l = charger(&mut tx, etab, id, acteur, false, &c).await?;
        let v = vue(&mut tx, etab, id, l, &c).await?;
        tx.commit().await.map_err(db)?;
        Ok(v)
    }

    /// Lit un brouillon (auteur ou destinataire). Un brouillon échu passe à `expire`.
    pub async fn brouillon_lire(&self, etab: Uuid, acteur: Uuid, id: Uuid) -> Result<BrouillonVue, EntDbError> {
        let c = ChampsSensibles::depuis_env();
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let mut l = charger(&mut tx, etab, id, acteur, true, &c).await?;
        expirer_si_besoin(&mut tx, etab, id, &mut l).await?;
        let v = vue(&mut tx, etab, id, l, &c).await?;
        tx.commit().await.map_err(db)?;
        Ok(v)
    }

    /// Décoche ou recoche un élément d'un lot (auteur seulement, brouillon proposé et non échu).
    pub async fn brouillon_retenir_element(
        &self,
        etab: Uuid,
        acteur: Uuid,
        id: Uuid,
        rang: i16,
        retenu: bool,
    ) -> Result<BrouillonVue, EntDbError> {
        let c = ChampsSensibles::depuis_env();
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let mut l = charger(&mut tx, etab, id, acteur, true, &c).await?;
        expirer_si_besoin(&mut tx, etab, id, &mut l).await?;
        if l.auteur != Some(acteur) || l.etat != "propose" {
            return Err(refus(RefusMetier::Conflit, "Ce brouillon ne peut plus être modifié."));
        }
        let n = sqlx::query(
            "UPDATE ent_brouillon_element SET retenu = $4, motif_ecart = CASE WHEN $4 THEN NULL ELSE 'decoche' END, modifie_le = now()
              WHERE etablissement_id = $1 AND brouillon_id = $2 AND rang = $3",
        )
        .bind(etab)
        .bind(id)
        .bind(rang)
        .bind(retenu)
        .execute(&mut *tx)
        .await
        .map_err(db)?
        .rows_affected();
        if n == 0 {
            return Err(introuvable());
        }
        let v = vue(&mut tx, etab, id, l, &c).await?;
        tx.commit().await.map_err(db)?;
        Ok(v)
    }

    /// Abandonne un brouillon proposé (auteur ou destinataire).
    pub async fn brouillon_abandonner(&self, etab: Uuid, acteur: Uuid, id: Uuid) -> Result<BrouillonVue, EntDbError> {
        let c = ChampsSensibles::depuis_env();
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let mut l = charger(&mut tx, etab, id, acteur, true, &c).await?;
        expirer_si_besoin(&mut tx, etab, id, &mut l).await?;
        if l.etat != "propose" {
            return Err(refus(RefusMetier::Conflit, "Ce brouillon est déjà décidé ou expiré."));
        }
        changer_etat(&mut tx, etab, id, "propose", "abandonne", Some(acteur), "geste_humain").await?;
        l.etat = "abandonne".into();
        let v = vue(&mut tx, etab, id, l, &c).await?;
        tx.commit().await.map_err(db)?;
        Ok(v)
    }

    /// Confirme un brouillon : geste humain sur l'aperçu dont `empreinte_vue` est l'empreinte.
    ///
    /// `reauth_recente` : témoin d'une ré-authentification récente (passkey), exigé en N3. Le **modèle ne peut pas appeler
    /// cette méthode** : elle n'est pas une capacité et sa route exige la session de la personne.
    pub async fn brouillon_confirmer(
        &self,
        etab: Uuid,
        acteur: Uuid,
        role: &str,
        id: Uuid,
        empreinte_vue: &str,
        reauth_recente: bool,
    ) -> Result<BrouillonVue, EntDbError> {
        let c = ChampsSensibles::depuis_env();
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let mut l = charger(&mut tx, etab, id, acteur, true, &c).await?;
        expirer_si_besoin(&mut tx, etab, id, &mut l).await?;
        if l.etat != "propose" {
            tx.commit().await.map_err(db)?;
            return Err(refus(RefusMetier::Conflit, "Ce brouillon est déjà décidé ou expiré : rien n'est rejoué."));
        }
        // Un autre état que celui vu par la personne : nouvel aperçu, rien n'est exécuté.
        if l.empreinte != empreinte_vue {
            tx.commit().await.map_err(db)?;
            return Err(refus(RefusMetier::Conflit, "Le brouillon a changé depuis votre aperçu : relisez-le avant de confirmer."));
        }
        if l.niveau == "N3" && !reauth_recente {
            tx.commit().await.map_err(db)?;
            return Err(refus(RefusMetier::Interdit, "Cette confirmation exige une ré-authentification récente."));
        }
        // Re-vérification des droits à l'instant du geste.
        if !self.a_action_etablissement(etab, acteur, role, Action::IaUtiliser).await? {
            changer_etat(&mut tx, etab, id, "propose", "refuse_reverification", Some(acteur), "droit_retire").await?;
            tx.commit().await.map_err(db)?;
            return Err(EntDbError::Forbidden);
        }
        if executeur(&l.commande_code).is_none() {
            tx.commit().await.map_err(db)?;
            return Err(refus(RefusMetier::Conflit, "Cette commande n'est pas encore ouverte aux brouillons."));
        }
        changer_etat(&mut tx, etab, id, "propose", "confirme", Some(acteur), "geste_humain").await?;
        let issue = match executeur(&l.commande_code) {
            #[cfg(all(test, feature = "labo"))]
            Some(Executeur::Essai) => Ok(()),
            None => Err(refus(RefusMetier::Conflit, "Commande non branchée.")),
        };
        match issue {
            Ok(()) => {
                changer_etat(&mut tx, etab, id, "confirme", "execute", Some(acteur), "geste_humain").await?;
                l.etat = "execute".into();
            }
            Err(_) => {
                changer_etat(&mut tx, etab, id, "confirme", "echec", Some(acteur), "echec_execution").await?;
                l.etat = "echec".into();
            }
        }
        let v = vue(&mut tx, etab, id, l, &c).await?;
        tx.commit().await.map_err(db)?;
        Ok(v)
    }
}

async fn ecrire_parametre(
    conn: &mut PgConnection,
    c: &ChampsSensibles,
    etab: Uuid,
    brouillon: Uuid,
    p: &Parametre,
) -> Result<(), EntDbError> {
    let pid = Uuid::new_v4();
    let q = sqlx::query(
        "INSERT INTO ent_brouillon_parametre (id, etablissement_id, brouillon_id, nom, type, valeur_uuid, valeur_date, valeur_instant,
             valeur_entier, valeur_decimal, valeur_texte_scelle, valeur_code, valeur_booleen)
         VALUES ($1,$2,$3,$4,$5, $6::uuid, $7::date, $8::timestamptz, $9::bigint, $10::numeric, $11, $12, $13)",
    )
    .bind(pid)
    .bind(etab)
    .bind(brouillon)
    .bind(&p.nom)
    .bind(p.valeur.type_code());
    let (mut vu, mut vd, mut vi, mut ve, mut vdec, mut vt, mut vc, mut vb): (
        Option<String>, Option<String>, Option<String>, Option<i64>, Option<String>, Option<String>, Option<String>, Option<bool>,
    ) = (None, None, None, None, None, None, None, None);
    match &p.valeur {
        Valeur::Uuid(v) => vu = Some(v.clone()),
        Valeur::Date(v) => vd = Some(v.clone()),
        Valeur::Instant(v) => vi = Some(v.clone()),
        Valeur::Entier(v) => ve = Some(*v),
        Valeur::Decimal(v) => vdec = Some(v.clone()),
        Valeur::Texte(v) => vt = Some(sceller(c, "ent_brouillon_parametre", "valeur_texte_scelle", pid, v)?),
        Valeur::Code(v) => vc = Some(v.clone()),
        Valeur::Booleen(v) => vb = Some(*v),
    }
    q.bind(vu).bind(vd).bind(vi).bind(ve).bind(vdec).bind(vt).bind(vc).bind(vb).execute(conn).await.map_err(db)?;
    Ok(())
}
