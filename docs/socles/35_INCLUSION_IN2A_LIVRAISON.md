# Socle 35 (inclusion) : lot IN2a « besoins, dossiers en préparation, avis du médecin », livraison

**Date :** 2026-12-01. **Branche :** `claude/inclusion-in2a`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` §9.1, §9.2, §13.2.
**Migration :** **6418** (`MIGRATION_TAG` passe à 6418). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.
**Découpage d'IN2** : IN2a (ici) ; IN2b = versions figées, signatures, mise en vigueur, reconduction, notifications CDAPH, reprise des
anciens dispositifs (`ent_eleve_dispositif`, MIG-3).

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| INC-110 signaler un besoin | `POST /inclusion/besoins` : gestionnaire, professeur de l'élève, vie scolaire, infirmerie, psychologue, AESH qui l'accompagne ; 300 caractères, **refus des mots de trouble ou de diagnostic** (R-INC1), texte **scellé au repos** |
| INC-119 file des besoins | `GET /inclusion/besoins` : gestionnaires seulement ; le signaleur ne relit rien |
| INC-113 ouvrir un dossier | `POST /inclusion/dossiers` (piste ppre, pap, mdph ; un dossier ouvert par piste et par élève ; le besoin est traité et lié) |
| INC-118 clore | `POST …/cloture` (motif codé) ; dossier jamais supprimé, plus modifiable une fois clos (déclencheur) |
| R-INC3 étapes | `ent_inc_dossier_etape` en ajout seul ; PPRE et MDPH : `POST …/redaction` |
| INC-115, 116, R-INC4 avis | `POST …/avis` (PAP seulement, niveau santé N-1) ; le **médecin du cercle de soins** lit les demandes (élève et date, ni piste ni besoin) et répond `POST …/avis/reponse` **sans motif** ; favorable : la rédaction s'ouvre ; défavorable : nouvelle demande possible |
| Journal, lecture massive | toute lecture nominative d'un dossier passe par `inc_tracer_lecture` (IN1) |

## Décisions prises par défaut (D-069)

1. Le texte du besoin est scellé avec la clé des champs sensibles existante, non avec une clé « inclusion » distincte (§20) : à séparer avec la gestion des clés.
2. La lecture d'un dossier et de la file est réservée aux gestionnaires (direction, référents) ; les autres cercles (PP, professeurs, famille) arrivent avec les mesures (IN3) et les signatures (IN2b).
3. L'avis du médecin est porté par ce lot (aucun consommateur du 34 n'existait) : demande et réponse dans `ent_inc_avis`, sans aucun motif ; le niveau santé N-1 est exigé pour demander comme pour répondre.
4. Aucune notification n'est encore émise (événements neutres seulement) ; branchement sur le socle 8 avec IN2b.

## Contre-revue indépendante

11 constats ; corrigés : lectures nominatives des listes tracées par élève (1), élève inconnu proprement refusé (2), lint durci (accents décomposés, caractères invisibles, sigles pointés, mots ajoutés ; « évaluation diagnostique » permise) (3), un seul dossier ouvert par piste défendu par un index unique (8), valeur morte `aucune` retirée, plafond de 20 besoins en attente par signaleur (6), commentaire `enc:v1` (10). Documentés, non corrigés : purge et suppression à prévoir avant IN11 (4), garde de l'export à revoir avec IN11 (5), besoin lié à un seul dossier et classement sans motif (7), écart avec le port `sante.avis.emettre` du 34 : l'avis vit ici (9), état des étapes en base sans machine d'états complète (8), ordre des étapes d'une même transaction à revoir en IN2b (10), invité sans accès aux dossiers (11).

## Tests

`tests_inclusion_in2.rs` : signalement (profils refusés, lint, bornes, scellé, file réservée), dossier (pistes, doublon, besoin lié, droits), PPRE sans avis, PAP après avis (N-0 refusé, médecin seul, défavorable puis favorable, étapes), clôture, déclencheurs, journal ; lint sans base (`nomme_un_diagnostic`). Registre, RLS (+4), fusion, champs chiffrés mis à jour.
