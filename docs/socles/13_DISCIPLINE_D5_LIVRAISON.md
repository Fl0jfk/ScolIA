# Socle 13, lot D5 : conseil de discipline et recours (livraison)

**Date :** 2026-11-29. **Branche :** `claude/project-thread-15wjyk`, à la suite du lot D7 (même PR 196, empilée sur D4, PR 195, D3, PR 194, D2, PR 193, D1, PR 192, et D0, PR 189). **Statut :** implémenté et testé en local (labo PostgreSQL 16), à relire par Florian ; **pas prêt pilote** (aucun écran Leptos, convocations et PV rendus en texte sans PDF du socle 7, avis du socle 8 non branchés : seuls les événements partent).
**Conception de référence :** `docs/socles/13_DISCIPLINE.md` (branche `ent-socle-13-conception`, ligne D5 du tableau des lots §27.1 ; §5, §6.4, RG-19 à RG-30, DIS-105, DIS-170, DIS-187 à DIS-191, DIS-200 à DIS-210, CD-25).
**Migration :** **2267** (réservée à D5 par §27.2, vérifiée libre sur les 373 branches distantes le 2026-11-29), ajoutée en fin de `MIGRATIONS` (règle 38, après 2269) ; `MIGRATION_TAG` inchangé.

## Architecture (faits)

- **Crate pure `ent-discipline`** : nouveau module `conseil.rs` (sièges du collège et du lycée, sièges vacants et dépassés, quorum, délibération valable en seconde réunion, date de séance, fenêtre du report pour quorum, convocation à temps, mode de convocation par destinataire, accès des membres au dossier, échéance de la copie au recteur, résultat d'un vote à bulletin secret avec voix prépondérante, recours admis, délais de recours et de décision, obligation scolaire ; textes de la convocation des parties avec la mention du droit de se taire, de la convocation des membres et témoins, du procès-verbal). Neuf listes fermées dans `vocab.rs` (formation, qualité d'un membre, instance d'une séance, état d'une séance, motif d'un déport, qualité d'une audition, nature, auteur et issue d'un recours) ; qualités de destinataire `membre` et `temoin` ; nature de pièce `convocation_conseil` ; 24 nouveaux refus ; 19 nouveaux événements. Tests de la crate : 54 au total.
- `procedures.rs` : gestes `DeciderConseil` et `ClasserConseil` depuis `conseil_saisi` ; contrôle d'une sanction du conseil (exclusion définitive comprise) ; notification qui nomme le conseil et donne l'appel au recteur sous huit jours.
- Dépôt dans `ent-db` (`discipline_d5.rs`), routes dans `ent-api` (`discipline_d5.rs`), comme D1 à D7. D3 ouvre au crate ses briques (lecture de procédure, émission de pièce, recalcul de la remise, alertes) ; une pièce peut désormais être liée à une séance (`emettre_tx_seance`).
- **Branchements** :
  - D3 : une procédure portée devant le conseil n'est plus décidée par le chef seul ; la sanction en vigueur d'une procédure est la dernière non annulée (une sanction réformée en remplace une autre) ; le recalcul de la notification d'une décision du conseil ouvre l'appel de huit jours ;
  - D3, effacement : les résumés d'audition sont vidés avec le reste ; D7 : ils sont archivés, scellés, avant ;
  - D7 : un recours pose automatiquement un **gel** du dossier, levé quand il est tranché ;
  - D4 : l'annulation d'une sanction sur recours fait cesser ses effets ; la sanction réformée est exécutée comme une notifiée.
- Deux actions D-017 ajoutées en fin de catalogue (`Action::TOUTES` **302 → 304**), portée établissement : `discipline.conseil.gerer` (admin, direction) et `discipline.recours.gerer` (admin, direction, administratif, qui enregistre le courrier reçu). Saisir le conseil, planifier, reporter, annuler, décider, trancher un recours et exporter le dossier d'appel exigent en plus le **profil direction**.

## Ce qui est livré

| Besoin | Livré |
|---|---|
| Saisine du conseil (DIS-170) | Par la direction, depuis une procédure engagée ou informée ; la décision du chef seul est ensuite refusée. |
| Composition de l'instance (DIS-105) | Membres datés (début, fin motivée), titulaires et suppléants d'un titulaire de même qualité ; un compte siège dans un profil cohérent (un parent au titre des parents, un élève au titre des élèves, un personnel au titre des personnels), une seule fois par qualité. Quatorze sièges : président, adjoint, CPE, gestionnaire, quatre enseignants, un ATSS, puis trois parents et deux élèves en collège, deux parents et trois élèves en lycée. |
| Séance (DIS-200, DIS-205) | Une à dix procédures portées devant le conseil, au moins cinq jours (ou le délai du profil) et au plus 120 jours à l'avance ; numéro `CD-AAAA-NNNN` ; délocalisation motivée ; conseil départemental (la procédure lui est portée). Une procédure n'attend qu'une séance à la fois. |
| Composition de la séance et déports (DIS-201, D511-34, CD-25) | Un siège par membre appelé ; le serveur **propose et applique** les incompatibilités du code (parent de l'élève, élève sous procédure, élève exclu depuis la rentrée, demandeur de la saisine, victime ou témoin) ; un déport déclaré (lien personnel, autre avec précision) s'ajoute ; sièges vacants affichés, sièges dépassés refusés. |
| Convocations (DIS-202, D511-31) | Par procédure : les parties (élève, représentants légaux, personne qui assiste) par **recommandé ou remise contre signature, jamais par courriel** ni par l'ENT, avec la mention du droit de se taire (bloquante) ; les membres siégeant et les témoins par tout moyen. Refusées tant que la composition est incomplète. La date retenue de chaque partie est suivie (bordereau et remises de D3). |
| Ouverture (DIS-206) | Le jour de la séance au plus tôt ; composition complète ; **toute partie convoquée à temps** (date retenue au moins cinq jours avant), sinon refus ; présences ; secrétaire désigné parmi les présents ; quorum de huit (sauf seconde réunion). |
| Report et annulation (DIS-210, D511-35) | Faute de quorum, constatée à la date de la séance : nouvelle réunion **entre cinq et dix jours** (plus tôt sur urgence motivée), qui délibère quel que soit le nombre de présents ; autre motif (demande de la famille) : nouvelle séance à cinq jours au moins. Les procédures en attente et les sièges passent à la nouvelle séance ; de nouvelles convocations sont dues. Annulation motivée : les procédures sont retirées de la séance et peuvent être inscrites à une autre. |
| Auditions (DIS-206) | Élève (résumé ou **silence**), représentant légal, personne qui assiste, professeur, délégué, témoin ; saisies par la direction ou le secrétaire de séance ; ajout seul ; résumés archivés puis vidés à l'effacement. |
| Votes (D511-41, R511-27, R-DS24) | Comptes seulement, jamais de vote nominatif ; au plus le nombre de présents ; partage : voix prépondérante du président, obligatoire ; cinq tours au plus ; plus de vote après une proposition adoptée ; ligne figée. |
| Décision du conseil (DIS-207, DIS-208, D511-42) | La sanction **adoptée au vote**, et elle seule (catégorie, durée, sursis), contrôlée et motivée (texte famille contrôlé) ; notification émise aussitôt **par recommandé le jour même**, et remise en séance sur demande ; appel au recteur sous huit jours à compter de la notification. Ou aucune sanction (motif) : la procédure est classée, la famille informée. |
| Exclusion définitive (DIS-191) | Événement à l'autorité académique pour la réaffectation, avec l'obligation scolaire (moins de seize ans, supposée si la date de naissance est inconnue). |
| Procès-verbal (DIS-209, RG-26) | Rédigé à la clôture (toutes les procédures tranchées) : date, lieu, seconde réunion, présents par qualité, nombre d'excusés, président, secrétaire, faits, auditions, tours de vote, décision. Signé par le président et le secrétaire, chacun une fois ; copie au recteur une fois les deux signatures posées, due sous cinq jours (tâche). |
| Dossier des membres (DIS-204, RG-21) | Pour un membre qui siège, jusqu'à deux jours après la séance : faits reprochés, pièces de la procédure, défense écrite, antécédents non effacés ; chaque lecture est tracée (journal et événement). Un membre déporté ou une autre personne n'y a pas accès. |
| Recours (DIS-187, DIS-189) | Appel au recteur contre une décision du conseil ; gracieux, hiérarchique contre une décision du chef ; contentieux administratif. Auteur : l'élève majeur, le représentant d'un mineur, le chef. Délai vérifié à partir de la notification (huit jours, deux mois), sans refuser un recours tardif (signalé) ; décision due (un mois pour l'appel). Un seul recours ouvert par sanction. **Gel** du dossier tant qu'il court. Issue : confirmée, irrecevable, désistement ; **annulée** (effets cessés) ; **réformée** (l'ancienne annulée, la nouvelle sanction de l'autorité, notifiée à sa date) ; le gel est levé. |
| Dossier d'appel (DIS-188) | Sanction, procédure (pièces, remises, défense), séances avec leur PV, votes, auditions, recours ; export tracé. |
| Tâches du conseil | Séances à venir, copies au recteur dues, recours à trancher. |

## Base (2267)

Sept tables avec leur déclencheur de garde : `ent_dis_instance_membre` (mandat daté, une seule fois par qualité), `ent_dis_seance` (machine d'états, ouverture et PV figés une fois posés), `ent_dis_seance_procedure` (issue posée une fois, une seule séance en attente par procédure), `ent_dis_seance_siege` (déport et présence seulement), `ent_dis_audition` (ajout seul, résumé réécrit seulement par l'effacement), `ent_dis_conseil_vote` (figé), `ent_dis_recours` (un ouvert par sanction, lié au gel). Colonne `ent_dis_piece.seance_id` (obligatoire pour une convocation au conseil, interdite sinon). Unicité de la sanction d'une procédure **parmi les non annulées** (index partiel en remplacement de l'unicité simple). Élargissements `NOT VALID` : types d'objet du journal et de l'archive, nature de pièce, qualités de destinataire, instance de procédure (`conseil_departemental`) et instance qui prononce (`conseil_departemental`, `recteur`).
Clés étrangères composites, `CHECK` de longueur et de cohérence, aucune colonne JSON. RLS sur les 7 tables (`tests_rls` +7), registre des données +7, fusion d'élèves : `ent_dis_recours` dans `TABLES_ELEVE`.

## Routes (21 chemins, 23 méthodes)

`POST /discipline/procedures/{id}/saisine-conseil` ; `GET|POST /discipline/conseil/membres`, `POST /discipline/conseil/membres/{id}/fin` ; `POST /discipline/conseil/seances`, `GET /discipline/conseil/seances/{id}` et `POST …/composition`, `…/convocations`, `…/ouverture`, `…/report`, `…/annulation`, `…/auditions`, `…/votes`, `…/decisions`, `…/cloture`, `…/pv/signature`, `…/copie-recteur` ; `GET /discipline/conseil/seances/{id}/procedures/{pid}/dossier` ; `GET /discipline/conseil/taches` ; `GET|POST /discipline/sanctions/{id}/recours`, `POST /discipline/recours/{id}/issue`, `GET /discipline/sanctions/{id}/dossier-appel`. Aucun contrôle de rôle dans les routes ; codes inconnus : 422.

## Tests

`crates/ent-db/src/tests_discipline_d5.rs` (labo, établissement supplémentaire ; les dates passées sont posées en contournant les déclencheurs, faute d'horloge de test) :
- **T1, de bout en bout** : saisine (CPE refusée, deuxième saisine refusée) ; membres (profil incohérent et doublon refusés) ; séance trop proche refusée, planification par la CPE refusée ; décision du chef seul refusée ; convocation refusée sans composition puis avec un siège vacant ; parent de l'élève écarté d'office, suppléant appelé ; déport « autre » sans précision refusé ; convocation des parties par courriel refusée ; ouverture refusée avant la date, puis sur des convocations sans date retenue, puis faute de quorum ; report hors fenêtre et report avec quorum atteint refusés ; seconde réunion reconvoquée, ouverte à trois présents (secrétaire absent refusé) ; auditions (silence d'un représentant refusé, saisie par le secrétaire de séance, parent tiers refusé) ; votes (partage sans voix prépondérante, bulletins en trop, vote après adoption refusés) ; décision (proposition rejetée, autre sanction, professeur refusés), événement d'exclusion définitive, notification par recommandé et en séance, appel ouvert huit jours ; dossier des membres (membre lu, parent déporté et tiers refusés) ; PV (seconde réunion et proposition dans le texte, copie avant signatures, signature d'un tiers et double signature refusées, copie une fois) ; recours (gracieux contre le conseil, majeur pour une mineure, professeur refusés ; appel formé par l'administratif, gel posé, second recours refusé ; dossier d'appel complet, refusé à l'administratif) ; réforme sans décision refusée, réforme en exclusion temporaire (ancienne annulée, nouvelle prononcée par le recteur et notifiée, gel levé, événement), recours déjà tranché.
- **T2** : séance annulée (motif vide refusé) puis procédure inscrite à une autre ; inscription en double refusée ; sièges dépassés refusés ; convocation en main propre avec un témoin ; clôture refusée tant qu'une procédure attend ; aucune sanction (motif vide refusé), procédure classée, pièce de classement, PV ; accès des membres fermé après deux jours ; décision du chef : appel au recteur refusé, recours gracieux daté dans le futur refusé, recours gracieux sans échéance (non notifiée), annulation, gel levé.

Les résultats et les suites voisines relancées sont listés dans la PR.

## Ce qui reste hors du lot (à reprendre)

1. **Écrans Leptos** (composition, séance guidée sur tablette, votes, PV, recours) : aucun, comme D1 à D7.
2. **Documents du socle 7** : convocations, PV et dossier d'appel rendus en texte et en données, sans PDF ni filigrane (DIS-204 demande un accès filigrané) ; la signature du PV est un horodatage, pas une signature électronique.
3. **Avis du socle 8** : seuls les événements partent (`famille: true` sur la convocation, la décision, le recours tranché).
4. **Privé** (conseil consultatif, recours interne, médiation) : livré par le lot D6 (`13_DISCIPLINE_D6_LIVRAISON.md`).
5. **Socle 46** : la composition se saisit localement ; elle ne lit pas les membres élus des instances.
6. **Membres experts** et retrait des délégués mineurs au délibéré (règle des deux tiers) : non modélisés.
7. **Contentieux** : enregistré comme un recours, sans suivi d'audience.

## Choix prudents, à confirmer

1. **Déports par séance**, pas par procédure : un membre incompatible pour une procédure ne siège pas de la séance.
2. **Composition complète exigée** avant les convocations et l'ouverture (un siège vacant bloque).
3. **Retard d'une convocation** : celui d'une partie bloque l'ouverture ; celui d'un membre non.
4. **Une séance s'ouvre** le jour prévu ou après, jamais avant.
5. **Le PV** est conservé comme archive et n'est pas vidé à l'effacement ; les résumés d'audition le sont (après archivage chiffré).
6. **Réforme** : nouvelle sanction prononcée par le recteur (appel, recours hiérarchique, contentieux) ou par le chef (gracieux), datée et notifiée à la date de la décision sur recours, recours ouvert deux mois.
7. **Obligation scolaire** supposée quand la date de naissance est inconnue (l'autorité est informée).
8. **Recours tardif** : enregistré et signalé, jamais refusé (l'autorité le déclare irrecevable).

## Contre-revue (2026-11-30)

Rapport : `revues/13_D5_D6_D7_DISCIPLINE_CONTRE_REVUE.md`. Constats du périmètre D5 et leur sort :

| Constat | Sort |
|---|---|
| **E1** (avec D7) Unicité « une sanction non annulée par procédure » posée sur `etat <> 'annulee'` : une sanction réformée puis effacée (état `effacee`) entrait en conflit avec la nouvelle, et la passe d'effacement échouait. | **Corrigé** : index `ent_dis_sanction_procedure_vigueur_uq` sur `annulee_le IS NULL` (2267), transition `annulee → effacee` admise (2269). Test D7 `d7_sanction_reformee_et_annulee_s_effacent`. |
| **M1** « Aucune sanction » enregistrée par la direction alors qu'une proposition avait été **adoptée** au vote : la décision du conseil était renversée. | **Corrigé** (`exiger_aucune_adoptee`). Assertion ajoutée au test T1. |
| **M2** Le dossier d'appel d'une sanction **effacée** sortait encore procédure, PV, votes et recours. | **Corrigé** : refusé (l'archive chiffrée, sur motif tracé, reste la seule voie). Test D7 T6. |
| **M4** Le secrétaire de séance (souvent un parent ou un élève élu) lisait la séance (auditions, votes, PV de toutes les procédures) sans limite de temps. | **Corrigé** : accès tant que la séance est ouverte, puis jusqu'à sa signature du PV. Assertions ajoutées au test T1. |
| **M5** Le procès-verbal (`pv_texte`) n'est ni archivé ni retiré à l'effacement (choix prudent 5) ; RG-06 range le « compte rendu » parmi les pièces retirées et archivées. Il reste lisible par la direction dans la vue de séance, sans motif. | **Décision de Florian** : garder le PV aux archives du conseil (RG-26) ou le retirer de la vue courante quand une sanction de la séance est effacée. Défaut actuel inchangé ; le dossier d'appel ne le sert plus (M2). |
| F2 Les convocations des parties ne bloquent l'ouverture que pour les destinataires inscrits ; une procédure sans destinataire « élève » s'ouvrirait sans convocation (supposé). | Noté. |
