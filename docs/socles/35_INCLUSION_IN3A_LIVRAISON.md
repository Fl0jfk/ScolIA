# Socle 35 (inclusion) : lot IN3a « diffusion des mesures de la version en vigueur », livraison

**Date :** 2026-12-01. **Branche :** `claude/inclusion-in3a`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` §9.5, R-INC5, DINC-12.
**Migration :** **6420** (`MIGRATION_TAG` passe à 6420). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.

## Ce qui est livré

À la mise en vigueur d'une version (IN2b), ses mesures sont **poussées dans `ent_amenagement`** (portée `les_deux`, début le jour de l'établissement) : l'appel, le cahier de textes, les évaluations, le remplacement et la liste des élèves aménagés, qui lisent déjà cette table avec leurs droits, reçoivent donc les mesures du PAP et du PPRE **sans aucun branchement supplémentaire** (R-INC5 : appliquées par défaut).

- La diffusion **resynchronise** les aménagements de l'élève sur **toutes** ses versions en vigueur (un PAP et un PPRE peuvent coexister) : un code porté par une autre version en vigueur n'est pas retiré avec celle qui s'éteint ; clôture et révision passent par la même routine.
- Un aménagement **saisi à la main** n'est jamais touché (ni repris, ni retiré, même de code identique) : seules les lignes marquées `inc_version_id` sont gérées.
- Une mesure **diffusée** ne se retire ni ne se redéfinit par les écrans d'aménagement existants (refus explicite) : elle change par une nouvelle version ou la clôture.
- Auteur de la ligne : le gestionnaire qui a soumis la version (pas le dernier signataire).

## Décisions par défaut (D-069)

1. Portée `les_deux` (cours et examens) : le catalogue n'a pas encore de portée par mesure (DINC-12) ; à affiner avec le catalogue étendu.
2. Pas encore de valeur (tiers-temps de 33 %), de matière ni de type d'activité : suite d'IN3.
3. Documentés, non corrigés (contre-revue) : retrait sans `date_fin` (`retire_at` seulement, comme l'existant), `date_debut` au jour de l'établissement contre `today_utc` dans le code ancien, aucun événement de diffusion, fusion d'élèves (le dossier reste sur l'absorbé : le référent revoit, CINC-27).
4. Reste d'IN3 : accusé de lecture des professeurs (INC-164), application « appliquée / impossible » (INC-165), signalement de non-application par la famille (INC-168), pastille, mesures de la séance et impression (INC-162, 171).

## Tests

`tests_inclusion_in2b.rs` complété : diffusion à la mise en vigueur, révision qui change les mesures, aménagement manuel conservé, retrait à la clôture.
