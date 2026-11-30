# Socle 35 (besoins éducatifs particuliers, inclusion) : lot IN0 « correctifs urgents », livraison

**Date :** 2026-11-28. **Branche :** `claude/project-thread-h4n6r7`, partie d'`origin/ENT` (`06333a59`). **Conception :**
`docs/socles/35_INCLUSION.md` (branche `ent-mc0hoe`), §2.2 (défauts DINC-01 à DINC-12), §8 (matrice), §10 (familles),
§12 (IA), §15 (droits et pièges), §21 (MIG-1, MIG-2), §22 (lot IN0), §30.5 (ajouts de la passe personas).
**Migration :** **722** (plage 722–723 attribuée par le coordinateur, vérifiée libre sur toutes les branches distantes le
2026-11-28 ; la plage 2700–2719 de la conception n'est pas utilisée). **723 reste libre** (non consommée).

## Ce qui change

| Défaut | Correctif | Où |
|---|---|---|
| **DINC-01** (élevé) : l'administrateur technique gère l'accompagnement et lit les comptes rendus d'équipe | `accompagnement.gerer` retiré à l'administrateur ; la direction reste seule gestionnaire (voir D-069 ci-dessous) | `ent-auth/src/actions.rs` |
| **DINC-02** (élevé) : `amenagements.lire` à l'échelle de l'établissement pour le secrétariat, le CPE, l'infirmerie, le psychologue et l'administrateur | portée « établissement » réservée à la direction ; le professeur garde « mes classes » ; plus aucune liste « tous les élèves aménagés » hors de la direction | `ent-auth/src/actions.rs` |
| **DINC-03** (élevé) : tout parent au lien actif lit les aménagements | lien **communicant** (actif, aucune interdiction de communication), **autorité parentale**, élève **mineur** à la date de l'établissement (`parent_titulaire_eleve_mineur`) | `ent-db/src/accompagnement.rs` |
| **DINC-04** (élevé) : libellé libre du dispositif servi dans `/eleves/{id}/dossier` à tout le personnel sauf les professeurs | la fiche ne sert **jamais** le libellé ; la nature (PAP, PPS…) n'est servie qu'à la direction et à l'infirmerie ; le suivi d'accompagnement masque le libellé hors gestion ; le libellé est **scellé au repos** (`CHAMPS_CHIFFRES`, valeurs héritées reprises par `rechiffrer_champs_sensibles`) | `ent-db/src/service.rs`, `accompagnement.rs`, `champs_chiffres.rs` |
| **DINC-05** (moyen) : `pai` et `gevasco` rangés parmi les dispositifs | gel : `gevasco` ne s'ouvre plus (`KINDS_DISPOSITIF`), et la base refuse toute nouvelle ligne `pai` / `gevasco` ou tout passage vers ces types (déclencheur de 722) ; lignes existantes conservées jusqu'à IN2 | `accompagnement.rs`, `722` |
| **DINC-07** (registre) : réunions d'équipe classées « emploi du temps » sans marque santé | `ent_equipe_reunion` classée `sante`, marque santé | `ent-db/src/registre_donnees.rs` |
| **DINC-08** (moyen) : clés étrangères simples, `ON DELETE SET NULL` vers le dispositif | clés composées (`etablissement_id`, `eleve_id`) vers l'élève et (`etablissement_id`, `dispositif_id`) vers le dispositif, **RESTRICT** ; posées NOT VALID puis validées ; inscrites à `CONTRAINTES_A_VALIDER` (signal au démarrage si une donnée existante les contredit) | `722`, `migrate.rs` |
| **DINC-09** (moyen) : trace écrite après la lecture ; lectures d'aménagements non tracées | trace **bloquante écrite avant la lecture** pour le suivi d'accompagnement, la lecture des aménagements d'un élève par un tiers (personnel ou parent ; pas l'élève lui-même) et la liste « mes élèves aménagés » ; garde de lecture massive (R-INC34) : au-delà de 30 élèves, seconde trace `mes_amenagements_massive`, sans refus | `accompagnement.rs` |
| Garde IA (R-INC19, « IA sans 35 ») | le copilote reconnaît les questions sur les besoins particuliers (sigles PAP, PPS, PPRE, ULIS, AESH, MDPH… en mots entiers ; aménagement, tiers-temps, handicap, trouble…) **avant toute autre intention** et refuse sans aucune lecture, quel que soit le rôle | `ent-db/src/copilote.rs`, `service.rs` |
| Seed sans trouble | vérifié : le seul dispositif de la graine est « Plan d'accompagnement personnalisé » (aucun nom de trouble) ; inchangé | `ent-db/src/seed.rs` |

## Décisions prises par défaut (D-069)

1. **La direction garde `accompagnement.gerer`** (la conception prévoit « lecture seule pour la direction » et la gestion au
   référent) : le rôle de référent n'arrive qu'en IN1 ; retirer la gestion à la direction dès IN0 laisserait l'établissement
   sans gestionnaire. À revoir en IN1 (droits fins, référents).
2. **La direction lit encore les comptes rendus d'équipe** (Q-INC25 : seulement si elle y participe) : les participants
   n'existent qu'en IN5. L'administrateur technique, lui, ne les lit plus.
3. **Infirmerie** : elle perd la liste d'établissement et la lecture par élève des aménagements (matrice §8.1 : « — ») mais
   garde le suivi d'accompagnement par élève (droit santé, existant), sans libellé libre ni compte rendu, et la nature du
   dispositif dans la fiche (avis du médecin). L'ouverture d'un PAP par l'infirmerie (DINC-11, faible) reste en IN2.
4. **CPE** : la matrice lui donne une « pastille » sans nature ; la pastille n'existe pas encore (IN3) : en IN0, le CPE ne lit
   ni la nature ni les aménagements.
5. **Pas de table `ent_inc_acces`** : les traces vont dans `ent_journal_modif` par `tracer_acces_sensible`, déjà bloquante et
   transactionnelle depuis le socle 27 (RG-D01) ; un journal propre au socle arrive avec IN1 (`inclusion.journal.lire`).
6. **Majorité** : jugée au jour de l'établissement (`ent_aujourdhui_etab`) ; l'élève majeur lit les siens ; la réouverture
   d'un accès par l'élève majeur (R-INC8, R-S13) est hors IN0.

## Tests

`ent-db/src/tests_inclusion_in0.rs` (feature `labo`, base locale) :
- `in0_matrice_personnel_qui_voit_quoi` : administrateur (aucune route, ni ouverture, ni révision, ni liste), secrétariat,
  CPE, psychologue, comptabilité (ni liste, ni lecture par élève, ni suivi), infirmerie (pas de liste, suivi sans libellé),
  direction (liste complète, libellé en clair), professeur (ses élèves seulement, ni nature ni libellé).
- `in0_familles_titulaires_d_un_mineur_seulement` : titulaire oui, parent d'un autre enfant non, parent sans autorité non,
  second titulaire oui, interdiction de communication active non puis levée oui, élève majeur : parents non, élève oui.
- `in0_fiche_eleve_sans_libelle_ni_nature_hors_cercle` : `/dossier` de neuf profils ; libellé jamais servi ; nature servie à
  la direction et à l'infirmerie seulement.
- `in0_traces_de_lecture_et_libelle_scelle` : une trace par lecture (professeur, parent, direction), aucune trace sur un
  refus, libellé scellé en base, absent du journal et des événements.
- `in0_migration_gel_restrict_et_cles_composees` : `pai` / `gevasco` refusés à l'insertion et au changement de type,
  dispositif non supprimable sous ses aménagements, élève ou dispositif d'un autre établissement refusés, six clés validées.
- `in0_copilote_refuse_les_besoins_particuliers` : refus sans données pour la direction, le professeur et le CPE.
- `in0_registre_et_champs_chiffres` (sans base) ; `copilote::tests::besoins_particuliers_toujours_refuses` (sans base).

Tests existants réalignés : `scenarios::documents_pap_grant_circuit` (le secrétariat ne lit plus la nature du PAP dans
la fiche ; la direction oui, sans libellé) ; `ent-api/tests/separation.rs` (spécifications `amenagements` et
`accompagnement` : l'administrateur, le secrétariat, le CPE, l'infirmerie et le psychologue sortent de la lecture
d'établissement des aménagements ; l'administrateur sort du suivi).

## Compteurs (règle 28)

Tables avec RLS : inchangé (aucune table) ; registre des données : inchangé en nombre (une table reclassée) ;
`CHAMPS_CHIFFRES` **+1 colonne** ; `Action::TOUTES` inchangé ; routes inchangées ; liste de `migrate.rs` **+1** (722, en fin
de tableau) ; `CONTRAINTES_A_VALIDER` **+6** ; `MIGRATION_TAG` inchangé (3808) ; `migrations_versees.txt` non touché.

## Restes pour IN1 et suivants

Droits fins `inclusion.*` et alias, référents et invités (IN1) ; dossiers à versions, avis, signatures, reprise de `pai` et
`gevasco` (IN2) ; pastille et mesures par séance (IN3) ; AESH liée à l'agent (IN4, DINC-06) ; participants des réunions
(IN5, DINC-07 sur le fond).

## Livraison (2026-11-29)

Validation locale (Rust 1.99.0, PostgreSQL 16 local, base neuve `ent_ci_test`) :
- `cargo test -p ent-auth` : 64 sur 64 verts.
- `ent-db` (feature `labo`) : les 7 tests IN0, `tests_sante` complet, `copilote`, `registre`, `m5_aucune_contrainte_attendue…`
  verts ; `scenarios::documents_pap_grant_circuit` vert après réalignement. Un passage de la suite `ent-db` à 4 fils (1 650
  tests environ, arrêté faute de temps) a montré 14 échecs : rejoués à un fil (comme la CI), 13 sont verts (concurrence
  entre fils, pas ce lot) et le 14e était le scénario réaligné ci-dessus. La suite complète est laissée à la CI.
- `ent-api/tests/separation.rs` réaligné mais **non exécuté en local** (CI).
- Clippy à zéro avertissement sur les 3 commandes de la CI ; `cargo metadata --locked` dans `ent-rust/web` : OK.

## Contre-revue (2026-11-30)

Rapport : `revues/35_IN0_INCLUSION_URGENTS_CONTRE_REVUE.md` (tête relue `53dedd48e`). Verdict : versable après
correctifs ; aucun élevé, deux moyens corrigés sur la branche, six faibles notés. Migration 722 inchangée.

| Constat | Sort |
|---|---|
| **M1** `eva_v4_amenagements_evaluation_for_actor` ouvrait les aménagements de toute l'évaluation à `notes.corriger`, que l'administrateur détient : chemin de côté de DINC-01/02 | corrigé : `notes.corriger` n'ouvre la vue entière qu'avec `amenagements.lire` d'établissement (direction) ; professeur du cours et AESH inchangés |
| **M2** minorité jugée par la seule date de naissance : les parents d'un élève **émancipé** lisaient ses aménagements | corrigé : `ent_internat_eleve_majeur` (majorité, émancipation, tutelle, précision de la date), même règle que l'internat et la santé (socle 34 S0) |
| F1 interdiction de communication seule (S0 : toute interdiction) ; F2 traces `amenagements_eleve` / `dossier_accompagnement` / `mes_amenagements` lisibles d'`audit.lire` ; F3 pas d'`exiger_eleve_visible` (préexistant) ; F4 date de naissance inconnue = mineur ; F5 trace sur liste vide ; F6 libellé scellé dans les exports génériques (supposé) | notés, IN1 et suivants |

Tests ajoutés : `tests_inclusion_in0::in0_contre_revue_emancipation_ferme_l_acces_des_parents` ;
`tests_evaluations_v4::v4_ce35_37_amenagements_visibles_du_professeur_et_de_l_aesh_sans_donnee_de_sante` complété
(administrateur refusé, direction servie).

Intégration avec la PR 190 (S0) : conflit attendu sur la section `dispositifs` de `get_dossier_for_actor` et sur
`modele_par_defaut` ; garder l'intersection (Direction et Infirmerie, module santé actif, libellé jamais servi).
