# Socle 14, lot AC4a « alerte de mise en sûreté et appel d'urgence » : livraison

**Date :** 2026-12-06. **Conception :** `docs/socles/14_ACCUEIL_SURETE.md` §5. **Statut :** implémenté, 6 tests exécutés en local (Postgres 16) ; ni validé par Florian, ni prêt pilote. **Frontend et mobile :** non touchés. **Migration :** 2285 (plage 2280–2299). `MIGRATION_TAG` inchangé.

## 1. Livré

* **Migration 2285** : `ent_accueil_alerte` (une alerte ouverte à la fois par index unique partiel ; déclencheur : pas de suppression, seule la levée modifie), `ent_accueil_alerte_appel` et `ent_accueil_alerte_manquant` (ajout seul), objet `alerte` ajouté au journal des lectures d'AC0. RLS, `BEFORE TRUNCATE`.
* **Routes** : `POST /accueil/alertes` (201), `GET /accueil/alertes` (historique), `GET /accueil/alertes/en-cours` (situation, 204 sans alerte), `POST /accueil/alertes/en-cours/lever`, `GET` et `POST /accueil/alertes/en-cours/mon-appel` (tout adulte). Réponses en `Cache-Control: no-store`. Les routes visent « l'alerte en cours » : personne n'a d'identifiant à chercher sous stress.
* **Droits** : `accueil.alerte` et `accueil.appel_urgence` (Action::TOUTES 331 → 333). Défauts : alerte pour administration, direction, secrétariat, vie scolaire, accueil ; appel pour tout le personnel.
* **Port du portail** : `PgEnt` implémente `PortAlerte` ; `portail_aujourdhui` lit désormais l'alerte réelle (plus `AucuneAlerte`). La liste « élèves en charge » reste vide jusqu'à AC4b.
* **Événements** : `accueil.alerte_declenchee`, `accueil.alerte_appel`, `accueil.alerte_levee`, sans nom, lieu ni identifiant d'élève.

## 2. Tests

`tests_accueil_ac4a` (4, sur un second établissement du semis pour ne pas croiser le portail) : cycle et port (type inconnu, précision trop longue, une alerte à la fois, levée unique, exercice) ; appels (refus, dernier appel fait foi, ancien conservé, tri, événements sans lieu ni élève) ; droits, visiteurs et accompagnants, journal ; gardes SQL (suppression, modification, TRUNCATE). 2 tests unitaires (consignes, totaux). `ent-auth` : 64 tests verts.

## 3. Compteurs

RLS +3 (`tests_rls.rs`), registre des données +3, `SOURCES` / `NOMS_SOURCES` 133 → 134, tableau de `migrate.rs` +1 (fin de tableau, règle 38), actions +2. Les tests de crate complets dépassent la mémoire de la machine de développement : seuls les modules de test du lot ont été compilés et exécutés ; `tests_rls` et la séparation des routes sont laissés à la CI.

## 4. Non fait (AC4b et suivants)

Élèves attendus par groupe (appel du socle 12) et « élèves en charge » du portail, personnels sur site, consigne hors ligne et SMS, compte rendu d'exercice et registre de sécurité (AC5), écrans et mobile (AC7). Conflit prévisible avec AC2 (PR 299) sur `actions.rs` (taille de `TOUTES`) et sur les compteurs.
