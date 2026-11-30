# Socle 13, lot D8 : suivi éducatif, mesures éducatives et commission éducative (livraison)

**Date :** 2026-11-29. **Branche :** `claude/project-thread-15wjyk`, à la suite des lots D7, D5 et D6 (même PR 196, empilée sur D4, PR 195). **Statut :** implémenté et testé en local (labo PostgreSQL 16), à relire par Florian ; **pas prêt pilote** (aucun écran Leptos, invitation et engagement en texte sans PDF du socle 7, notifications du socle 8 non branchées).
**Conception de référence :** `13_DISCIPLINE.md` (ligne D8 du tableau des lots §27.1 ; §10, §11, §13.1, DIS-230 à DIS-237, R-DS17, R-DS22, DV-10).
**Migration :** **2270** (réservée à D8 par §27.2, vérifiée libre sur toutes les branches distantes le 2026-11-29), ajoutée en fin de `MIGRATIONS` (règle 38, après 2268) ; `MIGRATION_TAG` inchangé.

## Principe

Le suivi éducatif, les mesures éducatives et la commission éducative sont le versant **éducatif** de la discipline : ils ne produisent **aucune sanction** (R-DS17) et n'entrent pas au dossier disciplinaire. La commission éducative propose des mesures ; elle ne prononce rien. Les écrits du suivi ont chacun une **visibilité** (CPE, équipe, famille) ; le texte confidentiel de la CPE ne se lit par la direction que sur un **motif codé et journalisé**.

## Ce qui est livré

| Besoin | Livré |
|---|---|
| Catalogue des mesures (DIS-233) | Types de mesures par établissement (prévention, accompagnement, réparation), libellé, ordre, activation ; un type inactif n'est plus proposé. |
| Suivi éducatif (DIS-230) | Ouverture par un personnel (motif fermé, objectifs, référent personnel, date de bilan entre demain et un an) ; **un seul suivi ouvert par élève** ; numéro `SUI-AAAA-NNNN` (compteur `ent_dis_compteur_educatif`, distinct de celui de D1 pour garder le rejeu de 2264) ; équipe (ajout, retrait daté) ; clôture avec bilan, puis suivi figé. |
| Entrées du suivi (DIS-231) | Entretien, point d'étape, contact famille, observation, engagement ; date au plus 60 jours en arrière, jamais future ; **ajout seul** (retrait motivé, sans effacement) ; une entrée « CPE » n'est écrite que par une CPE ; compteur d'entrées non lues. |
| Lecture (§13.1, R-DS22) | Auteur et CPE lisent tout ; équipe : entrées « équipe » et « famille » ; famille : entrées « famille » ; direction : tout, sauf le texte CPE, lu seulement avec un motif codé, journalisé `lecture_confidentielle`. |
| Engagement écrit (DIS-232) | Entrée de nature engagement, toujours visible de la famille ; signature par l'élève et un représentant légal, une fois chacun ; texte « outil éducatif, pas une sanction ». |
| Pastille et vue famille | Pastille « suivi en cours » pour qui observe l'élève (sans contenu) ; vue des représentants légaux limitée aux entrées « famille » et aux mesures. |
| Mesures éducatives (DIS-233, DIS-234) | Prévue, en cours, réalisée ou abandonnée ; origine (suivi, commission, CPE, direction) ; échéance au plus à un an ; tableau des échéances de l'établissement. |
| Commission éducative : membres (§11) | Qualités président, CPE, professeur, parent, autre ; fin de mandat datée ; **commission complète** exigée pour planifier : un président, un personnel (CPE ou professeur), un parent. |
| Cas (DIS-235) | Proposé par un professeur ou la CPE, saisi par la direction (ou refusé), retiré avec motif ; numéro `CE-AAAA-NNNN`. |
| Séances (DIS-236) | Planification entre maintenant et 120 jours, au plus 12 cas ; inscription d'un cas à un **horaire propre** (dans les 6 h de la séance, à 15 min au moins des autres : les familles ne se croisent pas) ; invitation à la famille (« ne prononce aucune sanction ») ; désinscription. |
| Examen (DIS-237) | Pas avant le début de la séance ; présents, compte rendu, propositions ; mesures proposées créées avec l'origine « commission » ; clôture ou annulation de la séance. |
| Ancienne commission (DV-10) | Liste, pour la direction, des dossiers de l'ancienne commission « vie scolaire » non requalifiés (seulement le fait qu'il y avait une décision ou des points) ; requalification en cas examiné d'une séance de reprise, **sans reprendre ni décision, ni points, ni textes** ; une seule fois par dossier. |

## Architecture (faits)

- `ent-discipline` : `educatif.rs` (bornes, dates, lecture, transitions des mesures et des cas, horaires, composition, textes) ; douze listes fermées dans `vocab.rs` ; quinze refus ; treize événements, tous hors chronologie disciplinaire. Tests de la crate : 59.
- `ent-auth` : action `discipline.suivi.gerer` (portée établissement ; admin, direction, CPE par défaut). `Action::TOUTES` : **304 → 305**. La commission réutilise `discipline.commission.gerer`.
- `ent-db` : `discipline_d8.rs` (services `discipline_*_for_actor`, sous `TenantTx`, journal et outbox) ; `tests_discipline_d8.rs`.
- `ent-api` : `discipline_d8.rs`, **31 chemins (34 méthodes)** sous `/discipline/mesures…`, `/discipline/suivis…`, `/discipline/commission…`, `/discipline/educatif/echeances`, `/discipline/eleves/{id}/…` et `/discipline/famille/eleves/{id}/suivis`.

## Tests

`crates/ent-db/src/tests_discipline_d8.rs` (labo) :
- **T1 `d8_suivi_educatif`** : types de mesures ; ouverture (second suivi refusé, bilan hors délai refusé) ; entrées et visibilités (CPE, équipe, famille, direction avec et sans motif) ; pastille ; engagement (signature double refusée) ; vue famille ; équipe ; retrait d'entrée ; mesures et transitions ; clôture puis suivi figé.
- **T2 `d8_commission_educative`** : membres ; planification refusée tant que la commission est incomplète ; cas proposé, saisi ; horaires rapprochés et hors séance refusés ; invitation ; examen refusé avant la séance puis accepté (séance antidatée en base) avec mesures proposées ; clôture, annulation, retrait ; requalification d'un ancien dossier (direction seule, une fois, aucune sanction créée, aucun texte repris).

## Choix prudents, à confirmer

1. Tables de la commission éducative **distinctes** de celles du conseil de discipline (D5).
2. Un professeur **propose** un cas ; la saisine appartient à la direction.
3. La direction lit le texte confidentiel de la CPE **seulement sur un motif codé**, journalisé.
4. Bilans et échéances bornés à un an ; entrées datées au plus 60 jours en arrière.
5. Composition minimale : président, un personnel, un parent ; familles espacées de 15 minutes dans une demi-journée de 6 heures.
6. Requalification de l'ancienne commission : on ne reprend **rien** du dossier (D0 a déjà gelé sanctions et points) ; la direction réécrit ce qui doit l'être.
7. L'élève n'a pas de vue propre du suivi : seule la vue des représentants légaux existe.

## Ce qui reste hors du lot

1. Purge de conservation des suivis et des mesures (durée à fixer avec le registre).
2. Prise de rendez-vous des entretiens par le socle 19 ; vue élève (mineur et majeur).
3. Fusion de deux élèves ayant chacun un suivi ouvert : l'unicité refusera la fusion ; arbitrage manuel à prévoir.
4. Textes du suivi en clair (comme les auditions de D5) ; scellement à décider avec le registre des champs chiffrés.
5. Écrans Leptos, PDF du socle 7, notifications du socle 8 : comme D1 à D7.

## Contre-revue (2026-11-30)

Contre-revue indépendante de D8, D9, D10 et D13 : `/mnt/project-files/revues/13_D8_D13_DISCIPLINE_CONTRE_REVUE.md`.

| Constat | Gravité | Sort |
|---|---|---|
| M3 — l'administrateur était lu comme la direction dans `discipline_suivi_for_actor` : avec un motif, il lisait le texte confidentiel de la CPE (§13.1, R-DS22 : la direction seule) | moyen | **corrigé** : seul le profil direction lit sur motif ; l'administrateur lit comme l'équipe ; test dans `d8_suivi_educatif` |
| F5 — deux requalifications simultanées de dossiers d'une même ancienne commission peuvent créer deux séances « reprise » | faible | noté (geste rare de la direction, sans perte : chaque dossier n'est requalifié qu'une fois, index `repris_uq`) |
| F10 — la requalification lit `ent_vs_commission*`, que D14 retire | faible | noté : la requalification doit être faite (ou abandonnée) avant le versement de D14 sur une base réelle |
