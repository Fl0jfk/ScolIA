# Socle 34 santé, lot S3b « PAI v2 : renouvellement, reconduction provisoire, adultes formés, vue du chef » : livraison

**Conception de référence :** `34_SANTE.md` §10.6, §14.6, §30.10 ; SAN-184, SAN-185, SAN-191, SAN-313, SAN-314, SAN-321 ; S-188 ; CS-05, CS-23.
**Migration :** `6414_sante_s3b_renouvellement_formation`, en fin de tableau (règle 38) ; `MIGRATION_TAG` passe à 6414.
**Suite de S3a** (`34_SANTE_S3A_LIVRAISON.md`). Restent hors de ce lot : l'impression de la conduite à tenir et l'information unique des parents au passage à la majorité (voir défauts prudents).

## Ce que fait le lot

| Besoin | Ce que fait ScolIA |
|---|---|
| Soins maintenus en attendant l'ordonnance (SAN-184, CS-23) | **Reconduction provisoire** : l'infirmier ou le médecin du cercle maintient les soins jusqu'à une date proche (**62 jours au plus**), motif codé (rentrée, autre établissement, ordonnance en attente). Ajout seul. Le médecin la **revoit une fois** (S-188). Tant qu'une reconduction attend la revue, une nouvelle est refusée. |
| Une seule date de couverture | `ent_san_pai_valide_jusqu` = la plus tardive entre l'échéance de la dernière ordonnance et la fin de la dernière reconduction. Lue par la fiche d'urgence, le registre et le passage quotidien : le volet soins n'est suspendu que si ni l'une ni l'autre ne couvre le jour. |
| Renouvellement (SAN-185) | Avis **« PAI à renouveler »** (U0, dans l'application) à J-30 de la fin de couverture, **une fois par date** ; passage quotidien. Une couverture déjà échue relève de l'avis « ordonnance échue » de S3a. |
| Tableau de rentrée (SAN-191) | Par PAI : état, version en vigueur, couverture, ordonnance attendue, à renouveler, élève majeur à faire signer. Réservé au cercle et à la direction (périmètre d'accompagnement). Tracé. |
| Relevé de conformité (SAN-313) | Comptes seulement (PAI en vigueur, signatures manquantes, couverture, adultes formés) : **aucun contenu médical**. |
| Vue du chef et signature en série (SAN-314) | Liste des versions à signer par le chef ; signature **en série** (100 au plus), une confirmation par PAI avec son empreinte lue, résultat PAI par PAI ; un refus n'arrête pas les autres. |
| Recopie | Recopie de la version en vigueur en nouvelle version à signer (par exemple à la majorité, CS-05) ; refusée si une version ouverte porte déjà une signature. |
| Adultes formés (SAN-321) | Adultes **de l'établissement** (hors parents et élèves) formés au geste du PAI, date et validité ; un seul actif par PAI ; seul le retrait (une fois) est permis. Leurs noms figurent sur la fiche d'urgence ; ceux dont la validité ou le PAI est échu n'y figurent plus. |

## Défense en base

- `ent_san_pai_reconduction` : durée 1 à 62 jours, suppression interdite, seule la revue s'écrit, une fois.
- `ent_san_pai_formation` : suppression interdite, seul le retrait s'écrit, une fois ; unicité de l'adulte actif par PAI.
- RLS posée par `ent_rls_poser`, clés composites, aucune cascade.

## Routes

`GET /sante/pai-v2/rentree`, `GET /sante/pai-v2/releve`, `GET /sante/pai-v2/a-signer-chef`, `POST /sante/pai-v2/signatures-chef`, `POST /sante/pai-v2/{id}/versions/recopie`, `POST /sante/pai-v2/{id}/reconduction`, `POST /sante/pai-v2/{id}/reconduction/revue`, `POST /sante/pai-v2/{id}/formations`, `POST /sante/pai-v2/{id}/formations/{formation}/retrait`. `no-store`, fermées en N-0, aucun contrôle de rôle dans `ent-api`.

## Défauts prudents (D-069)

- Reconduction de 62 jours au plus, enchaînement soumis à la revue du médecin.
- Avis de renouvellement glissant à J-30 (pas seulement juin et septembre).
- **Information des parents à la majorité (CS-05)** : non automatisée ; le tableau de rentrée signale l'élève majeur à faire signer et la recopie prépare la version.
- Formation saisie par les soignants du cercle seulement (le référent PAI non soignant attend la décision DPO Q-S33).
- Alerte « reconduction non revue depuis 30 jours » non ajoutée.

## Contre-revue indépendante (2026-12-01)

| # | Constat | Suite |
|---|---|---|
| 1 | Reconductions enchaînées sans revue du médecin. | **Corrigé** : refusée tant que la précédente n'est pas revue. |
| 2 | Adultes formés : un ancien membre ou un parent pouvait figurer. | **Corrigé** : adhésion active à l'établissement, hors parents et élèves. |
| 3 | Fin du PAI (`au`) ignorée par la fiche et le tableau. | **Corrigé**. |
| 4 | Appel au pool dans une transaction (`a_action_quelconque`). | **Corrigé** : direction bornée par `eleves_autorises_conn`, autres rôles refusés. |
| 5 | Recopie écrasant une version déjà signée. | **Corrigé** : refusée. |
| 6 | Traces sans élève. | **Assumé** : même convention que S3a. |
| 7 | Message d'erreur distinguant « interdit » et « inconnu ». | **Corrigé** : message unique. |
| 8 | `ordonnance_echeance` trompeur. | **Corrigé** : renommé `couvert_jusqu`. |
| 9 | Avis de renouvellement sur une couverture déjà échue. | **Corrigé**. |
| 10 | Refus non SQL avalés dans la série. | **Assumé** : un refus est un résultat par PAI. |

## Tests

Labo : `s3b_reconduction_renouvellement_formation_rentree_serie` (reconduction, revue, refus d'enchaînement, couverture, avis une fois par date, formation, retrait, tableau, relevé, vue du chef, série, recopie, défense en base). Compteurs RLS et registre mis à jour.
