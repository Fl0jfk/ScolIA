# Socle 35 (inclusion) : lot IN3b « lecture, application et non-application des mesures », livraison

**Date :** 2026-12-01. **Branche :** `claude/inclusion-in3b`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` §9.5, R-INC23.
**Migration :** **6421** (`MIGRATION_TAG` passe à 6421). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| INC-164 accusé de lecture | `POST /inclusion/mesures/lecture` : le personnel qui lit les aménagements de l'élève (professeur de l'élève, vie scolaire…) accuse lecture et reçoit les mesures en vigueur (libellés, sans piste ni dispositif) ; idempotent, ajout seul |
| INC-167 mesures non lues | `GET /inclusion/mesures/non-lues` (gestionnaires) : versions en vigueur sans aucune lecture, `a_relancer` après 7 jours |
| INC-165 application | `POST /inclusion/mesures/application` : « appliquée » ou « impossible » avec motif codé (matériel, temps, absence d'accompagnant, autre), facultatif, une note par mesure, élève, professeur et jour ; mesures diffusées seulement |
| R-INC23 agrégat | `GET …/application/synthese` (gestionnaires) : appliquées / impossibles par élève et mesure sur 30 jours ; **aucun nom de professeur, aucun classement** |
| INC-168 non-application | `POST /inclusion/mesures/signalements` : titulaire d'un élève mineur ou élève, sur une mesure diffusée, sans nommer de professeur ; une demande ouverte par mesure (index unique) ; 10 en attente au plus par personne |
| INC-169 réponse | `GET …/signalements` (gestionnaires), `POST …/signalements/{id}/reponse` : corrigée, expliquée ou sans suite, une fois ; la famille relit sa réponse codée (`GET …/mes-signalements`) |

## Décisions prises par défaut (D-069)

1. Pas de signalement par un élève majeur sans compte, ni par l'AESH : à ajouter avec IN4.
2. La réponse à la famille est un **code** (pas de texte libre) : aucune fuite de nom ou de diagnostic ; un message libre viendra avec les notifications (socle 8).
3. Le « délai de 7 jours » est constant (`RELANCE_JOURS`), non paramétrable ; la relance elle-même n'est pas envoyée (notifications : IN2c).
4. La note « levée sans motif pour un travail donné » (INC-166, R-C36) et la pastille (INC-170) restent à faire avec le cahier de textes et l'appel.

5. Contre-revue, corrigé : aucune ligne de journal ni événement nominatif pour une note d'application (R-INC23) ; l'accusé de lecture est tracé sans le seuil de lecture massive des dossiers ; la famille ne relit plus ses signalements une fois l'autorité perdue ou l'élève majeur ; un signalement classé « sans suite » ne se redépose pas avant 7 jours ; message clair quand l'autre responsable ou l'élève a déjà signalé.
6. Documentés, non corrigés : agrégat par élève et mesure sans seuil de contributeurs (un seul professeur qui note rend l'agrégat identifiable : à arbitrer en IN11), `LIMIT 500` silencieux, une note d'application ne se corrige pas, tout le personnel qui lit les aménagements peut la noter (pas de distinction de rôle), sondage possible des codes de mesure par la famille d'un élève (404/201), plafond de 10 signalements non verrouillé en concurrence.

## Tests

`tests_inclusion_in3b.rs` : lecture avant et après mise en vigueur, droits (famille, comptabilité, professeur, autre famille), idempotence, tableau des non lues, notes (statut, motif, mesure hors diffusion, doublon du jour), agrégat sans identifiant de professeur, signalement (une demande ouverte, autre famille refusée, réponse codée une fois, nouvelle demande permise), déclencheurs d'ajout seul. Registre, RLS (+3), fusion mis à jour.
