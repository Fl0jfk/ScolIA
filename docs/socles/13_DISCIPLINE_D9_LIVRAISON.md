# Socle 13, lot D9 : harcèlement (livraison)

**Date :** 2026-11-29. **Branche :** `claude/project-thread-15wjyk`, à la suite des lots D7, D5, D6 et D8 (même PR 196, empilée sur D4, PR 195). **Statut :** implémenté et testé en local (labo PostgreSQL 16), à relire par Florian ; **pas prêt pilote** (aucun écran Leptos, avis du socle 8 non branchés, transmission au socle 36 seulement tracée).
**Conception de référence :** `13_DISCIPLINE.md` (ligne D9 du tableau des lots §27.1, et « D9-minimal » de §32.8 ; §14, §17.4, §19.9, §32 ; DIS-250 à DIS-258, DIS-294, DIS-305, DIS-306, DIS-308, DIS-314, DIS-315 ; R-DS23, R-DS28, R-DS36 à R-DS39 ; RG-38 ; CD-54 à CD-59).
**Migration :** **2271** (réservée à D9 par §27.2, vérifiée libre sur les 373 branches distantes le 2026-11-29), ajoutée en fin de `MIGRATIONS` (règle 38, après 2270) ; `MIGRATION_TAG` inchangé. Les colonnes que §32.8 réservait à **2277** (« D9-minimal ») sont prises dans 2271 : **2277 reste libre**.

## Principe

Une situation de harcèlement se lit par ses **référents désignés** et par qui gère les situations (la direction par défaut), personne d'autre (R-DS23). Les autres adultes reçoivent une **consigne** sans motif. Le nom de qui a signalé ne sort jamais. Dès que les faits sont **établis**, une suite disciplinaire est **due contre chaque auteur** (R421-10 d, R-DS36) et la clôture « résolue » est bloquée tant qu'elle n'est pas liée. On ne déplace pas la victime sans son accord (R-DS38). ScolIA **trace** une transmission (information préoccupante, procureur), il ne l'envoie jamais. La situation elle-même ne crée aucune sanction.

## Ce qui est livré

| Besoin | Livré |
|---|---|
| Recueil (R470-1, DIS-250, DIS-294) | Tout compte de l'établissement signale (élève, famille, personnel, témoin), avec nature (harcèlement, cyberharcèlement, violence sexiste ou sexuelle, menace, intimidation, sexisme, autre) et cadre (établissement, **internat**, **voyage avec nuitée**, en ligne, trajet) ; numéro `SIG-AAAA-NNNN` ; **accusé de réception** neutre qui rappelle le 3018 et ne dit rien de la suite ; le signalant revoit seulement « reçu ». |
| Anonymat et débit (DIS-314) | « Anonyme » cache le nom aux référents (le compte reste gardé pour le débit et le journal) ; **cinq signalements par compte et par vingt-quatre heures** ; « non fondé » motivé, sans aucune sanction automatique. |
| Situation (DIS-251, DIS-252) | Ouverte par qui gère, depuis un signalement (une fois) ou directement ; numéro `SIT-AAAA-NNNN` ; au moins un référent personnel (six au plus), cibles, auteurs présumés, témoins ; un élève peut tenir deux rôles (CD-57) ; un rôle se clôt, il ne s'efface pas ; un référent suppléant s'ajoute, le dernier ne se retire pas (R-DS28, CD-59). |
| Situation sensible (CD-58) | Une violence sexiste ou sexuelle s'ouvre au profil direction et ne se lit que par ses référents et la direction, même pas par un autre compte qui gère les situations. |
| Protocole (DIS-253) | Sept étapes **préréglées pHARe** à l'ouverture (accueil de la cible J+1, évaluation J+3, information de sa famille J+3, mesures de protection J+3, entretien des auteurs J+7, information des familles des auteurs J+10, point de suivi J+21) ; étapes faites avec note, étapes ajoutées (jamais dans le passé, six mois au plus) ; l'état avance avec les étapes (signalée, évaluation, prise en charge, suivi). |
| Faits établis (DIS-306, R-DS36) | Date jamais future, une fois, au moins un auteur ; la liste des **suites dues** par auteur apparaît. |
| Suites liées (DIS-257) | Un incident (où l'élève est impliqué) ou une procédure (de cet élève) se relie à un auteur de la situation ; plus de suite due pour lui. |
| Éloignement (DIS-254, DIS-305, R-DS39) | Paire ordonnée de deux élèves de la situation, portée (classe, groupes, cantine, sorties, chambre, transport, **messagerie**, espaces partagés, partout), début et fin ; un seul en cours par paire et par portée ; levée motivée ; événement **sans motif ni situation**. |
| Consigne aux adultes | `GET /discipline/eleves/{id}/consignes` pour qui observe l'élève : « ne pas placer A et B ensemble (classe) », sans motif ni rôle ; une portée seulement numérique n'est pas une consigne de placement. |
| Messagerie (R-DS39) | Avec un éloignement numérique en cours, un élève ne peut plus écrire à l'autre élève : refus **neutre** « destinataire exclu », sans explication (`msg_m2.rs`, fonction `ent_dis_eloignement_numerique`). |
| Protection de la cible (DIS-308, R-DS38) | Adulte référent, lieu refuge, aménagement des horaires (**accord daté exigé**, aussi en base), autre ; pour un élève cible ; fin datée. |
| Famille de la cible (DIS-255, CD-54) | Information générée (mesures prises pour son enfant, jamais un autre nom ni une sanction) et étape faite ; vue famille limitée aux situations où l'enfant est cible et où la famille a été informée ; **non-information** décidée et motivée par la direction (puis l'information est refusée). La famille d'un auteur ne lit rien ici. |
| Transmission (DIS-256) | Information préoccupante ou avis au procureur, par la direction, datée, avec référence ; tracée, jamais envoyée. |
| Clôture (DIS-258) | Issue résolue (aucune suite due), transmise (une transmission au moins), non confirmée (faits non établis) ; bilan ; **point de suivi** entre une semaine et six mois, tenu une fois ; la situation close est figée en base. |
| Autres situations d'un auteur (DIS-315) | Pour les référents : numéro, nature, état, date, faits établis ou non ; les sensibles au profil direction. |
| Traçabilité | Chaque lecture du détail, de la file des signalements et des autres situations d'un auteur est journalisée. |

## Architecture (faits)

- `ent-discipline` : `harcelement.rs` (bornes, débit, étapes préréglées, transitions, paires, suites dues, clôture, textes neutres) ; douze listes fermées ; quatorze refus ; neuf événements, tous hors chronologie. Tests de la crate : 62.
- `ent-auth` : action `discipline.harcelement.gerer` (portée établissement ; **admin et direction** par défaut). `Action::TOUTES` : **305 → 306**.
- `ent-db` : `discipline_d9.rs` (services `discipline_*_for_actor`) ; `tests_discipline_d9.rs` ; branchement dans `msg_m2.rs` (refus neutre de la messagerie).
- `ent-api` : `discipline_d9.rs`, **25 chemins (27 méthodes)**.

## Tests

`crates/ent-db/src/tests_discipline_d9.rs` (labo) :
- **T1 `d9_harcelement_de_bout_en_bout`** : signalement anonyme d'une élève (accusé, « reçu » seul) ; débit ; file réservée ; nom anonyme caché ; non fondé une fois ; ouverture (CPE refusée, sans référent, parent référent refusés ; source reprise du signalement ; sept étapes ; rattachement unique) ; lecture par la référente seule, journalisée ; double rôle ; dernier référent et suppléant ; étapes ; éloignement (même élève, doublon refusés ; événement sans motif ; consigne ; **messagerie fermée**) ; protection (accord exigé, cible exigée) ; famille de la cible (rien avant l'information, puis ses mesures sans le nom de l'auteur) ; faits établis (date future refusée, une fois) ; clôture bloquée par la suite due, liée par un incident ; transmission (direction seule) ; clôture, figée en base ; point de suivi une fois ; levée de l'éloignement ; aucune sanction créée.
- **T2 `d9_situation_sensible_et_non_information`** : violence sexiste ou sexuelle ouverte par la direction, illisible par l'administrateur, lisible par la référente ; non-information motivée par la direction (CPE refusée, motif vide refusé), information ensuite refusée, vue famille vide ; clôture non confirmée.

## Choix prudents, à confirmer

1. **La direction seule** gère les situations par défaut ; les référents agissent par leur désignation, sans droit propre (la mission « référent harcèlement » du socle 6 n'est pas encore lue pour proposer les référents).
2. Débit : **cinq signalements par compte et par jour**.
3. Anonymat : le compte est gardé (débit, journal), jamais montré aux référents.
4. Une situation sensible n'est lisible que par ses référents et le **profil direction**.
5. Étapes pHARe et leurs échéances préréglées ; un protocole « établissement » part des mêmes étapes.
6. Seule la mesure « aménagement des horaires » est réputée contraindre la cible (accord exigé) ; le changement de classe (DIS-288) n'est pas fait.
7. Point de suivi entre une semaine et six mois après la clôture.

## Ce qui reste hors du lot

1. Écrans Leptos, avis du socle 8 (accusé, consigne, information de la famille), PDF du socle 7.
2. Transmission effective au socle 36 (seulement tracée) ; questionnaires R470 nominatifs (socle 36).
3. Message signalé de la messagerie qui ouvre un signalement (socle 16) ; gel des preuves jointes (socles 7 et 16).
4. Application des éloignements par les socles 5, 10, 41 et 42 (l'événement est publié, les consommateurs restent à écrire).
5. Changement de classe pour protection (DIS-288), recueil par l'adulte de nuit (DIS-294 : le cadre « internat » existe, l'avis du matin non).
6. Fusion d'élèves : les éloignements (`eleve_a_id`, `eleve_b_id`) ne suivent pas une fusion.
7. Conservation (trois ans après la clôture, §21.3) : purge à écrire avec le registre.

## Contre-revue (2026-11-30)

Contre-revue indépendante de D8, D9, D10 et D13 : `/mnt/project-files/revues/13_D8_D13_DISCIPLINE_CONTRE_REVUE.md`.

| Constat | Gravité | Sort |
|---|---|---|
| M1 — un compte qui gère les situations sans le profil direction (l'administrateur par défaut) pouvait ouvrir une situation **non sensible** depuis un signalement de violence sexiste ou sexuelle en saisissant une autre nature, puis lire le récit ; il pouvait aussi le classer « non fondé » | moyen | **corrigé** : la nature du signalement commande ; un signalement sensible exige le profil direction (ouverture et non fondé) et fait la situation sensible ; test dans `d9_situation_sensible_et_non_information` |
| M2 — la suite due contre un auteur (R-DS36) se soldait par un incident où il n'était que témoin ou victime | moyen | **corrigé** : l'incident lié doit le compter comme auteur présumé, rôle en cours ; test dans `d9_harcelement_de_bout_en_bout` |
| F1 — débit des signalements (cinq par 24 h) compté sans verrou : deux envois simultanés peuvent passer à six | faible | noté |
| F2 — `ent_dis_signalement.situation_id` sans clé étrangère (référence circulaire) | faible | noté (écrit par le service seul, sous le même établissement) |
| F3 — `eleve_a_id < eleve_b_id` et fusion d'élèves (déjà au « hors du lot » n° 6) | faible | noté |
| F4 — un lien de suite peut s'ajouter à une situation close | faible | noté (ajout seul, journalisé) |
| F8 — l'information de la famille de la cible part par l'outbox avec `famille: true` : le consommateur du socle 8 devra viser les seuls représentants **communicants** (interdiction de communication) | faible | noté pour le branchement du socle 8 |
