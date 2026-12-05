# Socle 50, lot E50-7 : écrans web (première tranche : « Écoles »)

**Date :** 2026-12-05. **Branche :** `claude/project-thread-283523`. **Conception :** `docs/socles/50_PREMIER_DEGRE.md` §3 (E50-7). Aucune migration. Dépend d'E50-0.

## Ce qui change
| Élément | Livré |
|---|---|
| `ent-types::ecole` | Contrat partagé de `GET /ecoles` : `EcoleProfilDto`, `JoursEcoleDto` (mêmes champs que la réponse d'`ent-api`). |
| `ent-web-api::ecole` | Client `ApiClient::ecoles()`. |
| `ent-web-app::modules::ecole` | Écran **Écoles** (`/web/ecoles`) : type, UAI, jours de classe, seuil de signalement (mois civil ou glissant), direction désignée ou à désigner ; états chargement, erreur avec relance, vide. Présentation pure testée (`modele.rs`). Entrée de menu « Écoles » pour qui gère le référentiel, à côté de « Référentiel ». |

Le serveur reste seul juge des droits : l'écran n'ajoute aucune règle.

## Deuxième tranche : écran « Appel » (branche empilée `claude/socle50-ecrans`)
Écran `/web/ecoles/appel/:classe` : choix de la demi-journée (matin avant 12 h 30, sinon après-midi), une ligne par élève attendu (présent, absent, en retard avec heure d'arrivée), enregistrement, enregistrement et clôture ; reprise de ce qui est déjà saisi, appel clôturé verrouillé, refus du serveur affiché tel quel. Contrat partagé : `AppelEcoleDto`, `LigneAppelSaisieDto`… dans `ent-types::ecole` ; client : `ecole_appel_ouvrir`, `ecole_appel_saisir`, `ecole_appel_cloturer`. Présentation et validation pures testées (`appel_helpers`). Pas encore d'entrée de menu : l'écran s'ouvre depuis la classe (lien à ajouter avec « Mes classes »).

## Reste du lot E50-7
Écrans du cahier journal, du livret par période, de l'équipe de classe, de l'export ONDE et de la liste communale ; édition du profil d'école. Chaque écran se branche sur les routes `/ecoles/*` déjà livrées.

## Vérification
`cargo test -p ent-web-app --lib` : 739 réussis (dont la présentation des écoles et les listes de navigation inchangées) ; `cargo clippy -p ent-web-app -p ent-web-api --lib --tests -D warnings` : propre ; `cargo fmt --check` des crates bloquantes (web et `ent-types`) : propre. Le build wasm et les tests contre le backend relèvent de la CI.
