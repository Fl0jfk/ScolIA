# Socle 13, lot D1 : brique discipline et incidents (livraison)

**Date :** 2026-11-29. **Branche :** `claude/project-thread-pf06l8`, partie de la branche du lot D0 (`claude/project-thread-rbthxa`, tête `e2456d880` puis `600231a9a` fusionnée, PR 189). **Statut :** implémenté et testé en local (labo PostgreSQL 16), à relire par Florian ; **pas prêt pilote** (aucun écran Leptos, avis in-app du socle 8 non branché).
**Conception de référence :** `docs/socles/13_DISCIPLINE.md` (branche `ent-socle-13-conception`, §27 et ligne D1 du tableau des lots).
**Migrations :** **2262** et **2263** (plage 2260–2279 de la conception, vérifiées libres sur toutes les branches distantes le 2026-11-29), ajoutées en fin de `MIGRATIONS` (règle 38) ; `MIGRATION_TAG` inchangé.

## Architecture (faits)

- **Crate pure `ent-discipline`** (D-026) : vocabulaire fermé (`vocab.rs` : rôles, lieux, précision, gravité, états, natures de suite, 16 codes de faits ScolIA avec leurs drapeaux légaux, natures de pièce, origine), règles sans base (`regles.rs` : bornes des textes, date du fait au plus 400 jours avant et 10 minutes après, transitions d'état, suite admise selon le rôle, clôture), contrôle de contenu (`contenu.rs` : nom d'un autre élève, santé, insulte), événements déclarés **dans la brique** (`evenements.rs`) et projections (`projections.rs` : retour au déclarant, fait vu par la famille). 19 tests unitaires.
- Le kit de briques (`ent-kit`) n'existe que sur `ent-architecture-briques`, pas sur `ENT` : le dépôt reste dans `ent-db` (`discipline_d1.rs`) et les routes dans `ent-api` (`discipline.rs`), comme les autres socles. Le jour où le kit arrive, seul le câblage change.
- `AggregateKind::Discipline` (ent-events), `event_store` « discipline ».
- Actions D-017 ajoutées en fin de catalogue (`Action::TOUTES` **288 → 293**) : `discipline.parametrer`, `discipline.observer`, `discipline.incidents.traiter`, `discipline.incidents.lire`, `discipline.procedures.lire`. Modèles : direction, administrateur et CPE ont les cinq (établissement) ; le professeur a `observer` et `incidents.lire` sur ses classes.

## Ce qui est livré

| Besoin | Livré |
|---|---|
| Profil et catégories | `ent_dis_profil` (cadre, délais, réglages ; préréglage public R-DS32), `ent_dis_categorie_fait` (libellés de l'établissement sur les 16 codes ScolIA, amorcées au premier accès ; drapeaux légaux **déduits** du code, jamais stockés), compteur sans trou `INC-AAAA-NNNN` par année scolaire. |
| Journal | `ent_dis_journal` : qui, quoi, quand, origine (écran, mobile, système ; IA réservée au lot D12), **ajout seul** (ni mise à jour, ni suppression, ni `TRUNCATE`). Les punitions, procédures et annulations de sanction des anciennes routes y écrivent aussi (DV-20). |
| Observations | Une par élève, courte, sans valeur de punition ; portée « mes classes » du professeur ; visibilité famille au choix ; **retrait** (jamais suppression) ; retirée = hors chronologie. |
| Incident à plusieurs personnes | Élèves, personnels, personne extérieure ; rôles auteur présumé, victime, témoin, signalant, impliqué ; un rôle se **clôt** (requalification gardée en historique) ; témoin anonyme pour les familles avec motif ; un élève hors des cours du déclarant fait de l'incident un **fait constaté** sans ouvrir de lecture (R-DS20). |
| Texte interne / texte famille | Texte interne contrôlé (alertes signalées, jamais bloquantes) ; **texte famille distinct**, versionné en ajout seul, par élève ou commun, **refusé** s'il nomme un autre élève de l'incident ou contient une mention de santé ou une insulte (remplace le champ vidé par D0). |
| File de traitement | Incidents ouverts, gravité immédiate d'abord ; élèves sans suite, rapports attendus, engagement obligatoire ; prise en charge par incident ou par élève. |
| Suites par élève | Une suite par élève dont le rôle l'attend (R-DS1), admise selon le rôle (pas de « protection » pour l'auteur, procédure réservée à la direction, « aucune » avec motif) ; **clôture refusée** tant qu'il manque une suite ; classement sans suite avec motif ; fusion d'un doublon (personnes reportées, source figée, fait montré une fois). |
| Rapports et pièces | Rapport circonstancié demandé à un **personnel** (échéance de 0 à 30 jours), rendu par lui seul ; pièces jointes par référence à un document du socle 7, capture gelée au dépôt. |
| Retour au déclarant | État et suite **en un mot** (« punition », « entretien ou observation »…), sans nom ni nombre d'élèves, jamais le détail d'une procédure (R-DS21). |
| Vue famille | Parent lié avec `peut_voir_vs` : **son** enfant seulement, place en mots simples, texte famille, suite en mots simples, « En cours » / « Traité » ; témoin et signalant jamais montrés ; l'élève (rôle `eleve`) n'a pas de section vie scolaire. |
| Chronologie neutre (DV-21) | Titres déclarés par la brique, les mêmes pour tous les rôles (« Fait de vie scolaire », « Observation », « Punition », « Décision disciplinaire »…) ; aucun événement pour le témoin ; famille : seulement les événements marqués `famille` ; observation retirée, élève retiré d'un incident, incident fusionné et procédure dont la sanction est effacée : hors chronologie. |

## Défauts hérités traités

| Défaut | Correctif |
|---|---|
| DV-13 | La CPE lit les procédures (`discipline.procedures.lire`) ; la famille lit les procédures dont elle a été **informée** (`informe_le`) : instance, état, dates, jamais les faits ni le texte de la décision (`GET /eleves/{id}/discipline/procedures`). L'engagement n'entre pas dans la chronologie de la famille. |
| DV-15 | Déclaration d'incident (ancienne route), annulation de sanction et décision de commission : écriture et événement dans **une** transaction (la décision de commission faisait deux écritures non atomiques puis un événement hors transaction). |
| DV-16 | `ON CONFLICT (id) DO UPDATE` retiré des insertions d'incident et de sanction : plus d'écrasement silencieux. |
| DV-17, DV-18 | Nouvelles tables : clés étrangères composites (`etablissement_id`, `id`), `CHECK` de longueur sur tous les textes, dates contrôlées. |
| DV-20 | Punitions et procédures S2-4 publiées sous `AggregateKind::Discipline` (au lieu de `Sanction`) et journalisées. |
| DV-23 | Référentiels VS protégés par `discipline.parametrer`, alertes CPE (création, clôture) par `discipline.alertes.lire` sur l'élève, au lieu du rôle ; contrôle de rôle retiré de la route. |

## Base

- **2262** : `ent_dis_profil`, `ent_dis_categorie_fait`, `ent_dis_compteur`, `ent_dis_journal`, `ent_dis_observation` ; fonction `ent_dis_ajout_seul`.
- **2263** : `ent_dis_incident` (jamais supprimé, figé une fois terminé, faits et déclarant non modifiables), `ent_dis_incident_categorie`, `ent_dis_implique` (une seule identité, rôle actif unique), `ent_dis_suite` (ajout seul), `ent_dis_incident_piece`, `ent_dis_rapport_demande`, `ent_dis_texte_famille` (ajout seul).
- RLS sur les 12 tables (`tests_rls` +12), registre des données +12 (export RGPD en attente du DPO), fusion d'élèves : `ent_dis_implique` et `ent_dis_observation` dans `TABLES_ELEVE` (les gardes laissent passer le seul changement d'élève).

## Routes (24)

`GET|PUT /discipline/profil`, `GET|POST /discipline/categories`, `POST /discipline/observations`, `POST /discipline/observations/{id}/retirer`, `GET /eleves/{id}/discipline/observations`, `POST /discipline/incidents`, `GET /discipline/file`, `GET /discipline/mes-declarations`, `GET /discipline/incidents/{id}`, `POST …/prise-en-charge`, `POST …/personnes`, `POST /discipline/impliques/{id}/clore`, `POST /discipline/impliques/{id}/suites`, `POST …/texte-famille`, `POST …/rapports`, `GET /discipline/rapports/a-rendre`, `POST /discipline/rapports/{id}/rendre`, `POST …/pieces`, `POST …/clore`, `POST …/classer`, `POST …/fusionner`, `GET /eleves/{id}/discipline/incidents`, `GET /eleves/{id}/discipline/faits`, `GET /eleves/{id}/discipline/procedures`. Aucun contrôle de rôle dans les routes ; codes inconnus : 422.

## Tests

`crates/ent-db/src/tests_discipline_d1.rs` (labo, établissement supplémentaire) : T1 incident à trois élèves de la déclaration à la clôture (événements dans la transaction, témoin sans événement, file refusée à la comptabilité, à l'infirmerie et au parent, texte famille nommant la victime refusé, clôture refusée sans suites, suites non admises refusées, vue famille sans texte interne ni nom, famille sans `peut_voir_vs` refusée, témoin absent de la vue de sa famille et de sa chronologie, retour au déclarant, journal et incident clos inaltérables) ; T2 fusion (un seul fait pour la famille et en chronologie) ; T3 observations (portée du professeur, comptabilité refusée, retrait) ; T4 procédures (CPE, famille informée, chronologie) et référentiels par action ; T5 RLS stricte. **5/5 verts.**

Suites voisines relancées, vertes : `tests_discipline` (D0 + D1, 10), `tests_vie_scolaire` (12), registre (34), `tests_rls` (9), `sanction` (7), `commission` (2), chronologie (2), fusion (32), ent-auth (64), domain-eleve (377), ent-discipline (19), gardes statiques d'ent-db, `documents_verif_publique` d'ent-api (construit le routeur complet). Quatre tests sans rapport (`suspension_coupe_l_acces_partout`, `c4_groupe_de_4…`, `p4_caducite…`, `s6_alerte_sans_destinataire…`) échouent lancés en parallèle sur la base partagée et passent seuls. La suite complète n'a pas été lancée d'un bloc : la CI fait foi.

## Choix prudents, à confirmer

1. Un élève hors des cours du déclarant rend tout l'incident « fait constaté » (pas seulement sa ligne).
2. Le témoin et le signalant n'ont pas de suite attendue ; une suite « entretien » ou « protection » leur reste possible.
3. Le texte famille commun sert à la famille d'un élève sans texte propre.
4. Le rapport circonstancié se demande à tout membre non parent et non élève de l'établissement.
5. L'engagement d'une procédure n'entre pas dans la chronologie de la famille (l'information formelle passe par la vue des procédures).
6. Catégories amorcées avec les libellés ScolIA au premier accès, modifiables ensuite.

## Limites (non faites dans ce lot)

- **Aucun écran** : l'UI JavaScript n'est pas étendue (F-001) ; les écrans Leptos viendront avec le module.
- **Écran d'information préalable** attendu (signalé par le lot D0, tête `600231a9a`) : depuis D0, la décision du chef sans information préalable est refusée (409) ; la route `POST /vs/procedures/{id}/information` existe, l'écran qui la sert reste à faire avec les écrans Leptos de la discipline.
- Avis in-app à la famille (M5 de la contre-revue D0) et avis à la direction d'un incident grave : seul l'événement `discipline.incident_grave` est publié ; le branchement du socle 8 reste à faire.
- La reprise par la vie scolaire d'un fait constaté de l'**ancienne** table (`ent_incident.fait_constate`, M6 de D0) n'est pas faite : les nouveaux faits constatés passent par la brique.
- Les anciennes tables (`ent_incident`, `ent_sanction`) ne sont pas migrées vers la brique ; pas d'export RGPD des nouvelles tables (DPO).
- DV-19 (retenue) : lot D2 ; DV-22 (carnet) : socle 16.

## Contre-revue (2026-11-30)

Contre-revue indépendante des lots D1 et D2 : `/mnt/project-files/revues/13_D1_D2_DISCIPLINE_CONTRE_REVUE.md`. Correctifs portés sur la branche du lot D2 (`claude/project-thread-2nzkz9`, PR 193), la PR 192 étant versée avec elle. Aucune migration modifiée.

| Constat | Sort |
|---|---|
| **E1** La famille voyait le fait (« mis en cause », catégories dont « harcèlement », état) et l'entrée « Fait de vie scolaire » de la chronologie **dès la déclaration**, avant tout traitement ni texte rédigé pour elle (§8.1 « rien vers les familles », §15). | **Corrigé** (défaut prudent, D-069) : un fait n'est montré à la famille, dans sa vue et dans sa chronologie, qu'une fois un texte rédigé pour elle (pour l'enfant ou pour tout l'incident). Test `d1_famille_ne_voit_le_fait_qu_apres_un_texte_redige_pour_elle` ; T2 rédige le texte commun avant de vérifier la vue famille. |
| F1 Suite décidée sur un rôle clos en même temps (lecture du rôle sans verrou). | **Corrigé** : rôle lu `FOR UPDATE` (ordre rôle puis incident, comme la clôture d'un rôle). |
| F2 à F6, F13 (agent du rapport sans lecture de l'incident, R-DS27 après départ de l'élève, faits des cours du professeur, fusion sans report des suites, pièce par simple référence, consignation de 2262-2263 absente de `MIGRATIONS.md`) | F13 **corrigé** (consignation ajoutée) ; les autres sont des limites notées pour les lots à venir. |

**Choix prudent ajouté, à confirmer par Florian :** 7. La famille ne voit un fait de la brique (vue des faits et chronologie) qu'après qu'un texte lui a été rédigé par la vie scolaire ; tant qu'aucun texte n'existe, le fait n'existe pas pour elle (y compris pour la victime). Si Florian préfère une autre porte (prise en charge, clôture), seul ce filtre change.
