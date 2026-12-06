//! Socle 43, lots P1 à P3 et T1 : famille, appel de l'assiduité, facturation, attestation, avis de transport.
//! Sans `ENT_DATABASE_URL` : ignorés en local et **en échec en CI**.

use super::*;
use chrono::{Duration, NaiveDate, NaiveTime};
use ent_types::periscolaire::*;
use uuid::Uuid;

const MDP: &str = "MotDePasse-P43-Aa9!";

async fn connecter() -> Option<PgEnt> {
    let url = crate::url_guard::url_labo_ou_echec()?;
    assert_local_postgres_url(&url).expect("ENT_DATABASE_URL doit être locale");
    let ent = PgEnt::connect(&url).await.expect("connect");
    ent.migrate().await.expect("migrate");
    Some(ent)
}

async fn compte(ent: &PgEnt, etab: Uuid, role: &str) -> Uuid {
    let email = format!("p43s-{role}-{}@ent.local", Uuid::new_v4().simple());
    ent.register_user(&email, MDP, Some(&format!("Nom {role}")), etab, role).await.expect("compte").id
}

async fn eleve(ent: &PgEnt, etab: Uuid) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO ent_eleve (id, etablissement_id, nom, prenom, status, created_at, updated_at) VALUES ($1,$2,'Nom','Prenom','actif', now(), now())")
        .bind(id).bind(etab).execute(ent.pool_verif()).await.unwrap();
    id
}

/// Un compte parent lié à l'élève avec autorité parentale.
async fn parent_de(ent: &PgEnt, etab: Uuid, eleve: Uuid) -> Uuid {
    let user = compte(ent, etab, "parent").await;
    let personne = Uuid::new_v4();
    sqlx::query("INSERT INTO ent_personne (id, etablissement_id, nom, user_id, source) VALUES ($1,$2,'Parent',$3,'saisie')")
        .bind(personne).bind(etab).bind(user).execute(ent.pool_verif()).await.expect("personne du parent");
    sqlx::query("INSERT INTO ent_eleve_lien (id, etablissement_id, eleve_id, user_id, personne_id, lien, autorite_parentale) VALUES ($1, $2, $3, $4, $5, 'parent', true)")
        .bind(Uuid::new_v4()).bind(etab).bind(eleve).bind(user).bind(personne).execute(ent.pool_verif()).await.unwrap();
    user
}

async fn notifs(ent: &PgEnt, etab: Uuid, user: Uuid, kind: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM ent_notification WHERE etablissement_id = $1 AND destinataire_user_id = $2 AND kind = $3")
        .bind(etab).bind(user).bind(kind).fetch_one(ent.pool_verif()).await.unwrap()
}

struct Cadre {
    ent: PgEnt,
    etab: Uuid,
    jour: NaiveDate,
    direction: Uuid,
}

impl Cadre {
    async fn nouveau() -> Option<Cadre> {
        let ent = connecter().await?;
        let etab = Uuid::new_v4();
        let jour = ent.aujourdhui_etablissement(etab).await.unwrap();
        let direction = compte(&ent, etab, "direction").await;
        Some(Cadre { ent, etab, jour, direction })
    }
    async fn activite(&self, nature: &str, places: Option<i16>, tarif: Option<i32>) -> ActiviteDto {
        let b = CreerActiviteBody {
            code: format!("a_{}", &Uuid::new_v4().simple().to_string()[..8]),
            libelle: "Étude du soir".into(),
            nature: nature.into(),
            site_id: None,
            responsable_agent_id: None,
            places,
            jours: vec![1, 2, 3, 4, 5, 6, 7],
            heure_debut: NaiveTime::from_hms_opt(17, 0, 0).unwrap(),
            heure_fin: NaiveTime::from_hms_opt(18, 0, 0).unwrap(),
            du: self.jour - Duration::days(30),
            au: self.jour + Duration::days(30),
            tarif_centimes: tarif,
        };
        let a = self.ent.creer_activite_for_actor(self.etab, self.direction, "direction", &b).await.unwrap();
        self.ent.changer_etat_activite_for_actor(self.etab, self.direction, "direction", a.id, "ouverte").await.unwrap()
    }
    async fn seances(&self, a: Uuid, du: i64, au: i64) -> Vec<SeanceDto> {
        let b = GenererSeancesBody { du: self.jour + Duration::days(du), au: self.jour + Duration::days(au) };
        self.ent.generer_seances_for_actor(self.etab, self.direction, "direction", a, &b).await.unwrap()
    }
}

#[tokio::test]
async fn famille_inscrit_son_enfant_liste_d_attente_promotion_avis_et_calendrier() {
    let Some(c) = Cadre::nouveau().await else { return };
    let a = c.activite("club", Some(1), None).await;
    let (e1, e2) = (eleve(&c.ent, c.etab).await, eleve(&c.ent, c.etab).await);
    let (p1, p2) = (parent_de(&c.ent, c.etab, e1).await, parent_de(&c.ent, c.etab, e2).await);
    // La famille voit l'activité pour son enfant seulement.
    let l = c.ent.activites_famille_for_actor(c.etab, p1).await.unwrap();
    assert_eq!(l.len(), 1);
    assert_eq!((l[0].eleve_id, l[0].inscription_etat.clone()), (e1, None));
    assert_eq!(l[0].eleve_libelle, "Prenom Nom");
    // Elle ne peut pas inscrire l'enfant d'un autre (404 uniforme).
    assert!(c.ent.demander_inscription_famille_for_actor(c.etab, p2, a.id, &DemandeInscriptionBody { eleve_id: e1 }).await.is_err());
    // Sa demande vaut autorisation : place attribuée ; l'autre famille rejoint la liste d'attente.
    let i1 = c.ent.demander_inscription_famille_for_actor(c.etab, p1, a.id, &DemandeInscriptionBody { eleve_id: e1 }).await.unwrap();
    assert_eq!(i1.etat, "inscrit");
    let i2 = c.ent.demander_inscription_famille_for_actor(c.etab, p2, a.id, &DemandeInscriptionBody { eleve_id: e2 }).await.unwrap();
    assert_eq!((i2.etat.as_str(), i2.rang_attente), ("attente", Some(1)));
    // Une famille ne retire que ses propres inscriptions.
    assert!(c.ent.retirer_inscription_famille_for_actor(c.etab, p2, i1.id).await.is_err());
    // Le retrait de la première famille promeut la seconde, qui est prévenue.
    let r = c.ent.retirer_inscription_famille_for_actor(c.etab, p1, i1.id).await.unwrap();
    assert_eq!((r.etat.as_str(), r.promue.clone()), ("retire", vec![i2.id]));
    assert_eq!(notifs(&c.ent, c.etab, p2, "periscolaire.place_attribuee").await, 1);
    assert_eq!(notifs(&c.ent, c.etab, p1, "periscolaire.place_attribuee").await, 0);
    // Calendrier : séances à venir de l'enfant inscrit ; l'annulation prévient la famille et se voit au calendrier.
    let s = c.seances(a.id, 1, 3).await;
    let cal = c.ent.calendrier_famille_for_actor(c.etab, p2).await.unwrap();
    assert_eq!(cal.len(), 3);
    assert!(c.ent.calendrier_famille_for_actor(c.etab, p1).await.unwrap().is_empty());
    let demain = s.iter().find(|x| x.jour == c.jour + Duration::days(1)).unwrap().id;
    c.ent.annuler_seance_activite_for_actor(c.etab, c.direction, "direction", demain, &AnnulerSeanceBody { motif: "meteo".into() }).await.unwrap();
    assert_eq!(notifs(&c.ent, c.etab, p2, "periscolaire.seance_annulee").await, 1);
    let cal = c.ent.calendrier_famille_for_actor(c.etab, p2).await.unwrap();
    assert_eq!(cal.iter().filter(|x| x.etat == "annulee").count(), 1);
}

#[tokio::test]
async fn appel_dans_l_assiduite_pour_une_etude_seulement() {
    let Some(c) = Cadre::nouveau().await else { return };
    let cpe = compte(&c.ent, c.etab, "cpe").await;
    c.ent.definir_activite_appelee_for_actor(c.etab, c.direction, "direction", "etude", true).await.unwrap();
    let etude = c.activite("etude", Some(10), None).await;
    let club = c.activite("club", Some(10), None).await;
    let e = eleve(&c.ent, c.etab).await;
    for a in [&etude, &club] {
        c.ent.inscrire_for_actor(c.etab, c.direction, "direction", a.id, &InscrireBody { eleve_id: e, autorisee_le: Some(c.jour), autorisation_source: Some("famille".into()) }).await.unwrap();
    }
    let s_etude = c.seances(etude.id, 0, 0).await[0].id;
    let s_club = c.seances(club.id, 0, 0).await[0].id;
    // Un club garde la présence du périscolaire ; une étude s'appelle dans l'assiduité.
    assert!(c.ent.ouvrir_appel_assiduite_for_actor(c.etab, cpe, "cpe", s_club).await.is_err());
    let o = c.ent.ouvrir_appel_assiduite_for_actor(c.etab, cpe, "cpe", s_etude).await.unwrap();
    assert!(!o.deja_ouvert);
    let o2 = c.ent.ouvrir_appel_assiduite_for_actor(c.etab, cpe, "cpe", s_etude).await.unwrap();
    assert_eq!((o2.appel_id, o2.deja_ouvert), (o.appel_id, true));
    // La présence propre est refusée une fois l'appel d'assiduité ouvert.
    let r = c.ent.faire_appel_for_actor(c.etab, c.direction, "direction", s_etude, &AppelBody { presences: vec![] }).await;
    assert!(r.is_err());
    // Un compte sans droit d'appel n'ouvre rien.
    let prof = compte(&c.ent, c.etab, "accueil").await;
    let autre = c.activite("etude", None, None).await;
    c.ent.inscrire_for_actor(c.etab, c.direction, "direction", autre.id, &InscrireBody { eleve_id: e, autorisee_le: Some(c.jour), autorisation_source: Some("famille".into()) }).await.unwrap();
    let s_autre = c.seances(autre.id, 0, 0).await[0].id;
    assert!(c.ent.ouvrir_appel_assiduite_for_actor(c.etab, prof, "accueil", s_autre).await.is_err());
}

#[tokio::test]
async fn attestation_compte_les_presences_par_activite() {
    let Some(c) = Cadre::nouveau().await else { return };
    let a = c.activite("club", None, None).await;
    let e = eleve(&c.ent, c.etab).await;
    c.ent.inscrire_for_actor(c.etab, c.direction, "direction", a.id, &InscrireBody { eleve_id: e, autorisee_le: Some(c.jour), autorisation_source: Some("famille".into()) }).await.unwrap();
    let s = c.seances(a.id, -2, -1).await;
    for (i, st) in ["present", "absent"].iter().enumerate() {
        c.ent.faire_appel_for_actor(c.etab, c.direction, "direction", s[i].id, &AppelBody { presences: vec![LignePresenceBody { eleve_id: e, statut: (*st).into() }] }).await.unwrap();
    }
    let at = c.ent.attestation_presence_for_actor(c.etab, c.direction, "direction", e, c.jour - Duration::days(5), c.jour).await.unwrap();
    assert_eq!(at.eleve_libelle, "Prenom Nom");
    let x = &at.activites[0];
    assert_eq!((x.seances_tenues, x.presences, x.absences, x.excuses), (2, 1, 1, 0));
    assert!(c.ent.attestation_presence_for_actor(c.etab, c.direction, "direction", e, c.jour, c.jour - Duration::days(1)).await.is_err());
    assert!(c.ent.attestation_presence_for_actor(c.etab, c.direction, "direction", Uuid::new_v4(), c.jour - Duration::days(5), c.jour).await.is_err());
}

#[tokio::test]
async fn avis_de_transport_previent_les_familles_une_fois() {
    let Some(c) = Cadre::nouveau().await else { return };
    let arrets = vec![
        ArretBody { ordre: 1, libelle: "Mairie".into(), heure_matin: None, heure_soir: None },
        ArretBody { ordre: 2, libelle: "Collège".into(), heure_matin: None, heure_soir: None },
    ];
    let l = c.ent.creer_ligne_for_actor(c.etab, c.direction, "direction", &CreerLigneBody { code: "l12".into(), libelle: "Ligne 12".into(), organisateur: "region".into(), arrets }).await.unwrap();
    let (e1, e2) = (eleve(&c.ent, c.etab).await, eleve(&c.ent, c.etab).await);
    let (p1, p2) = (parent_de(&c.ent, c.etab, e1).await, parent_de(&c.ent, c.etab, e2).await);
    for e in [e1, e2] {
        c.ent.abonner_for_actor(c.etab, c.direction, "direction", l.id, &AbonnerBody { eleve_id: e, arret_montee_id: l.arrets[0].id, arret_descente_id: l.arrets[1].id, jours: Some(vec![1, 2, 3, 4, 5, 6, 7]), du: c.jour, au: None }).await.unwrap();
    }
    let avis = |nature: &str, minutes: Option<i16>, jour: Option<NaiveDate>| AvisTransportBody { nature: nature.into(), jour, retard_minutes: minutes, arret_id: None };
    // Les minutes accompagnent le retard, et lui seul ; nature connue.
    assert!(c.ent.avis_transport_for_actor(c.etab, c.direction, "direction", l.id, &avis("retard", None, None)).await.is_err());
    assert!(c.ent.avis_transport_for_actor(c.etab, c.direction, "direction", l.id, &avis("greve", Some(5), None)).await.is_err());
    assert!(c.ent.avis_transport_for_actor(c.etab, c.direction, "direction", l.id, &avis("ovni", None, None)).await.is_err());
    // Un jour passé est refusé.
    assert!(c.ent.avis_transport_for_actor(c.etab, c.direction, "direction", l.id, &avis("greve", None, Some(c.jour - Duration::days(1)))).await.is_err());
    let r = c.ent.avis_transport_for_actor(c.etab, c.direction, "direction", l.id, &avis("retard", Some(15), None)).await.unwrap();
    assert_eq!((r.familles_prevenues, r.retard_minutes), (2, Some(15)));
    let pert = c.ent.perturbations_transport_for_actor(c.etab, c.direction, "direction", None).await.unwrap();
    assert_eq!((pert.len(), pert[0].eleves_concernes, pert[0].nature.as_str()), (1, 2, "retard"));
    assert_eq!(notifs(&c.ent, c.etab, p1, "transport.avis").await, 1);
    assert_eq!(notifs(&c.ent, c.etab, p2, "transport.avis").await, 1);
    // Même avis le même jour : refusé (pas de doublon) ; une autre nature passe.
    assert!(c.ent.avis_transport_for_actor(c.etab, c.direction, "direction", l.id, &avis("retard", Some(20), None)).await.is_err());
    c.ent.avis_transport_for_actor(c.etab, c.direction, "direction", l.id, &avis("intemperies", None, None)).await.unwrap();
    // Un avis envoyé ne se modifie pas.
    let e = sqlx::query("UPDATE ent_transport_avis SET nature = 'greve' WHERE id = $1").bind(r.id).execute(c.ent.pool_verif()).await;
    assert!(e.is_err());
    // Droit : un professeur n'envoie pas d'avis ; l'accueil non plus (lecture seule).
    let prof = compte(&c.ent, c.etab, "prof").await;
    assert!(c.ent.avis_transport_for_actor(c.etab, prof, "prof", l.id, &avis("greve", None, None)).await.is_err());
}

#[tokio::test]
async fn remise_en_fin_de_garderie_personne_habilitee_sans_interdiction() {
    let Some(c) = Cadre::nouveau().await else { return };
    let a = c.activite("garderie", None, None).await;
    let e = eleve(&c.ent, c.etab).await;
    c.ent.inscrire_for_actor(c.etab, c.direction, "direction", a.id, &InscrireBody { eleve_id: e, autorisee_le: Some(c.jour), autorisation_source: Some("famille".into()) }).await.unwrap();
    let s = c.seances(a.id, 0, 0).await;
    let parent = parent_de(&c.ent, c.etab, e).await;
    let personne: Uuid = sqlx::query_scalar("SELECT id FROM ent_personne WHERE etablissement_id = $1 AND user_id = $2")
        .bind(c.etab).bind(parent).fetch_one(c.ent.pool_verif()).await.unwrap();
    // Le parent titulaire peut reprendre l'enfant ; un inconnu non.
    let h = c.ent.personnes_habilitees_remise_for_actor(c.etab, c.direction, "direction", s[0].id, e).await.unwrap();
    assert_eq!(h.iter().map(|x| x.personne_id).collect::<Vec<_>>(), vec![personne]);
    let inconnu = RemiseBody { eleve_id: e, personne_id: Uuid::new_v4() };
    assert!(c.ent.remettre_eleve_for_actor(c.etab, c.direction, "direction", s[0].id, &inconnu).await.is_err());
    // Une interdiction de remise écarte la personne : plus personne n'est habilité et la remise est refusée.
    sqlx::query("INSERT INTO ent_eleve_interdiction (id, etablissement_id, eleve_id, personne_id, objet, fondement, consigne, du, decide_par)
                 VALUES ($1,$2,$3,$4,ARRAY['remise'],'decision_justice','Ne pas remettre',$5,$6)")
        .bind(Uuid::new_v4()).bind(c.etab).bind(e).bind(personne).bind(c.jour).bind(c.direction).execute(c.ent.pool_verif()).await.unwrap();
    assert!(c.ent.personnes_habilitees_remise_for_actor(c.etab, c.direction, "direction", s[0].id, e).await.unwrap().is_empty());
    let b = RemiseBody { eleve_id: e, personne_id: personne };
    assert!(c.ent.remettre_eleve_for_actor(c.etab, c.direction, "direction", s[0].id, &b).await.is_err());
    // Levée : la remise passe, une seule fois, et le fait est figé.
    sqlx::query("UPDATE ent_eleve_interdiction SET levee_le = now(), levee_par = $2 WHERE etablissement_id = $1").bind(c.etab).bind(c.direction).execute(c.ent.pool_verif()).await.unwrap();
    let r = c.ent.remettre_eleve_for_actor(c.etab, c.direction, "direction", s[0].id, &b).await.unwrap();
    assert_eq!(r.personne_id, personne);
    assert!(c.ent.remettre_eleve_for_actor(c.etab, c.direction, "direction", s[0].id, &b).await.is_err());
    assert!(sqlx::query("DELETE FROM ent_per_remise WHERE etablissement_id = $1").bind(c.etab).execute(c.ent.pool_verif()).await.is_err());
}

#[test]
fn attestation_pdf_ne_contient_que_des_chiffres() {
    let a = AttestationDto {
        eleve_id: Uuid::nil(),
        eleve_libelle: "Léa Martin".into(),
        du: NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
        au: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
        activites: vec![AttestationActiviteDto { activite_libelle: "Étude".into(), nature: "etude".into(), seances_tenues: 10, presences: 8, absences: 1, excuses: 1 }],
    };
    let l = crate::periscolaire_suites::lignes_attestation(&a).join("\n");
    assert!(l.contains("Étude : 10 séance(s) tenue(s), 8 présence(s), 1 absence(s), 1 excusée(s)."));
    assert!(l.contains("du 01/09/2026 au 01/12/2026"));
    assert!(crate::periscolaire_suites::pdf_attestation(&a).starts_with(b"%PDF"));
}

#[tokio::test]
async fn facturation_de_bout_en_bout_une_ligne_par_inscription_une_seule_fois() {
    let Some(c) = Cadre::nouveau().await else { return };
    // Établissement antérieur à la qualification des articles (valeur transitoire).
    sqlx::query("INSERT INTO ent_fin_parametres (etablissement_id, exiger_qualification_articles) VALUES ($1, false) ON CONFLICT (etablissement_id) DO UPDATE SET exiger_qualification_articles = false")
        .bind(c.etab).execute(c.ent.pool_verif()).await.unwrap();
    let a = c.activite("club", None, Some(1500)).await;
    let (avec_payeur, sans_payeur) = (eleve(&c.ent, c.etab).await, eleve(&c.ent, c.etab).await);
    for e in [avec_payeur, sans_payeur] {
        c.ent.inscrire_for_actor(c.etab, c.direction, "direction", a.id, &InscrireBody { eleve_id: e, autorisee_le: Some(c.jour), autorisation_source: Some("famille".into()) }).await.unwrap();
    }
    // Un seul élève a un foyer payeur.
    let payeur = compte(&c.ent, c.etab, "parent").await;
    let foyer = Uuid::new_v4();
    sqlx::query("INSERT INTO ent_foyer (id, etablissement_id, libelle) VALUES ($1, $2, 'Foyer 43')").bind(foyer).bind(c.etab).execute(c.ent.pool_verif()).await.unwrap();
    sqlx::query("INSERT INTO ent_eleve_lien (id, etablissement_id, eleve_id, user_id, foyer_id, lien, est_payeur, part_paiement) VALUES ($1,$2,$3,$4,$5,'mere',true,100)")
        .bind(Uuid::new_v4()).bind(c.etab).bind(avec_payeur).bind(payeur).bind(foyer).execute(c.ent.pool_verif()).await.unwrap();
    let article = c.ent.enregistrer_article_for_actor(c.etab, c.direction, "direction", None, &ent_types::finances::ArticleBody {
        code: "PERISCO".into(), libelle: "Périscolaire".into(), categorie: "activite".into(), compte_produit: None, actif: None,
    }).await.unwrap();
    let b = FacturerPeriscolaireBody { article_id: article.id };
    let r = c.ent.facturer_periscolaire_for_actor(c.etab, c.direction, "direction", &b).await.unwrap();
    assert_eq!((r.facturees, r.refusees.len()), (1, 1), "{r:?}");
    assert_eq!(r.refusees[0].code, "payeur_manquant");
    // Rejouer ne refacture rien : la ligne facturée est consommée, la ligne refusée reste en attente.
    let r2 = c.ent.facturer_periscolaire_for_actor(c.etab, c.direction, "direction", &b).await.unwrap();
    assert_eq!((r2.facturees, r2.refusees.len()), (0, 1));
    let reste: i64 = sqlx::query_scalar("SELECT count(*) FROM ent_per_a_facturer WHERE etablissement_id = $1 AND consomme_le IS NULL").bind(c.etab).fetch_one(c.ent.pool_verif()).await.unwrap();
    assert_eq!(reste, 1);
    // Un compte sans droit de facturation est refusé.
    let prof = compte(&c.ent, c.etab, "prof").await;
    assert!(c.ent.facturer_periscolaire_for_actor(c.etab, prof, "prof", &b).await.is_err());
}

#[tokio::test]
async fn suppleance_ouvre_l_appel_de_la_seance_seulement() {
    let Some(c) = Cadre::nouveau().await else { return };
    let a = c.activite("club", None, None).await;
    let e = eleve(&c.ent, c.etab).await;
    c.ent.inscrire_for_actor(c.etab, c.direction, "direction", a.id, &InscrireBody { eleve_id: e, autorisee_le: Some(c.jour), autorisation_source: Some("famille".into()) }).await.unwrap();
    let s = c.seances(a.id, -1, 1).await; // hier, aujourd'hui, demain
    let remplacant = compte(&c.ent, c.etab, "prof").await;
    let agent: Uuid = sqlx::query_scalar("SELECT a.id FROM ent_agent a JOIN ent_personne p ON p.etablissement_id = a.etablissement_id AND p.id = a.personne_id WHERE a.etablissement_id = $1 AND p.user_id = $2")
        .bind(c.etab).bind(remplacant).fetch_one(c.ent.pool_verif()).await.expect("agent du remplaçant");
    let appel = AppelBody { presences: vec![LignePresenceBody { eleve_id: e, statut: "present".into() }] };
    // Sans suppléance, le remplaçant n'a pas la main.
    assert!(c.ent.faire_appel_for_actor(c.etab, remplacant, "prof", s[1].id, &appel).await.is_err());
    // Le remplaçant ne se pose pas lui-même ; la gestion pose le suppléant sur la séance du jour.
    assert!(c.ent.poser_suppleant_for_actor(c.etab, remplacant, "prof", s[1].id, &PoserSuppleantBody { agent_id: Some(agent) }).await.is_err());
    let posee = c.ent.poser_suppleant_for_actor(c.etab, c.direction, "direction", s[1].id, &PoserSuppleantBody { agent_id: Some(agent) }).await.unwrap();
    assert_eq!(posee.suppleant_agent_id, Some(agent));
    // Séance passée : refus ; agent inconnu : refus.
    assert!(c.ent.poser_suppleant_for_actor(c.etab, c.direction, "direction", s[0].id, &PoserSuppleantBody { agent_id: Some(agent) }).await.is_err());
    assert!(c.ent.poser_suppleant_for_actor(c.etab, c.direction, "direction", s[2].id, &PoserSuppleantBody { agent_id: Some(Uuid::new_v4()) }).await.is_err());
    // Le suppléant fait l'appel de la séance du jour, pas celui d'une autre séance.
    c.ent.faire_appel_for_actor(c.etab, remplacant, "prof", s[1].id, &appel).await.expect("appel par le suppléant");
    assert!(c.ent.faire_appel_for_actor(c.etab, remplacant, "prof", s[0].id, &appel).await.is_err());
    // Retrait de la suppléance.
    let r = c.ent.poser_suppleant_for_actor(c.etab, c.direction, "direction", s[2].id, &PoserSuppleantBody { agent_id: None }).await.unwrap();
    assert_eq!(r.suppleant_agent_id, None);
}

#[tokio::test]
async fn tache_de_fond_verrou_passage_et_refus_non_declaree() {
    let Some(c) = Cadre::nouveau().await else { return };
    // Non déclarée : refus.
    assert!(c.ent.tache_de_fond("inconnue.tache", "t1", || async { Ok(0) }).await.is_err());
    // Passage normal : succès tracé avec le nombre d'objets.
    let p = c.ent.tache_de_fond("delegation.balayage", "t1", || async { Ok(3) }).await.unwrap();
    assert_eq!(p, crate::auto_taches::Passage::Execute);
    let l = c.ent.passages_tache("delegation.balayage", 5).await.unwrap();
    assert_eq!((l[0].0.as_str(), l[0].1), ("succes", 3));
    // Un échec est tracé, l'erreur remonte.
    assert!(c.ent.tache_de_fond("delegation.balayage", "t1", || async { Err(crate::personnels::invalide("x")) }).await.is_err());
    assert_eq!(c.ent.passages_tache("delegation.balayage", 1).await.unwrap()[0].0, "echec");
    // Deux instances : pendant qu'un passage tient le verrou, l'autre saute.
    let ent2 = connecter().await.expect("seconde instance");
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    let (tx2, rx2) = tokio::sync::oneshot::channel::<()>();
    let long = tokio::spawn(async move {
        ent2.tache_de_fond("structure.fermetures_levees", "A", || async move {
            let _ = tx2.send(());
            let _ = rx.await;
            Ok(1)
        }).await
    });
    let _ = rx2.await;
    let autre = c.ent.tache_de_fond("structure.fermetures_levees", "B", || async { Ok(0) }).await.unwrap();
    assert_eq!(autre, crate::auto_taches::Passage::SauteVerrou);
    let _ = tx.send(());
    assert_eq!(long.await.unwrap().unwrap(), crate::auto_taches::Passage::Execute);
}

#[tokio::test]
async fn automatismes_page_reglage_bornes_et_obligatoires() {
    let Some(c) = Cadre::nouveau().await else { return };
    let prof = compte(&c.ent, c.etab, "prof").await;
    // Un professeur ne voit pas la page.
    assert!(c.ent.automatismes_for_actor(c.etab, prof, "prof").await.is_err());
    let l = c.ent.automatismes_for_actor(c.etab, c.direction, "direction").await.unwrap();
    let relance = l.iter().find(|x| x.code == "assiduite.relance_appel").unwrap();
    assert_eq!((relance.mode.as_str(), relance.actif, relance.params[0].valeur), ("reglable", true, 15));
    use ent_types::automatismes::*;
    let corps = |actif: Option<bool>, v: Option<i32>| ReglerAutomatismeBody { actif, params: v.map(|valeur| vec![ValeurParamBody { code: "delai_minutes".into(), valeur }]).unwrap_or_default() };
    // Bornes (5 à 60) et paramètre inconnu.
    assert!(c.ent.regler_automatisme_for_actor(c.etab, c.direction, "direction", "assiduite.relance_appel", &corps(None, Some(4))).await.is_err());
    assert!(c.ent.regler_automatisme_for_actor(c.etab, c.direction, "direction", "assiduite.relance_appel", &corps(None, Some(61))).await.is_err());
    assert!(c.ent.regler_automatisme_for_actor(c.etab, c.direction, "direction", "inconnu.code", &corps(None, None)).await.is_err());
    // Obligatoire : jamais désactivable. Réglable : désactivé puis réglé.
    assert!(c.ent.regler_automatisme_for_actor(c.etab, c.direction, "direction", "delegation.balayage", &corps(Some(false), None)).await.is_err());
    c.ent.regler_automatisme_for_actor(c.etab, c.direction, "direction", "assiduite.relance_appel", &corps(Some(false), Some(30))).await.unwrap();
    assert!(!c.ent.automatisme_actif(c.etab, "assiduite.relance_appel").await.unwrap());
    assert_eq!(c.ent.automatisme_param(c.etab, "assiduite.relance_appel", "delai_minutes").await.unwrap(), 30);
    assert!(c.ent.automatisme_actif(c.etab, "delegation.balayage").await.unwrap());
    // Un autre établissement garde les défauts.
    let autre = Uuid::new_v4();
    assert_eq!(c.ent.automatisme_param(autre, "assiduite.relance_appel", "delai_minutes").await.unwrap(), 15);
    // Réglage sans changer `actif` : conservé.
    c.ent.regler_automatisme_for_actor(c.etab, c.direction, "direction", "assiduite.relance_appel", &corps(None, Some(20))).await.unwrap();
    assert!(!c.ent.automatisme_actif(c.etab, "assiduite.relance_appel").await.unwrap());
}

// ---------------------------------------------------------------------------------------------
// Socle 31, lot AU3a : règles de l'établissement (rédaction, quatre yeux, exécution, idempotence, journal)
// ---------------------------------------------------------------------------------------------

fn regle_retards() -> crate::regles_auto::Regle {
    use crate::regles_auto::*;
    Regle {
        declencheur: "vs.retard_enregistre".into(),
        population: Population::Niveau("6E".into()),
        conditions: vec![Condition { fait: "vs.retards_n_jours".into(), operateur: Operateur::SupEgal, valeur: Valeur::Entier(3), fenetre_jours: Some(7) }],
        au_moins: None,
        jours_ouvres_seulement: true,
        effets: vec![Effet { code: CodeEffet::TacheCreer, destinataire: DestinataireRegle::Direction, titre: "Échanger avec l'élève sur ses retards".into(), echeance_jours: Some(7) }],
        une_fois_par: PeriodeLimite::Semaine,
        plafond_jour: 50,
    }
}

async fn taches_regles(ent: &PgEnt, etab: Uuid, eleve: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM ent_afaire WHERE etablissement_id = $1 AND nature_code = 'regles.tache' AND eleve_id = $2")
        .bind(etab).bind(eleve).fetch_one(ent.pool_verif()).await.unwrap()
}

#[tokio::test]
async fn regles_redaction_quatre_yeux_execution_idempotence_et_journal() {
    use crate::regles_auto::*;
    let Some(c) = Cadre::nouveau().await else { return };
    let prof = compte(&c.ent, c.etab, "prof").await;
    let autre_direction = compte(&c.ent, c.etab, "direction").await;
    let el = eleve(&c.ent, c.etab).await;

    // Rédaction : un professeur ne peut pas ; une règle invalide (fait de santé) est refusée.
    assert!(c.ent.creer_regle_for_actor(c.etab, prof, "prof", "Retards", &regle_retards()).await.is_err());
    let mut sensible = regle_retards();
    sensible.conditions[0] = Condition { fait: "sante.pai".into(), operateur: Operateur::Egal, valeur: Valeur::Booleen(true), fenetre_jours: None };
    assert!(c.ent.creer_regle_for_actor(c.etab, c.direction, "direction", "Santé", &sensible).await.is_err());
    let (_regle, v1) = c.ent.creer_regle_for_actor(c.etab, c.direction, "direction", "Retards répétés", &regle_retards()).await.unwrap();

    let faits = |retards: i64| FaitsEnMemoire::default()
        .avec("eleve.niveau", None, Valeur::Code("6E".into()))
        .avec("vs.retards_n_jours", Some(7), Valeur::Entier(retards));
    // Un lundi : jour ouvré et semaine ISO fixes.
    let lundi = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();

    // Brouillon : ne s'exécute pas. Le rédacteur ne se valide pas lui-même ; un professeur non plus.
    assert!(c.ent.executer_regle(c.etab, v1, el, "vs.retard_enregistre", lundi, true, false, &faits(5)).await.is_err());
    assert!(c.ent.valider_version_for_actor(c.etab, c.direction, "direction", v1).await.is_err());
    assert!(c.ent.valider_version_for_actor(c.etab, prof, "prof", v1).await.is_err());
    c.ent.valider_version_for_actor(c.etab, autre_direction, "direction", v1).await.unwrap();
    // Déjà active : on ne la valide pas deux fois.
    assert!(c.ent.valider_version_for_actor(c.etab, autre_direction, "direction", v1).await.is_err());

    // Deux retards : rien. Trois : une tâche.
    let r = c.ent.executer_regle(c.etab, v1, el, "vs.retard_enregistre", lundi, true, false, &faits(2)).await.unwrap();
    assert_eq!((r.decision.resultat, r.taches_creees), (Resultat::ConditionsNonRemplies, 0));
    assert_eq!(taches_regles(&c.ent, c.etab, el).await, 0);
    let r = c.ent.executer_regle(c.etab, v1, el, "vs.retard_enregistre", lundi, true, false, &faits(3)).await.unwrap();
    assert_eq!((r.decision.resultat, r.taches_creees), (Resultat::EffetsProduits, 1));
    assert_eq!(taches_regles(&c.ent, c.etab, el).await, 1);

    // Rejeu et autre jour de la même semaine : rien de plus (une fois par élève et par semaine).
    let jeudi = lundi + chrono::Duration::days(3);
    for j in [lundi, jeudi] {
        let r = c.ent.executer_regle(c.etab, v1, el, "vs.retard_enregistre", j, true, false, &faits(9)).await.unwrap();
        assert_eq!(r.decision.resultat, Resultat::DejaFaitPeriode);
    }
    assert_eq!(taches_regles(&c.ent, c.etab, el).await, 1);
    // Semaine suivante : de nouveau possible.
    let r = c.ent.executer_regle(c.etab, v1, el, "vs.retard_enregistre", lundi + chrono::Duration::days(7), true, false, &faits(3)).await.unwrap();
    assert_eq!(r.decision.resultat, Resultat::EffetsProduits);
    assert_eq!(taches_regles(&c.ent, c.etab, el).await, 2);

    // Gel : journalisé, rien produit. Autre élève : cloison par cible.
    let el2 = eleve(&c.ent, c.etab).await;
    let r = c.ent.executer_regle(c.etab, v1, el2, "vs.retard_enregistre", lundi, true, true, &faits(9)).await.unwrap();
    assert_eq!(r.decision.resultat, Resultat::Gel);
    assert_eq!(taches_regles(&c.ent, c.etab, el2).await, 0);

    // Journal : faits lus conservés, ajout seul.
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM ent_auto_regle_execution_fait WHERE etablissement_id = $1").bind(c.etab).fetch_one(c.ent.pool_verif()).await.unwrap();
    assert!(n >= 4, "{n}");
    assert!(sqlx::query("UPDATE ent_auto_regle_execution SET pourquoi = 'x' WHERE etablissement_id = $1").bind(c.etab).execute(c.ent.pool_verif()).await.is_err());
    assert!(sqlx::query("DELETE FROM ent_auto_regle_execution WHERE etablissement_id = $1").bind(c.etab).execute(c.ent.pool_verif()).await.is_err());

    // Nouvelle version active : l'ancienne est archivée ; une règle avec destinataire nommé parti : effet sauté.
    let mut nommee = regle_retards();
    let parti = compte(&c.ent, c.etab, "cpe").await;
    nommee.effets[0].destinataire = DestinataireRegle::Compte(parti);
    nommee.population = Population::Tous;
    nommee.conditions.clear();
    let (r2, v2) = c.ent.creer_regle_for_actor(c.etab, c.direction, "direction", "Nommée", &nommee).await.unwrap();
    let _ = r2;
    c.ent.valider_version_for_actor(c.etab, autre_direction, "direction", v2).await.unwrap();
    sqlx::query("DELETE FROM ent_membership WHERE etablissement_id = $1 AND user_id = $2").bind(c.etab).bind(parti).execute(c.ent.pool_verif()).await.unwrap();
    let el3 = eleve(&c.ent, c.etab).await;
    let r = c.ent.executer_regle(c.etab, v2, el3, "vs.retard_enregistre", lundi, true, false, &FaitsEnMemoire::default()).await.unwrap();
    assert_eq!((r.decision.resultat, r.effets_sautes, r.taches_creees), (Resultat::EffetsProduits, 1, 0));
    assert_eq!(taches_regles(&c.ent, c.etab, el3).await, 0);
}
