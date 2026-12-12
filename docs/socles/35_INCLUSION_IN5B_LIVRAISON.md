# Socle 35 (inclusion) : lot IN5b — bilans des professeurs avant la réunion, livraison

**Date :** 2026-12-02. **Branche :** `claude/inclusion-in5b`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` §13.8. **Migration :** **6424** (`MIGRATION_TAG` passe à 6424). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| INC-202 collecter les bilans avant l'ESS | `POST /inclusion/reunions/{id}/bilans/demande` (référent, direction) : ouvre la collecte **une seule fois** pour une réunion planifiée, date limite facultative entre aujourd'hui et le jour de la réunion ; événement `inclusion.bilan_demande` (identifiants seulement) |
| INC-203 saisir son bilan de matière | `POST /inclusion/reunions/{id}/bilans` : tout membre du personnel qui peut lire les aménagements de l'élève (ses classes) ; matière (80 caractères) et texte (4000), **scellé au repos**, **refusé s'il nomme un trouble** ; un bilan par auteur et matière ; seulement tant que la réunion est planifiée, la collecte ouverte et la limite non dépassée |
| Retrouver ses demandes | `GET /inclusion/mes-bilans-a-rediger` : demandes ouvertes pour les élèves que je peux lire, avec les matières déjà rédigées |
| Lire les bilans | `GET /inclusion/reunions/{id}/bilans` (référent, direction) : demande et bilans déchiffrés, **lecture tracée** (objet `reunion`, sans contenu) |

Les bilans sont en ajout seul (garde SQL) ; un bilan ne se corrige pas : une erreur se signale au référent (reste à faire : complément). Aucun contrôle de rôle codé en dur dans les routes.

## Décisions prises par défaut (D-069)

1. Un bilan par (réunion, auteur, matière, insensible à la casse) ; la matière est un libellé libre (80 caractères), faute de référentiel de matières dans le socle.
2. Contrairement au compte rendu (avertissement doux), le bilan **refuse** un texte qui nomme un trouble : le professeur décrit ce qu'il observe (INC-203 « sans diagnostic »).
3. Le droit de saisie est celui de la lecture des aménagements de l'élève (mêmes « classes » que l'accusé de lecture IN3b) ; aucun nouveau droit.
4. La notification des professeurs viendra avec le socle 8 ; en attendant « mes bilans à rédiger ».

## Limites connues (contre-revue)

- La saisie d'un membre du personnel sans droit sur l'élève répond « introuvable », comme pour une réunion inconnue ; au plus dix matières par auteur et réunion ; la demande est refusée pour une réunion dont le jour est passé.
- « Mes bilans à rédiger » examine au plus 300 collectes ouvertes de l'établissement et en rend 100 : au-delà, filtrage SQL par classe à prévoir. Les droits se contrôlent un par un (hors transaction).
- La lecture des bilans par le référent est tracée sans la garde de lecture massive ; la liste « mes bilans à rédiger » n'est pas tracée ; la matière est un libellé libre non scellé (refus des diagnostics), les variantes d'écriture d'une même matière ne sont pas fusionnées ; tout membre du personnel qui peut lire les aménagements de l'élève peut saisir n'importe quelle matière ; limite de 100 bilans par réunion en lecture.

## Reste à faire

- Enseignant référent invité (cercle IN1) en lecture des bilans et du relevé diffusé ; bilans des psychologue, infirmière et AESH (aujourd'hui tout membre du personnel de l'élève).
- Complément de bilan, rappel avant la limite, relance des professeurs sans bilan, synthèse imprimable pour la réunion.
- Droits fins `inclusion.bilan_demande` / `inclusion.contribuer` (la gestion du référent et la lecture des aménagements les remplacent).

## Tests

`tests_inclusion_in5b.rs` : demande (droits, limite, une fois, événement), « mes bilans à rédiger » (professeur oui, famille et comptabilité non), saisie (droits, matière et texte vides ou trop longs, diagnostic refusé, un par matière, scellé au repos), lecture (droits, trace, ajout seul), réunion annulée (collecte close), limite du jour encore ouverte.
