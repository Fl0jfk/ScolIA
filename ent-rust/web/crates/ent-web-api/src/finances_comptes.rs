//! Comptes payeurs (socle 24, lots F1 et F2) : routes `/finances/guichet/*`, `/finances/comptes`,
//! `/finances/eleves/{id}/payeurs|designations` et `/finances/consequences*` d'`ent-api`, inchangées. Les types de
//! réponse sont ceux d'`ent-types` (partagés avec le serveur). Montants en centimes, parts en points de base
//! (10 000 = 100 %) : jamais de flottant. Qui voit quoi (guichet, comptes, conséquences) et la règle des parts
//! sont décidés par le serveur ; ce client ne fait que relayer.

use chrono::NaiveDate;
use ent_types::finances_comptes::{
    CompteDto, ConsequenceDto, GuichetCompteDto, GuichetPayeurDto, PayeursDto,
    ResultatConsequencesDto, ResultatDesignationDto,
};
use serde::Serialize;
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

/// Une part d'une répartition : compte payeur, part en points de base, rang (1 principal, 2 suivant).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SaisiePart {
    pub compte_id: Uuid,
    pub part_bps: i32,
    pub rang: i16,
}

/// Pièce de répartition : jugement, convention homologuée ou accord des deux.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SaisiePiece {
    pub nature: String,
    pub reference: String,
    pub document_id: Option<Uuid>,
}

/// Corps de `POST /finances/eleves/{id}/designations`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SaisieDesignation {
    pub categorie: String,
    pub parts: Vec<SaisiePart>,
    pub date_effet: NaiveDate,
    pub piece: Option<SaisiePiece>,
    pub motif: Option<String>,
}

impl ApiClient {
    /// `GET /finances/guichet/recherche` : nom et prénom complets du payeur présent (5 résultats au plus, sans
    /// adresse ni solde). Soumise au quota du guichet et journalisée. `auth` : `presentiel`, `espace_connecte` ou
    /// `rappel_numero_enregistre`.
    pub async fn guichet_rechercher(
        &self,
        nom: &str,
        prenom: &str,
        auth: &str,
    ) -> Result<Vec<GuichetPayeurDto>, ApiError> {
        self.appel(
            Methode::Get,
            &format!(
                "/finances/guichet/recherche?nom={}&prenom={}&auth={auth}",
                crate::communication::encoder_requete(nom),
                crate::communication::encoder_requete(prenom)
            ),
            None,
        )
        .await
    }

    /// `GET /finances/guichet/comptes/{id}` : solde, échéances et (selon le rôle) documents du seul payeur présent.
    pub async fn guichet_compte(
        &self,
        compte: Uuid,
        auth: &str,
    ) -> Result<GuichetCompteDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/finances/guichet/comptes/{compte}?auth={auth}"),
            None,
        )
        .await
    }

    /// `GET /finances/comptes` : les comptes débiteurs (`facturation.lire`).
    pub async fn finances_comptes(&self) -> Result<Vec<CompteDto>, ApiError> {
        self.appel(Methode::Get, "/finances/comptes", None).await
    }

    /// `GET /finances/eleves/{id}/payeurs?categorie=&date=` : la répartition en vigueur à une date.
    pub async fn finances_payeurs(
        &self,
        eleve: Uuid,
        categorie: &str,
        date: Option<NaiveDate>,
    ) -> Result<PayeursDto, ApiError> {
        let mut chemin = format!("/finances/eleves/{eleve}/payeurs?categorie={categorie}");
        if let Some(d) = date {
            chemin.push_str(&format!("&date={d}"));
        }
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `POST /finances/eleves/{id}/designations` : propose une répartition. Effective tout de suite avec une pièce,
    /// sinon en attente de l'acceptation des payeurs désignés.
    pub async fn finances_designer_payeurs(
        &self,
        eleve: Uuid,
        saisie: &SaisieDesignation,
    ) -> Result<ResultatDesignationDto, ApiError> {
        let corps = serde_json::to_value(saisie).map_err(|e| ApiError::Decodage(e.to_string()))?;
        self.appel(
            Methode::Post,
            &format!("/finances/eleves/{eleve}/designations"),
            Some(corps),
        )
        .await
    }

    /// `GET /finances/consequences?eleve_id=` : conséquences proposées sur les pièces déjà émises.
    pub async fn finances_consequences(
        &self,
        eleve: Option<Uuid>,
    ) -> Result<Vec<ConsequenceDto>, ApiError> {
        let chemin = match eleve {
            Some(e) => format!("/finances/consequences?eleve_id={e}"),
            None => "/finances/consequences".to_string(),
        };
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `POST /finances/consequences/{groupe}/decision` : applique (brouillons d'avoir à émettre ensuite) ou refuse
    /// (motif obligatoire).
    pub async fn finances_decider_consequences(
        &self,
        groupe: Uuid,
        appliquer: bool,
        motif: Option<&str>,
    ) -> Result<ResultatConsequencesDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/finances/consequences/{groupe}/decision"),
            Some(serde_json::json!({ "appliquer": appliquer, "motif": motif })),
        )
        .await
    }
}
