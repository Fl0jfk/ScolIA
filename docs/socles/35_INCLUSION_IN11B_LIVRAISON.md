# Socle 35 (inclusion) : lot IN11b — mes mesures expliquées, retour de l'élève, livraison

**Date :** 2026-12-02. **Branche :** `claude/inclusion-in11b`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` §13.12. **Migration :** **6428** (`MIGRATION_TAG` passe à 6428). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| INC-282 voir mes mesures expliquées | `GET /inclusion/mes-mesures?eleve=` : l'élève (ou son titulaire s'il est mineur) voit les mesures actuellement diffusées par un dossier en vigueur, chacune avec son libellé du catalogue, une **explication en langage adapté** (catalogue fermé, aucun trouble nommé) et son dernier avis |
| INC-283 « cette mesure m'aide / me gêne » | `POST /inclusion/mesures/retour` : **seul l'élève**, sur une mesure qui lui est appliquée ; avis codé `aide`, `gene` ou `ne_sait_pas`, **aucun texte libre** ; ajout seul ; le dernier avis fait foi ; cinquante avis au plus par mesure ; événement `inclusion.retour_eleve` (identifiant seulement) |
| Lecture du référent | `GET /inclusion/retours-eleve?eleve=` : référent et direction lisent le dernier avis par mesure et le nombre d'avis donnés, les mesures qui gênent en premier ; lecture tracée avec la garde de lecture massive |

Les professeurs, la famille (y compris le titulaire d'un élève mineur : l'avis est celui de l'élève) et les autres rôles ne lisent pas les avis. Le référent ne voit que les mesures encore appliquées. Les rôles non personnels et les personnels sans droit reçoivent « interdit » (la lecture par un personnel qui n'est ni référent ni direction est refusée sans révéler l'élève).

## Décisions prises par défaut (D-069)

1. L'élève donne son avis seul : ni le titulaire ni un professeur ne le donnent à sa place ; un élève mineur peut le donner.
2. L'avis est codé, sans commentaire libre, pour éviter qu'une confidence sensible soit stockée ; l'élève est invité à en parler au référent.
3. Un avis « gêne » ne modifie rien automatiquement : il apparaît en tête de la lecture du référent, qui décide (révision de la version, échange avec l'élève).

## Limites connues

- Le dernier avis est lié à la mesure (code), pas à une version : une mesure retirée puis réappliquée par un nouveau dossier retrouve l'ancien avis de l'élève.
- Une mesure échue dont l'aménagement reste actif est encore proposée à l'avis (même règle que l'IN3b) ; un élève fusionné garde ses avis sur la fiche absorbée (revue par le référent).
- L'ouverture de « mes mesures » est tracée à chaque lecture, sans dédoublonnage.
- Pas de notification au référent quand une mesure « gêne » ; pas de rappel pour inviter l'élève à donner son avis.
- Les explications sont celles du catalogue actuel (14 mesures) ; une mesure hors catalogue reçoit une explication générique.
- Pas de version dans une autre langue ni de pictogrammes pour les jeunes élèves.
- Le retour d'un élève majeur ne passe pas par une confirmation particulière ; la lecture par le titulaire d'un élève majeur reste interdite.
- Les avis ne sont pas encore agrégés dans les statistiques du pilotage (IN11a).

## Tests

`tests_inclusion_in11b.rs` : avant toute mesure, mesures expliquées (élève, titulaire, refus des autres familles, du professeur, de la comptabilité, d'un autre élève), explications sans mot de trouble, retour (rôles, avis inconnu, mesure non appliquée, plusieurs avis, dernier avis fait foi, événements), lecture du référent (rôles, élève inconnu, tri), ajout seul en SQL. Compteur RLS +1.

## Suite : recherche d'un élève par mesure (INC-317)

`GET /inclusion/eleves-par-mesure?code=…` : référent et direction seulement ; les élèves à qui la mesure du catalogue est diffusée par un dossier en vigueur (nom et prénom, aucun contenu). Chaque élève nommé est tracé (« lister »), les élèves protégés pour l'acteur (socle 2) sont omis, 300 résultats au plus, code hors catalogue refusé. Aucune migration. Test : `tests_inclusion_in11b.rs::in11b_inc317_eleves_par_mesure`.
