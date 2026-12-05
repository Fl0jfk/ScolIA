# Socle 47, lot P1 : valeurs figées et journal (livraison)

**Date :** 2026-12-05. **Branche :** `claude/project-thread-xczgbq`. **Migration :** 2860 (plage 2860–2879). `MIGRATION_TAG` inchangé. **Statut :** implémenté ; compilé (`cargo check -p ent-db --features labo --tests`) ; migration vérifiée à la main sur PostgreSQL 16 (contrainte de masquage, ajout seul) ; **test sur base écrit mais non exécuté ici** : la compilation du binaire de test d'`ent-db` dépasse la mémoire de cette session (SIGKILL au-delà de 13 Go). À faire passer par la CI.

## Ce qui change
- `ent_pilotage_indicateur` (réglages, seuil jamais sous 5), `ent_pilotage_valeur` (ajout seul, une valeur masquée ne garde pas son nombre, versions), `ent_pilotage_journal` (lectures, ajout seul), RLS par établissement.
- `PgEnt::figer_indicateur` (catalogue, périmètre permis, masquage à l'écriture, version suivante) et `PgEnt::lire_indicateur` (dernière version, trace de lecture).
- Registre des données : trois tables, domaine `portails`.

## Test
`tests_pilotage_p1` (labo) : valeur visible, petit effectif masqué sans nombre en base, nouvelle version, ajout seul, refus (indicateur inconnu, périmètre interdit, identifiant incohérent), seuil renforcé du sensible.

## Suite
P2 : premiers indicateurs calculés (effectifs, assiduité, discipline).
