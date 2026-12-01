# Socle 35 (inclusion) : lot IN2b « versions figées, signatures, mise en vigueur », livraison

**Date :** 2026-12-01. **Branche :** `claude/inclusion-in2b`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` §9.2, §13.3.
**Migration :** **6419** (`MIGRATION_TAG` passe à 6419). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.
**Reste d'IN2** (IN2c) : reprise des anciens dispositifs (`ent_eleve_dispositif`, MIG-3), notifications (socle 8), bilan annuel et rappel d'échéance, contributions des professeurs (INC-121), impression filigranée (INC-129).

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| INC-120 rédiger | `POST /inclusion/dossiers/{id}/versions` : 1 à 30 mesures **du catalogue d'aménagements** existant (sans doublon), en rédaction (PPRE, PAP après avis favorable). Une version « en cours » par dossier, défendu par un index unique. Piste MDPH exclue |
| R-INC9 version figée | numéro, **empreinte SHA-256** du contenu canonique, déclencheurs : version non modifiable (seuls soumission, abandon, vigueur s'écrivent, une fois), mesures et signatures en ajout seul, aucune suppression |
| INC-122 soumettre | `POST /inclusion/versions/{id}/soumission` ; le dossier passe à `signature` ; `GET /inclusion/a-signer` : ce que le lecteur doit encore signer |
| INC-123, 124 signer | `POST /inclusion/versions/{id}/signature` : **chef** (direction), **chaque titulaire** de l'autorité parentale (lien communicant, élève mineur), **élève** ; la signature recopie l'empreinte **lue** : empreinte périmée refusée, empreinte recalculée sur les mesures stockées |
| INC-125 mise en vigueur | automatique dès la signature du chef et d'un titulaire (de l'élève s'il est majeur) ; l'ancienne version cesse **ce jour** (jour de l'établissement) |
| INC-126 réviser | nouvelle version, ancienne gardée en vigueur jusqu'à la signature de la nouvelle ; `POST …/versions/{id}/abandon` rend le dossier à l'étape stable |
| INC-127 reconduire | `POST …/reconduction` recopie les mesures de la version en vigueur ; relecture et signatures exigées |
| INC-128 clore | la clôture (IN2a) arrête la version en vigueur à la date du jour et abandonne les versions non abouties |

## Décisions prises par défaut (D-069)

1. La signature de l'**élève mineur** est facultative et n'ouvre pas la vigueur ; celle de l'élève **majeur** remplace celle du titulaire, la famille ne lit ni ne signe plus.
2. La **signature d'un médecin** (§9.2) n'est pas exigée : l'avis favorable (IN2a) la remplace ; à revoir avec la conception du 34.
3. Un élève devenu majeur **entre deux signatures** : la mise en vigueur est évaluée à la prochaine signature (documenté, pas de tâche de fond).
4. La famille et l'élève ne lisent que les versions **soumises** (ou en vigueur) ; ni le dossier, ni l'avis, ni les étapes. Leurs lectures sont tracées au journal.
5. Aucune notification encore (événements neutres : `inclusion.version_creee`, `a_signer`, `signe`, `en_vigueur`) ; branchement avec IN2c.
6. **Bornes de vigueur inclusives** : le jour du remplacement, l'ancienne et la nouvelle version portent ce jour ; tout consommateur prend la version de numéro le plus élevé à la date d.
7. Contre-revue : la base refuse l'insertion d'une signature sur une version non signable ou d'une autre empreinte ; la liste « à signer » filtre en SQL avant la limite ; la reconduction revalide le catalogue. Documentés, non corrigés : mineur devenu majeur entre deux signatures sans compte élève (blocage jusqu'à abandon, signal à prévoir en IN2c), fenêtre entre le contrôle « communicant » et la transaction de signature, refus non tracés, tout compte direction peut signer « chef » (à confirmer côté produit).
8. Les étapes d'un dossier s'écrivent avec `clock_timestamp()` : leur ordre est stable même au sein d'une transaction (constat 10 d'IN2a).

## Tests

`tests_inclusion_in2b.rs` : droits (professeur, famille d'un autre élève), validation du catalogue, version en cours unique, figement en base, signatures par partie, empreinte périmée, doublon, mise en vigueur, révision, abandon, reconduction, remplacement de la version en vigueur, clôture ; élève majeur signant à la place de la famille ; MDPH exclue ; empreinte et règle des parties sans base. Registre, RLS (+3) mis à jour.
