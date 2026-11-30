# Socle 21 — lot V4b « séances de rattrapage, sujets adaptés, partage avec l'AESH, conflits d'accompagnement » : livraison

**Date :** 2026-11-28 — **Branche :** `claude/project-thread-ldba4b` (depuis `origin/ENT` 06333a59) — **PR en brouillon vers `ENT`**.
**Niveau :** *implémenté + testé en local* (PostgreSQL 16 local, base **neuve** `ent_v4b_test`, modes normal et `ENT_RLS_MODE=strict`, toolchain 1.99.0, `--locked`) ; **CI GitHub : voir la PR** ; **non validé par Florian ; non prêt pilote.**
**À lire avec :** `21_EVALUATIONS.md` (actions EVA-259 à EVA-261 « Rattrapages collectifs » et EVA-266 à EVA-268 « Aménagements et AESH », CE-81, CE-84, CE-85), `21_EVALUATIONS_V3C_V4_LIVRAISON.md` (rattrapages individuels, convocations, aménagements), `MIGRATIONS.md` (mise à jour du 2026-11-28).

## 1. Ce que le lot apporte
Le lot V4 a livré le rattrapage **individuel** (convocation, note du rattrapage, zéro de remplacement) et la lecture des aménagements. V4b complète le parcours réel d'un établissement :

| Action | Qui | Ce qui est fait |
|---|---|---|
| EVA-259 Organiser une séance collective (jour, horaires, lieu, surveillant) | vie scolaire, direction (organisateur) | `POST /eva/v4b/seances` ; jour non passé ; fin après début ; surveillant facultatif, membre du personnel de l'établissement à accès ouvert ; liste `GET /eva/v4b/seances?du&au` (organisateur : toutes ; surveillant : les siennes) ; le professeur lit les inscriptions de ses évaluations par `GET /eva/v4b/evaluations/{id}/inscriptions` |
| Inscrire des rattrapages prévus à une séance (toutes matières) | organisateur | `POST …/seances/{id}/inscriptions` ; le rattrapage individuel **prend** le jour, l'heure et le lieu de la séance (événement `rattrapage_deplace` de V4 + `rattrapage_inscrit`) ; un rattrapage n'est inscrit qu'à une séance à la fois |
| Retirer une inscription, annuler une séance (avec motif) | organisateur | les inscriptions sans constat sont retirées à l'annulation ; un rattrapage déjà constaté n'est jamais retiré |
| Voir la séance avec, par élève, l'évaluation, la matière, le sujet déposé et les aménagements (tiers-temps…) | organisateur, surveillant | `GET …/seances/{id}` ; aménagements en **libellés fonctionnels**, seulement si le module santé est ouvert (sinon `amenagements_masques = true`), lecture tracée |
| EVA-261 Constater « a composé » / « absent » | surveillant de la séance, organisateur | `POST /eva/v4b/inscriptions/{id}/constat` ; une fois seulement ; « a composé » → le professeur voit « à corriger » ; « absent » → CE-81 (le rattrapage reste à traiter par le professeur, rien n'est noté) |
| Voir où en sont les rattrapages de son évaluation | professeur (droits du cours) | `GET /eva/v4b/evaluations/{id}/inscriptions` |
| EVA-260 / EVA-266 Déposer un sujet (commun, adapté pour des élèves nommés, de rattrapage) | professeur (saisie ou correction sur le cours) | `POST /eva/v4b/evaluations/{id}/sujets` ; stockage objet privé, politique de fichiers du cahier de textes ; 10 sujets actifs au plus ; retrait possible (jamais de suppression) |
| Ouvrir un sujet | professeur ; surveillant d'une séance **du jour** où l'évaluation est inscrite (sujet de rattrapage seulement) ; AESH avec partage actif | `POST /eva/v4b/sujets/{id}/lien` : URL pré-signée courte, émise après contrôle des droits |
| EVA-267 Partager un sujet avec l'AESH d'un élève | professeur | `POST …/sujets/{id}/partages` ; l'AESH doit accompagner l'élève **aujourd'hui** ; l'évaluation doit être **annoncée et à venir** ; module santé ouvert ; retrait possible ; le partage tombe de lui-même quand l'accompagnement finit (lu à chaque accès) |
| Voir les sujets qu'on m'a partagés | AESH | `GET /eva/v4b/aesh/sujets` |
| EVA-266 Préparer une évaluation : résumé des aménagements du public et sujets adaptés attendus | professeur | `GET /eva/v4b/evaluations/{id}/preparation` (compte par aménagement, sans nom ni diagnostic ; élèves dont l'aménagement appelle un sujet adapté non encore déposé) |
| CE-85 Rappel de la veille | professeur | `GET /eva/v4b/rappels-sujets-adaptes` : évaluations de demain dont un élève attend un sujet adapté non déposé |
| EVA-268 / CE-84 Deux évaluations simultanées d'élèves accompagnés par le même AESH | direction (tout), AESH (les siens, évaluations annoncées), professeur (ses cours) | `GET /eva/v4b/conflits-accompagnement?du&au` (31 jours au plus) |

Famille et élève : **403 sur les 18 routes** (testé en HTTP, 4 acteurs).

## 2. Choix prudents par défaut (D-069) — à valider par Florian
1. **Organisateur** = droit `absences.justifier` (CPE, vie scolaire, direction, administratif) **ou** `notes.corriger` (direction). Aucune action nouvelle dans `Action::TOUTES` (le droit `evaluations.rattrapages_organiser` de la conception n'existe pas encore ; on réutilise les droits existants plutôt que d'en créer un sans validation).
2. **Fenêtre du constat** : du jour de la séance à 7 jours après. Au-delà, l'organisateur doit passer par le rattrapage individuel de V4.
3. **L'échéance de la convocation n'est jamais prolongée** : une séance postérieure à l'échéance est refusée à l'inscription.
4. **Le remplacement n'entre pas en séance** : seuls les rattrapages de nature « rattrapage » sont inscrits.
5. **Période** : l'élève est inscrit seulement si sa période est ouverte ou si un rattrapage y est autorisé (`eva_rattrapage_en_vigueur`, même règle que V4).
6. **Sujet visible du surveillant le jour même seulement**, et seulement le sujet de rattrapage (ni le commun, ni l'adapté).
7. **Partage AESH** : exige une évaluation annoncée et à venir, un accompagnement actif ce jour, le module santé ouvert ; la durée de l'accompagnement est relue à chaque accès (pas de date de fin copiée).
8. **Aménagements qui appellent un sujet adapté** : `agrandissement_sujets`, `police_adaptee`, `mise_en_page_aeree` (`AMENAGEMENTS_SUJET_ADAPTE`). Le tiers-temps n'en appelle pas.
9. **Conflits** : calculés à la lecture sur les horaires des séances d'emploi du temps des évaluations (une évaluation sans séance n'entre pas dans le calcul) ; aucun événement `conflit_accompagnement` n'est publié (il le sera avec les notifications du socle 8).
10. **Lieu** : texte libre facultatif (80 caractères au plus), pas encore de lien au socle 38 (salles).

## 3. Données (migration 708)
Cinq tables, toutes avec RLS (`ent_rls_poser`), aucune suppression (déclencheurs de garde, `TRUNCATE` interdit) :
* `eva_rattrapage_seance` : seule l'annulation la modifie (version incrémentée) ;
* `eva_rattrapage_inscription` : constat posé une fois ; retrait une fois, jamais après un constat ; une seule inscription active par rattrapage ;
* `eva_sujet` : seul le retrait la modifie ; `storage_key` privé ;
* `eva_sujet_eleve` : ajout seul ;
* `eva_sujet_partage` : seul le retrait la modifie ; un seul partage actif par (sujet, élève, AESH).

Aucune donnée de santé n'est copiée : les aménagements sont relus de V4 à chaque lecture.

## 4. Compteurs (règle 28)
* tables avec RLS : **+5** (`tests_rls.rs`) ;
* registre des données : **+5** (`eva_sujet` porte des fichiers objet) ;
* `TABLES_ELEVE` (fusion) : **+2** (`eva_sujet_eleve`, `eva_sujet_partage`) ;
* sources de routes : **77 → 78** (`evaluations_v4b.rs`) ;
* `Action::TOUTES` inchangé ; `MIGRATION_TAG` inchangé ; `migrate.rs` **+1** (708, à la fin du tableau) ; `migrations_versees.txt` non touché.

## 5. Tests
* `tests_evaluations_v4b` (6, verts en mode normal et strict) : séance, inscription, constat du surveillant et vue du professeur ; échéance, remplacement et annulation ; sujet de rattrapage visible du surveillant le jour même seulement ; préparation, sujet adapté et rappel de la veille (CE-85) ; partage avec l'AESH tant que dure l'accompagnement ; deux évaluations simultanées d'élèves accompagnés par le même AESH (CE-84).
* `ent-api/tests/separation.rs` : famille et élève reçoivent 403 sur les 18 routes.
* Non-régression locale : `tests_evaluations_v4` (29), `registre_donnees`, `tests_rls`, `migrate::`, `tests_eleve_fusion`, `domain-eleve`, `ent-types`.
* Jour fixe 2031-10-20 (monde V1) ; aucune horloge réelle.

## 6. Non fait (suites)
* Écrans Leptos (organisation de la séance, feuille du surveillant, dépôt du sujet, vue AESH) et appli mobile.
* Notifications (socle 8) : rappel de la veille, conflit d'accompagnement, constat au professeur. Le rappel n'est pas encore branché sur les passages quotidiens ; il est lisible par route.
* Réception des copies numérisées (socle 20).
* Lien du lieu aux salles (socle 38) et contrôle de capacité.

## 7. Contre-revue (2026-11-28) : constats et sort

Contre-revue : `revues/21_V4B_RATTRAPAGE_AESH_CONTRE_REVUE.md` (dossier partagé du projet). Correctifs : commit `f96a2adbe`.
Tests : `ent-db/src/tests_evaluations_v4b.rs`.

| Constat | Sort |
|---|---|
| E1 — conflits d'accompagnement : le professeur d'un cours recevait l'élève et l'évaluation (même non annoncée) de l'autre cours | **Corrigé** (S1) : pour un professeur, le côté qu'il ne lit pas est rendu sans identifiants (évaluation, cours, élève à nil). Test `v4b_ce84_deux_evaluations_simultanees_d_eleves_accompagnes_par_le_meme_aesh` (qui entérinait la fuite, corrigé). Champs `Option` dans le DTO : **décision** (changement de contrat), non fait |
| M1 — l'AESH et la liste des destinataires ne relisaient pas le module santé | **Corrigé** (S2, S2 bis). Test `v4b_s2_module_sante_ferme_apres_partage_plus_de_sujet_aesh_ni_destinataires` |
| M2 — convocation inscrite à une séance, déplacée par V4 : constat faux | **Corrigé** (S3) : constat refusé si la convocation n'est plus en cours ou plus au jour de la séance. Test `v4b_s3_constat_refuse_si_la_convocation_a_ete_deplacee_depuis_l_inscription`. Correctif complet (V4 refuse de déplacer une convocation inscrite) : **décision**, non fait |
| M3 — surveillant : tout compte du personnel, même fermé ; aménagements lisibles sans limite | **Corrigé** (S4) : accès ouvert exigé. Test `v4b_s4_surveillant_a_acces_ferme_refuse`. Bornage des aménagements du surveillant à la fenêtre du constat : **décision**, non fait |
| M4 — partage AESH : la direction ne le retirait pas ; il revivait après une interruption | Point 1 **corrigé** (S5). Test `v4b_s5_la_direction_retire_un_partage_aesh`. Point 2 (affectation qui couvre à la fois la date de l'évaluation et le jour) : **décision** (une affectation renouvelée en deux lignes perdrait l'accès), non fait |
| F3 | Corrigé (S6, livraison) |
| Autres faibles | Non traités |
