//! Bourses (socle 26, lot B1) : `GET /moi/bourses` d'`ent-api`. Le serveur décide qui voit quoi (responsables de l'élève,
//! élève majeur) et ne renvoie jamais le texte libre d'un motif : seulement le libellé du motif codé. Montants en centimes.

use chrono::{DateTime, Utc};
use serde::Deserialize;
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

/// Un dossier de bourse tel que la famille le lit.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct DossierBourseFamille {
    pub id: Uuid,
    pub eleve_id: Uuid,
    pub eleve_nom: String,
    pub eleve_prenom: String,
    pub annee_scolaire: String,
    pub campagne_libelle: String,
    pub statut: String,
    pub statut_libelle: String,
    pub echelon: Option<i16>,
    pub montant_annuel_centimes: Option<i64>,
    pub trimestres_centimes: Option<[i64; 3]>,
    pub mode_versement: Option<String>,
    pub motif_libelle: Option<String>,
    pub decide_le: Option<DateTime<Utc>>,
}

impl ApiClient {
    /// `GET /moi/bourses` : les dossiers de bourse des enfants de la personne connectée (ou les siens, si majeure).
    pub async fn bourses_mes_dossiers(&self) -> Result<Vec<DossierBourseFamille>, ApiError> {
        self.appel(Methode::Get, "/moi/bourses", None).await
    }
}
