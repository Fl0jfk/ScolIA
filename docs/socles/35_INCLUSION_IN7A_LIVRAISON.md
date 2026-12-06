# Socle 35 (inclusion) : lot IN7a — PPRE (objectifs, bilan), livraison

**Date :** 2026-12-02. **Branche :** `claude/inclusion-in7`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` §9.4, §13.7. **Migration :** **6425** (`MIGRATION_TAG` passe à 6425). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote. Le tutorat (INC-154 à 156) fera le lot IN7b.

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| INC-150 ouvrir un PPRE | `POST /inclusion/ppre` : le référent, la direction ou le **professeur principal de la classe de l'élève** ouvre un dossier de piste PPRE (un seul ouvert par élève) ; événement `inclusion.ppre_ouvert` |
| INC-150 objectifs et actions | `POST /inclusion/ppre/{dossier}/objectifs` : compétence du socle (code libre, 40 caractères), objectif (300), action (300), échéance d'ici un an ; **refusé s'il nomme un trouble** ; huit objectifs actifs au plus ; jamais modifié |
| Corriger une saisie | `DELETE /inclusion/ppre/objectifs/{id}` : retrait avant tout bilan ; la ligne reste |
| INC-153 bilan | `POST /inclusion/ppre/objectifs/{id}/bilan` : atteint, en progrès ou non atteint, **une seule fois** ; événement `inclusion.ppre_bilan` |
| Lire | `GET /inclusion/ppre/{dossier}/objectifs` (équipe) ; `GET /inclusion/mon-ppre?eleve=` (titulaire d'un élève mineur ou élève lui-même : objectifs et bilans, sans les retirés, autorité relue à chaque lecture) ; lectures tracées |

Gardes SQL : un objectif ne s'ajoute qu'à un PPRE ouvert ; seuls le bilan et le retrait s'écrivent, une fois ; aucune suppression. Aucun contrôle de rôle codé en dur dans les routes. Les acteurs sans droit sur l'élève reçoivent « introuvable » (pas de fuite d'existence) ; la famille et les rôles non personnel reçoivent « interdit » sur les routes de l'équipe.

## Décisions prises par défaut (D-069)

1. Le droit d'agir est celui de la gestion (référent, direction) ou du **professeur principal** de l'élève ; les autres professeurs de la classe contribueront plus tard (INC-152).
2. La clôture du PPRE reste celle d'IN2 (référent, direction, motif codé) ; le bilan se fait par objectif.
3. Texte en clair (pédagogique, pas de santé) mais filtré contre les diagnostics ; pas de proposition automatique d'objectifs : l'IA viendra avec ses garde-fous (R-INC19).
4. La famille est « informée » par la lecture de « mon PPRE » ; la notification viendra avec le socle 8.

## Limites connues (contre-revue)

- Retrait et bilan sont refusés sur un PPRE clos ; la compétence est filtrée comme l'objectif et l'action ; quarante objectifs au plus par PPRE (retirés compris), vue limitée à 100.
- La lecture équipe passe par la garde de lecture massive ; la lecture famille est tracée sans cette garde.
- Le professeur principal est détecté comme au cahier de textes (affectation active à la date du jour, sans contrôle de l'année) ; pas de liste « mes PPRE » pour l'équipe (l'identifiant du dossier est celui de l'ouverture) ; l'événement d'ouverture est `inclusion.ppre_ouvert` (et non `dossier_ouvert`) ; l'échéance du dossier n'est pas bornée.

## Reste à faire

- Prolonger un PPRE (nouvelle période), association des actions au cahier de textes (INC-152), proposition depuis le conseil de classe, contributions des autres professeurs, compétences du socle 22 en référentiel, objectifs proposés par l'IA relus un à un.
- Tutorat (IN7b) : tuteur adulte ou pair (accord des deux familles), rencontres, clôture.
- Droit fin `inclusion.ppre.gerer@mes_classes` (remplacé par gestion + professeur principal).

## Tests

`tests_inclusion_in7a.rs` : ouverture (famille, comptabilité, professeur non principal refusés ; un seul PPRE ; échéance passée), objectifs (droits, contenu, diagnostic refusé, bornes, plafond de huit), retrait et bilan (une fois, plus de retrait après bilan, gardes SQL de modification et de suppression), lecture équipe, lecture famille (titulaire seulement, retirés masqués, trace).
