# Socle 34 santé, lot S2c « consignes, fiche d'urgence, protocoles, trousses » : livraison

**Conception de référence :** `34_SANTE.md` §9, §10.5, §14.7, §30.9 ; SAN-200 à 217 ; R-S3, R-S4, R-S19, R-S39 (partiel), R-S51 (port) ; CS-34, CS-37, CS-56.
**Migration :** `6412_sante_s2c_consignes_trousses` (dernière de la plage 6410–6412 du lot S2), en fin de tableau (règle 38) ; `MIGRATION_TAG` passe à 6412.

## Ce que fait le lot

| Besoin | Ce que fait ScolIA |
|---|---|
| Dire à l'adulte **quoi faire**, jamais pourquoi (§9.3) | Catalogue fermé de **37 consignes** rédigées comme des instructions (« Repas : servir sans arachide », « En cas de malaise : ne jamais le laisser seul », « Téléphone autorisé pour son suivi : ne pas le confisquer »), dont les ajouts du §9.3 et du §30.9. **Aucun code ni libellé ne nomme une maladie, un médicament ou un organe** : lint R-S4 testé ; la base refuse tout code hors catalogue (test de concordance Rust ↔ 6412). |
| Publier (SAN-200) | Soignant du cercle (infirmier, remplaçante, médecin). Audiences fermées par code : restauration, professeurs, sorties, internat de nuit. Source **manuelle** (motif codé : PAI en préparation, certificat attendu, arrivée récente, mesure temporaire ; **3 mois au plus**, S-184, CS-34) ou **PAI** (PAI actif de l'élève ; la consigne ne survit pas à son PAI). Une seule consigne en vigueur par code et par élève ; une consigne échue du même code est retirée à la republication. |
| Retirer (SAN-201) | Retrait daté, une fois ; l'historique reste au cercle. Aucune autre réécriture ni suppression (déclencheur). |
| Qui lit quoi (§9.1) | **Cercle** : tout, avec la source et l'historique. **AESH** : toutes les consignes des **seuls** élèves qu'il accompagne ce jour (CS-37). **Professeurs** : l'audience « professeurs » de leurs élèves. **Restauration** (gestion ou passage des repas), **sorties**, **internat** : leur audience. Familles et élèves : jamais par ces routes. Toujours sans source. Chaque lecture nominative est tracée avant d'être servie. |
| Liste du jour (SAN-203) | Par audience (`restauration`, `professeurs`, `sorties`, `internat_nuit`, ou `aesh`) : élève, classe, consignes, lieu et état de la trousse. Élèves sortis exclus. **Élèves à fiche protégée retirés** de la liste nominative et seulement comptés (« N autre(s) élève(s) : voir l'infirmerie »). |
| Export pour le prestataire (SAN-205, CS-56) | CSV de l'audience restauration, **validité du jour imprimée**, sans source, neutralisé contre les formules, empreinte SHA-256, `no-store`, tracé, événement `sante.consignes_exportees`. Gestion des repas seulement. |
| Fiche d'urgence v2 (SAN-207) | Cercle, AESH de l'élève, ou personnel ayant `sante.urgence_lire` sur l'élève. **Joignables autorisés seulement** (aucune personne interdite, aucune interdiction de communication, aucune adresse), consignes de l'audience du contexte (classe, sortie, nuit ; accompagnement pour l'AESH), trousses et lieu, « Conduite à tenir : dans la trousse de l'élève » (N-1), numéros 15, 112, 18, 114, consigne générale, **filigrane nominatif** (lecteur, date et heure locales), consigne « direction » si une interdiction ne nomme personne. Tracée. |
| Trousses (SAN-214 à 217) | Élève, collective de premiers secours ou PPMS ; **lieu sans mot médical** (même lint) ; portée par l'élève ; conservation (ambiante, froid) ; péremption ; état (présente, sortie, manquante, retirée : définitif). Chaque changement est journalisé (ajout seul). Inventaire de la trousse collective avec les **éléments manquants codés** (protocole de 2000). Liste de l'infirmerie avec échéance (périmée, à renouveler à J-30, ok, sans date). |
| Péremption (SAN-215) | Passage quotidien : avis **U0** « trousse à renouveler » à la famille (l'élève majeur le reçoit), **une fois par date de péremption** ; dans l'application seulement. Rien si N-1 n'est pas actif. |
| Protocoles (SAN-211 à 213) | Génériques (thèmes sans maladie : malaise, plaie, chute, gêne respiratoire, réaction alimentaire grave…), **versions figées avec empreinte**, **aucun nom d'élève** (refus si un « prénom nom » de l'établissement y figure), **validés par le médecin du cercle seulement**, une fois ; le personnel ne lit que la version validée ; le cercle voit la version en attente. Archivage. |
| Port pour la discipline (R-S51, CS-67) | `sante_consigne_active(etab, eleve, code)` : vrai ou faux, rien d'autre ; une panne remonte en erreur (jamais « pas de consigne »). |

## Défense en base

- 8 tables, RLS posée, clés composites, aucune cascade : `ent_san_consigne`, `ent_san_consigne_audience` (ajout seul), `ent_san_trousse`, `ent_san_trousse_evenement` (ajout seul), `ent_san_trousse_inventaire` (ajout seul), `ent_san_trousse_manque` (ajout seul), `ent_san_protocole`, `ent_san_protocole_version`.
- Codes de consigne, audiences, motifs, natures, états, éléments et thèmes : listes fermées en base.
- Consigne : seul le retrait (une fois) est permis. Trousse retirée : figée. Version de protocole : seule la validation (une fois) est permise.
- Journal des accès : catégories `consignes`, `consignes_export`, `trousses`.

## Routes

`GET /sante/consignes/catalogue`, `POST /sante/consignes`, `POST /sante/consignes/{id}/retrait`, `GET /sante/consignes/du-jour?audience=`, `GET /sante/consignes/export-restauration`, `GET /sante/eleves/{id}/consignes`, `GET /sante/eleves/{id}/fiche-urgence?contexte=`, `GET|POST /sante/trousses`, `POST /sante/trousses/{id}`, `POST /sante/trousses/{id}/inventaire`, `GET|POST /sante/protocoles-v2`, `POST /sante/protocoles-v2/{id}/versions/{v}/validation`, `POST /sante/protocoles-v2/{id}/archive`. Toutes en `Cache-Control: no-store`, fermées en N-0.

## Droits

Aucune nouvelle action : le **cercle de soins** (S1) pour écrire ; pour lire, les actions existantes (`contraintes.lire`, `repas.gerer`/`repas.scanner`, `sorties.gerer`/`sorties.controler`, `internat.lire`/`internat.appel`, `sante.urgence_lire`) et l'affectation AESH du jour.

## Défauts prudents (D-069)

- **Audience R-S39** (« qui a l'élève maintenant ») : approchée par la portée « mes classes » de `contraintes.lire` ; le remplaçant et l'intervenant du jour viendront avec le port de l'emploi du temps.
- **Audiences `periscolaire`, `examens`, `zone_ppms`** (§30.9) : non ouvertes, faute d'action de lecture correspondante.
- **`pas_de_jeune_force`** (« à valider » au §9.3) : non inscrit au catalogue.
- **Consigne tirée d'un certificat** : refusée jusqu'au lot S4 (inaptitudes).
- **Fiche d'urgence** : un encadrant ne lit que l'audience qu'il a (un professeur ne lit pas les consignes de nuit) ; la fiche de sortie complète par participant arrive avec S7-min.
- **Élève à fiche protégée** : retiré des listes nominatives et de l'export (compté seulement) ; ses consignes passent directement par l'infirmerie.
- **Fusion d'élèves** : consignes et trousses restent sur la fiche d'origine (la santé ne suit pas une fusion, SD-16) ; elles **se lisent depuis la fiche conservée** (consignes de l'élève, fiche d'urgence, port de la discipline) et l'infirmerie est **alertée** (`GET /sante/fusions-a-reprendre`) jusqu'à ce qu'elle les republie sur la fiche conservée et les retire de l'ancienne. Les listes du jour et l'export restent par fiche (choix gardé pour la cantine).
- **Une consigne future bloque la publication d'une consigne courante du même code** : retirer l'une pour publier l'autre.
- **Garde « aucun nom d'élève »** des protocoles : « prénom nom » ou « nom prénom » exacts (casse ignorée) ; un prénom seul ou une forme abrégée n'est pas détecté.
- **Reprise MIG-7** : les contraintes héritées (`ent_contrainte_publiee`) et l'ancien registre des protocoles (`ent_sante_protocole`) restent servis par l'UI historique ; leur reprise dans les tables v2 viendra avec MIG-7.

## Contre-revue indépendante (2026-11-30)

| # | Constat | Suite |
|---|---|---|
| 1 | Fiche d'urgence : le paramètre `contexte` donnait à un encadrant une audience qu'il n'a pas (consignes alimentaires lues en « sortie » ou « nuit »). | **Corrigé** : hors cercle et AESH, l'audience du contexte doit être celle du lecteur. Testé. |
| 2 | Listes du jour et export : élèves à fiche protégée visibles du tiers. | **Corrigé** : retirés et comptés (`proteges_caches_conn`). |
| 3 | Élève sorti encore listé, exporté, lu par l'AESH. | **Corrigé** (`date_sortie`). |
| 4 | Lint contournable (forme NFD, racine au milieu du mot, mots manquants). | **Corrigé** : accents combinants retirés, racines « partout » (glyc, allerg…), liste complétée. Testé. |
| 5 | Consigne tirée d'un PAI survivant à la fin du PAI. | **Corrigé** : en vigueur seulement tant que le PAI est actif et non terminé, à chaque lecture. |
| 6 | Panne prise pour « N-1 inactif » (port R-S51, péremptions). | **Corrigé** : seul le refus N-1 vaut inactif ; le reste remonte. |
| 7 | Interdiction sans personne nommée non signalée sur la fiche. | **Corrigé** : consigne « direction ». |
| 8 | Double validation concurrente : erreur générique. | **Corrigé** : verrou du protocole puis relecture de la version et du maximum. |
| 9 | Doubles envois (trousse, version identique). | **Corrigé** : refus. Testé. |
| 10 | Garde « nom d'élève » faible. | **Assumé**, documenté (défauts prudents). |
| 11 | Membre du cercle ayant quitté l'établissement. | **Corrigé** : appartenance exigée. |
| 12 | Avis de trousse par courriel et aperçu de notification. | **Corrigé** : dans l'application seulement. |
| 13 | Consigne échue bloquant la republication. | **Corrigé** (retrait à la republication) ; consigne future : documenté. |
| 14 | Fusion : consignes restées sur la fiche absorbée. | **Corrigé (correctif du 2026-11-30)** : lecture depuis la fiche conservée et alerte de l'infirmerie. Testé. |
| 15 | `no-store` sur les seules réponses export et fiche. | **Corrigé** : toutes les routes du lot. |

## Tests

- Règles pures (`sante_s2c::tests`) : lint R-S4 (catalogue, thèmes, éléments ; NFD, racines internes), concordance catalogue ↔ 6412, publication (3 mois, motif, audiences, PAI, certificat), échéances, contextes, empreinte.
- Labo (`tests_sante_s2c.rs`) : N-0 et hors cercle refusés ; CS-34 ; restauration, professeur, AESH (CS-37), parent ; export CS-56 tracé ; retrait et historique ; port R-S51 ; déclencheurs (réécriture, suppression, code hors catalogue) ; événements sans code ; fiche d'urgence (audience du contexte, conduite, numéros, filigrane, trace, personne interdite retirée, contexte hors audience refusé) ; trousses (lint, doublon, journal, péremption J-30 avec un seul avis, retrait définitif, inventaire) ; protocoles (nom d'élève refusé, validation par le médecin seul et une fois, version en vigueur, version identique refusée, version figée en base, archivage).
