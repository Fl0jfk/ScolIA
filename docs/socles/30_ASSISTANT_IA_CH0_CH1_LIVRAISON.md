# Socle 30 — livraison des lots CH0 et CH1 (fil 27)

**Date :** 2026-12-05. **Branche :** `claude/project-thread-9q048d` (partie d'`ENT`). **Conception :** `30_ASSISTANT_IA.md` (reprise de la branche `ent-socle-30-31-conception`, jamais versée dans ENT jusque-là) et `IA_COEUR.md`.

## CH0 — correctifs du copilote (sans migration)

| Défaut | Correctif | Où |
|---|---|---|
| DI-01 deux moteurs de droits | effectif, absences, impayés, sans compte : moteur D-017 (`eleves_autorises`, `a_action_etablissement`) | `ent-db/src/service.rs` (`copilote_calculer`) |
| DI-02 effectif d'une classe ouvert à tout le personnel | l'effectif d'une classe n'est donné que si tous ses élèves sont dans la portée ; sinon réponse identique à « classe inconnue » | idem |
| DI-03 aucun journal | `ent_journal_modif`, domaine `copilote` : intention, volume, refus ; jamais la question ni la réponse | `ent-db/src/copilote_garde.rs` |
| DI-04 pas de limite de débit, refus en 200 | 30 questions par minute et par personne (429, `ENT_RATE_COPILOTE_USER`) ; refus de droit en 403, corps inchangé | `ent-api/src/routes.rs` |
| DI-05 listes non plafonnées | 50 élèves au plus, « et N autres » et lien `/web/absences` | `service.rs` |
| DI-06 impayés | compteur et montant, aucun nom | `service.rs` |
| DI-07 classe par texte libre | classe de l'année en cours résolue par code exact ; ambiguïté = liste de choix | `copilote_garde.rs` |

Le jour du copilote est le jour de l'établissement (`aujourdhui_etablissement`), plus l'UTC.

## CH1 — contrat, registre et réglages

- **Droits** (`ent-auth`) : dix actions `ia.*` au catalogue (`ia.utiliser`, `ia.familles.utiliser`, `ia.eleves.utiliser`, `ia.parametrer`, `ia.journal.lire`, `ia.documentation.valider`, `ia.incident.ouvrir`, `ia.incident.valider`, `ia.exclusion.poser`, `ia.donnees_sensibles`). Modèles par défaut : tout le personnel `ia.utiliser` ; l'administrateur règle et ouvre les incidents ; la direction lit le journal, valide les incidents et la documentation ; secrétariat et direction posent « hors IA ». **Aucun droit par défaut** pour les familles, les élèves et la santé (`ia.donnees_sensibles`, R-CH6).
- **Crate `ent-ia`** (sans réseau ni base, vérifié par un test) : `Capacite`, `Genre`, `Sensibilite` C0–C4, `NiveauConfirmation`, `ClasseTraitement`, `Profil`, `Tache` ; registre statique (les cinq lectures du copilote) ; catalogue de tâches (`question.frequente`, `appreciation.rediger` fermée par ScolIA) ; politique `decider` (assistant actif, tâche existante et ouverte pour le profil, droit d'usage, **tous** les droits de **chaque** capacité) ; contrôles de garde (capacité sans droit, commande sans simulation, vue C4, identifiants en double).
- **Migration 2600** : `ent_ia_reglage` (inactif par défaut ; CHECK : pas d'activation sans AIPD attestée), `ent_ia_fournisseur_autorise`, `ent_ia_tache_ouverte`, `ent_ia_ouverture`, `ent_ia_langue`, RLS.
- **Service** (`ent-db/src/ia_reglages.rs`) et **routes** (`ent-api/src/ia.rs`) : `GET /ia/reglage`, `PUT /ia/reglage/limites`, `PUT /ia/reglage/aipd`, `POST /ia/reglage/activer`, `POST /ia/reglage/coupe-circuit` (instantané, idempotent, `ia.parametrer` ou `ia.journal.lire`, rien n'est effacé), `PUT /ia/taches/{code}/{profil}` (une tâche fermée par ScolIA ou non permise au profil ne s'ouvre pas). Chaque modification est tracée au journal métier (domaine `assistant`).

## Vérifié, non vérifié

- Vérifié ici : `cargo test -p ent-auth` (65), `cargo test -p ent-ia` (11), tests unitaires de `ent-db` (copilote), migration 2600 appliquée et rejouée sur un Postgres local, CHECK d'AIPD refusant une ligne active sans attestation, RLS posée sur les cinq tables.
- **Non exécuté ici** (la compilation des tests d'`ent-db` avec la fonctionnalité `labo` dépasse la mémoire de l'environnement) : scénarios Postgres `copilote_ch0_portee_classe_et_journal`, `tests_ia_ch1`, test d'API `api_copilote_ask_et_roles` (403), compte RLS (+5), inventaire de séparation (+1 source). À valider par la CI.

## Écarts et points ouverts

- `ia.donnees_sensibles` existe au catalogue mais n'est « non attribuable » à un rôle libre que par convention (aucun modèle ne la donne) ; un garde d'attribution est à ajouter avec le journal (CH2) si le pilote le veut.
- Le coupe-circuit est ouvert à `ia.journal.lire` (administrateur, direction) en plus de `ia.parametrer`, pour suivre AST-221 (« ADM, direction »).
- Le copilote n'est pas encore soumis au réglage « assistant actif » : le rebranchement sur le registre est le lot CH4.

## CH2 — journal de l'assistant (migration 2601)

- Tables `ent_ia_journal` (+ `_capacite`, `_donnee`, `_alerte`) en **ajout seul** (déclencheur, y compris pour le propriétaire) et **sans contenu** ; CHECK : sensibilités C3 et C4 refusées, décision et profil en listes fermées, `fournisseur` seulement avec modèle. `ent_ia_consommation` (jour × personne × tâche, mise à jour atomique dans la transaction du journal, reconstructible). La plage prévoyait 2604 pour la consommation : elle est créée ici, 2604 est libérée.
- `PgEnt::ia_journaliser` (écrit entrée, filles et compteur) ; `GET /ia/journal` (`ia.journal.lire`, filtres personne, tâche, période, refus et alertes, 200 lignes). Tests `tests_ia_ch2` (non exécutés ici, voir plus haut).
- Reste de CH2 : purge du détail nominatif à un an (AST-281) et marque `origine` du journal métier, qui dépendent des brouillons (CH3) et de la tâche planifiée du socle 31.

## CH3 : brouillons d'action (livré, 2602)

- Migration `2602_brouillons_action.sql` : brouillon, paramètres typés (D-036), éléments décochables, événements d'état (ajout seul).
- `ent-ia::brouillon` : valeurs typées, empreinte SHA-256 de l'aperçu ; `ent-db::brouillons` : préparer (idempotent), lire, retenir un élément, abandonner, confirmer.
- Confirmation : geste humain sur l'empreinte vue, une seule exécution, expiration paresseuse, re-vérification du droit, N3 exige une ré-authentification récente.
- Routes : `GET /ia/brouillons/{id}`, `PUT …/elements/{rang}`, `POST …/abandonner`, `POST …/confirmer`. La confirmation N3 reste impossible côté route tant que le témoin de ré-authentification n'est pas branché (sûr par défaut).
- Aucune commande métier branchée en CH3 (seule `essai.noop` en test) : les socles propriétaires brancheront leurs exécuteurs.
- Non vérifié localement : exécution des tests labo (compilés seulement) ; à confirmer par la CI.

## CH4 (1re tranche) : fournisseur nul et simulé, validation des sorties

- `ent-ia::fournisseur` : trait `Fournisseur`, `Nul` (défaut, AST-262) et `Simule` (scripté pour CI). Aucun réseau.
- `ent-ia::sortie` : pseudonymes `[Pn]` par requête, rejet d'un nombre absent des sources ou d'un jeton inconnu, suppression des liens externes.
- Reste en CH4 : orchestrateur d'intentions, résolution des noms dans la portée, table « hors IA » (2605), copilote en façade.

## Mise à jour du 2026-12-07
ENT fusionné dans la branche (conflits résolus : `TOUTES` 347, sources de routes 135, compteur RLS +14, migrations 2600 à 2602 en fin de tableau). PR passée « prête » : CI complète.

## CH4 (suite) : marque « hors IA » (2026-12-08, migration 2605)

- Table `ent_ia_exclusion` : une marque active par élève (index unique partiel), levée = horodatage (l'historique reste), origine de la demande en liste fermée (`responsable`, `eleve_majeur`, `etablissement`), aucun texte libre, FK composite vers l'élève, RLS.
- `ent-db::ia_exclusion` : `ia_exclusion_poser`, `ia_exclusion_lever` (idempotents, `ia.exclusion.poser`, tracés au journal métier domaine `assistant`), `ia_exclusions_actives`, et `ia_eleves_exclus` : garde interne que la construction du contexte appellera (R-CH31, tous profils).
- Routes : `GET /ia/exclusions`, `POST /ia/exclusions`, `DELETE /ia/exclusions/{eleve_id}` (204, idempotent).
- Test labo `tests_ia_ch4b` (non exécuté ici : compilation `labo` d'ent-db hors mémoire ; à confirmer par la CI). Compilation hors tests vérifiée.
- Reste en CH4 : orchestrateur d'intentions, résolution des noms dans la portée, copilote en façade ; effacement anticipé des conversations (CH5), demande par la famille (CH12).
