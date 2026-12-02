# Socle 35 (inclusion) : lot IN4a « accompagnement humain : affectation, plages, notes », livraison

**Date :** 2026-12-02. **Branche :** `claude/inclusion-in4a`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` §9.6, §13.7, R-INC10, R-INC26.
**Migration :** **6422** (`MIGRATION_TAG` passe à 6422). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| INC-180 affecter un accompagnant | `POST /inclusion/accompagnements` : un **agent avec compte** (socle 6) accompagne un élève actif ; type (individuelle, mutualisée, collective), minutes hebdomadaires notifiées, début, accompagnement temporaire ; un même agent n'accompagne un même élève qu'une fois à la fois |
| INC-181 plages | `POST …/{id}/plages` : remplace les créneaux hebdomadaires (cours ou pause méridienne, loi 2024-475) ; les anciens sont retirés, jamais effacés ; **chevauchement avec un autre accompagnement du même agent signalé** (CINC-03, R-INC26) dans la réponse |
| INC-183 mes élèves accompagnés | `GET /inclusion/mes-accompagnes` : l'accompagnant voit ses élèves, ses plages et les **libellés** des mesures diffusées (IN3a) ; ni dispositif, ni piste, ni notes d'application, ni discipline (R-INC10) |
| INC-186 notes d'observation | `POST/GET …/{id}/notes` : « ce qui aide », 600 caractères, sans diagnostic (même garde que le besoin signalé), **scellée au repos**, ajout seul ; lue par le référent et par l'auteure |
| INC-189 synthèse | `GET /inclusion/accompagnement-synthese` (gestionnaires) : minutes notifiées et planifiées **par élève**, sans nom d'accompagnant ni évaluation |
| INC-190 fin | `POST …/{id}/fin` : date du jour et motif codé ; l'accès de l'accompagnant se ferme à l'appel (le jour même au plus tard) |
| Liste du référent | `GET /inclusion/accompagnements?eleve=&clos=` |

Droits : le référent (ou la direction) gère ; l'accompagnant n'a aucun droit propre, il agit sur **ses** accompagnements en cours (agent lié à son compte). Tout est tracé dans le journal du socle (objet `accompagnement`, sans contenu) ; événements à enveloppe neutre : `inclusion.accompagnement_affecte`, `plages_definies`, `accompagnement_fin`, `note_accompagnement`.

## Décisions prises par défaut (D-069)

1. Un chevauchement de plages est **signalé, non bloquant** : le référent arbitre (une AESH mutualisée peut légitimement suivre deux élèves de la même classe à la même heure). Le modèle n'a pas encore de classe sur la plage.
2. Les plages sont des **créneaux hebdomadaires libres** (jour, heures) ; le lien aux séances de l'emploi du temps (socle 10) et le planning dérivé du jour restent à faire.
3. Les heures **notifiées** sont en minutes par semaine ; les heures réalisées viendront avec l'absence de l'accompagnant (socle 15).
4. Un accompagnement ne se modifie pas : pour changer le type ou les minutes, on le termine et on en ouvre un autre (la ligne et l'historique restent).
5. L'accompagnant n'a pas de rôle dédié : tout membre du personnel lié à un agent avec compte et ayant un accompagnement en cours.

6. Contre-revue, corrigé : un accompagnement qui **commence dans le futur** n'ouvre aucun accès (lecture, note) ; les heures d'une plage sont **à la minute** (la vue et la synthèse comptent pareil) ; une note concurrente d'une fin est sérialisée (verrou partagé) ; le texte scellé tient dans la contrainte SQL (8000) ; le journal de lecture de l'accompagnant compte une ligne par élève et par heure.
7. Documentés, non corrigés : les mesures servies ne sont pas restreintes aux plages ni aux dates de chaque mesure (même règle que IN3b : mesures diffusées en vigueur) ; le drapeau `temporaire` est stocké sans effet automatique ; un agent **fusionné** après l'affectation ferme l'accès de l'accompagnant (fail-closed, sans alerte du référent) ; la lecture des notes par le référent est tracée mais sans seuil de lecture massive ; mettre fin à un accompagnement futur écrit une date de fin égale au début.

## Reste à faire

- Planning du jour de l'accompagnant et prévenance des changements (INC-183, 184 : socles 10 et 8) ; cahier de textes des cours accompagnés (INC-185 : socle 20) ; absence de l'accompagnant (INC-187 : socle 15) ; remplacement ponctuel (INC-188) ; import des affectations (INC-182) ; réunions (INC-191 : IN5).
- Lien à la notification MDPH (IN9/CDAPH) et reprise des anciennes affectations `ent_aesh_affectation` (MIG-5, par le référent, jamais automatique).
- Une note n'est pas lue par l'enseignant référent invité (cercle IN1) ; l'accompagnant ne relit pas ses notes après la fin.
- Fusion d'élèves : l'accompagnement reste sur l'élève absorbé (registre de fusion, revue du référent).

## Tests

`tests_inclusion_in4a.rs` : droits (professeur, famille, collègue sans accompagnement), validation (type, minutes, agent sans compte, doublon, élève inconnu), plages (nature, jour, ordre, chevauchement interne refusé, chevauchement entre élèves signalé, remplacement sans effacement, garde SQL), lecture de l'accompagnante (ses élèves seulement, mesures diffusées, rien de plus), notes (diagnostic refusé, scellées, ajout seul, lecteurs), synthèse sans nom, fin et accès fermé, journal.
