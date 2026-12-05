# Socle 35 (inclusion) : lot IN5a « réunions d'équipe : convocation, relevé, compte rendu », livraison

**Date :** 2026-12-02. **Branche :** `claude/inclusion-in5a`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` §9.7, §13.8.
**Migration :** **6423** (`MIGRATION_TAG` passe à 6423). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| INC-200 planifier | `POST /inclusion/reunions` : nature (équipe éducative, ESS, suivi, bilan), jour (d'aujourd'hui à un an), heure, lieu, dossier lié |
| INC-201 convoquer | `POST …/{id}/convoques` : chaque convoqué l'est **pour soi** : famille (titulaire d'un élève mineur), élève, agent avec compte, intervenant extérieur sans compte (enseignant référent) ; retrait d'un convoqué tant que la réunion est planifiée ; événement `inclusion.convocation` |
| INC-204, 205 tenir | `POST …/{id}/tenue` : présences et **relevé de décisions codé** (mesure ajoutée ou retirée du catalogue, demande MDPH, orientation, autre), en une transaction ; impossible avant le jour de la réunion |
| INC-206 compte rendu | `POST/GET …/{id}/comptes-rendus` : texte scellé, 4000 caractères, **compléments ajoutés** (jamais modifié), avertissement doux si le texte semble nommer un trouble ; lu par le référent seulement |
| INC-207 diffuser | `POST …/{id}/diffusion` : une fois ; les convoqués lisent alors le relevé **codé**, jamais le compte rendu |
| INC-208 reporter, annuler | report (cinq au plus) ; annulation avec motif codé ; une réunion tenue ou annulée ne change plus |
| INC-209 historique | `GET /inclusion/reunions?eleve=` (référent) ; `GET /inclusion/mes-convocations` (chaque convoqué) |

Droits : le référent (ou la direction) gère ; les convoqués n'ont aucun droit propre. Tout est tracé dans le journal du socle (objet `reunion`, sans contenu) ; la famille et l'élève **relisent leur autorité à chaque lecture** (un titulaire qui l'a perdue ne voit plus rien).

## Décisions prises par défaut (D-069)

1. Le relevé **ne modifie pas** les mesures : « mesure ajoutée / retirée » est une décision de la réunion ; la mesure ne naît ou ne s'éteint que par une version signée (IN2b), pour que rien n'arrive en classe sans les signatures.
2. Les décisions sont des **codes** : aucun texte libre dans ce que la famille relit.
3. Le compte rendu est **lu par le référent seulement** ; l'avertissement « pas de diagnostic » est doux (rien n'est refusé), à la différence du besoin signalé.
4. L'heure d'une réunion est une heure locale libre ; le lien aux rendez-vous et à la visio (socles 19 et 33) reste à faire.

5. Contre-revue, corrigé : texte scellé multioctet (contrainte élargie) ; lecture des convocations tracée (une ligne par élève et par heure) ; décisions en double ou contradictoires refusées ; compléments plafonnés à 50 ; une réunion annulée reste visible du convoqué avec son statut (pas de déplacement inutile) ; gardes SQL sur l'état de la réunion pour les convoqués, le relevé et le compte rendu.
6. Documentés, non corrigés : convoquer un agent lui ouvre la convocation et le relevé diffusé sans passer par le cercle d'invitation (accès volontaire par convocation) ; un convoqué retiré ne reçoit aucune prévenance (socle 8) ; reporter sans heure efface l'heure ; une réunion du jour peut être déclarée tenue avant son heure ; la lecture des convocations ne recontrôle pas le statut de l'élève ; droits fins `inclusion.reunions.*` remplacés par la gestion du référent.

## Reste à faire

- Notification effective des convocations et du relevé (socle 8) et accusé de réception ; délai de convocation (S-2703) ; traduction.
- Bilans des professeurs avant l'ESS (INC-202, 203), enseignant référent invité en lecture (cercle IN1), lien aux rendez-vous du socle 19, visio (33).
- Reprise des anciennes réunions `ent_equipe_reunion` (MIG-6), qui restent lisibles par l'ancien chemin.
- Fusion d'élèves : la réunion reste sur l'élève absorbé (registre de fusion, revue du référent).

## Tests

`tests_inclusion_in5a.rs` : droits (professeur, famille), validation (nature, dates, élève, dossier), report et plafond, convoqués (titulaire, compte étranger, formes interdites, doublon, retrait), lecture de chaque convoqué, réunion à venir non tenue, annulation, tenue atomique, gardes SQL (réunion tenue, décisions, présence), compte rendu (scellé, compléments, avertissement), diffusion unique et relevé sans compte rendu, historique, perte d'autorité, journal.
