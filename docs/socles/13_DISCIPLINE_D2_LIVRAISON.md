# Socle 13, lot D2 : punitions scolaires et retenues (livraison)

**Date :** 2026-11-29. **Branche :** `claude/project-thread-2nzkz9`, partie de la branche du lot D1 (`claude/project-thread-pf06l8`, PR 192, elle-même sur D0, PR 189). **Statut :** implémenté et testé en local (labo PostgreSQL 16), à relire par Florian ; **pas prêt pilote** (aucun écran Leptos, avis du socle 8 non branchés : seuls les événements partent).
**Conception de référence :** `docs/socles/13_DISCIPLINE.md` (branche `ent-socle-13-conception`, ligne D2 du tableau des lots, §8, §15, §21, §32).
**Migration :** **2264** (plage 2260–2279, vérifiée libre sur toutes les branches distantes le 2026-11-29), ajoutée en fin de `MIGRATIONS` (règle 38) ; `MIGRATION_TAG` inchangé.

## Architecture (faits)

- **Crate pure `ent-discipline`** : vocabulaire fermé ajouté à `vocab.rs` (nature de punition avec son préréglage, état, présence à la retenue, accompagnement de l'élève exclu, objet confisqué, remise prévue, issue d'une contestation) ; règles sans base dans `punitions.rs` (bornes, libellé d'un type avec les interdits R-DS2, durée d'une retenue 15–480 min, saisie admise selon la nature, transitions d'état, effet du pointage, jours ouvrés et préavis, annulation par le donneur sous 24 h, capacité, état en mots pour la famille) ; 19 nouveaux événements dans `evenements.rs` avec leurs titres de chronologie neutres (« Punition », « Punition faite », « Retenue prévue »). Tests unitaires de la crate : 28.
- Dépôt dans `ent-db` (`discipline_d2.rs`), routes dans `ent-api` (`discipline_d2.rs`), comme D1. Les aides de D1 (journal, événements, numéros, année scolaire, noms protégés) sont réutilisées (`pub(crate)`).
- Action D-017 ajoutée en fin de catalogue (`Action::TOUTES` **293 → 294**) : `discipline.retenues.gerer` (« Gérer les retenues et le suivi des exclusions de cours »), portée établissement ; modèles : administrateur, direction, CPE. Donner une punition reste `punitions.donner` (déjà au catalogue), paramétrer reste `discipline.parametrer`, répondre à une contestation reste `discipline.gerer`.
- Exclusion de cours : `assiduite_as2.rs` expose `appel_exclusion_tx` et `appel_arrivee_tx` (même transaction que la punition) ; l'alerte de non-arrivée du socle 12 (`assiduite_as6.rs`) lit son délai dans le profil discipline (`exclusion_cours_alerte_minutes`, S-1306), défaut inchangé sinon.
- Tâche de fond horaire (`main.rs`) : rappel de la veille des retenues du lendemain, une fois par affectation (idempotent).

## Ce qui est livré

| Besoin | Livré |
|---|---|
| Catalogue | Six types préréglés amorcés au premier accès (carnet, excuse, devoir supplémentaire, retenue 60 min, exclusion de cours, travail d'intérêt scolaire) ; types de l'établissement ; **interdits R-DS2** (zéro, lignes, punition collective, amende, pénalité) refusés par le service **et** par un `CHECK` de la base ; nature d'un type figée. |
| Donner une punition | Une punition **par élève** (R-DS1), numéro `PUN-AAAA-NNNN`, motif **rédigé pour la famille** obligatoire et contrôlé (bloquant s'il nomme un autre élève, une donnée de santé ou une insulte, R-DS5/6), motif interne distinct (alertes non bloquantes), travail obligatoire pour un devoir, un travail d'intérêt scolaire, une exclusion ou « autre » ; échéance au plus 120 jours ; lien facultatif à un incident D1. Hors des classes du professeur : **fait constaté**, tracé (R-DS20). |
| Cycle de vie | Donnée, planifiée, faite, non faite, annulée, levée. Annulation d'une erreur par le donneur pendant 24 h, puis par la vie scolaire ; levée par la vie scolaire, avec motif ; états terminaux gelés par la base. Une punition annulée **n'existe pas pour la famille** (vue et chronologie). |
| Retenues | Gabarits hebdomadaires (lundi–samedi), génération idempotente des séances sur au plus 62 jours hors jours fériés ; séance ponctuelle ; salle du socle 10 **réservée dans la même transaction** (refus si un cours ou une réservation l'occupe) ou lieu libre ; surveillant ; capacité. |
| Affectation | Une seule affectation active par punition (index partiel) ; capacité vérifiée ; **préavis de deux jours ouvrés** (S-1305) sauf décision explicite de la vie scolaire, tracée ; élève disponible (pas de cours à l'emploi du temps, pas en stage, pas déjà en retenue) ; durée contenue dans la séance. |
| Appel de retenue | Liste du surveillant **sans motif ni donneur** ; pointage à partir de 15 minutes avant le début : présent ou en retard = faite, absent = non faite (proposée à la vie scolaire, **jamais d'aggravation automatique**, R-DS15), excusé = à replanifier ; ce n'est **pas** une absence d'assiduité ; clôture de la séance une fois tous pointés. |
| Annulation de séance | Motif obligatoire ; report de tous les élèves vers une autre séance (capacité et disponibilité vérifiées) ou retour « à planifier » ; salle libérée ; un événement par punition. |
| Exclusion ponctuelle de cours | **Seulement depuis l'appel**, par le professeur de la séance ou son délégué ; motif famille et **travail demandé obligatoires** (RG-34) ; ligne d'appel « localisé, vie scolaire », **jamais absent** (R-DS19) ; une par appel et par élève ; suivi du jour pour la vie scolaire, arrivée confirmée par elle (met à jour l'appel et l'exclusion), rapport du professeur contrôlé. |
| Confiscation | Téléphone, écouteurs, objet dangereux, autre (description obligatoire pour les deux derniers) ; remise prévue à l'élève en fin de journée ou à la famille ; remise tracée une seule fois ; liste des objets non rendus. Ce n'est pas une punition. |
| Contestation | Le parent lié avec la vie scolaire conteste par écrit dans les 30 jours ; une seule ouverte par punition ; réponse motivée de la direction attendue sous 15 jours ; issue maintenue, annulée ou levée (qui applique l'état). |
| Lectures | Mes punitions données (le donneur, même après le départ de l'élève de ses cours) ; punitions d'un élève : vie scolaire et direction tout, un professeur de l'élève les siennes et seulement « retenue prévue » pour les autres, sans motif ; lecture journalisée ; punitions à suivre (retenues manquées, jamais planifiées) ; vue famille en mots simples. |

## Base (2264)

`ent_dis_punition_type`, `ent_dis_punition`, `ent_dis_retenue_gabarit`, `ent_dis_retenue_seance`, `ent_dis_retenue_affectation`, `ent_dis_exclusion_cours`, `ent_dis_confiscation`, `ent_dis_punition_contestation`. Clés étrangères composites, `CHECK` de longueur sur tous les textes, aucune colonne JSON, un déclencheur de garde par table (pas de suppression, identité et champs figés, état terminal gelé). Série `PUN` ajoutée au compteur, sept types d'objet ajoutés au journal. RLS sur les 8 tables (`tests_rls` +8), registre des données +8, fusion d'élèves : `ent_dis_punition`, `ent_dis_exclusion_cours`, `ent_dis_confiscation` dans `TABLES_ELEVE`.

## Routes (28 chemins, 33 méthodes)

`GET|POST /discipline/punitions/types`, `POST /discipline/punitions`, `GET /discipline/punitions/miennes`, `GET /discipline/punitions/a-suivre`, `POST /discipline/punitions/{id}/effectuee|annuler|lever|retenue|contester`, `GET /eleves/{id}/discipline/punitions`, `GET|POST /discipline/retenues/gabarits`, `POST /discipline/retenues/gabarits/{id}/actif`, `GET|POST /discipline/retenues/seances`, `POST /discipline/retenues/generer`, `GET|PUT /discipline/retenues/seances/{id}`, `POST /discipline/retenues/seances/{id}/pointer|clore|annuler`, `POST /appels/{id}/discipline/exclusion`, `GET /discipline/exclusions?jour=`, `POST /discipline/exclusions/{id}/arrivee|rapport`, `GET|POST /discipline/confiscations`, `POST /discipline/confiscations/{id}/rendre`, `GET /discipline/contestations`, `GET /discipline/contestations/{id}`, `POST /discipline/contestations/{id}/repondre`, `GET /eleves/{id}/discipline/punitions-famille`. Aucun contrôle de rôle dans les routes ; codes inconnus : 422.

## Tests

`crates/ent-db/src/tests_discipline_d2.rs` (labo, établissement supplémentaire), **7/7 verts** : T1 catalogue (préréglage, interdits R-DS2 dans le service et la base, durées, doublons, droits) ; T2 une punition par élève et qui voit quoi (travail obligatoire, motif nommant un autre élève refusé, exclusion hors appel refusée, vue famille sans motif interne ni autre élève, autre parent et élève refusés, annulation par le donneur, sortie de la chronologie de la famille, gestes après terme) ; T3 retenue (séance, capacité, double affectation, préavis refusé au professeur et accepté explicitement par la vie scolaire, liste sans motif, pointage avant l'heure refusé, faite et non faite, aucune punition créée par le système, aucune absence, clôture) ; T4 séance annulée avec report puis sans report ; T5 exclusion depuis l'appel (travail obligatoire, professeur étranger refusé, doublon refusé, « localisé vie scolaire », aucune absence, arrivée, rapport, vue famille) ; T6 confiscation et contestation ; T7 gardes de la base et RLS stricte.

Les suites voisines relancées sont listées dans la PR.

## Choix prudents, à confirmer

1. **Préavis :** le jour de la séance compte ; une retenue posée lundi pour mercredi a donc deux jours ouvrés de préavis.
2. **Excusé à une retenue :** la punition revient « à planifier » ; l'événement `discipline.retenue_excusee` n'est pas montré à la famille (elle sera prévenue de la nouvelle date).
3. **L'élève** (rôle `eleve`) n'a pas encore de vue de ses punitions, comme en D1 pour la vie scolaire ; seule la famille a une vue.
4. Les **tables S2-4** (`ent_punition` et routes anciennes) restent en place ; leur reprise vers les nouvelles tables est un lot à part.
5. **Téléphone pour raison médicale (CD-15)** non traité : aucune donnée du socle 34 n'est disponible.
6. Un professeur lit seulement « retenue prévue » des punitions de ses collègues, champs masqués.

## Contre-revue (2026-11-30)

Contre-revue indépendante des lots D1 et D2 : `/mnt/project-files/revues/13_D1_D2_DISCIPLINE_CONTRE_REVUE.md`. Aucune migration modifiée.

| Constat | Sort |
|---|---|
| **M1** La contestation (avec la réponse de la direction) restait lisible par le parent qui l'avait formée après la perte de la vie scolaire ou une interdiction de communication (seul `formee_par` était vérifié). | **Corrigé** : droit famille revérifié à chaque lecture (lien communicant et `peut_voir_vs`), 404 sinon. Test ajouté à T6. |
| **M2** Une exclusion de cours **annulée** (erreur de saisie) déclenchait quand même l'alerte « non arrivé » du socle 12 à la vie scolaire. | **Corrigé** : l'alerte ignore une exclusion dont la punition est annulée. Test `d2_exclusion_annulee_sans_alerte_de_non_arrivee` (avec un témoin qui, lui, alerte). La ligne d'appel reste « localisée, vie scolaire » : le professeur la corrige dans l'appel (F9). |
| F6 à F12 (faux positifs des interdits R-DS2, « Retenue prévue » d'une séance annulée resté en chronologie, oracle d'annulation à la contestation, ligne d'appel après annulation, journal des lectures, report qui échoue en bloc, disponibilité non verrouillée par élève) | Notés, non corrigés (faibles). |
