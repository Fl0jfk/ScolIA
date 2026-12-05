# Socle 47 — Pilotage et indicateurs

**Date :** 2026-12-05. **Statut :** conception initiale (fil 25), lot P0 codé dans la foulée. **Plage de migrations :** **2860–2879** (vérifiée libre sur `ENT` et sur les PR ouvertes le 2026-12-05). `MIGRATION_TAG` inchangé tant que les numéros restent sous 6434.
Cadre : `docs/SOCLES.md` §3 (socle 47), `docs/socles/21_EVALUATIONS.md` (indicateurs d'évaluation), `docs/socles/27_*` (RGPD). Les décisions métier sans réponse prennent la valeur par défaut prudente (D-069) et sont listées au §10.

---

## 0. En bref

Le socle 47 donne à la direction **un seul endroit** pour lire l'état de l'établissement : effectifs, assiduité, discipline, évaluations, finances, restauration, internat, santé (agrégats seulement). Il ne **calcule pas à la place** des socles : chaque socle **déclare** ses indicateurs ; le 47 les **range, les fige, les compare d'une année sur l'autre et en contrôle l'accès**.

Trois règles non négociables :

1. **Un indicateur est un agrégat.** Jamais une personne. Aucun classement nominatif des personnels, nulle part (vue, export, assistant IA).
2. **Un petit effectif ne se publie pas.** Sous le seuil (5 par défaut), la valeur est **masquée avec sa raison**, jamais remplacée par zéro.
3. **Une valeur publiée est figée.** Recalculer ne modifie pas le passé : on ajoute une valeur plus récente (ajout seul), et la comparaison d'une année sur l'autre lit des valeurs figées à la clôture.

## 1. Évaluation franche de l'existant [F]

| Existant | Constat |
|---|---|
| `ent-db/src/copilote.rs` | Intentions en français (effectif, absences non justifiées, impayés, sans compte, alertes CPE), requêtes directes sur les tables de chaque socle. **Aucun registre** : chaque question réécrit sa SQL, sans seuil de petit effectif, sans historique. Hors périmètre du 47 à ce stade (le cœur IA, socle 30, le remplacera par des lectures déclarées). |
| `domain-eleve/src/indicateur.rs` | Ce sont les **pastilles d'une fiche élève** (socle 2) : un fait par élève. Autre objet, autre vocabulaire : **ne pas les confondre** avec les indicateurs d'établissement. |
| Éditions de vie scolaire (081) | Listes et compteurs ponctuels, non versionnés. |
| `ent-obs` | Métriques techniques (latence, erreurs). Hors sujet métier. |

Verdict : il n'existe **ni catalogue, ni valeur figée, ni règle de masquage**. Le 47 est donc à construire, mais sans réécrire ce que chaque socle calcule déjà.

## 2. Vocabulaire fixé

- **Indicateur** : définition stable (`code`, domaine propriétaire, libellé, unité, sens, périodicité, seuil, droit de lecture). Déclaré par le socle propriétaire dans le catalogue du 47.
- **Valeur** : résultat d'un indicateur pour un **périmètre** (établissement, niveau, classe, groupe) et une **période** (jour, mois, année scolaire). Ajout seul.
- **Périmètre** : jamais « personne ». Les niveaux possibles sont fermés : `etablissement`, `niveau`, `classe`, `groupe`.
- **Petit effectif** : nombre de personnes comptées inférieur au seuil de l'indicateur ; la valeur est **masquée**.
- **Figeage** : enregistrement de la valeur d'un indicateur à une date, rejouable (même entrée, même sortie).

## 3. Frontières

| Question | Propriétaire |
|---|---|
| Calcul d'un indicateur (SQL, règle métier) | socle du domaine (12 absences, 13 discipline, 21 évaluations, 24 finances…) |
| Catalogue, valeurs figées, masquage, comparaison, droits de lecture | **47** |
| Alertes précoces sur un élève | 21 (V11), pas le 47 : une alerte vise **une personne**, un indicateur vise **un groupe** |
| Tableaux de bord personnalisés par l'assistant IA | 30 (lecture déclarée au registre `ent-ia`) |
| Statistiques de rentrée et remontées au rectorat | 9 (interopérabilité), le 47 fournit les valeurs figées |

## 4. Modèle de données (plage 2860–2879)

- `ent_pilotage_indicateur` : une ligne par indicateur **activé** pour l'établissement (réglages : seuil, périodicité). La définition vient du code (catalogue compilé), la table ne porte que les réglages et l'activation. Clé `(etablissement_id, code)`.
- `ent_pilotage_valeur` : **ajout seul**. `(etablissement_id, indicateur, perimetre_type, perimetre_id, periode_debut, periode_fin, valeur NUMERIC, effectif INT, masquee BOOL, calcule_le, version)`. Une valeur masquée **ne stocke pas** le nombre (colonne `valeur` nulle) : le masquage est fait à l'écriture, pas à l'affichage.
- `ent_pilotage_journal` : lectures de tableaux de bord nominatives par périmètre (qui a lu quoi, quand), ajout seul.
- RLS par établissement sur les trois tables (`ent_rls_poser`).

## 5. Règles

- **R-PI1** — Un indicateur déclare l'**action** qui le lit (catalogue D-017) ; pas d'action, pas de lecture. Un indicateur n'a jamais de périmètre « personne » (test de compilation du catalogue).
- **R-PI2** — Seuil de petit effectif par défaut : **5**. Réglable à la hausse seulement par l'établissement (jamais sous 5 pour un indicateur qui touche un groupe de moins de 30 élèves).
- **R-PI3** — **Complément** : si deux valeurs masquées d'un même ensemble permettraient de retrouver une valeur par soustraction avec le total, la deuxième est masquée aussi (masquage secondaire).
- **R-PI4** — Un indicateur sur des personnels (heures, absences de personnel) n'est publié **qu'au niveau service ou établissement**, jamais par personne, et jamais en classement.
- **R-PI5** — Un indicateur dont la source est la **santé** (34) ou l'**inclusion** (35) n'est exposé qu'en agrégat de **toute la structure** et masqué sous le seuil renforcé de **10**.
- **R-PI6** — Comparaison d'une année sur l'autre : variation absolue et relative **calculée** sur deux valeurs figées de même périmètre ; une valeur masquée d'un côté masque la variation.
- **R-PI7** — Aucune valeur n'est modifiée ni supprimée ; la correction d'un calcul est une **nouvelle version** (colonne `version`), l'ancienne reste lisible par l'audit.
- **R-PI8** — La conservation des valeurs figées suit la catégorie « statistique agrégée » du registre des données (27) : conservées à durée illimitée parce que non nominatives.

## 6. Lots

| Lot | Contenu | État |
|---|---|---|
| **P0** | Catalogue des indicateurs, règles pures (seuil, masquage, variation, périmètres), tests | **codé** (`domain-eleve/src/pilotage.rs`) |
| P1 | Migration 2860 (tables, RLS), service d'écriture des valeurs figées, journal | à faire |
| P2 | Premiers indicateurs : effectifs par niveau, assiduité (socle 12), discipline (13) | à faire |
| P3 | Comparaison annuelle et clôture d'année (figeage) | à faire |
| P4 | API et droits (action `pilotage.lire`, `pilotage.regler`) | à faire |
| P5 | Écrans Leptos du tableau de bord direction | à faire |
| P6 | Indicateurs finances (24), restauration (40), internat (41) | à faire |
| P7 | Déclaration au registre `ent-ia` et exports pour le rectorat (9) | à faire |

## 7. Tests exigés

Pure : seuil, masquage secondaire, périmètre interdit, variation, catalogue (codes uniques, actions déclarées, aucun périmètre nominatif). Base (P1 et suivants) : isolation entre établissements, ajout seul (suppression et réécriture refusées), valeur masquée sans nombre en base.

## 8. Risques

| # | Risque | Réponse |
|---|---|---|
| RI-1 | Réidentification par recoupement de petits groupes | R-PI2, R-PI3 |
| RI-2 | Détournement en outil de surveillance des personnels | R-PI4, aucune vue par personne, test de catalogue |
| RI-3 | Valeur qui change après publication | R-PI7, ajout seul |
| RI-4 | Dérive entre le calcul du socle et l'indicateur figé | l'indicateur appelle la fonction du socle, jamais sa propre SQL parallèle ; test de rejeu |

## 9. Interactions

Consomme les ports d'indicateurs des socles 12, 13, 21, 24, 40, 41 ; expose ses valeurs à 30 (IA), 9 (rectorat) et 29 (« Aujourd'hui » de la direction).

## 10. Valeurs par défaut prises (D-069), à relire

1. Seuil de petit effectif : 5 (10 pour santé et inclusion).
2. Périodicités : jour, mois, année scolaire.
3. Niveaux de périmètre : établissement, niveau, classe, groupe.
4. Conservation illimitée des valeurs agrégées.
5. Plage de migrations 2860–2879.
