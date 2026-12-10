//! Socle 11, lot MB4 : appareils mobiles et session liée à l'appareil (`docs/socles/11_MB4_LIVRAISON.md`).
//!
//! Le serveur ne garde que la **clé publique** de l'appareil (ECDSA P-256) et son empreinte ; la clé privée reste dans
//! le Keystore ou la Secure Enclave. Une session « mobile » qui a prouvé une passkey **et** inscrit une clé d'appareil
//! sur un téléphone verrouillé reçoit la durée longue (90 jours glissants, 365 au plus) ; sinon elle garde la durée du
//! web (DS2, R-MO3, R-MO9). Une session liée n'écrit que par des requêtes signées (couche `signature_appareil` de
//! l'API) : un jeton copié ailleurs sans la clé ne peut que lire, 15 minutes après la dernière requête signée (R-MO5).
//!
//! Chaque opération est une transaction unique, sous le contexte d'établissement (RLS). L'horloge est celle de la base
//! (`now()`), sauf pour les fonctions qui reçoivent un instant en paramètre.

use crate::tenant_tx::TenantTx;
use crate::PgEnt;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

/// Fenêtre de lecture sans signature après la dernière requête signée (R-MO5), en secondes.
pub const LECTURE_SANS_SIGNATURE_S: i64 = 15 * 60;
/// Au plus une écriture de « dernière signature » par session et par intervalle (amortissement), en secondes.
const AMORTISSEMENT_SIGNATURE_S: i64 = 30;
/// Une clé d'appareil ne s'inscrit que dans les minutes qui suivent l'ouverture de la session (la preuve de passkey
/// est alors récente) : un jeton volé plus tard ne permet pas de se faire accorder la durée longue.
pub const INSCRIPTION_DELAI_MIN: i64 = 15;
/// Nombre maximal d'appareils actifs par personne et par établissement (garde-fou).
pub const APPAREILS_ACTIFS_MAX: i64 = 10;

#[derive(Debug, Clone)]
pub struct AppareilMobile {
    pub id: Uuid,
    pub etablissement_id: Uuid,
    pub compte_id: Uuid,
    pub session_id: Option<Uuid>,
    pub plateforme: String,
    pub libelle: String,
    pub modele_generique: Option<String>,
    pub version_systeme: String,
    pub version_appli: String,
    pub cle_publique: String,
    pub cle_empreinte: String,
    pub cle_materielle: bool,
    pub cle_presence: bool,
    pub attestation: String,
    pub verrou_configure: bool,
    pub signal_modifie: bool,
    pub inscrit_le: DateTime<Utc>,
    pub dernier_contact_le: DateTime<Utc>,
    pub etat: String,
    pub etat_le: DateTime<Utc>,
    pub revoque_motif: Option<String>,
}

const COLONNES: &str = "id, etablissement_id, compte_id, session_id, plateforme, libelle, modele_generique, \
    version_systeme, version_appli, cle_publique, cle_empreinte, cle_materielle, cle_presence, attestation, \
    verrou_configure, signal_modifie, inscrit_le, dernier_contact_le, etat, etat_le, revoque_motif";

fn depuis_ligne(r: &sqlx::postgres::PgRow) -> AppareilMobile {
    AppareilMobile {
        id: r.get("id"),
        etablissement_id: r.get("etablissement_id"),
        compte_id: r.get("compte_id"),
        session_id: r.get("session_id"),
        plateforme: r.get("plateforme"),
        libelle: r.get("libelle"),
        modele_generique: r.get("modele_generique"),
        version_systeme: r.get("version_systeme"),
        version_appli: r.get("version_appli"),
        cle_publique: r.get("cle_publique"),
        cle_empreinte: r.get("cle_empreinte"),
        cle_materielle: r.get("cle_materielle"),
        cle_presence: r.get("cle_presence"),
        attestation: r.get("attestation"),
        verrou_configure: r.get("verrou_configure"),
        signal_modifie: r.get("signal_modifie"),
        inscrit_le: r.get("inscrit_le"),
        dernier_contact_le: r.get("dernier_contact_le"),
        etat: r.get("etat"),
        etat_le: r.get("etat_le"),
        revoque_motif: r.get("revoque_motif"),
    }
}

/// Inscription d'un appareil (clé déjà canonisée et preuve de possession déjà vérifiée par l'appelant).
#[derive(Debug, Clone)]
pub struct InscriptionAppareil {
    pub etablissement_id: Uuid,
    pub compte_id: Uuid,
    pub session_id: Uuid,
    pub plateforme: String,
    pub libelle: String,
    pub modele_generique: Option<String>,
    pub version_systeme: String,
    pub version_appli: String,
    pub cle_publique: String,
    pub cle_empreinte: String,
    pub cle_materielle: bool,
    pub cle_presence: bool,
    pub verrou_configure: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DureeAccordee {
    /// Durée longue : 90 jours glissants, 365 au plus.
    Mobile,
    /// Durée du web, avec la raison.
    Web(RaisonDureeWeb),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaisonDureeWeb {
    /// L'appareil n'a aucun verrou (R-MO9) : ni session longue ni profil hors ligne.
    SansVerrou,
    /// La session n'a pas été ouverte par une passkey sur un client mobile.
    SansPasskey,
}

#[derive(Debug)]
pub struct AppareilInscrit {
    pub appareil: AppareilMobile,
    pub duree: DureeAccordee,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ErreurAppareil {
    /// Session morte, d'une autre personne, ou pas complète.
    SessionInvalide,
    /// Session ouverte depuis plus de [`INSCRIPTION_DELAI_MIN`] minutes : se reconnecter pour associer l'appareil.
    SessionAncienne,
    /// Cette clé est déjà inscrite par une autre personne de l'établissement.
    CleDejaInscrite,
    /// Cette clé appartient à un appareil révoqué, perdu ou expiré : une nouvelle clé est nécessaire.
    AppareilNonActif,
    /// La session est déjà liée à un autre appareil.
    SessionDejaLiee,
    /// Trop d'appareils actifs.
    TropDAppareils,
    /// Appareil inconnu **ou** d'une autre personne (aucun oracle d'existence).
    Introuvable,
    Infra,
}

fn infra(e: sqlx::Error) -> ErreurAppareil {
    tracing::error!(erreur = %e, "mobile_appareil : erreur base");
    ErreurAppareil::Infra
}

impl PgEnt {
    /// Inscrit l'appareil et lie la session qui l'inscrit. Idempotent pour la même personne, la même clé et un
    /// appareil actif (réinstallation de session : les métadonnées sont rafraîchies, la session précédente de
    /// l'appareil est fermée).
    pub async fn mob_inscrire_appareil(
        &self,
        cmd: InscriptionAppareil,
    ) -> Result<AppareilInscrit, ErreurAppareil> {
        let mut tx = TenantTx::begin(self.pool(), cmd.etablissement_id)
            .await
            .map_err(infra)?;
        // Verrou sur la session : l'inscription et la révocation de cette session ne se croisent pas.
        let session = sqlx::query(
            r#"SELECT client, assurance, portee, appareil_id,
                      created_at >= now() - make_interval(mins => $4) AS fraiche
                 FROM ent_session
                WHERE id = $1 AND user_id = $2 AND etablissement_id = $3 AND ent_session_vivante(id)
                FOR UPDATE"#,
        )
        .bind(cmd.session_id)
        .bind(cmd.compte_id)
        .bind(cmd.etablissement_id)
        .bind(INSCRIPTION_DELAI_MIN as i32)
        .fetch_optional(&mut *tx)
        .await
        .map_err(infra)?
        .ok_or(ErreurAppareil::SessionInvalide)?;
        let client: String = session.get("client");
        let assurance: String = session.get("assurance");
        let portee: String = session.get("portee");
        let deja_liee: Option<Uuid> = session.get("appareil_id");
        let fraiche: bool = session.get("fraiche");
        if portee != "complete" {
            return Err(ErreurAppareil::SessionInvalide);
        }
        // Une session déjà liée au même appareil peut se réinscrire (rafraîchir ses métadonnées) ; une session non
        // liée doit être récente.
        if deja_liee.is_none() && !fraiche {
            return Err(ErreurAppareil::SessionAncienne);
        }

        let existant = sqlx::query(&format!(
            "SELECT {COLONNES} FROM ent_mob_appareil WHERE etablissement_id = $1 AND cle_empreinte = $2 FOR UPDATE"
        ))
        .bind(cmd.etablissement_id)
        .bind(&cmd.cle_empreinte)
        .fetch_optional(&mut *tx)
        .await
        .map_err(infra)?;

        let appareil_id = match existant {
            Some(r) => {
                let a = depuis_ligne(&r);
                if a.compte_id != cmd.compte_id {
                    return Err(ErreurAppareil::CleDejaInscrite);
                }
                if a.etat != "actif" {
                    return Err(ErreurAppareil::AppareilNonActif);
                }
                // Le matériel et le verrou sont des déclarations de l'appli, rafraîchies à chaque inscription ;
                // la clé, elle, ne change jamais (déclencheur).
                sqlx::query(
                    r#"UPDATE ent_mob_appareil
                          SET libelle = $2, modele_generique = $3, version_systeme = $4, version_appli = $5,
                              cle_materielle = $6, cle_presence = $7, verrou_configure = $8,
                              dernier_contact_le = now(), modifie_le = now()
                        WHERE id = $1 AND etablissement_id = $9"#,
                )
                .bind(a.id)
                .bind(&cmd.libelle)
                .bind(&cmd.modele_generique)
                .bind(&cmd.version_systeme)
                .bind(&cmd.version_appli)
                .bind(cmd.cle_materielle)
                .bind(cmd.cle_presence)
                .bind(cmd.verrou_configure)
                .bind(cmd.etablissement_id)
                .execute(&mut *tx)
                .await
                .map_err(infra)?;
                a.id
            }
            None => {
                let (n,): (i64,) = sqlx::query_as(
                    "SELECT count(*) FROM ent_mob_appareil WHERE etablissement_id = $1 AND compte_id = $2 AND etat = 'actif'",
                )
                .bind(cmd.etablissement_id)
                .bind(cmd.compte_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(infra)?;
                if n >= APPAREILS_ACTIFS_MAX {
                    return Err(ErreurAppareil::TropDAppareils);
                }
                let id = Uuid::new_v4();
                sqlx::query(
                    r#"INSERT INTO ent_mob_appareil (
                           id, etablissement_id, compte_id, plateforme, libelle, modele_generique,
                           version_systeme, version_appli, cle_publique, cle_empreinte, cle_materielle,
                           cle_presence, verrou_configure)
                       VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)"#,
                )
                .bind(id)
                .bind(cmd.etablissement_id)
                .bind(cmd.compte_id)
                .bind(&cmd.plateforme)
                .bind(&cmd.libelle)
                .bind(&cmd.modele_generique)
                .bind(&cmd.version_systeme)
                .bind(&cmd.version_appli)
                .bind(&cmd.cle_publique)
                .bind(&cmd.cle_empreinte)
                .bind(cmd.cle_materielle)
                .bind(cmd.cle_presence)
                .bind(cmd.verrou_configure)
                .execute(&mut *tx)
                .await
                .map_err(infra)?;
                id
            }
        };
        if deja_liee.is_some_and(|d| d != appareil_id) {
            return Err(ErreurAppareil::SessionDejaLiee);
        }

        // Un appareil n'a qu'une session vivante : la précédente est fermée (les inscriptions de notification
        // qu'elle portait sont révoquées par le déclencheur de MB0, dans la même transaction).
        sqlx::query(
            "UPDATE ent_session SET revoked_at = now() WHERE appareil_id = $1 AND id <> $2 AND revoked_at IS NULL AND etablissement_id = $3",
        )
        .bind(appareil_id)
        .bind(cmd.session_id)
        .bind(cmd.etablissement_id)
        .execute(&mut *tx)
        .await
        .map_err(infra)?;

        let duree = if client != "mobile" || assurance != "passkey" {
            DureeAccordee::Web(RaisonDureeWeb::SansPasskey)
        } else if !cmd.verrou_configure {
            DureeAccordee::Web(RaisonDureeWeb::SansVerrou)
        } else {
            DureeAccordee::Mobile
        };
        let jours = crate::auth_repo::session_mobile_jours() as i32;
        let max_jours = crate::auth_repo::session_mobile_max_jours() as i32;
        sqlx::query(
            r#"UPDATE ent_session
                  SET appareil_id = $2, derniere_signature_le = now(),
                      expires_at = CASE WHEN $3 THEN LEAST(now() + make_interval(days => $4),
                                                           created_at + make_interval(days => $5))
                                        ELSE expires_at END,
                      inactivite_max_secs = CASE WHEN $3 THEN NULL ELSE inactivite_max_secs END
                WHERE id = $1 AND etablissement_id = $6"#,
        )
        .bind(cmd.session_id)
        .bind(appareil_id)
        .bind(duree == DureeAccordee::Mobile)
        .bind(jours)
        .bind(max_jours)
        .bind(cmd.etablissement_id)
        .execute(&mut *tx)
        .await
        .map_err(infra)?;
        sqlx::query(
            "UPDATE ent_mob_appareil SET session_id = $2 WHERE id = $1 AND etablissement_id = $3",
        )
        .bind(appareil_id)
        .bind(cmd.session_id)
        .bind(cmd.etablissement_id)
        .execute(&mut *tx)
        .await
        .map_err(infra)?;

        let r = sqlx::query(&format!(
            "SELECT {COLONNES} FROM ent_mob_appareil WHERE id = $1 AND etablissement_id = $2"
        ))
        .bind(appareil_id)
        .bind(cmd.etablissement_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(infra)?;
        let appareil = depuis_ligne(&r);
        tx.commit().await.map_err(infra)?;
        Ok(AppareilInscrit { appareil, duree })
    }

    /// Appareil d'une session liée, pour vérifier une signature. `None` si l'appareil n'existe pas.
    pub async fn mob_appareil_par_id(
        &self,
        etablissement_id: Uuid,
        appareil_id: Uuid,
    ) -> Result<Option<AppareilMobile>, ErreurAppareil> {
        let mut tx = TenantTx::begin(self.pool(), etablissement_id)
            .await
            .map_err(infra)?;
        let r = sqlx::query(&format!(
            "SELECT {COLONNES} FROM ent_mob_appareil WHERE id = $1 AND etablissement_id = $2"
        ))
        .bind(appareil_id)
        .bind(etablissement_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(infra)?;
        tx.commit().await.map_err(infra)?;
        Ok(r.as_ref().map(depuis_ligne))
    }

    /// Note une requête signée valide : fenêtre de lecture de la session et dernier contact de l'appareil.
    /// Écriture amortie (au plus une par intervalle) et **strictement croissante** sur l'heure signée : une signature
    /// rejouée (même heure, ou plus ancienne) n'ouvre pas de nouvelle fenêtre de lecture.
    pub async fn mob_noter_signature(
        &self,
        etablissement_id: Uuid,
        session_id: Uuid,
        appareil_id: Uuid,
        heure_signee_ms: i64,
    ) -> Result<(), ErreurAppareil> {
        let mut tx = TenantTx::begin(self.pool(), etablissement_id)
            .await
            .map_err(infra)?;
        let res = sqlx::query(
            r#"UPDATE ent_session SET derniere_signature_le = now(), derniere_signature_t_ms = $4
                WHERE id = $1 AND appareil_id = $2 AND revoked_at IS NULL
                  AND (derniere_signature_le IS NULL
                       OR derniere_signature_le < now() - make_interval(secs => $3))
                  AND (derniere_signature_t_ms IS NULL OR derniere_signature_t_ms < $4)
                  AND etablissement_id = $5"#,
        )
        .bind(session_id)
        .bind(appareil_id)
        .bind(AMORTISSEMENT_SIGNATURE_S as f64)
        .bind(heure_signee_ms)
        .bind(etablissement_id)
        .execute(&mut *tx)
        .await
        .map_err(infra)?;
        if res.rows_affected() > 0 {
            sqlx::query("UPDATE ent_mob_appareil SET dernier_contact_le = now() WHERE id = $1 AND etat = 'actif' AND etablissement_id = $2")
                .bind(appareil_id)
                .bind(etablissement_id)
                .execute(&mut *tx)
                .await
                .map_err(infra)?;
        }
        tx.commit().await.map_err(infra)?;
        Ok(())
    }

    /// Appareils d'une personne dans l'établissement : les actifs d'abord, puis les plus récents (borné à 50).
    pub async fn mob_lister_appareils(
        &self,
        etablissement_id: Uuid,
        compte_id: Uuid,
    ) -> Result<Vec<AppareilMobile>, ErreurAppareil> {
        let mut tx = TenantTx::begin(self.pool(), etablissement_id)
            .await
            .map_err(infra)?;
        let rows = sqlx::query(&format!(
            "SELECT {COLONNES} FROM ent_mob_appareil WHERE etablissement_id = $1 AND compte_id = $2
              ORDER BY (etat = 'actif') DESC, dernier_contact_le DESC LIMIT 50"
        ))
        .bind(etablissement_id)
        .bind(compte_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(infra)?;
        tx.commit().await.map_err(infra)?;
        Ok(rows.iter().map(depuis_ligne).collect())
    }

    /// Révoque (ou déclare perdu) un appareil **de la personne** : l'appareil change d'état et toutes les sessions
    /// qu'il porte sont fermées dans la même transaction (les inscriptions de notification suivent par le
    /// déclencheur de MB0). Idempotent : un appareil déjà non actif est rendu tel quel. Un appareil d'une autre
    /// personne est « introuvable ».
    pub async fn mob_revoquer_appareil(
        &self,
        etablissement_id: Uuid,
        compte_id: Uuid,
        appareil_id: Uuid,
        perdu: bool,
    ) -> Result<AppareilMobile, ErreurAppareil> {
        let mut tx = TenantTx::begin(self.pool(), etablissement_id)
            .await
            .map_err(infra)?;
        let r = sqlx::query(&format!(
            "SELECT {COLONNES} FROM ent_mob_appareil WHERE id = $1 AND etablissement_id = $2 AND compte_id = $3 FOR UPDATE"
        ))
        .bind(appareil_id)
        .bind(etablissement_id)
        .bind(compte_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(infra)?
        .ok_or(ErreurAppareil::Introuvable)?;
        let a = depuis_ligne(&r);
        if a.etat == "actif" {
            let (etat, motif) = if perdu {
                ("perdu", "perte")
            } else {
                ("revoque", "revocation_personne")
            };
            sqlx::query(
                "UPDATE ent_mob_appareil SET etat = $2, revoque_motif = $3, etat_le = now(), modifie_le = now() WHERE id = $1 AND etablissement_id = $4",
            )
            .bind(appareil_id)
            .bind(etat)
            .bind(motif)
            .bind(etablissement_id)
            .execute(&mut *tx)
            .await
            .map_err(infra)?;
        }
        sqlx::query("UPDATE ent_session SET revoked_at = now() WHERE appareil_id = $1 AND revoked_at IS NULL AND etablissement_id = $2")
            .bind(appareil_id)
            .bind(etablissement_id)
            .execute(&mut *tx)
            .await
            .map_err(infra)?;
        let r = sqlx::query(&format!(
            "SELECT {COLONNES} FROM ent_mob_appareil WHERE id = $1 AND etablissement_id = $2"
        ))
        .bind(appareil_id)
        .bind(etablissement_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(infra)?;
        tx.commit().await.map_err(infra)?;
        Ok(depuis_ligne(&r))
    }

    /// Politique mobile de l'établissement (valeurs par défaut sans ligne).
    pub async fn mob_politique(
        &self,
        etablissement_id: Uuid,
    ) -> Result<PolitiqueMobile, ErreurAppareil> {
        let mut tx = TenantTx::begin(self.pool(), etablissement_id)
            .await
            .map_err(infra)?;
        let r = sqlx::query(
            r#"SELECT verrouillage_min, apercus_defaut, postes_partages, refuser_appareil_modifie_c2,
                      pause_eleves, presence_grace_familles_s, presence_grace_personnels_s
                 FROM ent_mob_politique WHERE etablissement_id = $1"#,
        )
        .bind(etablissement_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(infra)?;
        tx.commit().await.map_err(infra)?;
        Ok(match r {
            None => PolitiqueMobile::default(),
            Some(r) => PolitiqueMobile {
                verrouillage_min: r.get::<i16, _>("verrouillage_min"),
                apercus_defaut: r.get("apercus_defaut"),
                postes_partages: r.get("postes_partages"),
                refuser_appareil_modifie_c2: r.get("refuser_appareil_modifie_c2"),
                pause_eleves: r.get("pause_eleves"),
                presence_grace_familles_s: r.get::<i16, _>("presence_grace_familles_s"),
                presence_grace_personnels_s: r.get::<i16, _>("presence_grace_personnels_s"),
            },
        })
    }

    /// Remplace la politique de l'établissement (bornes contrôlées par la base).
    pub async fn mob_definir_politique(
        &self,
        etablissement_id: Uuid,
        par: Uuid,
        p: &PolitiqueMobile,
    ) -> Result<(), ErreurAppareil> {
        let mut tx = TenantTx::begin(self.pool(), etablissement_id)
            .await
            .map_err(infra)?;
        sqlx::query(
            r#"INSERT INTO ent_mob_politique (
                   etablissement_id, verrouillage_min, apercus_defaut, postes_partages,
                   refuser_appareil_modifie_c2, pause_eleves, presence_grace_familles_s,
                   presence_grace_personnels_s, modifie_par, modifie_le)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9, now())
               ON CONFLICT (etablissement_id) DO UPDATE SET
                   verrouillage_min = EXCLUDED.verrouillage_min, apercus_defaut = EXCLUDED.apercus_defaut,
                   postes_partages = EXCLUDED.postes_partages,
                   refuser_appareil_modifie_c2 = EXCLUDED.refuser_appareil_modifie_c2,
                   pause_eleves = EXCLUDED.pause_eleves,
                   presence_grace_familles_s = EXCLUDED.presence_grace_familles_s,
                   presence_grace_personnels_s = EXCLUDED.presence_grace_personnels_s,
                   modifie_par = EXCLUDED.modifie_par, modifie_le = now()"#,
        )
        .bind(etablissement_id)
        .bind(p.verrouillage_min)
        .bind(&p.apercus_defaut)
        .bind(p.postes_partages)
        .bind(p.refuser_appareil_modifie_c2)
        .bind(&p.pause_eleves)
        .bind(p.presence_grace_familles_s)
        .bind(p.presence_grace_personnels_s)
        .bind(par)
        .execute(&mut *tx)
        .await
        .map_err(infra)?;
        tx.commit().await.map_err(infra)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolitiqueMobile {
    pub verrouillage_min: i16,
    pub apercus_defaut: String,
    pub postes_partages: bool,
    pub refuser_appareil_modifie_c2: bool,
    pub pause_eleves: String,
    pub presence_grace_familles_s: i16,
    pub presence_grace_personnels_s: i16,
}

impl Default for PolitiqueMobile {
    fn default() -> Self {
        Self {
            verrouillage_min: 5,
            apercus_defaut: "deverrouille".into(),
            postes_partages: true,
            refuser_appareil_modifie_c2: true,
            pause_eleves: "fin_des_cours".into(),
            presence_grace_familles_s: 0,
            presence_grace_personnels_s: 60,
        }
    }
}
