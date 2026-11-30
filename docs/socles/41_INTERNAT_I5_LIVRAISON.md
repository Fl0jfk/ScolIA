# Socle 41 « Internat » — palier I5 « Sécurité de nuit » : livraison

Branche `claude/project-thread-d9wtyp` (base `origin/ENT` 06333a59, PR en brouillon vers `ENT`). Conception : `docs/socles/41_INTERNAT.md` §5.5, §12.1, §19.8 (INT-122, INT-127, INT-196 à INT-199, INT-215), §20 (R-IT6, R-IT27, R-IT28, R-IT30, R-IT38, R-IT42), §24. Niveau : **implémenté, testé en local** ; ni validé, ni prêt pilote. Frontend non touché (pas d'écran Leptos dans ce palier, règle 27).

**Choix du palier** : la file détaillée n'avait pas été remise à jour depuis le 26-11 ; I5 est le lot suivant de l'ordre recommandé du socle 41 (§25.2 : I0 → I1 → I2 → I3 → **I5** → I10…), il fait partie du parcours minimal de la rentrée 2027, et il ne touche aucune table des PR ouvertes 165 à 182 ni du lot V16.

**Environnement des tests** : PostgreSQL 16 local, base neuve `ent_i5_test`, `ENT_EXIGER_BASE=1`, `ENT_ENV=test`, Rust 1.99.0, `--locked`. Aucun test ne dépend de l'heure réelle : chaque commande `*_a` reçoit son instant ; nuit fixe du samedi 28 mars 2026 (changement d'heure), banc du lot I2.

## 1. Ce qui est fait

| Domaine | Livré |
|---|---|
| Migration | **710** `internat_i5_securite` : `ent_internat_exercice` (ajout seul, correction par remplacement motivé), `ent_internat_exercice_rappel` (rappel émis une fois). RLS, `BEFORE TRUNCATE`, clés composites. Aucune fonction nouvelle. |
| Présents de nuit (INT-196, R-IT27) | `GET /internat/securite/presents[?batiment_id=]` : en un geste, par bâtiment et par zone, horodatée. État de chaque élève depuis le **dernier fait de présence de la nuit, tous appels confondus** (un appel « rassemblement » d'I2 sert donc au comptage d'une évacuation) : `present`, `a_chercher` (attendu non pointé ou pointé absent), `hors_internat` (parti, en activité, retard annoncé), `infirmerie`, `couvert` (retiré de l'attendu, à ne pas chercher ; motif public, « santé » → « excusé »). Compteurs par zone et au total. Lecture journalisée (`presents`), événement `internat.presents_produits` en compteurs seulement. |
| Liste imprimée (INT-122, R-IT42) | `GET /internat/securite/presents-prevus/pdf[?batiment_id=]` : attendu calculé de la nuit par bâtiment, zone, chambre, lit ; « À détruire le » lendemain ; aucun texte de santé ; élève protégé = « Élève protégé », retrouvé par son lit. Contenu testé avant rendu (le PDF encode son texte en glyphes). |
| Port PPMS (INT-199) | `presents_par_zone_ppms_a` (appel système, socle 14) : présents et élèves à chercher par zone, **identifiants seulement**. |
| Exercices (INT-197, R-IT28) | `POST /internat/securite/exercices` : bâtiment d'hébergement (au moins une zone d'internat), type `evacuation` / `confinement` / `alerte_reelle`, heure (jamais dans le futur, 30 jours au plus après coup), durée (1 s à 4 h), observations (2000 caractères, mots de santé refusés). « De nuit » calculé sur l'heure murale (21 h à 7 h). Attendus du bâtiment calculés pour un exercice de nuit ; présents comptés depuis l'appel « rassemblement » de la même nuit qui couvre le bâtiment, ou saisis (jamais les deux). Correction : `remplace_id` + motif, l'ancienne ligne reste lisible, marquée `remplace` ; une ligne déjà corrigée ne se corrige plus. `GET …/exercices[?du=&au=]`. Événement `internat.exercice_enregistre` sans texte libre. |
| Export du registre | `GET /internat/securite/exercices/csv` : lignes effectives (non remplacées), heure murale, en-tête « ne remplace pas le registre de sécurité (CCH R. 123-51) », champs entre guillemets et **formules de tableur neutralisées** (`=`, `+`, `-`, `@`). Lecture journalisée (`registre`). |
| Rappels (INT-198) | `GET /internat/securite/exercices/a-faire` : par bâtiment d'hébergement et pour l'année scolaire du jour, « exercice d'évacuation de nuit dans le mois qui suit la rentrée » et « deux exercices d'évacuation de nuit dans l'année » (`fait`, `a_faire`, `en_retard`). Veille branchée dans la tâche planifiée des sorties (`internat_sorties_tache`, chaque minute) : `internat.exercice_a_faire` **une seule fois** par bâtiment, année et motif ; avis aux responsables de l'internat par le consommateur existant `i4.internat_alertes` (texte fixe, jamais regroupé). |
| Fiche de nuit (INT-127, INT-215) | `GET /internat/eleves/{id}/fiche-nuit` : chambre, lit, zone, bâtiment, statut dans l'attendu ; numéros des titulaires joignables (fonction d'I2, jamais d'adresse, masqués par prudence pour un élève protégé) ; « ne pas laisser sortir avec » (interdictions actives de remise, visite ou contact) **sans motif ni fondement** ; consigne « santé non gérée dans ScolIA, se référer au classeur de l'infirmerie » (D-034). Élève non hébergé cette nuit : introuvable. Lecture journalisée (`fiche_nuit`). |
| Droits | 1 action : `internat.securite` (287 au total), portées établissement et désignés ; défaut : administration, direction, CPE. Présents et liste imprimée : `internat.securite` **ou** `internat.appel` (le surveillant de nuit) ; fiche de nuit : `internat.lire`, `internat.appel` ou `internat.securite` ; saisie et export des exercices : `internat.securite` à portée établissement. Professeur, infirmerie, psychologue, comptabilité, familles, élèves : aucun. |

## 2. Tests (base locale)

- `ent-db` `tests_internat_i5` (13 tests) : cycle des présents (couverts, motif santé neutre, compteurs par zone, journal, événement sans nom), dernier fait tous appels confondus, filtre de bâtiment, portée restreinte (présents et fiche), refus sans droit et isolation entre établissements, port PPMS, PDF (« à détruire le », aucun motif santé, élèves et zones), exercice avec rassemblement (de nuit, attendus, écart) et correction en ajout seul, refus (type, futur, 30 jours, durée, santé, motif seul, appel non « rassemblement », double comptage, bâtiment sans internat, droits), exercice de jour, CSV, obligations et rappels uniques, fiche de nuit (santé non gérée, interdit sans motif, non-interne introuvable), gardes SQL (UPDATE, DELETE, TRUNCATE).
- Tests unitaires de `internat_securite.rs` : état d'un élève, nuit de 21 h à 7 h, échéances, CSV.
- `ent-api` : les 8 nouvelles routes ajoutées au test « aucune route sans session » (401) ; `SOURCES` / `NOMS_SOURCES` +1.

Résultats chiffrés : voir la section « Vérifications » de la PR.

## 3. Compteurs (règle 28)

`Action::TOUTES` 286 → 287 ; RLS `tests_rls.rs` +2 ; registre des données +2 tables (`vie_pratique`, non personnelles : aucune colonne d'élève) ; `TABLES_ELEVE` inchangé (aucune colonne d'élève) ; `SOURCES` / `NOMS_SOURCES` 77 → 78 (`internat_securite.rs`) ; événements +3 (`internat.presents_produits`, `internat.exercice_enregistre`, `internat.exercice_a_faire`) ; `MIGRATION_TAG` inchangé (3808) ; tableau de `migrate.rs` +1 (710, en fin).

## 4. Choix par défaut (D-069), à relire quand tu veux

1. **De nuit** = heure murale de 21 h à 7 h.
2. Un exercice se saisit au plus **30 jours** après coup.
3. Seule une **évacuation de nuit** compte pour les deux obligations ; un confinement ou une alerte réelle est tracé mais ne remplace pas l'exercice (§5.9.1 : le texte exact de l'article R 33 reste à lire).
4. Rappel du premier exercice **14 jours après la rentrée** s'il n'est pas fait ; rappel des deux exercices de nuit **5 mois après la rentrée**. Une seule fois chacun.
5. La rentrée est la date de début de l'année scolaire (socle 5) qui contient le jour.
6. Le surveillant (`internat.appel`) peut produire les présents et la liste imprimée sans le droit `internat.securite` : c'est lui qui est là la nuit.

## 5. Non fait, écarts, limites

- **Consignes de santé de l'audience « internat »** (socle 34) : le socle santé n'a pas cette audience ; tant que le mode santé est désactivé (D-034), la fiche affiche la consigne fixe et **ne recueille rien en remplacement** (R-IT6). Le mouvement de premiers secours (INT-216) et « peut regagner l'internat » (INT-217) attendent le socle 34 ; « absent : santé » (INT-218) existe déjà (retrait `sante` d'I2).
- **Alerte** (INT-195, INT-261) : déjà couverte par l'événement de nuit « critique » d'I4 (`internat.alerte`, jamais regroupée) ; pas de route dédiée « surveillant en difficulté » sans élève dans ce palier.
- **Hors ligne** (R-IT42) : la liste imprimée sert de secours ; la liste et la fiche hors ligne relèvent du lot I10 (mobile surveillant).
- **Impression automatique à la clôture du soir** : non ; le PDF se produit à la demande (le réglage `impression_presents` d'I1 n'est pas encore lu).
- Photo de l'élève sur la fiche de nuit : non (aucune photo exposée par le socle 2 à ce jour).
- Pas d'écran Leptos (règle 27).
- La plage de conception 2830 étant consommée par les suites d'I4, I5 prend 710 (plage confiée par le coordinateur).

## 6. Contre-revue (`revues/INTERNAT_I5_SECURITE_NUIT_CONTRE_REVUE.md`, dossier du projet)

Verdict de la revue : versable après correctifs (deux élevés, sept moyens). Correctifs dans `6b0f37cc2`, sauf E2
(commit suivant). Sans migration.

| Réf. | Sort | Preuve |
|---|---|---|
| **E1** liste et papier tronqués sans le dire pour une portée restreinte | **corrigé** : compteur `hors_portee` par zone et total, `portee_restreinte`, ligne « Liste limitée à votre portée » sur le papier | `c1_portee_restreinte_compte_les_hors_portee` |
| **E2** présent puis parti (portail, absence partie, sortie de groupe, retrait posé dans la nuit) resté « présent » | **corrigé** : pour un élève retiré, le départ connu le plus récent (sortie ou absence `depart_effectif`, `parti_le` de groupe, `cree_le` d'un retrait de la nuit) postérieur au dernier pointage l'emporte : couvert ; un pointage postérieur garde « présent » | `internat_securite.rs` (`lignes_presents_tx`) ; `e2_present_puis_parti_couvert_et_retire_revenu_present` |
| M1 rassemblement de tout l'internat compté contre un bâtiment, écart écrêté | **corrigé** : comptage sur les élèves du bâtiment, écart signé | `c2_rassemblement_compte_le_seul_batiment_et_ecart_signe` |
| M2 protégé nommé sur le papier quand l'imprimeur voit les noms | **corrigé** : tout protégé masqué sur le papier | `c3_pdf_masque_tout_eleve_protege` |
| M3 interdiction invisible de minuit à midi le jour de sa prise d'effet | **corrigé** : interdiction du lendemain visible dès la nuit | `c4_interdiction_du_lendemain_sur_la_fiche_de_nuit` |
| M4 port PPMS sans les élèves à l'infirmerie | **corrigé** : `infirmerie` par zone | `ppms_identifiants_par_zone` |
| M5 impression du soir non garantie, papier sans numéro d'urgence | **partiel** : numéros d'urgence et conduite sur le papier (corrigé) ; l'obligation d'impression chaque soir (rappel « liste non imprimée ») reste une **décision** (heure, destinataire), voir §5 | `internat_securite.rs` (`intro` du PDF) |
| M6 attendu d'un exercice saisi après coup recalculé à la saisie | **décision**, non tranchée : figer les attendus à l'instant de l'exercice ou afficher les deux chiffres. Défaut actuel : attendus de la nuit au moment de la saisie (à lire avec prudence pour une saisie tardive) | — |
| M7 élève sans chambre perdu au filtre de bâtiment | **corrigé** : gardé sous « Sans chambre connue », bâtiment strict pour les attendus d'exercice | `c7_sans_chambre_garde_au_filtre_de_batiment` |
| F2 PDF mis en cache | **corrigé** : `no-store` | `ent-api/src/internat_securite.rs` |
