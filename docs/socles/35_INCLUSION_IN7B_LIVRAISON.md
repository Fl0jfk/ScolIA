# Socle 35 (inclusion) : lot IN7b — tutorat, livraison

**Date :** 2026-12-02. **Branche :** `claude/inclusion-in7b`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` §9.10. **Migration :** **6426** (`MIGRATION_TAG` passe à 6426). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| INC-154 désigner un tuteur | `POST /inclusion/tutorats` : le référent, la direction, le **professeur principal** de l'élève ou la **vie scolaire** (CPE) désigne un tuteur **adulte** (agent avec compte) ou un **élève pair** ; pour un pair, l'**accord des deux familles est attesté** par la personne qui désigne (horodaté, tracé) ; objectif de 300 caractères sans diagnostic ; un même tuteur ne suit un même élève qu'une fois à la fois ; événement `inclusion.tuteur_designe` |
| INC-155 noter une rencontre | `POST /inclusion/tutorats/{id}/rencontres` : le tuteur adulte ou ceux qui gèrent ; date depuis le début du tutorat et au plus tard aujourd'hui, note courte facultative sans donnée sensible ; ajout seul ; deux cents au plus |
| INC-156 clore | `POST /inclusion/tutorats/{id}/cloture` : ceux qui gèrent, une seule fois ; plus de rencontre ensuite |
| Lectures | `GET /inclusion/tutorats?eleve=` (fiche, ceux qui gèrent) ; `GET /inclusion/tutorats/{id}/rencontres` (gestion et tuteur adulte) ; `GET /inclusion/mes-tutores` (tuteur adulte : mes élèves tutorés) ; `GET /inclusion/mon-tutorat?eleve=` (famille ou élève : nature, objectif, dates, dates des rencontres, **jamais l'identité du tuteur pair ni les notes**) |

Gardes SQL : seule la fin d'un tutorat s'écrit, une fois ; rencontres en ajout seul ; pair différent de l'élève ; accord obligatoire pour un pair. Les acteurs sans droit sur l'élève reçoivent « introuvable » ; la famille et les rôles non personnel reçoivent « interdit » sur les routes de l'équipe. Lectures tracées. Aucun contrôle de rôle codé en dur dans les routes.

## Décisions prises par défaut (D-069)

1. Le droit de gérer est celui de la gestion (référent, direction), du professeur principal de l'élève (mêmes règles que le PPRE) ou de la vie scolaire.
2. Le tuteur adulte doit avoir un compte (il écrit ses rencontres) ; un tuteur pair **n'écrit pas** et ne voit rien du tutorat dans ce lot.
3. L'accord des familles d'un tuteur pair est **attesté par la personne qui désigne**, faute d'accord numérique des familles (socle 4 / IN1) ; l'accord numérique remplacera l'attestation.
4. Aucune donnée d'un élève pair n'est exposée à l'autre ; la famille ne voit jamais l'identité du pair.

## Limites connues (contre-revue)

- Un **tuteur pair** ne se désigne que par le référent ou la direction (l'attestation de l'accord des familles n'est pas ouverte au professeur principal ni à la vie scolaire) ; deux élèves ne se tutorent pas l'un l'autre ; le pair ne voit rien et sa famille n'est pas prévenue (accord numérique à venir).
- La vie scolaire (CPE) ne gère que les élèves de son périmètre de suivi ; les lectures nominatives de l'équipe passent par la garde de lecture massive ; la lecture famille est tracée sans cette garde.
- Un tuteur dont l'agent est fusionné perd l'accès (la reprise passe par une nouvelle désignation) ; le tuteur adulte garde la lecture des rencontres d'un tutorat clos (limitation de durée à prévoir) ; le plafond de 200 rencontres n'est pas strictement sérialisé.

## Reste à faire

- Accord numérique des deux familles, retrait d'un accord, prévenance du pair et de sa famille ; vue de l'élève pair sur son rôle.
- Bilan de tutorat, objectifs multiples, lien avec les élèves à haut potentiel, rappels de rencontre, tutorat conduit par un AED sans compte.
- Droit fin `inclusion.tutorat.gerer` (remplacé par gestion + professeur principal + vie scolaire).

## Tests

`tests_inclusion_in7b.rs` : désignation (famille, comptabilité refusées ; tuteur adulte ou pair, jamais les deux ; objectif vide ou diagnostic refusé ; tuteur sans compte ou inconnu ; accord des deux familles ; pas soi-même ; doublons), rencontres (droits, dates, notes, diagnostic, tuteur et gestion), lectures (mes tutorés, fiche, vue famille sans pair ni notes, titulaire seulement), clôture (une fois, plus de rencontre, gardes SQL, nouveau tutorat possible après la clôture).
