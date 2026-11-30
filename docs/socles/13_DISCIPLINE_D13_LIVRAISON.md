# Socle 13, lot D13 : reprise de l'ancienne génération et sanctions hors ScolIA (livraison)

> **Mise à jour du 2026-11-30 (lot D14)** : la reprise de l'ancienne génération (correspondance, rapport, requalification, classement, action `discipline.reprise.conduire`) est **retirée** avec les anciennes tables, sur décision de Florian ; seul l'enregistrement d'une sanction prononcée hors ScolIA reste. Voir `13_DISCIPLINE_D14_LIVRAISON.md`.

**Date :** 2026-11-30. **Branche :** `claude/project-thread-15wjyk`, à la suite des lots D7, D5, D6, D8, D9 et D10 (même PR 196, empilée sur D4, PR 195). **Statut :** implémenté et testé en local (labo PostgreSQL 16), à relire par Florian ; **pas prêt pilote** (aucun écran Leptos ; la reprise n'a jamais tourné sur des données réelles, ce qui reste hors de notre accès).
**Conception de référence :** `13_DISCIPLINE.md` (ligne D13 du tableau des lots §27.1 ; §26 ; §32 n° 2 ; DIS-274 ; E6, E8 ; Q-DS1 ; R511-14 ; RG-03, DV-02).
**Migration :** **2273** (réservée à D13 par §27.2, vérifiée libre sur les 373 branches distantes le 2026-11-30), ajoutée en fin de `MIGRATIONS` (règle 38, après 2272) ; `MIGRATION_TAG` inchangé.

D11 (mobile, socle 11), D12 (assistance IA, socle 30) et D14 (retrait des anciennes tables, migration 2279 destructive) ne sont pas pris : ils dépendent d'autres socles ou d'une décision.

## Principe

Deux besoins proches. Une sanction **prononcée hors de ScolIA** (année de doublon, élève arrivé avec un historique, décision prise avant la bascule) doit compter pour l'échelle, le sursis et l'effacement, sans qu'aucune pièce ni aucun courrier ne parte (§32 n° 2). Et les données de **l'ancienne génération** (P0, S2-4) doivent passer dans la brique `discipline` sans rien perdre ni rien inventer : on ne reprend **aucune sanction sans catégorie**, on ne **ressuscite** jamais une sanction effacée, on ne touche **aucune** ancienne ligne, et tout ce qui ne se reprend pas tout seul part dans une **file de requalification** pour la direction (§26, E8).

## Ce qui est livré

| Besoin | Livré |
|---|---|
| Sanction hors ScolIA (DIS-274) | Saisie par la direction (`sanctions.prononcer` et profil direction) : élève, catégorie, **autorité** (chef, conseil de discipline, conseil départemental, recteur), date de décision (jamais future, dix ans au plus), modalités (service, durée, début, heures, sursis). Mêmes contrôles qu'une décision prise dans ScolIA ; le chef seul ne prononce pas l'exclusion définitive (R511-14, aussi en base). Une sanction **déjà effaçable** n'est pas enregistrée (elle est effacée en droit). Procédure `hors_scolia` créée et notifiée, faits neutres (« Sanction prononcée hors de ScolIA et enregistrée par la direction. ») ; numéro, échéance d'effacement, journal, événement interne ; les sursis et l'échelle (D4) en tiennent compte. **Aucune pièce, aucun courrier.** |
| Reprise (§26) | Lancée par l'administration ou la direction (`discipline.reprise.conduire`, nouvelle action), **idempotente** et rejouable : une ligne de correspondance par ligne ancienne (`ent_dis_reprise_correspondance`), dans l'ordre incidents, punitions, sanctions, procédures. |
| Incidents | Repris **clos**, l'élève comme auteur présumé ; description reprise (texte neutre si elle manquait). |
| Punitions | Type de reprise inactif (« Punition reprise (ancienne génération) », jamais proposé à la saisie), nature « autre » ; état repris (donnée, effectuée, annulée avec un motif neutre) ; lien vers l'incident repris. L'ancien motif est gardé **en interne** ; la famille lit un motif neutre (R-DS6 : l'ancien motif n'a jamais été relu comme un texte famille). |
| Sanctions | Catégorie connue : reprise comme sanction `hors_scolia` (autorité « chef », ou « conseil » pour l'exclusion définitive), liée à son incident. Sans catégorie, « autre », mesure de responsabilisation sans heures, exclusion temporaire sans durée : **à requalifier**. Effacée dans l'ancienne génération : reprise **effacée** ; signalée si l'effacement était **antérieur à l'échéance** (DV-02). Déjà effaçable : non reprise, signalée. |
| Procédures | Liée à une sanction reprise : pointe la nouvelle sanction. En cours sans sanction : **à requalifier** (elle se réengage dans la procédure D3). Close sans sanction : non reprise, signalée. |
| Rapport | Comptes par table et par statut ; lignes signalées (à requalifier, ou reprises avec une raison) pour la direction. |
| Requalification | La direction saisit la catégorie, l'autorité et les modalités d'une ancienne sanction ; **l'élève et la date de décision sont ceux de l'ancienne ligne** ; une fois. |
| Classement | La direction classe une ligne de la file **sans reprise**, une fois. |

## Points de sécurité

- Toutes les tables sous RLS (`ent_rls_poser`), cloisonnées par établissement ; la correspondance ne se supprime jamais et ne se traite qu'une fois (déclencheur de garde).
- L'autorité d'une sanction enregistrée est figée en base ; la contrainte R511-14 est en base comme dans le code.
- Les anciennes tables ne sont ni modifiées ni supprimées ; aucun `DELETE` (E6).
- La reprise ne lit que l'établissement de la session ; elle ne fabrique aucune décision : ce qui manque part dans la file.

## Code

- `ent-discipline` : `reprise.rs` (contrôle d'une sanction enregistrée, correspondance des anciennes catégories et des anciens états, textes neutres) ; vocabulaire `AutoriteExterne`, `StatutReprise`, `RaisonReprise` ; refus `SanctionDejaEffacee`, `RepriseDejaTraitee` ; événements `discipline.sanction_enregistree`, `discipline.reprise_executee` (hors chronologie famille).
- `ent-auth` : action `discipline.reprise.conduire` (admin, direction) ; `Action::TOUTES` 307 → 308.
- `ent-db` : `discipline_d13.rs` (services `discipline_enregistrer_sanction_for_actor`, `discipline_reprendre_for_actor`, `discipline_reprise_rapport_for_actor`, `discipline_requalifier_sanction_for_actor`, `discipline_classer_reprise_for_actor`) ; `tests_discipline_d13.rs`.
- `ent-api` : `discipline_d13.rs`, **5 chemins** : `POST /discipline/sanctions-enregistrees`, `POST /discipline/reprise`, `GET /discipline/reprise/rapport`, `POST /discipline/reprise/sanctions/{id}/requalification`, `POST /discipline/reprise/{table}/{id}/classement`.

## Tests

`crates/ent-discipline/src/reprise.rs` (règles pures) : échéances (blâme repris, avertissement déjà effacé), date future, compétence du chef, exclusion définitive par le conseil, durée et début d'une exclusion temporaire ; correspondance des anciennes catégories, des états de punition et des procédures ; effacement trop tôt.

`crates/ent-db/src/tests_discipline_d13.rs` (labo) :
- **T1 `d13_sanction_prononcee_hors_scolia`** : refusée à la CPE et à l'administrateur (profil direction) ; date future, sanction déjà effaçable, exclusion définitive par le chef refusées ; blâme enregistré (procédure `hors_scolia`, aucune pièce, aucun courrier, échéance) ; exclusion définitive du conseil ; exclusion temporaire avec durée et début ; autorité figée en base.
- **T2 `d13_reprise_idempotente_et_requalification`** : ancienne génération semée (un incident, deux punitions, quatre sanctions dont une effacée, trois procédures) ; reprise refusée à la CPE ; toutes les lignes reprises ou signalées, puis zéro au second passage ; anciennes lignes intactes ; raisons (catégorie autre, durée manquante, procédure ouverte, effacée avant l'échéance, procédure sans sanction) ; incident clos avec son auteur présumé ; motifs de punition (famille neutre, ancien motif interne) ; blâme lié à l'incident ; sanction effacée restée effacée ; procédure liée ; requalification une fois (l'élève et la date de l'ancienne ligne) ; classement une fois.

## Choix prudents, à confirmer

1. Le texte de l'ancienne décision (motivation) **n'est pas repris** : il n'a jamais été relu au regard de R-DS6 ; la sanction reprise a des faits neutres.
2. L'ancien motif d'une punition est gardé **en interne** ; la famille lit un motif neutre.
3. Les incidents sont repris **clos** : l'ancienne génération ne suivait pas leur traitement.
4. Une ancienne exclusion définitive est attribuée **au conseil de discipline** (le chef seul ne la prononce pas) ; les autres sanctions au chef d'établissement.
5. Une mesure de responsabilisation ancienne part en requalification (les heures, exigées par RG-03, n'existaient pas).
6. Une sanction effacée trop tôt par l'ancienne génération **reste effacée** et est signalée ; on ne la ressuscite pas.
7. Une sanction hors ScolIA se saisit dix ans en arrière au plus.

## Ce qui reste hors du lot

1. Écrans Leptos (saisie d'une sanction hors ScolIA, file de requalification).
2. Anciennes **alertes CPE** (`ent_alerte_cpe`, encore servies par les anciennes routes) et ancienne **commission** (reprise par D8) : non reprises ici.
3. Import d'un historique **Charlemagne** ou d'un autre logiciel : en attente du format d'export.
4. Retrait des anciennes tables et routes (D14, migration 2279, destructive : décision à prendre).

## Contre-revue (2026-11-30)

Contre-revue indépendante de D8, D9, D10 et D13 : `/mnt/project-files/revues/13_D8_D13_DISCIPLINE_CONTRE_REVUE.md`.

| Constat | Gravité | Sort |
|---|---|---|
| E1 — une ancienne sanction **déjà effaçable** (échéance R511-13 IV passée, jamais effacée par l'ancienne génération) était reprise **vivante** (`notifiee`, `efface_le` nul) avec la raison `deja_effacable`, contre la livraison (« non reprise, signalée ») : elle réapparaissait dans le dossier, la vue famille, la synthèse du conseil et l'échelle des sursis jusqu'au passage de la tâche d'effacement ; sa procédure partait « à requalifier » | élevé | **corrigé** : la sanction est notée `ignoree` (`deja_effacable`), sans aucune ligne nouvelle ; sa procédure suit le même sort ; test dans `d13_reprise_idempotente_et_requalification` |
| F10 — la reprise lit les anciennes tables que D14 retire | faible | noté : sur toute base réelle, la reprise (et le traitement de sa file) doit précéder le versement de la migration de D14 |
