# Socle 47, lot P0 : catalogue des indicateurs et règles pures (livraison)

**Date :** 2026-12-05. **Branche :** `claude/project-thread-xczgbq`. **Conception :** `docs/socles/47_PILOTAGE.md`. **Statut :** implémenté et testé (logique pure, sans base). **Migrations :** aucune (plage réservée 2860–2879, premier usage au lot P1). `MIGRATION_TAG` inchangé.

## Ce qui change
`domain-eleve::pilotage` : périmètres fermés (aucune « personne »), catalogue de six indicateurs de départ avec leur action de lecture, seuil de petit effectif (5, renforcé à 10 pour santé et inclusion, jamais abaissable), masquage primaire sans valeur conservée, masquage secondaire contre la soustraction, variation annuelle masquée si un côté l'est, périmètre des personnels limité à la structure.

## Tests
7 tests purs (`cargo test -p domain-eleve pilotage`), clippy `-D warnings` propre sur `domain-eleve`.

## Choix par défaut (D-069)
Seuils 5 et 10, périmètres établissement / niveau / classe / groupe, plage 2860–2879.

## Suite
P1 : migration 2860 (tables, RLS, ajout seul) et service d'écriture des valeurs figées.
