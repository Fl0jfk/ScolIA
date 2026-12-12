//! Achats de la comptabilité (socle 48, lots CG5 à CG7a) : routes `/comptabilite/fournisseurs/*` et `/comptabilite/achats/*`
//! d'`ent-api`. Droits, séparation des tâches, seuils, rapprochement et double validation sont décidés par le serveur ; ce
//! client transporte. Aucun IBAN en clair ne traverse ce client en lecture (masques seulement).

use ent_types::comptabilite_achats::*;
use serde_json::json;
use uuid::Uuid;

use crate::{ApiClient, ApiError, Methode};

fn corps<T: serde::Serialize>(valeur: &T) -> Result<serde_json::Value, ApiError> {
    serde_json::to_value(valeur).map_err(|e| ApiError::Decodage(e.to_string()))
}

/// Encodage d'une valeur de paramètre d'adresse (tout sauf lettres, chiffres et `-_.~`).
fn encoder(valeur: &str) -> String {
    let mut s = String::new();
    for b in valeur.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

/// Ajoute `?a=b&c=d` pour les paramètres présents et non vides.
fn avec_parametres(base: &str, parametres: &[(&str, Option<String>)]) -> String {
    let morceaux: Vec<String> = parametres
        .iter()
        .filter_map(|(k, v)| {
            v.as_ref()
                .filter(|v| !v.is_empty())
                .map(|v| format!("{k}={}", encoder(v)))
        })
        .collect();
    if morceaux.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", morceaux.join("&"))
    }
}

impl ApiClient {
    // ───────────── fournisseurs (CG5) ─────────────

    /// `GET /comptabilite/fournisseurs?etat=…&q=…`.
    pub async fn ach_fournisseurs(
        &self,
        etat: Option<&str>,
        q: Option<&str>,
    ) -> Result<Vec<FournisseurDto>, ApiError> {
        let chemin = avec_parametres(
            "/comptabilite/fournisseurs",
            &[
                ("etat", etat.map(str::to_string)),
                ("q", q.map(str::to_string)),
            ],
        );
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `GET /comptabilite/fournisseurs/{id}` : fiche, contacts, banques masquées, vigilances, doublons.
    pub async fn ach_fournisseur(&self, id: Uuid) -> Result<FournisseurDetailDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/comptabilite/fournisseurs/{id}"),
            None,
        )
        .await
    }

    /// `POST /comptabilite/fournisseurs`.
    pub async fn ach_creer_fournisseur(
        &self,
        b: &CreerFournisseurBody,
    ) -> Result<FournisseurDetailDto, ApiError> {
        self.appel(Methode::Post, "/comptabilite/fournisseurs", Some(corps(b)?))
            .await
    }

    /// `PUT /comptabilite/fournisseurs/{id}`.
    pub async fn ach_modifier_fournisseur(
        &self,
        id: Uuid,
        b: &ModifierFournisseurBody,
    ) -> Result<FournisseurDetailDto, ApiError> {
        self.appel(
            Methode::Put,
            &format!("/comptabilite/fournisseurs/{id}"),
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /comptabilite/fournisseurs/{id}/bloquer`.
    pub async fn ach_bloquer_fournisseur(
        &self,
        id: Uuid,
        motif: &str,
    ) -> Result<FournisseurDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/fournisseurs/{id}/bloquer"),
            Some(json!({ "motif": motif })),
        )
        .await
    }

    /// `POST /comptabilite/fournisseurs/{id}/debloquer`.
    pub async fn ach_debloquer_fournisseur(&self, id: Uuid) -> Result<FournisseurDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/fournisseurs/{id}/debloquer"),
            Some(json!({})),
        )
        .await
    }

    /// `POST /comptabilite/fournisseurs/{id}/archiver`.
    pub async fn ach_archiver_fournisseur(&self, id: Uuid) -> Result<FournisseurDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/fournisseurs/{id}/archiver"),
            Some(json!({})),
        )
        .await
    }

    /// `POST /comptabilite/fournisseurs/{id}/contacts`.
    pub async fn ach_ajouter_contact(
        &self,
        id: Uuid,
        b: &AjouterContactBody,
    ) -> Result<Vec<ContactFournisseurDto>, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/fournisseurs/{id}/contacts"),
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /comptabilite/fournisseurs/{id}/contacts/{contact}/retirer`.
    pub async fn ach_retirer_contact(
        &self,
        id: Uuid,
        contact: Uuid,
    ) -> Result<Vec<ContactFournisseurDto>, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/fournisseurs/{id}/contacts/{contact}/retirer"),
            Some(json!({})),
        )
        .await
    }

    /// `POST /comptabilite/fournisseurs/{id}/vigilances`.
    pub async fn ach_saisir_vigilance(
        &self,
        id: Uuid,
        b: &SaisirVigilanceBody,
    ) -> Result<Vec<VigilanceDto>, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/fournisseurs/{id}/vigilances"),
            Some(corps(b)?),
        )
        .await
    }

    /// `GET /comptabilite/fournisseurs/vigilances?jours=…` : attestations à échéance.
    pub async fn ach_vigilances(&self, jours: Option<i64>) -> Result<Vec<VigilanceDto>, ApiError> {
        let chemin = avec_parametres(
            "/comptabilite/fournisseurs/vigilances",
            &[("jours", jours.map(|j| j.to_string()))],
        );
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `GET /comptabilite/fournisseurs/doublons` : couples de fiches probablement en double.
    pub async fn ach_doublons(
        &self,
    ) -> Result<Vec<(DoublonFournisseurDto, DoublonFournisseurDto)>, ApiError> {
        self.appel(Methode::Get, "/comptabilite/fournisseurs/doublons", None)
            .await
    }

    /// `POST /comptabilite/fournisseurs/{id}/fusionner`.
    pub async fn ach_fusionner(
        &self,
        id: Uuid,
        b: &FusionnerFournisseursBody,
    ) -> Result<FusionFournisseursDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/fournisseurs/{id}/fusionner"),
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /comptabilite/fournisseurs/{id}/iban` : proposition d'un IBAN (le clair part, jamais ne revient).
    pub async fn ach_proposer_iban(
        &self,
        id: Uuid,
        b: &ProposerIbanBody,
    ) -> Result<PropositionIbanDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/fournisseurs/{id}/iban"),
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /comptabilite/fournisseurs/iban/{banque}/contre-appel`.
    pub async fn ach_contre_appel(
        &self,
        banque: Uuid,
        b: &ContreAppelBody,
    ) -> Result<BanqueFournisseurDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/fournisseurs/iban/{banque}/contre-appel"),
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /comptabilite/fournisseurs/iban/{banque}/valider` (second valideur, différent du préparateur).
    pub async fn ach_valider_iban(&self, banque: Uuid) -> Result<BanqueFournisseurDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/fournisseurs/iban/{banque}/valider"),
            Some(json!({})),
        )
        .await
    }

    /// `POST /comptabilite/fournisseurs/iban/{banque}/refuser`.
    pub async fn ach_refuser_iban(
        &self,
        banque: Uuid,
        motif: &str,
    ) -> Result<BanqueFournisseurDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/fournisseurs/iban/{banque}/refuser"),
            Some(json!({ "motif": motif })),
        )
        .await
    }

    // ───────────── demandes d'achat (CG3) ─────────────

    /// `GET /comptabilite/achats/demandes?portee=…&etat=…`.
    pub async fn ach_demandes(
        &self,
        portee: Option<&str>,
        etat: Option<&str>,
    ) -> Result<Vec<DemandeDto>, ApiError> {
        let chemin = avec_parametres(
            "/comptabilite/achats/demandes",
            &[
                ("portee", portee.map(str::to_string)),
                ("etat", etat.map(str::to_string)),
            ],
        );
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `GET /comptabilite/achats/demandes/{id}`.
    pub async fn ach_demande(&self, id: Uuid) -> Result<DemandeDetailDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/comptabilite/achats/demandes/{id}"),
            None,
        )
        .await
    }

    /// `POST /comptabilite/achats/demandes`.
    pub async fn ach_creer_demande(
        &self,
        b: &CreerDemandeBody,
    ) -> Result<DemandeDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            "/comptabilite/achats/demandes",
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /comptabilite/achats/demandes/{id}/devis`.
    pub async fn ach_ajouter_devis(
        &self,
        id: Uuid,
        b: &AjouterDevisBody,
    ) -> Result<DemandeDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/demandes/{id}/devis"),
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /comptabilite/achats/demandes/{id}/soumettre`.
    pub async fn ach_soumettre_demande(
        &self,
        id: Uuid,
        b: &SoumettreDemandeBody,
    ) -> Result<DemandeDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/demandes/{id}/soumettre"),
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /comptabilite/achats/demandes/{id}/{decision}` : `valider`, `refuser`, `renvoyer` ou `annuler`.
    pub async fn ach_decider_demande(
        &self,
        id: Uuid,
        decision: &str,
        motif: Option<&str>,
    ) -> Result<DemandeDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/demandes/{id}/{decision}"),
            Some(json!({ "motif": motif })),
        )
        .await
    }

    // ───────────── commandes, réceptions, contrats (CG4) ─────────────

    /// `GET /comptabilite/achats/commandes?etat=…`.
    pub async fn ach_commandes(&self, etat: Option<&str>) -> Result<Vec<CommandeDto>, ApiError> {
        let chemin = avec_parametres(
            "/comptabilite/achats/commandes",
            &[("etat", etat.map(str::to_string))],
        );
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `GET /comptabilite/achats/commandes/{id}`.
    pub async fn ach_commande(&self, id: Uuid) -> Result<CommandeDetailDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/comptabilite/achats/commandes/{id}"),
            None,
        )
        .await
    }

    /// `POST /comptabilite/achats/commandes`.
    pub async fn ach_creer_commande(
        &self,
        b: &CreerCommandeBody,
    ) -> Result<CommandeDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            "/comptabilite/achats/commandes",
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /comptabilite/achats/commandes/{id}/envoyer`.
    pub async fn ach_envoyer_commande(&self, id: Uuid) -> Result<CommandeDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/commandes/{id}/envoyer"),
            Some(json!({})),
        )
        .await
    }

    /// `POST /comptabilite/achats/commandes/{id}/{decision}` : `annuler` ou `solder`, avec un motif.
    pub async fn ach_decider_commande(
        &self,
        id: Uuid,
        decision: &str,
        motif: Option<&str>,
    ) -> Result<CommandeDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/commandes/{id}/{decision}"),
            Some(json!({ "motif": motif })),
        )
        .await
    }

    /// `POST /comptabilite/achats/commandes/{id}/receptions`.
    pub async fn ach_enregistrer_reception(
        &self,
        id: Uuid,
        b: &EnregistrerReceptionBody,
    ) -> Result<ReceptionResultatDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/commandes/{id}/receptions"),
            Some(corps(b)?),
        )
        .await
    }

    /// `GET /comptabilite/achats/commandes/reliquats`.
    pub async fn ach_reliquats(&self) -> Result<Vec<ReliquatDto>, ApiError> {
        self.appel(
            Methode::Get,
            "/comptabilite/achats/commandes/reliquats",
            None,
        )
        .await
    }

    /// `GET /comptabilite/achats/contrats`.
    pub async fn ach_contrats(&self) -> Result<Vec<ContratDto>, ApiError> {
        self.appel(Methode::Get, "/comptabilite/achats/contrats", None)
            .await
    }

    /// `GET /comptabilite/achats/contrats/a-echoir?jours=…` : contrats proches de leur date limite de résiliation.
    pub async fn ach_contrats_a_echoir(
        &self,
        jours: Option<i64>,
    ) -> Result<Vec<ContratDto>, ApiError> {
        let chemin = avec_parametres(
            "/comptabilite/achats/contrats/a-echoir",
            &[("jours", jours.map(|j| j.to_string()))],
        );
        self.appel(Methode::Get, &chemin, None).await
    }

    // ───────────── factures fournisseurs (CG6) ─────────────

    /// `GET /comptabilite/achats/factures?etat=…&fournisseur_id=…`.
    pub async fn ach_factures(
        &self,
        etat: Option<&str>,
        fournisseur_id: Option<Uuid>,
    ) -> Result<Vec<FactureFournisseurDto>, ApiError> {
        let chemin = avec_parametres(
            "/comptabilite/achats/factures",
            &[
                ("etat", etat.map(str::to_string)),
                ("fournisseur_id", fournisseur_id.map(|i| i.to_string())),
            ],
        );
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `GET /comptabilite/achats/factures/{id}`.
    pub async fn ach_facture(&self, id: Uuid) -> Result<FactureDetailDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/comptabilite/achats/factures/{id}"),
            None,
        )
        .await
    }

    /// `POST /comptabilite/achats/factures`.
    pub async fn ach_deposer_facture(
        &self,
        b: &DeposerFactureBody,
    ) -> Result<FactureDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            "/comptabilite/achats/factures",
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /comptabilite/achats/factures/{id}/{action}` sans motif : `rapprocher` ou `bon-a-payer`.
    pub async fn ach_action_facture(
        &self,
        id: Uuid,
        action: &str,
    ) -> Result<FactureDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/factures/{id}/{action}"),
            Some(json!({})),
        )
        .await
    }

    /// `POST /comptabilite/achats/factures/{id}/{action}` avec motif : `accepter-ecart`, `debloquer` ou `annuler`.
    pub async fn ach_decider_facture(
        &self,
        id: Uuid,
        action: &str,
        motif: &str,
    ) -> Result<FactureDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/factures/{id}/{action}"),
            Some(json!({ "motif": motif })),
        )
        .await
    }

    /// `POST /comptabilite/achats/factures/{id}/litige`.
    pub async fn ach_ouvrir_litige(
        &self,
        id: Uuid,
        b: &OuvrirLitigeBody,
    ) -> Result<FactureDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/factures/{id}/litige"),
            Some(corps(b)?),
        )
        .await
    }

    /// `POST /comptabilite/achats/factures/{id}/litige/echanges`.
    pub async fn ach_echange_litige(
        &self,
        id: Uuid,
        message: &str,
    ) -> Result<FactureDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/factures/{id}/litige/echanges"),
            Some(json!({ "message": message })),
        )
        .await
    }

    /// `POST /comptabilite/achats/factures/{id}/litige/clore`.
    pub async fn ach_clore_litige(
        &self,
        id: Uuid,
        b: &ClorreLitigeBody,
    ) -> Result<FactureDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/factures/{id}/litige/clore"),
            Some(corps(b)?),
        )
        .await
    }

    // ───────────── lots de paiement SEPA (CG7a) ─────────────

    /// `GET /comptabilite/achats/emetteur` : compte émetteur (masque), `None` tant qu'il n'est pas défini.
    pub async fn ach_emetteur(&self) -> Result<Option<EmetteurVirementDto>, ApiError> {
        self.appel(Methode::Get, "/comptabilite/achats/emetteur", None)
            .await
    }

    /// `POST /comptabilite/achats/emetteur`.
    pub async fn ach_definir_emetteur(
        &self,
        b: &DefinirEmetteurBody,
    ) -> Result<EmetteurVirementDto, ApiError> {
        self.appel(
            Methode::Post,
            "/comptabilite/achats/emetteur",
            Some(corps(b)?),
        )
        .await
    }

    /// `GET /comptabilite/achats/paiements/a-payer?horizon_jours=…`.
    pub async fn ach_a_payer(
        &self,
        horizon_jours: Option<i64>,
    ) -> Result<Vec<FacturePayableDto>, ApiError> {
        let chemin = avec_parametres(
            "/comptabilite/achats/paiements/a-payer",
            &[("horizon_jours", horizon_jours.map(|j| j.to_string()))],
        );
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `GET /comptabilite/achats/lots?etat=…`.
    pub async fn ach_lots(&self, etat: Option<&str>) -> Result<Vec<LotPaiementDto>, ApiError> {
        let chemin = avec_parametres(
            "/comptabilite/achats/lots",
            &[("etat", etat.map(str::to_string))],
        );
        self.appel(Methode::Get, &chemin, None).await
    }

    /// `GET /comptabilite/achats/lots/{id}`.
    pub async fn ach_lot(&self, id: Uuid) -> Result<LotDetailDto, ApiError> {
        self.appel(
            Methode::Get,
            &format!("/comptabilite/achats/lots/{id}"),
            None,
        )
        .await
    }

    /// `POST /comptabilite/achats/lots`.
    pub async fn ach_preparer_lot(&self, b: &PreparerLotBody) -> Result<LotDetailDto, ApiError> {
        self.appel(Methode::Post, "/comptabilite/achats/lots", Some(corps(b)?))
            .await
    }

    /// `POST /comptabilite/achats/lots/{id}/soumettre`.
    pub async fn ach_soumettre_lot(&self, id: Uuid) -> Result<LotDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/lots/{id}/soumettre"),
            Some(json!({})),
        )
        .await
    }

    /// `POST /comptabilite/achats/lots/{id}/valider` : le valideur se réauthentifie par son mot de passe (R-CG23).
    pub async fn ach_valider_lot(
        &self,
        id: Uuid,
        mot_de_passe: &str,
    ) -> Result<LotDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/lots/{id}/valider"),
            Some(json!({ "mot_de_passe": mot_de_passe })),
        )
        .await
    }

    /// `POST /comptabilite/achats/lots/{id}/fichier` : fichier de virement SEPA, toujours le même pour un lot donné.
    pub async fn ach_fichier_lot(&self, id: Uuid) -> Result<FichierVirementDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/lots/{id}/fichier"),
            Some(json!({})),
        )
        .await
    }

    /// `POST /comptabilite/achats/lots/{id}/remettre`.
    pub async fn ach_remettre_lot(
        &self,
        id: Uuid,
        reference: Option<&str>,
    ) -> Result<LotDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/lots/{id}/remettre"),
            Some(json!({ "reference": reference })),
        )
        .await
    }

    /// `POST /comptabilite/achats/lots/{id}/annuler`.
    pub async fn ach_annuler_lot(
        &self,
        id: Uuid,
        motif: Option<&str>,
    ) -> Result<LotDetailDto, ApiError> {
        self.appel(
            Methode::Post,
            &format!("/comptabilite/achats/lots/{id}/annuler"),
            Some(json!({ "motif": motif })),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parametres_vides_ignores_et_valeurs_encodees() {
        assert_eq!(avec_parametres("/x", &[("a", None)]), "/x");
        assert_eq!(avec_parametres("/x", &[("a", Some(String::new()))]), "/x");
        assert_eq!(
            avec_parametres(
                "/x",
                &[("q", Some("é &=".into())), ("etat", Some("actif".into()))]
            ),
            "/x?q=%C3%A9%20%26%3D&etat=actif"
        );
    }
}
