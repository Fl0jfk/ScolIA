# Socle 13, lot D4 : exécution des sanctions (livraison)

**Date :** 2026-11-29. **Branche :** `claude/project-thread-5e70vm`, partie de la branche du lot D3 (`claude/project-thread-4qql8q`, PR 194, elle-même sur D2, PR 193, D1, PR 192, et D0, PR 189). **Statut :** implémenté et testé en local (labo PostgreSQL 16), à relire par Florian ; **pas prêt pilote** (aucun écran Leptos, avis du socle 8 non branchés : seuls les événements partent, conventions et engagements sans PDF du socle 7).
**Conception de référence :** `docs/socles/13_DISCIPLINE.md` (branche `ent-socle-13-conception`, ligne D4 du tableau des lots §27.1 ; §6.3, §8.9, §10, §19.1 DIS-104, §19.5 DIS-180 à DIS-186, §32.5 DIS-279, DIS-284, DIS-287, DIS-296, DIS-297, DIS-323, §32.7, §32.8).
**Migrations :** **2266** et **2276** (plage 2260–2279, vérifiées libres sur toutes les branches distantes le 2026-11-29), ajoutées en fin de `MIGRATIONS` (règle 38) ; `MIGRATION_TAG` inchangé.

## Architecture (faits)

- **Crate pure `ent-discipline`** : listes fermées ajoutées à `vocab.rs` (état attendu et sa source, nature d'une structure, origine et état d'une responsabilisation, issue d'une alternative, portée d'une mesure conservatoire, qualité et motif d'une suspension de l'accès, motif d'une remise, présence à l'accueil) ; règles sans base dans le nouveau `execution.rs` (état attendu d'une catégorie, jours fermes et avec sursis, jours d'exécution en jours de classe, plages, plafond de huit jours cumulés, contrôle d'une révocation, échéance du sursis, conditions de début d'une responsabilisation, heures prévues et pointées, transitions de la responsabilisation et de l'alternative, effacement avancé d'une alternative respectée, durée d'une suspension, motivation). 21 nouveaux refus, 24 nouveaux événements ; tests unitaires de la crate : 7 nouveaux (42 au total).
- Dépôt dans `ent-db` (`discipline_d4.rs`), routes dans `ent-api` (`discipline_d4.rs`), comme D1 à D3.
- **Branchements dans D3** (même transaction) : la notification effective programme les jours et publie les états ; l'annulation les retire ; une mesure conservatoire prononcée ou levée, une procédure classée ou abandonnée recalculent les états ; l'effacement R511-13 IV vide aussi la motivation d'une révocation, l'activité d'une responsabilisation et le motif d'une alternative. La séance de retenue (D2) porte désormais un `usage` (`retenue` ou `accueil_exclusion`) ; le planning des retenues ne montre que les retenues.
- La tâche quotidienne de D0 appelle aussi `discipline_execution_quotidienne` : jours passés marqués exécutés, sursis échus constatés une fois (journal et événement pour le décideur, DIS-186).
- Deux actions D-017 ajoutées en fin de catalogue (`Action::TOUTES` **297 → 299**), portée établissement : `discipline.execution.suivre` (administrateur, direction, CPE) et `discipline.eleves.remettre` (administrateur, direction, CPE, accueil).

## Ce qui est livré

| Besoin | Livré |
|---|---|
| Effets d'une exclusion (DIS-180) | À la notification effective : jours fermes programmés en jours de classe à partir du début décidé (jamais avant la notification), sursis partiel déduit. États attendus recalculés depuis les sources (sanction, mesure conservatoire, suspension de l'accès), publiés **sans motif** ; une source retirée retire ses états. |
| Appel (socle 12) | Situation d'assiduité `exclusion_temporaire` (exclusion de l'établissement, mesure conservatoire) ou `exclusion_inclusion` (exclusion de la classe) : l'appel pré-remplit « exclu », jamais une absence (R-DS19). |
| Accueil (socle 14) | Les situations d'accueil portent `acces_interdit` pour une exclusion de l'établissement. |
| Cahier de textes (socle 20, DIS-182) | Continuité « exclusion » ouverte sur les cours de l'élève pour le travail des professeurs, close au retrait. |
| Cantine et internat (40, 41) | Fonction port `ent_dis_etats_attendus(etab, jour)` : élève, état, service, accès interdit. Une mesure conservatoire peut viser l'internat ou la demi-pension (`portee`). |
| Mesure de responsabilisation (DIS-183) | Structure de l'annuaire (DIS-104, direction), activité, lieu, référent ; accord recueilli avant de commencer hors temps scolaire ; convention signée avant de commencer dans une structure ; heures prévues au plus les heures décidées (≤ 20) ; heures pointées en ajout seul ; attestation de la structure ; réalisée ou non réalisée (motif rendu au décideur, jamais une sanction automatique, R-DS15). |
| Mesure alternative (DIS-184) | Ouverte à la notification si elle a été proposée (l'exclusion attend son issue) ; acceptée avec engagement signé ; respectée seulement quand la mesure est réalisée, ce qui **avance** l'effacement à la fin de l'année scolaire suivante ; refusée ou non respectée (direction, motivée) : l'exclusion se programme. |
| Sursis (DIS-185, DIS-186) | Révocation par le chef après une **autre** procédure du même élève, défense close, faits commis pendant la révocabilité, niveau égal ou supérieur, plafond de huit jours cumulés avec la nouvelle exclusion ; une seule révocation ; jours programmés à la date choisie. Sursis en cours et échéance suivis. |
| Suspension de l'accès (DIS-284, R421-12-1) | Élève ou parent lié, cinq jours au plus, par la direction ; date de saisine du DASEN ; levée ; sans effet sur le dossier disciplinaire. |
| Accueil des exclus de la classe (DIS-181, DIS-287) | Séances d'accueil (lieu, adulte, capacité) ; affectation d'un élève dont l'exclusion de la classe couvre le jour ; travail prévu ; pointage présent ou absent. |
| Liste du jour de l'accueil (DIS-279, DIS-323) | Élèves dont l'accès est interdit ce jour et parents suspendus : noms et classes, jamais de motif (R-DS41). |
| Remise contrôlée (DIS-296, R-DS41) | Un élève exclu ou sous mesure n'est remis qu'à une personne autorisée (règle des sorties d'internat) ; un mineur n'est jamais laissé seul ; le refus est tracé ; retour anticipé d'un séjour (DIS-297) par la direction. |

## Base (2266, 2276)

**2266** : `ent_dis_structure`, `ent_dis_alternative`, `ent_dis_responsabilisation`, `ent_dis_responsabilisation_heure`, `ent_dis_sursis_revocation`, `ent_dis_etat_attendu` ; fonction `ent_dis_etats_attendus` ; types d'objet du journal, nature d'assiduité `exclusion_temporaire` et lieu d'appel `exclu` ajoutés (`NOT VALID`) ; garde de `ent_dis_sanction` recréée (effacement avancé seulement par une alternative respectée). **2276** : `ent_dis_sanction_jour`, `ent_dis_suspension_acces`, `ent_dis_accueil_exclusion`, `ent_dis_remise_eleve` ; colonnes `portee` (mesure conservatoire) et `usage` (séance), figées ; une retenue ne s'affecte pas à une séance d'accueil.
Clés étrangères composites, `CHECK` de longueur, aucune colonne JSON, un déclencheur de garde par table (pas de suppression, identité figée, ajout seul pour les heures et les remises, élève modifiable seulement par la fusion). RLS sur les 10 tables (`tests_rls` +10), registre des données +10, fusion d'élèves : 7 tables dans `TABLES_ELEVE`.

## Routes (18 chemins, 20 méthodes)

`GET|POST /discipline/structures`, `POST /discipline/structures/{id}/retirer`, `GET /discipline/execution`, `GET /discipline/execution/etats-attendus?jour=`, `GET /discipline/sanctions/{id}/execution`, `POST /discipline/sanctions/{id}/responsabilisations|alternative|revocation`, `POST /discipline/responsabilisations/{id}/gestes`, `POST /discipline/suspensions`, `POST /discipline/suspensions/{id}`, `GET|POST /discipline/accueil/seances`, `GET /discipline/accueil/seances/{id}`, `POST /discipline/accueil/seances/{id}/eleves`, `POST /discipline/accueil/{id}/pointer`, `GET /discipline/accueil/liste-du-jour`, `POST /discipline/remises`. Aucun contrôle de rôle dans les routes ; codes inconnus : 422.

## Tests

`crates/ent-db/src/tests_discipline_d4.rs` (labo, établissement supplémentaire) : T1 exclusion de l'établissement (jours programmés, état sans motif, situation d'appel, événement sans motif, droits du professeur, de la famille et d'un autre établissement, tâche quotidienne idempotente, annulation qui retire les effets et garde le jour exécuté) ; T2 sursis total puis révocation (même procédure, niveau inférieur et CPE refusés, révocation unique) ; T3 responsabilisation dans une structure hors temps scolaire (accord, convention, heures, attestation, heures en ajout seul) ; T4 alternative respectée (effacement avancé) et non respectée (motivée, direction, exclusion programmée) ; T5 accueil des exclus de la classe (séance d'accueil, affectation unique, pointage) ; T6 liste du jour, remise contrôlée (mineur seul et personne non autorisée refusés, refus tracé, remise au représentant), suspension d'un parent et de l'élève, levée. Les résultats et les suites voisines relancées sont listés dans la PR.

## Ce qui reste hors du lot (à reprendre)

1. **Écrans Leptos** (suivi de l'exécution, accueil, liste du jour) : aucun, comme D1 à D3.
2. **Avis du socle 8** : seuls les événements partent (révocation et issue de l'alternative portent `famille: true`) ; la pièce de notification d'une révocation et la vue famille des dates reprogrammées ne sont pas faites.
3. **Documents du socle 7** : convention de responsabilisation et engagement de l'alternative sont des dates, sans PDF ni signature.
4. **Internat et cantine** : la fonction port existe ; les fonctions de nuit de l'internat et la cantine ne la lisent pas encore.
5. **Exclusion-inclusion côté emploi du temps (socle 10)** et **évaluations** : l'appel et le cahier de textes sont branchés, pas la version individuelle d'emploi du temps ni les devoirs manqués.

## Choix prudents, à confirmer

1. **Jours de classe** : lundi à vendredi hors fériés, comme D3 (Q-DS28) ; le calendrier de l'établissement n'est pas lu.
2. **Plafond de huit jours** : jours déjà programmés de la sanction révoquée plus jours fermes de la nouvelle sanction (si elle est donnée), comparés aux jours révoqués.
3. **Date des faits** d'une révocation : la plus tardive des incidents rattachés à la nouvelle procédure (heure de Paris).
4. **Responsabilisation d'une alternative** : les heures prévues sont obligatoires (aucune heure décidée ne les borne, sinon la limite de vingt).
5. **Remise sans personne** : admise pour un élève majeur ou émancipé seulement.

## Contre-revue (2026-11-30)

Rapport : `revues/13_D3_D4_DISCIPLINE_CONTRE_REVUE.md`.

| # | Constat | Sort |
|---|---|---|
| M1 | La révocation du sursis était admise pour des faits **antérieurs** à la sanction révoquée ; date des faits en `Europe/Paris` écrit en dur | corrigé : refus si les faits datent d'avant la décision révoquée (au jour de l'établissement, dans son fuseau) ; test T2 |
| M5 | Chronologie : « Mesure alternative respectée » restait après l'annulation ou l'effacement de la sanction (l'événement porte `sanction_id`, pas `procedure_id`) | corrigé : le filtre de la chronologie reconnaît `payload.sanction_id` ; test T4 |
| M6 | Une révocation programme des jours d'exclusion **sans notification** à la famille (début possible le jour même) | **soumis à Florian** : il faut une pièce `notification_revocation` et sa notification effective (lot suivant). Défaut proposé en attendant : jours programmés seulement après la remise de la notification, ou au moins début au lendemain et remise en main propre tracée |
| — | Migration 2276 : complément additif en fin de fichier (garde de la mesure conservatoire, M2 de D3) | sa somme de contrôle change : une base de labo qui l'a versée doit être recréée (2276 n'est versée ni en pilote ni en production) |
