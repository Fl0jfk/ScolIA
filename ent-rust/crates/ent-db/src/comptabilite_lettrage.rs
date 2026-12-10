//! Socle 48 (comptabilité), lot CG9 : le **lettrage** des comptes de tiers (CGA-229, KD-09, migration 2967).
//!
//! Lettrer rapproche des lignes **validées** d'un même tiers et d'un même compte dont les débits égalent les crédits (une facture et son
//! règlement) : elles reçoivent un code (`A`, `B`… `AA`) et une date de lettrage, seule évolution permise d'une ligne validée. Un lettrage se
//! défait en bloc (tracé). Le lettrage automatique n'apparie que des montants égaux d'un même tiers et d'un même compte, le plus ancien
//! d'abord. Les lignes lettrées sortent de la balance âgée.

use crate::comptabilite::{entite_id, geste};
use crate::internat_nuit::{conflit, db, refus};
use crate::service::{EntDbError, PgEnt};
use crate::tenant_tx::TenantTx;
use chrono::{DateTime, NaiveDate, Utc};
use ent_auth::Action;
use ent_types::comptabilite::*;
use sqlx::PgConnection;
use std::collections::{BTreeMap, HashMap, VecDeque};
use uuid::Uuid;

const MAX_LIGNES_PAR_LETTRAGE: usize = 50;
const MAX_LIGNES_LISTE: i64 = 1_000;
const MAX_LETTRAGES_AUTO: usize = 500;

/// Code de lettrage de rang `n` : `A`…`Z`, `AA`, `AB`… (comme les colonnes d'un tableur).
pub(crate) fn code_lettrage(mut n: u64) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (n % 26) as u8) as char);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    s
}

type LigneBrute = (
    Uuid,
    NaiveDate,
    String,
    Option<i64>,
    Option<String>,
    String,
    String,
    String,
    i64,
    i64,
);

fn vers_dto(r: LigneBrute) -> LigneALettrerDto {
    LigneALettrerDto {
        ligne_id: r.0,
        date_ecriture: r.1,
        journal_code: r.2,
        numero: r.3,
        piece_ref: r.4,
        libelle: r.5,
        compte_numero: r.6,
        tiers_numero: r.7,
        debit_centimes: r.8,
        credit_centimes: r.9,
    }
}

async fn non_lettrees(
    conn: &mut PgConnection,
    etab: Uuid,
    tiers: Option<&str>,
) -> Result<Vec<LigneALettrerDto>, EntDbError> {
    let rows: Vec<LigneBrute> = sqlx::query_as(
        "SELECT l.id, e.date_ecriture, j.code, e.numero, e.piece_ref, COALESCE(l.libelle, e.libelle), c.numero, t.numero, \
                l.debit_centimes, l.credit_centimes \
           FROM ent_cg_ecriture_ligne l \
           JOIN ent_cg_ecriture e ON e.etablissement_id = l.etablissement_id AND e.id = l.ecriture_id AND e.etat = 'validee' \
           JOIN ent_cg_journal j ON j.etablissement_id = e.etablissement_id AND j.id = e.journal_id \
           JOIN ent_cg_compte c ON c.etablissement_id = l.etablissement_id AND c.id = l.compte_id \
           JOIN ent_cg_tiers t ON t.etablissement_id = l.etablissement_id AND t.id = l.tiers_id \
          WHERE l.etablissement_id = $1 AND l.lettrage_code IS NULL AND ($2::TEXT IS NULL OR t.numero = $2) \
          ORDER BY t.numero, c.numero, e.date_ecriture, e.numero, l.ordre LIMIT $3",
    )
    .bind(etab)
    .bind(tiers)
    .bind(MAX_LIGNES_LISTE + 1)
    .fetch_all(conn)
    .await
    .map_err(db)?;
    if rows.len() as i64 > MAX_LIGNES_LISTE {
        return Err(conflit(
            "plus de 1 000 lignes non lettrées : filtrer par tiers",
        ));
    }
    Ok(rows.into_iter().map(vers_dto).collect())
}

/// Prochain code libre pour un tiers et un compte.
async fn prochain_code(
    conn: &mut PgConnection,
    etab: Uuid,
    tiers: Uuid,
    compte: Uuid,
) -> Result<String, EntDbError> {
    let n: i64 = sqlx::query_scalar(
        "SELECT count(DISTINCT lettrage_code) FROM ent_cg_ecriture_ligne \
          WHERE etablissement_id = $1 AND tiers_id = $2 AND compte_id = $3 AND lettrage_code IS NOT NULL",
    )
    .bind(etab)
    .bind(tiers)
    .bind(compte)
    .fetch_one(&mut *conn)
    .await
    .map_err(db)?;
    let mut rang = n as u64;
    loop {
        let code = code_lettrage(rang);
        let pris: Option<bool> = sqlx::query_scalar(
            "SELECT true FROM ent_cg_ecriture_ligne WHERE etablissement_id = $1 AND tiers_id = $2 AND compte_id = $3 \
                AND lettrage_code = $4 LIMIT 1",
        )
        .bind(etab)
        .bind(tiers)
        .bind(compte)
        .bind(&code)
        .fetch_optional(&mut *conn)
        .await
        .map_err(db)?;
        if pris.is_none() {
            return Ok(code);
        }
        rang += 1;
    }
}

/// Lettre des lignes déjà vérifiées (même tiers, même compte, équilibrées) ; rend le code posé.
async fn poser(
    conn: &mut PgConnection,
    etab: Uuid,
    tiers: Uuid,
    compte: Uuid,
    ids: &[Uuid],
    maintenant: DateTime<Utc>,
) -> Result<String, EntDbError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('ent_cg_lettrage:' || $1::TEXT || $2::TEXT, 0))")
        .bind(tiers)
        .bind(compte)
        .execute(&mut *conn)
        .await
        .map_err(db)?;
    let code = prochain_code(conn, etab, tiers, compte).await?;
    sqlx::query(
        "UPDATE ent_cg_ecriture_ligne SET lettrage_code = $3, lettre_le = $4 WHERE etablissement_id = $1 AND id = ANY($2)",
    )
    .bind(etab)
    .bind(ids)
    .bind(&code)
    .bind(maintenant)
    .execute(&mut *conn)
    .await
    .map_err(db)?;
    Ok(code)
}

impl PgEnt {
    /// Lignes validées non lettrées, éventuellement d'un seul tiers (`comptabilite.lire`).
    pub async fn cg_lignes_a_lettrer_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        tiers: Option<&str>,
    ) -> Result<Vec<LigneALettrerDto>, EntDbError> {
        self.fin_exiger(etab, actor, role, Action::ComptabiliteLire)
            .await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let l = non_lettrees(
            &mut tx,
            etab,
            tiers.map(str::trim).filter(|t| !t.is_empty()),
        )
        .await?;
        tx.commit().await.map_err(db)?;
        Ok(l)
    }

    /// Lettrages automatiques possibles : un débit et un crédit de même montant, même tiers, même compte (`comptabilite.lire`).
    pub async fn cg_lettrage_propositions_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
    ) -> Result<Vec<LettrageDto>, EntDbError> {
        self.fin_exiger(etab, actor, role, Action::ComptabiliteLire)
            .await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let l = non_lettrees(&mut tx, etab, None).await?;
        tx.commit().await.map_err(db)?;
        Ok(apparier(&l))
    }

    /// Lettre des lignes validées (`comptabilite.saisir`) : même tiers, même compte, jamais déjà lettrées, débits égaux aux crédits.
    pub async fn cg_lettrer_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        b: &LettrerBody,
        maintenant: DateTime<Utc>,
    ) -> Result<LettrageDto, EntDbError> {
        self.fin_exiger(etab, actor, role, Action::ComptabiliteSaisir)
            .await?;
        let mut ids = b.ligne_ids.clone();
        ids.sort();
        ids.dedup();
        if ids.len() < 2 || ids.len() > MAX_LIGNES_PAR_LETTRAGE {
            return Err(refus("lettrage : de 2 à 50 lignes distinctes"));
        }
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        entite_id(&mut tx, etab).await?;
        let rows: Vec<(Uuid, Uuid, Uuid, String, String, i64, i64, bool)> = sqlx::query_as(
            "SELECT l.id, l.tiers_id, l.compte_id, t.numero, c.numero, l.debit_centimes, l.credit_centimes, l.lettrage_code IS NOT NULL \
               FROM ent_cg_ecriture_ligne l \
               JOIN ent_cg_ecriture e ON e.etablissement_id = l.etablissement_id AND e.id = l.ecriture_id AND e.etat = 'validee' \
               JOIN ent_cg_tiers t ON t.etablissement_id = l.etablissement_id AND t.id = l.tiers_id \
               JOIN ent_cg_compte c ON c.etablissement_id = l.etablissement_id AND c.id = l.compte_id \
              WHERE l.etablissement_id = $1 AND l.id = ANY($2) FOR UPDATE OF l",
        )
        .bind(etab)
        .bind(&ids)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
        if rows.len() != ids.len() {
            return Err(refus(
                "lignes inconnues, sans tiers, ou d'une écriture non validée",
            ));
        }
        if rows.iter().any(|r| r.7) {
            return Err(conflit("une des lignes est déjà lettrée"));
        }
        let (tiers, compte) = (rows[0].1, rows[0].2);
        if rows.iter().any(|r| r.1 != tiers || r.2 != compte) {
            return Err(refus(
                "lettrage : même tiers et même compte pour toutes les lignes",
            ));
        }
        let (debit, credit): (i64, i64) = rows.iter().fold((0, 0), |(d, c), r| (d + r.5, c + r.6));
        if debit != credit || debit == 0 {
            return Err(refus(
                "lettrage : le total des débits doit égaler celui des crédits",
            ));
        }
        let code = poser(&mut tx, etab, tiers, compte, &ids, maintenant).await?;
        geste(
            &mut tx,
            etab,
            actor,
            "lettrage_pose",
            Some(ids[0]),
            None,
            maintenant,
        )
        .await?;
        tx.commit().await.map_err(db)?;
        Ok(LettrageDto {
            code,
            tiers_numero: rows[0].3.clone(),
            compte_numero: rows[0].4.clone(),
            ligne_ids: ids,
            montant_centimes: debit,
        })
    }

    /// Défait le lettrage auquel appartient la ligne (`comptabilite.saisir`) ; rend le nombre de lignes libérées.
    pub async fn cg_delettrer_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        ligne: Uuid,
        maintenant: DateTime<Utc>,
    ) -> Result<i64, EntDbError> {
        self.fin_exiger(etab, actor, role, Action::ComptabiliteSaisir)
            .await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        let l: Option<(Option<Uuid>, Uuid, Option<String>)> = sqlx::query_as(
            "SELECT tiers_id, compte_id, lettrage_code FROM ent_cg_ecriture_ligne WHERE etablissement_id = $1 AND id = $2 FOR UPDATE",
        )
        .bind(etab)
        .bind(ligne)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        let (tiers, compte, code) = l.ok_or_else(|| refus("ligne inconnue"))?;
        let (Some(tiers), Some(code)) = (tiers, code) else {
            return Err(conflit("cette ligne n'est pas lettrée"));
        };
        let n = sqlx::query(
            "UPDATE ent_cg_ecriture_ligne SET lettrage_code = NULL, lettre_le = NULL \
              WHERE etablissement_id = $1 AND tiers_id = $2 AND compte_id = $3 AND lettrage_code = $4",
        )
        .bind(etab)
        .bind(tiers)
        .bind(compte)
        .bind(code)
        .execute(&mut *tx)
        .await
        .map_err(db)?
        .rows_affected() as i64;
        geste(
            &mut tx,
            etab,
            actor,
            "lettrage_retire",
            Some(ligne),
            None,
            maintenant,
        )
        .await?;
        tx.commit().await.map_err(db)?;
        Ok(n)
    }

    /// Pose tous les lettrages automatiques possibles (`comptabilite.saisir`), au plus 500 par appel.
    pub async fn cg_lettrer_auto_a(
        &self,
        etab: Uuid,
        actor: Uuid,
        role: &str,
        maintenant: DateTime<Utc>,
    ) -> Result<RapportLettrageDto, EntDbError> {
        self.fin_exiger(etab, actor, role, Action::ComptabiliteSaisir)
            .await?;
        let mut tx = TenantTx::begin(self.pool(), etab).await.map_err(db)?;
        entite_id(&mut tx, etab).await?;
        let l = non_lettrees(&mut tx, etab, None).await?;
        let mut rapport = RapportLettrageDto::default();
        let ids_ligne: HashMap<Uuid, (String, String)> = l
            .iter()
            .map(|x| {
                (
                    x.ligne_id,
                    (x.tiers_numero.clone(), x.compte_numero.clone()),
                )
            })
            .collect();
        for prop in apparier(&l).into_iter().take(MAX_LETTRAGES_AUTO) {
            let (tiers_num, compte_num) = &ids_ligne[&prop.ligne_ids[0]];
            let r: Option<(Uuid, Uuid)> = sqlx::query_as(
                "SELECT t.id, c.id FROM ent_cg_tiers t, ent_cg_compte c \
                  WHERE t.etablissement_id = $1 AND t.numero = $2 AND c.etablissement_id = $1 AND c.numero = $3 AND c.entite_id = t.entite_id",
            )
            .bind(etab)
            .bind(tiers_num)
            .bind(compte_num)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
            let Some((tiers, compte)) = r else { continue };
            poser(&mut tx, etab, tiers, compte, &prop.ligne_ids, maintenant).await?;
            rapport.lettrages += 1;
            rapport.lignes += prop.ligne_ids.len() as i64;
        }
        if rapport.lettrages > 0 {
            geste(
                &mut tx,
                etab,
                actor,
                "lettrage_pose",
                None,
                None,
                maintenant,
            )
            .await?;
        }
        tx.commit().await.map_err(db)?;
        Ok(rapport)
    }
}

/// Apparie, par tiers et par compte, chaque débit avec un crédit de même montant (le plus ancien d'abord).
pub(crate) fn apparier(lignes: &[LigneALettrerDto]) -> Vec<LettrageDto> {
    let mut groupes: BTreeMap<(&str, &str), Vec<&LigneALettrerDto>> = BTreeMap::new();
    for l in lignes {
        groupes
            .entry((l.tiers_numero.as_str(), l.compte_numero.as_str()))
            .or_default()
            .push(l);
    }
    let mut out = Vec::new();
    for ((tiers, compte), ls) in groupes {
        let mut credits: HashMap<i64, VecDeque<&LigneALettrerDto>> = HashMap::new();
        for l in ls
            .iter()
            .filter(|l| l.credit_centimes > 0 && l.debit_centimes == 0)
        {
            credits.entry(l.credit_centimes).or_default().push_back(l);
        }
        for d in ls
            .iter()
            .filter(|l| l.debit_centimes > 0 && l.credit_centimes == 0)
        {
            if let Some(c) = credits
                .get_mut(&d.debit_centimes)
                .and_then(VecDeque::pop_front)
            {
                out.push(LettrageDto {
                    code: String::new(),
                    tiers_numero: tiers.to_string(),
                    compte_numero: compte.to_string(),
                    ligne_ids: vec![d.ligne_id, c.ligne_id],
                    montant_centimes: d.debit_centimes,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(id: u128, tiers: &str, debit: i64, credit: i64) -> LigneALettrerDto {
        LigneALettrerDto {
            ligne_id: Uuid::from_u128(id),
            date_ecriture: NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
            journal_code: "VT".into(),
            numero: None,
            piece_ref: None,
            libelle: "x".into(),
            compte_numero: "411000".into(),
            tiers_numero: tiers.into(),
            debit_centimes: debit,
            credit_centimes: credit,
        }
    }

    #[test]
    fn codes_comme_les_colonnes_d_un_tableur() {
        assert_eq!(code_lettrage(0), "A");
        assert_eq!(code_lettrage(25), "Z");
        assert_eq!(code_lettrage(26), "AA");
        assert_eq!(code_lettrage(27), "AB");
        assert_eq!(code_lettrage(701), "ZZ");
        assert_eq!(code_lettrage(702), "AAA");
    }

    #[test]
    fn appariement_par_tiers_montant_egal_le_plus_ancien_d_abord() {
        let lignes = [
            l(1, "C000001", 9_000, 0),
            l(2, "C000001", 4_000, 0),
            l(3, "C000001", 0, 9_000),
            l(4, "C000002", 0, 4_000), // autre tiers : jamais apparié avec la ligne 2
            l(5, "C000001", 0, 7_777), // sans débit de même montant
        ];
        let p = apparier(&lignes);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].ligne_ids, vec![Uuid::from_u128(1), Uuid::from_u128(3)]);
        assert_eq!(p[0].montant_centimes, 9_000);
    }

    #[test]
    fn deux_debits_egaux_prennent_deux_credits_egaux_dans_l_ordre() {
        let lignes = [
            l(1, "C000001", 100, 0),
            l(2, "C000001", 100, 0),
            l(3, "C000001", 0, 100),
            l(4, "C000001", 0, 100),
        ];
        let p = apparier(&lignes);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].ligne_ids, vec![Uuid::from_u128(1), Uuid::from_u128(3)]);
        assert_eq!(p[1].ligne_ids, vec![Uuid::from_u128(2), Uuid::from_u128(4)]);
    }
}
