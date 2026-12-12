# Socle 13, lot D7 : effacement, gel, archives, droits (livraison)

**Date :** 2026-11-29. **Branche :** `claude/project-thread-15wjyk`, partie de la branche du lot D4 (`claude/project-thread-5e70vm`, PR 195, elle-même sur D3, PR 194, D2, PR 193, D1, PR 192, et D0, PR 189). **Statut :** implémenté et testé en local (labo PostgreSQL 16), à relire par Florian ; **pas prêt pilote** (aucun écran Leptos, attestation sans PDF du socle 7, avis du socle 8 non branchés : seuls les événements partent).
**Conception de référence :** `docs/socles/13_DISCIPLINE.md` (branche `ent-socle-13-conception`, ligne D7 du tableau des lots §27.1 ; §9.3, §17.3 CD-44 à CD-53, §19.7 DIS-222 à DIS-228, §19.10 DIS-265, DIS-275, §21.3, §25 « Effacement, gel, reprise », §32.5 DIS-316, DIS-317, DIS-320).
**Migration :** **2269** (réservée à D7 par §27.2, vérifiée libre sur toutes les branches distantes le 2026-11-29), ajoutée en fin de `MIGRATIONS` (règle 38) ; `MIGRATION_TAG` inchangé.

## Architecture (faits)

- **Crate pure `ent-discipline`** : nouveau module `effacement.rs` (réponse due à deux mois et silence qui vaut acceptation, sanctions visées par une demande, revue d'un gel bornée à douze mois, sort final à dix ans, échéances de purge des observations et des punitions, motivations) ; cinq listes fermées dans `vocab.rs` (motif d'un gel, qualité du demandeur, décision sur une demande, motif d'un effacement, motif d'une consultation de l'archive) ; 10 nouveaux refus, 11 nouveaux événements. Tests de la crate : 5 nouveaux (47 au total).
- Dépôt dans `ent-db` (`discipline_d7.rs`), routes dans `ent-api` (`discipline_d7.rs`), comme D1 à D4.
- **Branchements** :
  - l'effacement de D3 (`d3_effacer`, une transaction) **archive** d'abord chaque texte retiré, scellé (AES-256-GCM de `champs_chiffres`, AAD liée à la ligne), puis vide aussi les contestations jointes ;
  - les deux passes d'effacement (D0 pour l'ancienne génération, D3 pour la brique) **sautent un élève gelé** et le comptent ;
  - la tâche quotidienne de D0 appelle `discipline_d7_quotidienne` (silence, exécutions en attente, sort final, purges) ;
  - l'ancien effacement de D0 inscrit le motif `demande` ou `fin_scolarite` quand il est appelé par D7.
- Trois actions D-017 ajoutées en fin de catalogue (`Action::TOUTES` **299 → 302**), portée établissement, modèle admin et direction : `discipline.effacement.gerer`, `discipline.archives.consulter`, `discipline.dossier.extraire`. Décider (gel, réponse, terme de la scolarité) exige en plus le **profil direction**, comme le prononcé en D0. Le DPO reçoit les deux dernières par un rôle paramétrable : il n'a pas de profil propre.
- `ent_dis_archive_texte.texte` est déclaré dans `CHAMPS_CHIFFRES` (rechiffrement et inventaire de la clé).

## Ce qui est livré

| Besoin | Livré |
|---|---|
| Gel d'un dossier (DIS-225, CD-48, CD-53) | Recours, contentieux, réquisition ou autre motif motivé ; référence ; revue datée (par défaut six mois, au plus douze, reportable) ; levée motivée, une fois. Tant qu'un gel tient : aucune sanction de l'élève ne s'efface (à l'échéance, sur demande ou au terme de la scolarité) et aucun texte n'est purgé ; tout reprend à la passe suivante après la levée. |
| Demande d'effacement au changement d'établissement (DIS-223, CD-47) | En ligne par l'élève majeur ou un titulaire de l'autorité parentale d'un mineur (jamais par les parents d'un majeur) ; ou saisie par la direction qui reçoit l'écrit (datée du jour de réception, au plus trois jours avant). Une seule ouverte par élève ; refusée s'il n'y a rien à effacer. Réponse due sous deux mois ; refus motivé ; **le silence vaut acceptation** (tâche quotidienne, décision sans auteur). Une acceptation efface toutes les sanctions de l'élève **sauf l'exclusion définitive** ; si un gel tient, elle attend sa levée. La famille suit ses demandes. |
| Terme de la scolarité (DIS-222, CD-46) | Constat de la direction (une fois par élève, jamais dans le futur) : toutes les sanctions s'effacent, exclusion définitive comprise, sauf gel. |
| Archive chiffrée (§25, RG-06) | Motivation de la sanction, faits reprochés, pièces, défense, contestations, textes de l'exécution (révocation, responsabilisation, alternative) : déplacés et scellés à l'effacement, **jamais en clair en base** (`CHECK` sur le préfixe). Consultation par la direction ou le DPO sur motif codé, tracée au journal et par un événement. Sort final dix ans après l'effacement : le texte est éliminé, la ligne reste comme preuve. Sans clé, l'effacement échoue et sera rejoué (fail-closed) plutôt que de perdre un texte. |
| Effacements à venir et faits (DIS-224) | Tableau : sanctions qui s'effacent d'ici une date (gel signalé), registre des effacements (preuve sans contenu), demandes ouvertes ou en attente d'exécution, gels actifs et gels à revoir. |
| Attestation d'effacement (DIS-228) | Catégorie, date de décision, date et motif de l'effacement, texte rendu ; jamais les faits. |
| Rejeu après restauration (DIS-317) | Déjà assuré par le registre de D0 ; l'archive reste idempotente (une ligne par objet et colonne), et le rejeu ne dépend pas d'un gel. |
| Droit d'accès (DIS-265, CD-51) | Extraction du dossier d'un élève : ses observations, ses rôles dans les incidents (auteur présumé, victime, impliqué) avec le **seul texte validé pour la famille**, ses punitions, ses sanctions (effacées réduites à leur trace), contestations, gels, demandes. Jamais un autre élève, un témoin, un signalant ni les faits internes (RGPD 15 §4). Tracée. |
| Journal des accès (DIS-275) | Qui a lu ou agi sur l'élève, ses incidents, procédures, sanctions, gels et demandes : codes seulement. |
| Contestation des faits (DIS-316) | Jointe par un destinataire famille de la procédure (mêmes règles d'accès que la vue famille de D3) : annexée, les faits ne changent pas ; ajout seul ; vidée et archivée à l'effacement ; impossible après. |
| Purge à durée (DIS-227, §21.3) | Observations à la fin de l'année scolaire suivante, punitions après un an : textes remplacés une fois, la ligne reste (compteurs, chronologie) ; jamais pour un élève gelé ; par paquets de 500 (effacement étalé, DIS-320) ; événement agrégé sans élève. |

## Base (2269)

`ent_dis_gel`, `ent_dis_demande_effacement`, `ent_dis_fin_scolarite`, `ent_dis_archive_texte`, `ent_dis_contestation_faits` ; fonctions `ent_dis_texte_purge()` et `ent_dis_eleve_gele(etab, eleve)` ; colonnes `purge_le` des observations et des punitions, gardes de 2262 et 2264 recréées à l'identique avec la seule purge en plus ; types d'objet du journal et motifs du registre élargis (`NOT VALID`).
Clés étrangères composites, `CHECK` de longueur et de cohérence (refus motivé, silence sans auteur, exécution seulement d'une acceptation), aucune colonne JSON, un déclencheur de garde par table (pas de suppression, décision figée, élève modifiable seulement par la fusion). RLS sur les 5 tables (`tests_rls` +5), registre des données +5, fusion d'élèves : 5 tables dans `TABLES_ELEVE`.

## Routes (11 chemins, 13 méthodes)

`POST /discipline/gels`, `POST /discipline/gels/{id}` (`revoir` ou `lever`), `GET /discipline/effacement?jusqu_au=`, `GET|POST /discipline/effacement/demandes`, `POST /discipline/effacement/demandes/{id}/decision`, `POST /discipline/eleves/{id}/fin-scolarite`, `GET /discipline/sanctions/{id}/attestation-effacement`, `POST /discipline/eleves/{id}/archive` (motif), `GET /discipline/eleves/{id}/extraction`, `GET /discipline/eleves/{id}/journal-acces`, `GET|POST /discipline/procedures/{id}/contestations`. Aucun contrôle de rôle dans les routes ; codes inconnus : 422.

## Tests

`crates/ent-db/src/tests_discipline_d7.rs` (labo, établissement supplémentaire) : T1 gel (vie scolaire, administrateur, motivation courte et revue trop lointaine refusés), effacement reporté puis repris à la levée, archive scellée jamais en clair et figée, consultation refusée à la vie scolaire, au professeur et à un autre établissement, tracée, attestation, sort final à dix ans ; T2 demande du titulaire (autre parent refusé, une seule ouverte), refus motivé, saisie par la direction (date future ou trop ancienne refusée), silence de deux mois qui accepte et efface (motif « demande »), idempotence, élève majeur qui demande lui-même et parents refusés ; T3 terme de la scolarité retenu par un gel puis exécuté à la levée (motif « fin_scolarite ») ; T4 contestation par la famille destinataire (professeur et autre famille refusés, faits inchangés, ajout seul), extraction sans le témoin ni l'autre élève, journal des accès, contestation vidée et archivée à l'effacement ; T5 purges des observations et des punitions à leur durée, élève gelé conservé, ligne purgée figée, passe suivante vide. Les résultats et les suites voisines relancées sont listés dans la PR.

## Ce qui reste hors du lot (à reprendre)

1. **Écrans Leptos** (tableau de l'effacement, gels, demandes, archive, extraction) : aucun, comme D1 à D4.
2. **Documents du socle 7** : l'attestation d'effacement et l'extrait pour un droit d'accès sont rendus en données, sans PDF ; le visa d'élimination des archives (DIS-226, VERIF R40) n'est pas outillé.
3. **Avis du socle 8** : seuls les événements partent (`demande_effacement` et sa décision portent `famille: true`).
4. **Transfert au nouvel établissement** (DIS-276) : non fait, base légale à confirmer (Q-DS14).
5. **Incidents sans suite** : leur purge à la fin de l'année suivante (§21.3) n'est pas faite (les faits internes d'un incident à plusieurs élèves demandent une règle par impliqué) ; ni les suivis et situations (lots D8, D9).
6. **Ancienne génération** (`ent_sanction`) : effacée par la demande et le terme de la scolarité, mais ses textes ne sont pas archivés (reprise D13).
7. **Terme de la scolarité détecté** : constaté par la direction ; il n'est pas déduit des sorties du socle 3.

## Choix prudents, à confirmer

1. **Fin d'année scolaire** au 31 août, comme D0 (Q-DS3) : une observation de 2026-2027 est purgée le 1ᵉʳ septembre 2028.
2. **Saisie d'une demande par la direction** : datée du jour de réception de l'écrit, au plus trois jours avant la saisie.
3. **Demande pour un majeur** : seul l'élève majeur ou émancipé la dépose ; ses parents ne le font plus pour lui.
4. **Ancienne génération** : un type encore « autre » n'est pas effacé par une demande (il peut cacher une exclusion définitive) ; il l'est au terme de la scolarité.
5. **Revue d'un gel** : six mois par défaut, douze au plus ; un gel non revu ne se lève pas tout seul.
6. **Sort final** de toutes les archives à dix ans (durée du PV et du dossier de procédure, RG-46), en attendant les durées du DPO pour le reste.
7. **Consultation de l'archive** : la direction par défaut ; le DPO par un rôle paramétrable.

## Contre-revue (2026-11-30)

Rapport : `revues/13_D5_D6_D7_DISCIPLINE_CONTRE_REVUE.md`. Constats du périmètre D7 et leur sort :

| Constat | Sort |
|---|---|
| **E1** Une sanction **annulée** (D3, ou sur recours en D5) ne pouvait pas s'effacer : la contrainte d'état de 2265 et la garde de 2266 refusaient `annulee → effacee`, la passe quotidienne échouait sur elle et plus rien ne s'effaçait dans l'établissement ; la demande et le terme de la scolarité échouaient de même. | **Corrigé** (2269 : contrainte d'état et garde recréées avec la seule transition `annulee → effacee` ; `d3_effacer` vide et archive aussi le motif d'annulation ; 2267 : unicité « en vigueur » sur `annulee_le IS NULL`). Test `d7_sanction_reformee_et_annulee_s_effacent`. |
| **M3** Un titulaire sous **interdiction de communication** déposait une demande (avec l'oracle « rien à effacer »), suivait ses demandes et contestait les faits. | **Corrigé** : `ent_eleve_lien_communicant` pour la demande, le suivi et la contestation. Test `d7_parent_sous_interdiction_de_communication`. |
| F1 Gel lu puis effacement dans une autre transaction (fenêtre courte). | Noté, non corrigé. |
| F6 L'extraction livre les observations internes en texte libre (un tiers peut y être nommé). | Noté : relecture humaine de l'extrait avant remise (à confirmer par le DPO). |
| F9 La saisie par la direction accepte « titulaire » pour un élève majeur. | Noté. |
