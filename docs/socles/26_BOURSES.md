# Socle 26 — Bourses et aides financières (conception courte)

> **Statut : conception à valider.** Rédigée par le fil de code 46 le 2026-12-06 faute de conception antérieure (état des lieux du 4 déc. : « 26 Bourses, 18 lots, tout à faire »). Elle s'appuie sur la fiche de `SOCLES.md` (domaine 26), sur les tables existantes (017, 033, 200, 582) et sur le socle 24. Les règles réglementaires sont des **hypothèses [H]** à vérifier sur les textes officiels (D-019) avant le lot qui les code. Un fil de conception sur Opus pourra la remplacer ; les lots ci-dessous restent compatibles.

## 1. Périmètre

Bourses nationales (campagne, dossier, échelon, déduction ou versement) [H] ; fonds sociaux (commission, décision anonymisée) ; aides locales (région, département) ; quotient familial ; primes [H]. Hors socle : encaissements et prélèvements (25) ; facturation (24) ; comptabilité (48).

## 2. Existant à respecter

| Existant | Rôle | Conséquence |
|---|---|---|
| `ent_bourse_type`, `ent_eleve_bourse` (017) | bourse d'un élève : type, échelon, procuration, statut `demandee/acceptee/refusee/cloturee` | **Reste la source de la déduction en facture** (F2, `finances.rs`) jusqu'au lot B3, qui y branche les dossiers du socle 26. Pas de double écriture avant. |
| `ent_fin_bourse_bareme` (200) | montant annuel par (type, échelon, année) | Source du montant proposé à l'accord (B2). |
| `ent_echeance_bourse` (033) | échéance de versement | Lot B4 (versement). |
| Action `bourses.gerer` | direction, administrateur, comptabilité | **Droit unique de ce socle pour le personnel** ; réutilisé tel quel. |

## 3. Principes

1. Un dossier est un **fait instruit** : campagne, élève, état, décision. Chaque état est gardé à l'historique en ajout seul ; aucune suppression.
2. L'accord fixe **échelon, montant annuel et mode de versement** ; le montant se lit toujours sur l'accord, jamais recalculé après coup.
3. La famille ne voit que ses propres dossiers, **jamais** ceux d'un autre foyer ; le motif d'un refus ne se diffuse pas à un tiers.
4. Les montants sont en centimes entiers. Aucune somme n'est envoyée dans un événement (identifiants seulement).
5. Rien ne s'applique tout seul à la facture avant le lot B3 ; la déduction reste sous contrôle de la comptabilité.

## 4. Modèle (lot B0, migration 2610)

- `brs_campagne` : une par année scolaire (`AAAA-AAAA`), ouverture, clôture prévue, clôture réelle (`close_le`, définitive).
- `brs_dossier` : campagne, élève, statut (`demande`, `instruction`, `accordee`, `refusee`, `annulee`), échelon 1 à 6, montant annuel, mode de versement (`deduction` ou `famille`), motif, référence externe, version.
- `brs_dossier_historique` : un état par version.

Gardes de la base : pas de suppression ; élève et campagne figés ; refusé et annulé définitifs ; un accordé ne peut qu'être annulé ; version +1 à chaque modification ; accord complet (échelon, montant, mode, décideur) ; refus et annulation motivés ; un seul dossier actif par élève et par campagne.

## 5. Transitions

`demande → instruction → accordée | refusée` ; `demande → accordée | refusée` ; annulation (avec motif) depuis `demande`, `instruction` ou `accordée`. Version lue obligatoire sur chaque geste (modification concurrente refusée).

## 6. Lots

| Lot | Contenu | État |
|---|---|---|
| **B0** | campagnes, dossiers, instruction, accord, refus, annulation, historique (API, base, RLS, tests) | ce lot |
| B1 | lecture par la famille et l'élève majeur ; notification de décision ; pièces justificatives (socle 7) | à faire |
| B2 | barème par échelon par campagne (reprise de `ent_fin_bourse_bareme`), montant proposé à l'accord, échelons selon le niveau [H] | à faire |
| B3 | branchement sur la facturation : déduction de l'accord (`mode = deduction`), fin de la double source `ent_eleve_bourse` | à faire |
| B4 | versement à la famille, échéances (`ent_echeance_bourse`), rapprochement avec le socle 25 | à faire |
| B5 | fonds social : commission, décision anonymisée, plafond annuel | à faire |
| B6 | aides locales (région, département), quotient familial | à faire |
| B7 | primes [H] ; reprise des bourses de l'ancien modèle | à faire |
| B8 | écrans web (Leptos) et mobile | à faire |
| B9 | tableau de bord : taux de dossiers instruits, délais, montants par échelon ; export | à faire |

## 7. Questions ouvertes

- Q1 : barème et échelons exacts (collège, lycée) et seuils de ressources : à vérifier sur les textes officiels avant B2 [H].
- Q2 : la bourse nationale est-elle déposée par la famille auprès de l'administration (l'ENT ne fait alors que suivre) ou saisie par l'établissement ? B0 permet les deux (saisie par le personnel, référence externe).
- Q3 : établissements privés sous contrat : la procuration de versement à l'établissement existe-t-elle toujours (cas de `avec_procuration` en 017) ? À confirmer avec Florian.
