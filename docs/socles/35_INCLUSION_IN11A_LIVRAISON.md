# Socle 35 (inclusion) : lot IN11a « pilotage en lecture », livraison

**Date :** 2026-12-02. **Branche :** `claude/inclusion-in11a`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` §9.12, §13.11.
**Migration :** **aucune** (`MIGRATION_TAG` inchangé, 6423). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| INC-260, 261 tableau du cycle et de rentrée | `GET /inclusion/pilotage/cycle` (référent, direction) : dossiers ouverts par piste et étape ; échéances à 60 jours ou dépassées (liste **nominative, tracée**, 200 au plus, triée) ; versions à signer ; mesures **sans aucune lecture** et à relancer (7 jours, toujours sans lecture) ; besoins en attente ; signalements ouverts ; réunions à clore et à venir sous 30 jours ; accompagnements en cours, sans plage, minutes notifiées et planifiées |
| INC-262 statistiques anonymes | `GET /inclusion/pilotage/statistiques` (**direction seulement**) : élèves par piste (dossiers ouverts, en vigueur), par mesure diffusée, par type d'accompagnement ; **aucun nom**, toute cellule de moins de 5 élèves **sans nombre**, **aucun total**, masquage complémentaire quand l'écart entre « dossiers ouverts » et « en vigueur » d'une piste tomberait sous 5 |
| INC-263 relevé de conformité | `GET /inclusion/pilotage/conformite?eleve=` (référent, direction) : par dossier, étape, échéance, dernière version, en vigueur, **parties qui ont signé**, nombre de lectures ; réunions tenues et dernière date ; accompagnements en cours ; signalements ouverts ; **aucun contenu** (ni texte, ni mesure, ni décision) ; lecture tracée avec la protection contre la lecture massive |

Aucune migration : tout se calcule sur les tables de IN2 à IN5. Les routes n'ont aucun contrôle de rôle codé en dur.

## Décisions prises par défaut (D-069)

1. Seuil de masquage **5** (constante `SEUIL_MASQUAGE`), non paramétrable pour l'instant ; l'horizon des échéances est de 60 jours.
2. Les compteurs du tableau du cycle sont **agrégés** (sans nom) ; seules les échéances nomment l'élève, car le référent doit agir dessus.
3. « AESH non affectées » du tableau de rentrée est traduit par les accompagnements **sans plage** et l'écart minutes notifiées / planifiées (le besoin d'un accompagnement non notifié viendra avec la notification MDPH, IN9).
4. Les statistiques ne sont pas encore exportables ni reliées au socle 47.

## Limites connues (contre-revue)

- Le tableau du cycle, nominatif et réservé aux gestionnaires, donne des comptes exacts : l'anonymat vaut pour les **statistiques** seules ; recoupements entre rubriques (types d'accompagnement, mesures) et variations entre deux appels non traités (pas de bruit ni d'arrondi) : à reprendre avant tout export vers le socle 47.
- Le relevé de conformité retient la version **en vigueur** (sinon la dernière) et signale la **révision en cours** ; les signatures `titulaire` sont comptées une par signataire ; limite de 50 dossiers par élève.
- La liste des échéances est coupée à 200 (`echeances_tronquees`). La lecture nominative du tableau est tracée `lister` mais échappe encore à la garde de lecture massive ; objet de journal `pilotage` à prévoir (IN11b). Les élèves partis non clos peuvent y figurer.

## Reste à faire

- Statistiques par période et par niveau, export pour l'enquête, lien au socle 47 ; seuil paramétrable.
- Droits fins `inclusion.pilotage.lire` (la gestion du référent et de la direction les remplace) ; accès du délégué à la protection des données.
- Journal des accès d'un dossier (INC-270), accès RGPD (INC-271), destruction à l'échéance (INC-272, 273), accès des parents d'un élève majeur (INC-274).
- Heures réalisées de l'accompagnement (socle 15), conformité des réunions et des bilans (IN5b).

## Tests

`tests_inclusion_in11a.rs` : droits (professeur, comptabilité, famille refusés sur les trois routes), tableau du cycle (comptes par étape, échéances triées et nominatives, compteurs cohérents, trace de la liste), statistiques (cellules chiffrées d'au moins 5, aucun nom, aucun total), conformité (étapes, signatures, lectures, élève inconnu, lecture tracée) ; test unitaire du masquage.
