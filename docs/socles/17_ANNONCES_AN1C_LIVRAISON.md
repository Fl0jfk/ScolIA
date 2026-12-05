# Socle 17, lot AN1c : élèves choisis, « pourquoi », affichage, duplication, minimisation (livraison)

**Date :** 2026-12-05. **Statut :** implémenté et testé en local (labo PostgreSQL 16) ; non validé par un utilisateur. **Migration :** 2343. Empilé sur AN1b (écrans) et AN1a (PR 302).

| Action | Ce qui est fait |
|---|---|
| ANN-126 | Critère « élève » : un élève précis (200 au plus). Valable tant que l'élève est dans l'établissement. Un auteur limité à ses classes est refusé si un élève choisi sort de son périmètre. |
| ANN-124 | Les exclusions de tout type (dont « élève ») retranchent de l'audience ; au moins une inclusion reste exigée. |
| ANN-131 | `GET /publications/{id}/pourquoi/{eleve_id}` : un critère par ligne (correspond ou non), le verdict et le nombre de personnes informées pour cet élève. Aucun motif de dossier. Un brouillon ne s'explique qu'à son auteur ; un auteur limité n'interroge que ses élèves. |
| ANN-132 | `POST /publications/{id}/dupliquer` : nouveau brouillon (texte et critères repris, période d'affichage effacée), audience recalculée à l'aperçu, droits et portée rejugés. |
| ANN-135 | L'aperçu rend des `avertissements` non bloquants : numéro de compte, montant, numéro de téléphone ou autre suite de chiffres, terme sensible (handicap, signalement, exclusion…), nom d'un élève de l'audience cité dans le texte. |
| ANN-140 | `affiche_jusqu_au` (ni passé, ni au-delà d'un an) : au-delà, la publication quitte le fil sans être retirée. La modification d'un brouillon remplace la période (absente : effacée). |

Hors lot : critères avancés (régime, transport, niveau de vie scolaire ; D-022) ; écran des nouveautés (date de fin, « pourquoi », duplication) dans les pages AN1b ; reprise des annonces existantes (AN1d) ; validation à quatre yeux et programmation (AN2).

Tests : `ent-db/src/tests_publications_an1c.rs` (2 parcours), 2 tests de domaine ajoutés.
