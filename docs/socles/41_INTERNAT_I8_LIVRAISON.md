# Socle 41 « Internat » — palier I8 « Rentrée et installation » : livraison

Branche `claude/project-thread-s808i4` (base `origin/ENT` 06333a59, PR en brouillon vers `ENT`). Conception : `docs/socles/41_INTERNAT.md` §8.3, §8.4, §15, §18.1, §19.2 (INT-108, INT-109), §19.11 (INT-220 à INT-229), §24, §30.2 (INT-265) ; CIT-43 ; NI-44 à NI-48 ; DI-07. Niveau : **implémenté, testé en local** ; ni validé, ni prêt pilote. Frontend non touché (règle 27).

Choix du palier : dans l'ordre recommandé du socle (§25.2 : I0 → I1 → I2 → I3 → I5 → I10 → I8 …), I5 est en PR (184) et **I10 (mobile surveillant) dépend d'I5**, non versé ; I8 ne dépend que d'I1 (versé). Aucune branche ni PR ne portait I8 le 2026-11-28.

## 1. Ce qui est fait

| Domaine | Livré |
|---|---|
| Migrations | **711** (campagne d'installation, jours, créneaux fermés, réservations) et **712** (vœux de cohabitation, séparations demandées, clôture d'année). 7 tables, RLS, `BEFORE TRUNCATE`, clés composites, suppression interdite ou ajout seul. Aucune fonction nouvelle. |
| Campagne (INT-220) | une par année scolaire ; titre, lieu, durée du créneau (5 à 240 min), familles par créneau (1 à 50), fenêtre de réservation, jours et heures **murales**, créneaux fermés. Reconfiguration refusée si une réservation confirmée perdrait son créneau (supprimé, fermé) ou dépasserait la nouvelle capacité. |
| Créneaux (INT-221) | calculés (pas de la durée, jamais au-delà de la fermeture ni de minuit), places restantes ; **aucune donnée personnelle** dans la vue famille. |
| Réservation (INT-222, INT-223, DI-07) | **POST authentifié seul** ; élève du socle 2 inscrit **interne à la rentrée** de l'année (régime daté, R-IT1) ; compte **titulaire** (règle commune `titulaire_pour_tx` : autorité parentale, garde, interdictions de remise, règle M-A), ou élève majeur lui-même, ou responsable de l'internat (famille sans compte, hors fenêtre : `par_l_internat`). Capacité sous verrou de la campagne ; une réservation confirmée par élève (index unique). Fichier **`.ics`** (UTC calculé avec le fuseau de l'établissement, rappel la veille par `VALARM`, aucun nom d'élève). |
| Déplacement, annulation (INT-224) | le déplacement annule l'ancienne et la chaîne (`remplacee_par`) dans la même transaction ; annulation datée par la famille ou l'internat ; jamais de suppression. Un compte sans qualité reçoit « introuvable ». |
| Vœux (INT-225) | trois au plus, par rang, remplacés en bloc (retrait daté) ; réciprocité calculée ; **lus du seul responsable** (`internat.gerer`), lecture journalisée. |
| Séparations | paire normalisée par année, sans motif ; retrait daté. |
| Répartition (INT-108) | **calcul déterministe, jamais stocké** (§18.1 : le solveur décide). Dur : public de la chambre (R-IT11) sauf dérogation, accessibilité demandée, interdictions de contact sans dérogation (R-IT12), séparations, lits libres et capacité de la chambre. Souple : vœux mutuels (la paire loge ensemble si une chambre le permet, sinon chacun seul), même niveau, chambre entamée d'abord, chambre accessible gardée. Raisons codées par place (`public`, `voeu_mutuel`, `meme_niveau`, `accessibilite`), non placés avec raison (`sexe_inconnu`, `aucune_chambre_compatible`, `capacite_epuisee`). |
| Acceptation | **chambre par chambre, tout ou rien** ; chaque place repasse par l'affectation commune (`affecter_tx` : régime, public, dérogations, interdictions, lit libre, verrou de la chambre, R-IT10) et par les séparations ; motif `rentree`, début à la date de rentrée. |
| Reconduction (INT-226, CIT-43) | liste des réinscrits internes ayant eu un lit l'année précédente, lit encore libre ou non ; **confirmation explicite** (S-4116) ; une affectation encore ouverte est close la veille de la rentrée dans la même transaction ; même lit. |
| Capacité (INT-109) | port `capacite_internat_tx` pour le socle 3 (R-I15) et route de lecture : lits actifs, occupés, libres à une date, par `filles`, `garcons`, `pmr`. |
| Tableau de rentrée (INT-265, partiel) | par interne de l'année : chambre et lit à la rentrée, créneau d'installation, nombre de vœux, réinscrit ou non ; compteurs. |
| Clôture d'année (INT-229) | confirmation explicite ; chaque affectation ouverte commencée au plus tard le dernier jour de l'année prend fin ce jour-là (**possible dès juin** : l'élève reste logé jusqu'à cette date, et la répartition de la rentrée voit son lit libre) ; séjours resynchronisés depuis le régime (R-IT1, jamais fermés à la main) ; une clôture par année, rejeu sans effet ; verrou consultatif. |
| Droits | **aucune action nouvelle** (`Action::TOUTES` inchangé) : `internat.gerer` pour le responsable, `internat.lire` pour la capacité et les créneaux ; familles par la qualité de titulaire. |
| API | 15 chemins (`ent-api/src/internat_rentree.rs`), session obligatoire, vérifiés « sans session » (401). |
| Événements | `internat.installation_configuree`, `_reservee`, `_annulee`, `internat.annee_close` (identifiants, dates, compteurs ; jamais de nom) ; les affectations de rentrée et les fins d'année publient l'événement existant `internat.affectation`. |

## 2. Choix par défaut (D-069)

- **Rentrée** = `date_debut` de l'année scolaire visée ; **fin d'année** = `date_fin` de l'année close.
- **Interne de l'année** : régime daté « interne » à la date de rentrée (socle 2), à défaut de période le régime de la fiche ; l'interne externé n'est pas concerné.
- **Vœux** saisis par le responsable (depuis le formulaire papier ou du socle 18, non livré) ; l'élève ne saisit pas lui-même dans ce palier.
- **Séparations** traitées comme une contrainte **dure** de la proposition (la conception la classait « souple ») : prudence, le responsable peut la retirer.
- **Niveau** lu de la classe de la fiche (`ent_eleve.classe`), faute de port du socle 5 pour la classe de l'année suivante.
- **Accessibilité** : liste d'élèves fournie par le responsable à la demande de proposition ; aucun aménagement du socle 35 n'est lu.
- **Réservation par l'internat** permise hors fenêtre (famille sans compte), jamais pour un créneau passé ni au-delà de la capacité.
- **Fenêtre de réservation** close au plus tard le dernier jour d'installation ; jours d'installation au plus 120 jours avant la rentrée.

## 3. Tests

- **3 tests purs** (`ent-db/src/internat_rentree.rs`, module `tests_purs`) : calcul des créneaux (fermés, débordement, minuit), solveur (public, vœu mutuel, déterminisme, incompatibilité, accessibilité, dérogation, raisons).
- **6 tests sur base** (`ent-db/src/tests_internat_i8.rs`) : cycle de réservation (capacité, créneau fermé ou inventé, parent d'un autre enfant, déplacement chaîné, vue famille sans nom, `.ics`, annulation, fenêtre, réservation par l'internat, créneau passé, liste du responsable, élève non interne) ; reconfiguration gardée ; vœux, séparations, proposition déterministe, acceptation (motif, séparation revérifiée, public revérifié), tableau ; reconduction explicite, clôture (dès juin, rejeu), capacité ; gardes SQL ; droits.
- Garde de l'API : toutes les routes du palier sans session → 401 (`ent-api/src/tests_internat.rs`).

## 4. Compteurs (règle 28)

`Action::TOUTES` inchangé ; RLS **+7** ; registre des données **+7** tables ; `SOURCES` / `NOMS_SOURCES` 77 → 78 (`internat_rentree.rs`) ; `MIGRATION_TAG` inchangé (3808) ; événements +4 ; `TABLES_ELEVE` **+2** (`ent_internat_installation_reservation`, `ent_internat_voeu_cohabitation`, toutes deux « reste » : rendez-vous et vœux pris pour une fiche restent sur elle à la fusion). **Conflit attendu avec la PR 184 (I5)** sur les mêmes lignes de compteurs (`SOURCES` 77 → 78, somme RLS, fin de `migrate.rs`) : au versement du second, recalculer (78 → 79, RLS + 2 + 7).

## 5. Non fait, écarts, limites

- **États des lieux et clés (INT-227, INT-228)** : socle 44 non livré ; rien n'est simulé.
- **Lien nominatif à usage unique** pour une famille sans compte (§15) : non ; le responsable réserve pour elle.
- **Rappel la veille** par avis du socle 8 : seul le rappel du fichier `.ics` existe ; pas de veille planifiée (elle toucherait la veille commune d'I5).
- **Moteur de créneaux du socle 19** : absent, le palier utilise le sien (Q-IT26).
- **Étiquettes de porte (INT-264)**, **ouverture de l'année suivante dès juin dans ScolIA (INT-266, avec I11)**, explication en langage naturel (I13) : non.
- **Écrans** (web Leptos, applis) : non (règle 27) ; l'API est prête.

## 6. Correctifs de la contre-revue (2026-11-28)

Contre-revue : `revues/INTERNAT_I8_RENTREE_INSTALLATION_CONTRE_REVUE.md` (dossier du projet). Correctifs C1 à C5 appliqués, sans migration :

- **E1 (C1)** : la clôture d'année est refusée avant le début de l'année visée et après le début d'une année postérieure (au-delà, les affectations se terminent une à une, au départ réel) ; l'`UPDATE` pose `modifie_le`.
- **E2 (C2)** : la reconduction « même lit » applique les séparations demandées (requête commune `separation_dans_chambre_tx`, partagée avec l'acceptation).
- **M1 (C3)** : la capacité compte par chambre `max(lits occupés, affectations couvrant la date)`, plafonné aux lits actifs (une affectation héritée sans lit occupe une place) ; la chambre fermée sans dates est exclue, comme dans la répartition.
- **M2 (C4)** : acceptation et reconduction reçoivent l'instant du serveur et sont refusées une fois la rentrée passée (pas d'affectation rétroactive).
- **M5 (C5)** : le tableau de rentrée marque `a_reconduire` l'interne logé par la seule affectation de l'an dernier encore ouverte ; il ne compte pas dans `loges` (compteur `a_reconduire` ajouté).
- Tests ajoutés : clôture tardive et d'année future, reconduction avec séparation (rien n'est écrit), acceptation et reconduction après la rentrée, capacité avec une affectation sans lit, compteurs du tableau.

Restent ouverts (décision ou autre socle) : M3 (clôture anticipée et changements de chambre de fin d'année), M4 (séparations et vœux à la fusion de fiches, socle 2), et les faibles F1 à F13.
