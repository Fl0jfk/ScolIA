# Socle 15, lot A12 : « Mes absences » dans les applis mobiles

Date : 2026-12-05. Branche `claude/mobile-absences-personnel`. Références : D-003 (une appli par plateforme, version quotidienne), D-017 (droits portés par les actions), socle 15 (`15_ABSENCES_PERSONNELS`, lots A0 à A11 versés sur ENT), socle 11 (`docs/MOBILE.md`, contrat MB2).

**Niveau atteint** : *implémenté* ; cœurs Kotlin et Swift *testés* (tests unitaires et décodage du contrat) ; écrans Compose et SwiftUI **non compilés dans le conteneur** (ni SDK Android, ni Swift), à vérifier par les jobs « Android » et « iOS » de la CI. Rien n'est validé sur appareil.

## Ce qui est livré

Un écran **« Mes absences »** pour tout le personnel (profil « personnel » de `Capacites`, sans droit particulier : le serveur n'exige que d'être un agent, `exiger_personnel_abs`) :

| Geste de l'agent | Route (liste blanche MB2) | Règles lues du serveur |
|---|---|---|
| Voir les motifs proposés | `GET /personnels/absences/natures` | liste courte propre à son engagement ; le texte libre n'est proposé que si la nature le permet (jamais pour une nature sensible, R-AP1) |
| Déclarer sa propre absence | `POST /personnels/absences` | sans `agent_id` : soi-même ; dates inclusives en jour de l'établissement ; sans heures : journée entière ; « je préciserai plus tard » = aucune nature ; « je prolongerai » = fin provisoire ; les chevauchements sont signalés, jamais bloquants (ABP-108) |
| Suivre ses absences | `GET /personnels/absences/moi` | états en clair (déclarée, validée, refusée, annulée…) ; décision de l'employeur signalée |
| Prolonger / reprendre plus tôt | `POST …/{id}/prolonger`, `…/{id}/ecourter` | nouvelle dernière journée ; le serveur refuse une fin qui n'est pas plus tardive (resp. plus précoce) |
| Annuler | `POST …/{id}/annuler` | seulement **avant le début** (ABP-113) ; rien n'est supprimé |
| Confirmer une absence signalée par un collègue | `POST …/{id}/confirmer` | état « signalée » seulement ; idempotent |

Confirmation humaine avant l'envoi d'une déclaration (la direction est informée). Clés d'idempotence gardées par intention après un échec incertain (réseau, 5xx, 429) : un nouvel essai identique rejoue au lieu d'enregistrer deux fois ; le message de coupure ne dit jamais « rien n'est parti ».

## Choix et limites (à relire)

- **Fin exclusive côté serveur** : une journée entière finit à minuit le lendemain. L'affichage montre le dernier jour réellement absent, en heure de Paris (fuseau supposé de l'établissement, §15 du socle 15 : *à confirmer si un établissement hors métropole est servi*).
- **Saisie des dates au clavier** (`JJ/MM/AAAA`, `HH:MM`) : pas de sélecteur de date natif, pour garder la logique testable hors Android et iOS. Un sélecteur natif peut venir ensuite.
- **L'aide d'affichage** (annulable, modifiable) reprend les tables d'états du serveur ; le serveur reste juge (403 / 409 lus proprement).
- **Hors périmètre mobile (web)** : valider, refuser, requalifier, instruire, pièces justificatives, remplacement et suppléance, compteurs, tableau de bord, règles de circuit. Les écrans « à valider » de la direction restent sur le web (D-003) ; ils pourront venir ensuite (`GET /personnels/absences/a-valider`).
- **Pas de signalement d'un collègue** (`POST /personnels/absences/signalements`) : geste de la direction ou de l'accueil, laissé au web.

## Contrat MB2

- `routes.txt` : 7 routes ajoutées. Le banc serveur (`tests_contrat_mobile.rs`) les joue avec le professeur du labo (déclarer un jour lointain, prolonger, écourter, relire, confirmer, annuler) ; la parité web / appli les classe « propre à la session » (`parite_mobile.rs`, EXCLUES) avec la raison.
- Fixtures `contrat/mobile/personnels_absences_*.json` produites par le banc ; les cœurs Kotlin (`ContratMb2Test`, `ContratClesTest`) et Swift (`ContratMb2Tests`, `ContratClesTests`) les décodent.

## Tests

- Kotlin `AbsencesPersonnelTest` (8) et Swift `AbsencesPersonnelTests` (miroir) : module réservé au personnel, lecture des dates et heures, mêmes refus que le serveur avant l'envoi, corps minimal, période en jour de l'établissement (heure d'hiver et d'été, fin exclusive), gestes selon l'état et l'heure, routes appelées, clé d'idempotence.
- Compose `EcransComposeTest` : déclarer une absence après confirmation (rien ne part avant), retrouver le suivi.
