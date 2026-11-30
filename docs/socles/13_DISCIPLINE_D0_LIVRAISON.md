# Socle 13, lot D0 : correctifs urgents de la discipline (livraison)

**Date :** 2026-11-28. **Branche :** `claude/project-thread-rbthxa`, partie de `origin/ENT`. **Statut :** implémenté et testé en local (labo), à relire par Florian ; pas prêt pilote tant que les écrans (D1) ne sont pas repris.
**Conception de référence :** `docs/socles/13_DISCIPLINE.md` (branche `ent-socle-13-conception`, §27.1 et ligne D0 du tableau des lots), défauts DV-01 à DV-12 et DV-14.
**Migrations :** **714** et **719** (attribuées par le coordinateur pour ce palier et vérifiées libres sur toutes les branches distantes le 2026-11-28). La plage 2260–2279 de la conception n'est pas utilisée par ce lot.

## Ce qui change (faits)

| Défaut | Correctif livré |
|---|---|
| DV-01 : CPE et secrétariat prononcent et annulent des sanctions sans procédure | `sanctions.prononcer` réservé à la direction (`roles.rs`, modèles d'`actions.rs`) ; `POST /eleves/{id}/sanctions` exige `procedure_id` d'une procédure **décidée** du même élève (409 sinon) ; nouvelle route `POST /vs/procedures/{id}/sanction` ; une sanction par procédure (index unique en base) ; date de la sanction = date de la décision. L'ancien chemin interne `prononcer_sanction` reste sans contrôle d'accès pour le seed et la reprise. |
| DV-02, DV-03 : effacement faux, jamais déclenché, paramétrable | Table R511-13 IV codée (`discipline_d0::echeance_effacement`) : avertissement fin de l'année N, blâme et mesure de responsabilisation fin de N+1, exclusions temporaires fin de N+2 ; paramétrage supprimé (`PUT` de la règle : 410) ; tâche horaire idempotente dans `ent-api` (`discipline_effacement_tache`, jour métier de chaque établissement, paquets de 200) ; catégorie obligatoire (`NOT NULL DEFAULT 'autre'`), `autre` jamais effacé ni prononçable, file `GET /vs/sanction-types/a-requalifier`. |
| DV-04 : effacement partiel | Effacement en profondeur dans une transaction : note, description de l'incident lié, motif de punition, faits et décision de la procédure, motifs et textes du dossier de commission, corps des SMS ; chronologie filtrée (sanction effacée, et annulée pour la famille) ; registre sans texte `ent_dis_effacement` (ajout seul) avec **rejeu** : une sanction inscrite au registre et retrouvée non effacée (restauration de sauvegarde) est effacée de nouveau. `GET /vs/effacements` pour la direction. |
| DV-05 : pas de contradictoire | `informe_le` (`POST /vs/procedures/{id}/information`, texte avec faits, délai, assistance, consultation du dossier et **droit de se taire**) ; décision du chef au plus tôt le lendemain du 2ᵉ jour ouvrable (lundi–samedi hors fériés) ; délai de convocation du conseil de 5 à 60 jours (CHECK), compté depuis la **remise**, mode (`recommande`, `main_propre`) et date de remise exigés (CHECK). |
| DV-06, DV-14 : fuite vers les familles | Vue famille et élève : `note` de sanction et `description` d'incident vides, sanctions annulées non servies (listes, dossier, chronologie). |
| DV-07 : SMS de sanction | Supprimé ; corps des anciens SMS de sanction purgés par 714. L'avis neutre viendra du socle 8. |
| DV-08 : RLS | Les dépôts concernés passaient déjà par `TenantTx` sur `ENT` ; ajout d'un test en rôle strict (`ent_dis_effacement`, `ent_procedure_disciplinaire`, `ent_edition_vs`, `ent_alerte_cpe`). |
| DV-09 : alertes CPE | Action `discipline.alertes.lire` (profils qui gèrent les alertes) ; ni comptabilité, ni infirmerie, ni psychologue, ni famille ; journal de l'alerte non visible famille. |
| DV-10 : commission « à points » | Action `discipline.commission.gerer` (admin, direction, CPE) ; une commission ne décide plus ni avertissement ni exclusion ni retrait de points (service et déclencheur `ent_vs_commission_dossier_gel_d0`) ; décisions anciennes et points masqués aux familles ; solde de points refusé hors personnel ; lien parent sans `peut_voir_vs` refusé. |
| DV-11 : éditions VS | Rendu seulement pour un élève suivi par l'acteur (`suivi.eleve`). |
| DV-12 : incident déclaré partout par un professeur | Portée « mes classes » ; hors de ses classes, `fait_constate: true` crée un fait constaté pour la vie scolaire, sans aucune lecture. |

Compteurs (règle 28, inchangés par les correctifs) : `Action::TOUTES` **286 → 288** (deux actions ajoutées à la fin) ; routes **+5** ; migrations **+2** ; tables avec RLS **+1** ; registre des données **+1**.

## Correctifs de la contre-revue (2026-11-29)

Rapport : `docs/pilotage/revues/13_D0_DISCIPLINE_URGENTS_CONTRE_REVUE.md` (2 élevés, 9 moyens, 10 faibles). Appliqués sur la même branche, **sans nouveau numéro** (714 et 719 complétées, non versées) :

| Constat | Correctif |
|---|---|
| **E1** parent sous interdiction de communication | Les lectures famille (sections du dossier, sanctions, incidents, chronologie, commissions) passent par `ent_eleve_lien_communicant` **et** `peut_voir_vs` ; test avec une vraie ligne `ent_eleve_interdiction`. |
| **E2** exclusion définitive par le chef seul | `instance_competente` : l'exclusion définitive n'est prononcée qu'à l'issue d'un conseil de discipline (R511-14). |
| M1 alertes et élèves protégés | Alertes ouvertes filtrées par `proteges_caches` ; le secrétariat ne lit plus les alertes (choix prudent). |
| M2 requalification rétroactive | Catégorie modifiable seulement depuis `autre` ou pour un type sans sanction non effacée ; journalisée. |
| M3 dates antidatées (partiel) | Information et remise de convocation saisies le jour même ou la veille. |
| M4 représentant légal | `representant_informe_le` (714) ; exigé pour un élève mineur (ou majorité incalculable) avant la décision du chef ; le délai court depuis la dernière des deux informations ; `POST …/information` avec `representants: true`. |
| M6 fait constaté | Inséré avec son drapeau dans une seule transaction, sans événement famille ; masqué aux familles tant que la vie scolaire ne l'a pas repris (reprise : lot D1). |
| M7 index unique | 714 détache d'abord une sanction rattachée à plusieurs procédures (la plus ancienne garde le lien). |
| M8 rôles libres | Prononcer et annuler exigent le profil direction ; un rôle libre ne peut plus porter `sanctions.prononcer`. |
| M9 registre | 719 ne garde que l'identifiant, l'échéance, le motif et l'instant ; purge des lignes de plus de 3 ans par la tâche. |
| F1, F2, F5 | Fait constaté refusé sur un élève caché ; l'incident de la procédure prime ; motifs et texte de décision de commission non servis à la famille. |

Restent hors lot (assumés) : **M5** aucun avis in-app à la famille quand une sanction est prononcée (canal du socle 8, à brancher en D1 ; tant que ce n'est pas fait, le lot n'est pas prêt pilote) ; F3 sort d'une sanction annulée ; F8 faits « pour la famille » dans l'information préalable (D1) ; F9 effacement de la ligne de sanction, de l'export RGPD, de l'entrée « Incident » et des courriers (D7) ; F10 jours fériés et date d'engagement selon le territoire.

## Choix prudents (D-069), à confirmer

1. Fin d'année scolaire au **31 août** ; l'effacement tombe le 1ᵉʳ septembre suivant.
2. Jours fériés de **métropole** pour le délai de défense (pas encore le territoire de l'établissement).
3. Décision du chef possible **le lendemain** du 2ᵉ jour ouvrable suivant l'information (le délai est un délai plein).
4. Les observations de l'élève restent **facultatives** : le droit de se taire interdit d'en faire une condition.
5. L'exclusion définitive et « toutes les sanctions au terme de la scolarité » relèvent du **lot D7** (sortie de l'élève) : rien n'est effacé ici pour elles.
6. Les types sans catégorie passent en `autre` : ni prononçables ni effacés tant que la direction ne les a pas requalifiés.
7. Registre des effacements conservé **3 ans**, puis purgé.
8. Secrétariat sans lecture des alertes CPE ; prononcé et annulation réservés au profil direction (pas d'`admin`).
9. Élève dont la majorité ne peut pas être calculée : traité comme mineur (représentant légal à informer).
10. Les sanctions anciennes, prononcées sans procédure, sont **gardées** (reprise) ; elles s'effacent selon leur catégorie.

## Tests (« qui voit quoi » dès le départ)

`crates/ent-db/src/tests_discipline_d0.rs` : T1 sanction par la direction après information et décision ; T2 effacement en profondeur, registre en ajout seul, rejeu, isolation ; T3 lien sans `peut_voir_vs` puis vraie interdiction de communication, fait constaté masqué, textes et annulations masqués, commission gelée (service et base), alertes refusées à la comptabilité, l'infirmerie, le psychologue et la famille, éditions refusées à la comptabilité et au professeur hors de ses classes (cas de l'ancien professeur principal), fait constaté ; T4 conseil (mode, remise, 5 jours, CHECK) ; T5 RLS stricte. Les tests qui effacent travaillent dans un établissement supplémentaire. Tests existants adaptés : `tests_vie_scolaire` (effacement et procédure), `tests_notifications_n0a` (plus de SMS de sanction), `scenarios`, ent-auth (oracles R2 et A1), domain-eleve (commission), labo `ent-lab`.

## Hors lot (questions)

- Les écrans Leptos et les applis mobiles ne demandent pas encore `procedure_id` ni `fait_constate` : à reprendre en D1.
- Données AESH et notes non publiées : sans objet pour la discipline ; aucun accès nouveau n'est ouvert.
