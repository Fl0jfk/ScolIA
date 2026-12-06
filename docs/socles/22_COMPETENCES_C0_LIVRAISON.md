# Socle 22 — lot C0 « correctifs urgents » : livraison

**Date :** 2026-12-04 — **Branche :** `claude/project-thread-wl0nun` (depuis `origin/ENT` `2e4c737d`) — **PR vers `ENT`**.
**Niveau :** *implémenté + testé en local* (PostgreSQL 16 local, base neuve, `--locked`, `ENT_ENV=test`) ; **CI GitHub : voir la PR** ; **non validé par Florian ; non prêt pilote.**
Migration **2440** (plage imposée 2440–2459 du socle 22, `22_COMPETENCES.md` §23.2). Conception : `22_COMPETENCES.md` §2.2 (CD1 à CD5), §22 (M1), §23.1 (C0). Les conceptions des socles 22 et 23 (`22_COMPETENCES.md`, `23_BULLETINS.md`, `PERSONAS_22.md`, `PERSONAS_23.md`), jusque-là sur la branche `ent-socle-22-23-conception`, sont versées avec ce lot pour que les lots suivants les lisent sur `ENT`.

## 1. Ce qui est fait

| Défaut | Correction | Où |
|---|---|---|
| **CD1** positionnement écrasé sans trace | table `ent_competence_evaluation_journal` en **ajout seul** (déclencheur) ; un déclencheur `BEFORE UPDATE` copie l'ancienne valeur (niveau, commentaire, auteur, date de saisie) quand une évaluation change ; une réécriture identique ne laisse rien ; RLS posée | migration `2440`, `registre_donnees.rs`, `fusion.rs` (la ligne reste sur la fiche concernée) |
| **CD2** bilan de cycle visible dès sa validation | la famille et l'élève ne lisent un bilan que s'il est **validé ET que le bulletin de la dernière période de son année est publié** (dernière période = fin la plus tardive parmi les périodes de l'année du bilan) ; le personnel habilité le lit toujours | `evaluations_conseil.rs` (`bilans_cycle_eleve_for_actor`) |
| **CD3** publication du livret sans contrôle | `POST /eleves/{id}/livret-competences` répond **410** avec le chemin de remplacement ; la fonction de service n'est plus exposée (labo et scénarios seulement, documenté) | `routes.rs`, `service.rs` |
| **CD4** référentiel modifiable sans droit dédié | nouvelle action **`competences.referentiels_gerer`** (administrateur, direction, établissement entier) exigée pour créer ou modifier un item ; `matieres.gerer` et `eleves.gerer` ne suffisent plus ; ajoutée au modèle « Direction » de l'éditeur de rôles | `actions.rs`, `service.rs`, `roles/modele.rs` |
| **CD5** graine fabriquée | `seed_competences_socle` n'existe plus **qu'avec la feature `labo`** (garde de compilation : aucun binaire de production ne contient la graine) | `service.rs` |

L'action est placée **après `CahierViser`** dans `Action::TOUTES` : hors des 53 historiques et hors de la fin du tableau, les deux repères de position des tests restent justes (`TOUTES` passe à 327).

## 2. Tests

- `tests_competences_c0.rs` (ent-db, feature `labo`) : journal (première saisie sans ligne, ré-évaluation par un autre auteur conservée avec l'ancien auteur, réécriture identique sans trace, ajout seul en `UPDATE` et `DELETE`) ; droit dédié (professeur, administratif, CPE, parent, élève refusés ; direction et administrateur admis) ; bilan (invisible avant publication, visible après, refermé quand une dernière période plus tardive n'est pas publiée).
- `ent-api` : la route du livret répond 410 au professeur habilité.
- `ent-auth` : catalogue (327 actions, matrice historique inchangée).

## 3. Décisions prises sans question (D-069)

1. **Dernière période de l'année** = la période de notes à `date_fin` la plus tardive dont la fin tombe dans l'année du bilan ; le bilan d'une année sans période reste fermé à la famille (valeur prudente).
2. **Direction et administrateur seulement** pour `competences.referentiels_gerer` (le chef de département viendra avec le lot C1, comme le prévoit le §15.1).
3. La fonction de service du livret est **conservée** (labo, scénarios de reprise) plutôt que supprimée : les scénarios existants l'utilisent ; elle ne se déclenche plus par une route.

## 4. Reste pour le socle 22

C1 (référentiels et paramètres, tables `ref_cmp_*`, `cmp_*`), C2 (positionnements historisés), puis C3 à C13 (`22_COMPETENCES.md` §23.1). CD6 à CD10 ne sont pas traités ici (C1 à C4, C12, C13).
