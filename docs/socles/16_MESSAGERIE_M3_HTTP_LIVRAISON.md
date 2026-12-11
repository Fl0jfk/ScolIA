# Socle 16 — lot M3 : routes HTTP des boîtes de service

Niveau : **implémenté, testé en local (PostgreSQL 16 neuve `ent_ci_test`, `ENT_ENV=test`), non validé par Florian, non prêt pilote.** Aucune migration, aucune table : la couche base de M3 (`ent-db/src/msg_m3.rs`) existait sans route ; ce lot l'expose.

Fichier : `crates/ent-api/src/messagerie_m3.rs` (aucune règle, tout est dans `ent-db`). Inventaire des routes : `tests/separation/routes_src.rs` (source et nom).

| Route | Action (§19.3) |
|---|---|
| `GET/POST /messagerie/boites` | mes boîtes ; créer une boîte (MSG-160) |
| `POST /messagerie/boites/{id}/parametres` | libellé, accueil, réponse automatique (`""` efface), délai, actif (MSG-169) |
| `PUT /messagerie/boites/{id}/horaires` | horaires |
| `GET/POST /messagerie/boites/{id}/membres`, `POST …/missions`, `POST …/astreinte`, `POST …/etiquettes` | membres, missions, astreinte, étiquettes (MSG-161, 170) |
| `GET /messagerie/eleves/{eleve_id}/boites`, `POST /messagerie/boites/{id}/fils` | familles et élèves : à qui écrire, ouvrir un fil (R-M26) |
| `GET …/file?statut=&limite=` | file de la boîte, tri par urgence (MSG-162) ; `limite` bornée à 200 |
| `POST …/fils/{fil_id}/{prendre,attente-famille,traiter,echeance,etiquette,transferer,repondre}`, `GET/POST …/notes` | traitement (MSG-163 à 168) |
| `GET /messagerie/fils/{fil_id}/expediteurs` | boîtes au nom desquelles répondre |
| `GET/POST /messagerie/messages-telephoniques` | message téléphonique de l'accueil (MSG-171) |

Test : `tests_messagerie_m3_http` (401, parent refusé, création et paramétrage de bout en bout, filtre invalide, cloisonnement indistinct d'un identifiant inexistant).

Non fait : écrans Leptos des boîtes (M14), routes de M2 (aperçu des destinataires) et de M4 (modèles, brouillons, programmation), messages entrants SMS / courriel (`deposer_message_entrant` : appel interne, sans route), routes mobiles (contrat `routes.txt`).
