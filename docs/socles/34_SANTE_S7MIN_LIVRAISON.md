# Socle 34 santé, lot S7-min « Sorties et voyages : volet santé » : livraison

**Conception de référence :** `34_SANTE.md` §10.7, §14.8 ; SAN-220 à SAN-225 ; R-S40, R-S42 ; CS-21, CS-38. Échéance de la conception : avant le 16 avril 2027.
**Migration :** `6416_sante_s7min_sorties` (réserve 6410–6489 du socle 34, au-dessus de 6415), en fin de tableau (règle 38) ; `MIGRATION_TAG` passe à 6416.

## Ce que fait le lot

| Besoin | Ce que fait ScolIA |
|---|---|
| Récapitulatif santé de la sortie (SAN-220, SAN-221) | Pour le porteur, les encadrants et le cercle de soins : **trousses à emporter** (nom, lieu, péremption, état), **consignes de l'audience « sorties »** des participants (libellés d'instruction du catalogue), **alertes** de PAI qui conditionnent la sortie : « nuitée non prévue » (PAI sans nuitée, voyage), « conditions à vérifier » (accompagnement requis), « PAI à préciser » (reprise). Les alertes ne portent **jamais** le diagnostic. Tracé. |
| Trousse emportée (SAN-222) | L'encadrant coche la trousse d'un participant (sortie prête ou en cours) ; l'état de la trousse passe à « sortie » (journal de la trousse) ; une fois ; une trousse périmée à la fin de la sortie est **signalée, jamais bloquée** (CS-21). |
| Fiches d'urgence hors ligne (SAN-223) | La fiche **minimale** de chaque participant (joignables autorisés, consignes « sorties », trousses, numéros d'urgence) remise à l'encadrant, avec l'**heure d'effacement attendue** sur l'appareil (fin de la sortie + 24 h, SEJ-08) ; une note pour une destination à l'étranger (CS-38) ; remise tracée. Refusée une fois le volet clos. |
| Retour et clôture (SAN-225) | Chaque trousse est **rendue** (présente ou manquante) par l'encadrant ou le cercle, une fois ; le volet santé se **clôt** quand toutes sont rendues ; les fiches ne sont plus remises. |
| Bénévole et prestataire (R-S40, R-S42) | Seuls le porteur et les encadrants de rôle « responsable » ou « encadrant » ouvrent le volet : un intervenant ou un encadrant « non compte » n'a rien. Aucun service de voyages ne lit une table de santé (test de source). |

## Défense en base

- `ent_san_sortie_trousse` : une trousse par sortie ; seul le retour s'écrit, une fois ; aucune suppression.
- `ent_san_sortie_fiche` et `ent_san_sortie_volet` : ajout seul ; un volet par sortie.
- RLS posée, clés composites, aucune cascade.

## Routes

`GET /sante/sorties/{id}/recapitulatif`, `POST /sante/sorties/{id}/trousses/{trousse}/emportee`, `POST /sante/sorties/{id}/trousses/{trousse}/retour`, `POST /sante/sorties/{id}/fiches-hors-ligne`, `POST /sante/sorties/{id}/cloture`. `no-store`, fermées en N-0, aucun contrôle de rôle dans `ent-api`.

## Défauts prudents (D-069)

- **Qui encadre** : relation à la sortie (porteur, encadrant, responsable), sans nouvelle action de droits.
- **Bénévole limité à son groupe** (R-S40) : le socle 42 n'a pas de notion de groupe d'encadrants ; le lot exclut les intervenants et les encadrants sans compte ; la limitation par groupe viendra avec ce concept.
- **Fiche chiffrée sur l'appareil, effacement automatique** : côté application mobile ; le serveur fournit l'heure d'effacement et refuse toute nouvelle remise après la clôture.
- **Premiers secours pendant la sortie** (SAN-224) : le mouvement de premiers secours de S2a existe déjà ; la saisie hors ligne et la synchronisation viennent avec l'application.
- **Alertes à l'infirmière** (SAN-221) : lues dans le récapitulatif ; pas d'avis dédié ni d'événement `sante.sortie_conditionnee`.
- **Numéros d'urgence du pays** : ceux de la France et de l'Europe, avec une note à compléter pour l'étranger.
- **Participants** : états « inscrit », « prêt » et « parti » ; un participant ajouté après le cochage apparaît au récapitulatif suivant.

## Contre-revue indépendante (2026-12-01)

Revue par un agent indépendant : 14 constats, tous traités.

| Sujet | Correctif |
|---|---|
| Écritures concurrentes sur la sortie | Sortie verrouillée (`FOR UPDATE`) pour toute écriture |
| Personnes fusionnées comptées comme encadrants | Filtre `fusionnee_dans IS NULL` |
| Trousse emportée jamais rendue si la sortie est annulée | Retour possible quel que soit l'état de la sortie, trousse verrouillée, conflit si l'infirmerie a changé son état |
| Clôture trop permissive | Seulement depuis `rentree` ou `close` |
| Double emport | Conflit explicite |
| Récapitulatif incomplet | Trousses emportées non rendues toujours listées ; consignes évaluées à la date de début de la sortie ; alerte PAI calculée sur les dossiers réels |
| Traçabilité | Une trace d'accès par participant |
| Tests | Participant rentré, étape « rentrée », étape « annulée » ajoutés |

## Tests

Règles pures (alertes sans mot médical, aucune lecture de santé par les services de voyages). Labo : qui voit le volet (intervenant, direction, autre professeur, parent refusés) et le récapitulatif ; trousses emportées, rendues, fiches hors ligne, clôture, défense en base.
