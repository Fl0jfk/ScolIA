# Socle 35 (inclusion) : lot IN8a — ULIS, UPE2A, SEGPA, livraison

**Date :** 2026-12-02. **Branche :** `claude/inclusion-in8a`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` §9.9 et §13.10. **Migration :** **6427** (`MIGRATION_TAG` passe à 6427). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| Dispositif collectif | `POST /inclusion/collectifs` (direction ou référent) : nature ULIS, UPE2A ou SEGPA, libellé, coordonnateur (agent avec compte) ; `PUT …/coordonnateur` ; `POST …/fermeture` (plus aucun élève en cours) ; `GET /inclusion/collectifs` (tout pour la gestion, les siens pour un coordonnateur) |
| INC-230, 234, 238 appartenance | `POST /inclusion/collectifs/{id}/eleves` : le coordonnateur ou la gestion inscrit un élève actif ; **un seul dispositif de chaque nature à la fois** (verrou par élève) ; événement `inclusion.collectif_entree` |
| INC-236 sortie | `POST /inclusion/collectif-eleves/{id}/sortie` : date du jour, **bilan de sortie facultatif scellé**, fin des inclusions en cours, une seule fois ; événement `inclusion.collectif_sortie` |
| INC-235 inclusion par matière | `POST …/inclusions` (une par matière à la fois, vingt au plus) ; `POST /inclusion/inclusions/{id}/fin` ; événement `inclusion.inclusion_planifiee` |
| INC-233 bilan par période | `POST/GET …/bilans` : texte **scellé**, un par période, ajout seul |
| INC-234 positionnement UPE2A | `POST/GET …/positionnements` : langue de scolarisation antérieure (code ISO) et niveau CECRL (pré-A1 à C1) par compétence (oral, écrit, compréhension, expression) ; **ni nationalité ni pays d'origine** (R-INC25) ; ajout seul ; refusé hors UPE2A |
| Lectures | `GET …/eleves` (gestion, coordonnateur) ; `GET /inclusion/inclusions-eleve?eleve=` (gestion et personnels qui lisent les aménagements de l'élève : professeurs d'accueil) ; `GET /inclusion/mon-collectif?eleve=` (famille ou élève : appartenance et matières, jamais bilans ni positionnements) |

Gardes SQL : seuls le coordonnateur et la fermeture d'un dispositif ouvert, la sortie d'une appartenance, la fin d'une inclusion s'écrivent (une fois) ; bilans et positionnements en ajout seul ; rien ne s'ajoute à une appartenance terminée ni à un dispositif fermé. Les personnels sans droit reçoivent « introuvable », les rôles non personnels « interdit ». Journal des accès : objet `collectif`, sans contenu.

## Décisions prises par défaut (D-069)

1. Le coordonnateur (CUL, enseignant d'UPE2A) est désigné par la gestion ; seul lui et la gestion agissent sur son dispositif.
2. Les textes libres du lot (bilans) sont scellés ; ULIS est une donnée de santé indirecte, UPE2A non, mais les deux sont traités au même niveau de protection.
3. La classe de référence et l'emploi du temps d'inclusion (port du socle 10) ne sont pas modélisés ici : l'inclusion est une matière nommée ; le recalcul à chaque changement d'EDT reste à faire.

## Limites connues

- Pas encore de prévenance automatique des professeurs d'accueil ni de la famille (INC-232) : ils lisent l'inclusion, ils ne sont pas notifiés.
- Pas de lien avec les cours réels (matière en texte libre) ; pas de liste d'appel élargie pour l'élève inclus dans une autre classe.
- Documents traduits pour la famille (INC-237) et alerte à l'échéance de la durée UPE2A : à faire (lot IN8b).
- Orientation SEGPA : appartenance seulement ; la modalité de scolarisation du socle 2 n'est pas écrite.
- Le coordonnateur dont l'agent est fusionné perd la main ; la gestion le remplace.
- L'unicité « un dispositif par nature » repose sur un verrou applicatif par élève, pas sur une contrainte SQL (un import direct la contournerait).
- Un élève devenu inactif ou fusionné garde son appartenance ouverte (elle bloque la fermeture) tant que le coordonnateur ne l'a pas sortie ; aucun outil de revue après fusion.
- Un positionnement peut être daté d'avant l'entrée de l'élève dans le dispositif.
- Les lectures nominatives sont tracées sous l'objet `dossier` pour entrer dans la garde de lecture massive ; la liste des élèves d'un dispositif est tracée sans détail par élève.
- Le bilan de sortie est lu avec les bilans, sous la période « Sortie ».

## Tests

`tests_inclusion_in8a.rs` : création (droits, forme, doublon, coordonnateur sans compte), listes par rôle, entrées (droits, nature unique, élève inconnu), inclusions (doublon, matière retirée puis réinscrite), bilans (scellés, une fois par période), positionnement (codes, futur, doublon, hors UPE2A), vue famille, sorties (bilan scellé, fin des inclusions, gardes SQL), fermeture, absence de nationalité ou pays dans le schéma. Compteur RLS +5.
