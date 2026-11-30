# Socle 13, lot D3 : procédure disciplinaire et sanctions (livraison)

**Date :** 2026-11-29. **Branche :** `claude/project-thread-4qql8q`, partie de la branche du lot D2 (`claude/project-thread-2nzkz9`, PR 193, elle-même sur D1, PR 192, et D0, PR 189). **Statut :** implémenté et testé en local (labo PostgreSQL 16), à relire par Florian ; **pas prêt pilote** (aucun écran Leptos, avis du socle 8 non branchés : seuls les événements partent, pièces sans PDF du socle 7).
**Conception de référence :** `docs/socles/13_DISCIPLINE.md` (branche `ent-socle-13-conception`, ligne D3 du tableau des lots §27.1, §8, §9, §15, §32.8).
**Migrations :** **2265** et **2275** (plage 2260–2279, vérifiées libres sur les 370 branches distantes le 2026-11-29), ajoutées en fin de `MIGRATIONS` (règle 38) ; `MIGRATION_TAG` inchangé.

## Architecture (faits)

- **Crate pure `ent-discipline`** : vocabulaire fermé ajouté à `vocab.rs` (instance, état de procédure, catégorie de sanction avec son rang et sa compétence, sursis, service annexe, qualité du destinataire, nature de pièce, mode et état de remise, nature de la défense, fondement d'une mesure conservatoire, motifs d'engagement et de saisine obligatoires, réponses) ; règles sans base dans le nouveau `procedures.rs` (obligations R421-10-1 et D511-30 depuis les catégories du fait, machine d'états de la procédure, modes admis par pièce, transitions de remise, **date retenue** d'un exemplaire, notification effective, délai de défense en jours ouvrables ou ouvrés, contrôle d'une sanction du chef, motivation, échéance d'effacement, révocabilité d'un sursis, fin d'une exclusion en jours de classe, recours, textes des pièces avec la mention du droit de se taire, « vos droits »). 27 nouveaux événements dans `evenements.rs`, titres de chronologie neutres (« Procédure disciplinaire engagée », « Mesure conservatoire », « Décision disciplinaire », « Procédure disciplinaire close sans sanction »). Tests unitaires de la crate : 8 nouveaux.
- Dépôt dans `ent-db` (`discipline_d3.rs`), routes dans `ent-api` (`discipline_d3.rs`), comme D1 et D2. Aides de D0 à D2 réutilisées (journal, événements, numéros, année scolaire, profil direction, calendriers).
- Trois actions D-017 ajoutées en fin de catalogue (`Action::TOUTES` **294 → 297**), portée établissement : `discipline.procedures.engager` (conduire la procédure ; administrateur, direction), `discipline.mesures_conservatoires` (administrateur, direction), `discipline.pieces.remettre` (enregistrer la remise des exemplaires ; administrateur, direction, secrétariat, accueil). Prononcer reste `sanctions.prononcer`, lire reste `discipline.procedures.lire` (vie scolaire).
- La tâche quotidienne d'effacement de D0 efface aussi les sanctions de la nouvelle table (`discipline_effacer_echues_d3`).
- Chronologie de l'élève : une procédure dont la sanction est effacée ne laisse plus d'entrée (pour tous) ; une sanction annulée n'existe pas pour la famille.

## Ce qui est livré

| Besoin | Livré |
|---|---|
| Demande de la vie scolaire | La vie scolaire demande l'engagement (motif) ; la direction engage ou renonce par écrit ; la demande est close par l'engagement. |
| Engagements dus | File des faits dont la catégorie impose l'engagement (R421-10-1 a–d) ou la saisine du conseil, par élève, tant qu'aucune procédure n'est engagée. |
| Engagement | Numéro `PROC-AAAA-NNNN` ; faits reprochés contrôlés comme un texte famille (bloquant s'il nomme un autre élève) ; un fait × élève ne fonde qu'**une** procédure active (index partiel, R-DS3) ; obligations figées ; délai de défense et mode de jours figés depuis le profil ; destinataires calculés et figés : l'élève, et ses représentants légaux s'il est mineur (lien actif, pas seulement `peut_voir_vs`) ; la procédure est la suite donnée à l'élève dans l'incident (file D1). |
| Destinataires | Personne qui assiste l'élève (nom, qualité) ; parent seulement informé (majeur qui l'a choisi), sans les faits. |
| Pièces | Information préalable (faits, délai, droit d'être assisté, de consulter, **de se taire**), notification de sanction (normale ou protégée sans dates d'exécution, R-DS40), classement, mesure conservatoire et levée, information du parent, refus de saisine. Contenu rendu figé en base ; un exemplaire par destinataire. |
| Remise et preuve | Coffre ENT (ne vaut notification qu'à l'ouverture sous **passkey**, jamais saisi par le personnel), main propre (refus de signer avec témoin nommé), recommandé (présentation, avis, distribution, non réclamé, retour ; bordereau de dépôt ; AR joint), courrier simple, courriel (admis seulement pour les pièces sans délai). Date retenue calculée par le serveur : un pli non réclamé vaut à sa présentation ; une date saisie après coup sans preuve vaut à l'instant de la saisie. |
| Notification effective | Seulement quand **tous** les destinataires dus ont un exemplaire qui vaut notification ; la plus tardive fait foi ; calendrier figé ensuite (base). |
| Défense | Entretien oral (présents, copie remise, interprète), observations écrites, consultation du dossier, silence ; observations et demande de rendez-vous déposées par l'élève ou son représentant ; silence expliqué, référent PPS informé, protection fonctionnelle proposée à la victime personnel. |
| Dossier | Pièces de l'incident partageables seulement en version occultée (R-DS37, R-DS38). |
| Mesure conservatoire | Bornée par la fin du délai de défense ; une seule active ; levée motivée ; pièces remises en main propre ou recommandé. |
| Décision | Chef d'établissement seul, profil direction : refus avant l'information, avant la fin du délai ou si la saisine est obligatoire ; catégories 1° à 4° seulement ; exclusion temporaire 1 à 8 jours, début au plus 120 jours après ; responsabilisation en heures ; sursis total ou partiel ; motivation de 20 caractères au moins, contrôlée ; fin d'exclusion en jours de classe ; échéance d'effacement et révocabilité calculées ; alertes non bloquantes (punition sur les mêmes faits, sursis en cours, PPS). |
| Fins sans sanction | Classement motivé (pièce due si l'information est partie), abandon (le fait est libéré), suspension (poursuites pénales) et reprise. |
| Annulation | Retrait ou recours : la sanction annulée disparaît pour la famille. |
| Saisine | Demande écrite d'un personnel (D511-30), réponse due sous 15 jours ; refus motivé notifié au demandeur ; acceptation : la procédure passe au conseil et le chef ne décide plus seul. |
| Élève majeur | Choix d'informer ses parents, réservé à l'élève majeur ou émancipé. |
| Vue famille | Procédures dont une pièce lui est adressée ; faits pour les parties seulement ; pièces avec « vos droits » ; observations déposées ; sanction une fois notifiée ; rien après effacement. |
| Effacement | À l'échéance : sanction effacée, motivation, faits, pièces et défense vidés ; registre sans texte de D0 ; idempotent. |

## Base (2265, 2275)

**2265** : `ent_dis_procedure`, `ent_dis_procedure_incident`, `ent_dis_procedure_destinataire`, `ent_dis_piece`, `ent_dis_piece_emise`, `ent_dis_defense`, `ent_dis_mesure_conservatoire`, `ent_dis_sanction`, `ent_dis_procedure_demande` ; séries `PROC` et `SAN` du compteur, neuf types d'objet du journal ; fonctions `ent_dis_texte_efface()` et `ent_dis_seul_eleve_change()`. **2275** : `ent_dis_bordereau`, `ent_dis_piece_occultee`, `ent_dis_choix_parents_majeur`, `ent_dis_demande_saisine` ; colonnes de preuve des exemplaires (bordereau, authentification forte, témoin du refus, avis, protection), interprète de la défense, référent PPS et silence expliqué de la procédure.
Clés étrangères composites, `CHECK` de longueur, aucune colonne JSON, un déclencheur de garde par table (pas de suppression, identité et décision figées, faits réécrits seulement par l'effacement, délai qui ne raccourcit pas, calendrier figé à la notification, états terminaux gelés, élève modifiable seulement par la fusion). RLS sur les 13 tables (`tests_rls` +13), registre des données +13, fusion d'élèves : 7 tables dans `TABLES_ELEVE`.

## Routes (29 chemins, 32 méthodes)

`GET|POST /discipline/procedures/demandes`, `POST /discipline/procedures/demandes/{id}/renoncer`, `GET /discipline/procedures/engagements-dus`, `GET|POST /discipline/procedures`, `GET /discipline/procedures/{id}`, `POST /discipline/procedures/{id}/assistants|informer-parent|pieces|defense|observations|silence-explique|referent-pps|protection-fonctionnelle|mesures|decision|terminer`, `GET /discipline/procedures/{id}/dossier`, `GET /discipline/exemplaires/a-suivre`, `POST /discipline/exemplaires/{id}/remise`, `POST /discipline/bordereaux`, `POST /discipline/incidents/pieces/{id}/occulter`, `POST /discipline/mesures/{id}/lever`, `POST /discipline/sanctions/{id}/annuler`, `GET|POST /discipline/saisines`, `POST /discipline/saisines/{id}/repondre`, `POST /discipline/choix-parents`, `GET /eleves/{id}/discipline/procedures-famille`, `GET /discipline/procedures/{id}/famille`, `POST /discipline/procedures/{id}/famille/ouvrir` (passkey de la session = authentification forte). Aucun contrôle de rôle dans les routes ; codes inconnus : 422.

## Tests

`crates/ent-db/src/tests_discipline_d3.rs` (labo, établissement supplémentaire) : T1 parcours complet d'un mineur (engagement dû, demande de la CPE, engagement refusé à la CPE et au professeur, non bis in idem, décision refusée avant l'information, information avec droit de se taire, courriel refusé, vue famille et autre famille, main propre puis recommandé non réclamé, notification effective seulement au dernier destinataire, défense avec interprète et observations de la famille, décision refusée avant la fin du délai, exclusion de 9 jours, exclusion définitive et motivation courte refusées, décision et fin en jours de classe, notification en coffre refusée pour une exclusion, notification, vue famille avec la sanction, chronologie, effacement en profondeur et rejeu) ; T2 mesure conservatoire, classement, suspension, reprise, abandon qui libère le fait ; T3 demande écrite de saisine, refus motivé, saisine du conseil ; T4 coffre ouvert sans puis avec passkey ; T5 gardes de la base et RLS stricte.

**Correctif de rejeu (2264) :** `migrate::rejouer_tout` rejouait 2264 après des lignes du journal de types plus récents et échouait (`23514`). Le `CHECK` des types d'objet du journal est désormais posé `NOT VALID` en 2264 et en 2265 : une ligne de 2264, la même modification reprise dans la PR 193 (commit `83c130a36`), sans conflit. La somme de contrôle de 2264 change : une base de labo qui l'a déjà versée doit être recréée (2264 n'est versée ni en pilote ni en production).

Les résultats et les suites voisines relancées sont listés dans la PR.

## Choix prudents, à confirmer

1. **Destinataires figés à l'engagement** : un élève qui devient majeur en cours de procédure (CD-30) n'est pas recalculé ; la direction ajoute un destinataire si besoin.
2. **Représentants légaux** : lien actif avec l'autorité parentale, indépendamment de `peut_voir_vs` (ce sont des parties).
3. **Fin d'exclusion en jours de classe** : lundi à vendredi hors fériés (Q-DS28) ; le calendrier de l'établissement (socle 9) n'est pas encore lu.
4. **Refus de saisine sans procédure** : la réponse motivée est rattachée à la dernière procédure de l'élève ; sans procédure, elle est refusée pour l'instant (repris avec le conseil, lot D5).
5. **Version occultée** dans une table à part, la pièce d'incident restant en ajout seul.
6. **Accueil** : peut enregistrer une remise en main propre (`discipline.pieces.remettre`), sans lire les faits ; à retirer du modèle par défaut si Florian préfère réserver ce geste au secrétariat.
7. Hors lot : conseil de discipline (D5), effets sur la journée et révocation du sursis (D4), PDF et coffre du socle 7, avis du socle 8, écrans Leptos ; les anciennes tables (`ent_procedure_disciplinaire`, `ent_sanction`) restent en place jusqu'au lot de reprise.

## Contre-revue (2026-11-30)

Rapport : `revues/13_D3_D4_DISCIPLINE_CONTRE_REVUE.md`. Les correctifs sont poussés sur la branche de D4 (PR 195),
même ceux qui touchent au code de D3.

| # | Constat | Sort |
|---|---|---|
| E1 | Un parent sous interdiction de communication était destinataire des pièces, lisait la procédure et y déposait des observations (`ent_eleve_lien_actif`) | corrigé : destinataires, vue famille et information du parent sans exercice lisent `ent_eleve_lien_communicant` ; test T6 |
| E2 | Notification protégée (R-DS40) : la vue famille servait les dates d'exécution au titulaire protégé | corrigé : sans `debut` ni `fin` pour un destinataire d'un exemplaire protégé ; test T6 |
| M2 | Effacement : motif de la mesure conservatoire, motif de sa levée et `etat_motif` de la procédure non vidés | corrigé : garde de la mesure recréée en fin de 2276 (seule réécriture vers le texte d'effacement) ; test T6 |
| M3 | La vie scolaire relisait une procédure dont la sanction est effacée | corrigé : direction seule (R-DS25) ; test T6 |
| M4 | La notification d'une sanction annulée restait servie à la famille | corrigé (R-DS26) ; test T1 de D4 |
| F1 à F11 | voir le rapport | notés |

**Choix prudent appliqué (D-069), à confirmer par Florian :** une personne sous interdiction de communication n'est
jamais destinataire d'une pièce, même titulaire de l'autorité parentale. La notification effective ne l'attend donc
pas. Si le juge n'a interdit que certaines informations, la direction ajoute la pièce hors ScolIA.
