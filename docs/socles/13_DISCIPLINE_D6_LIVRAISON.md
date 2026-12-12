# Socle 13, lot D6 : conseil de discipline du privé (livraison)

**Date :** 2026-11-29. **Branche :** `claude/project-thread-15wjyk`, à la suite des lots D7 et D5 (même PR 196, empilée sur D4, PR 195). **Statut :** implémenté et testé en local (labo PostgreSQL 16), à relire par Florian ; **pas prêt pilote** (aucun écran Leptos, pièces en texte sans PDF du socle 7, avis du socle 8 non branchés).
**Conception de référence :** `docs/socles/13_DISCIPLINE.md` (ligne D6 du tableau des lots §27.1 ; §5.3, S-1301, S-1302, DIS-211, F-DS7).
**Migration :** **2268** (réservée à D6 par §27.2, vérifiée libre sur les 373 branches distantes le 2026-11-29), ajoutée en fin de `MIGRATIONS` (règle 38, après 2267) ; `MIGRATION_TAG` inchangé.

## Principe

Dans un établissement privé (sous contrat ou hors contrat), le conseil de discipline est l'instance prévue par le **règlement intérieur**. Il ne décide pas : il **rend un avis**. La décision appartient au **chef d'établissement**, dans un acte distinct qui vise l'avis et sa date, et qui **motive tout écart**. Les instances et voies du public (conseil départemental, copie du procès-verbal au recteur, appel au recteur, recours hiérarchique, contentieux administratif) n'existent pas dans ce cadre et sont refusées.

## Ce qui est livré

| Besoin | Livré |
|---|---|
| Cadre du conseil | Lu du profil de l'établissement (`cadre`, `jours_mode`, `delai_convocation_jours`, `recours_interne`) ; premier degré : pas de conseil (refus). |
| Composition (règlement intérieur) | Pas de grille de quatorze sièges : au moins **un président et deux autres membres** qui siègent ; pas de sièges « dépassés » ; les déports du code restent proposés. |
| Quorum | Majorité des membres appelés qui siègent ; la seconde réunion (report pour quorum) délibère sans quorum, comme dans le public. |
| Délai de convocation (S-1302) | Compté dans les jours du profil (**ouvrables ou ouvrés**), du lendemain de la remise au jour de la séance inclus ; même calendrier pour la date de séance et le report. Dans le public : calendaire, inchangé. |
| Convocation des parties | Le texte dit que le conseil **rend un avis** et que la décision appartient au chef, qui la notifiera ; droits rappelés selon le cadre ; mention du droit de se taire inchangée. |
| Avis du conseil (DIS-211) | `POST /discipline/conseil/seances/{id}/avis` : séance ouverte, procédure inscrite et devant le conseil ; soit la **proposition adoptée au vote** (comptes seulement), soit **aucune sanction proposée** avec un motif ; une seule fois ; par la direction ou le secrétaire de séance. Événement `discipline.conseil_avis_rendu` (sans sens nominatif des voix). La décision du conseil (D5) est refusée dans le privé. |
| Procès-verbal | Ligne « Avis du conseil » au lieu de « Décision » ; pas de copie au recteur (échéance nulle, copie refusée). |
| Décision du chef après avis | `POST /discipline/procedures/{id}/decision-apres-avis` : profil direction et action de prononcer ; toute l'échelle (exclusion définitive comprise) ou aucune sanction (motif) ; **écart** avec l'avis (autre catégorie, autre durée, sursis différent, sanction contre un avis sans sanction ou l'inverse) : motif obligatoire, joint à la motivation notifiée ; instance `chef_apres_avis`, séance de l'avis et écart enregistrés et figés ; notification par recommandé (et en main propre sur demande) qui vise l'avis et sa date. |
| Exclusion définitive (privé) | La notification rappelle l'obligation scolaire et l'accompagnement de la famille ; l'événement porte `prive: true` ; la tutelle n'est **pas** informée d'office (F-DS7, soumis) et « autorité à informer » reste faux. |
| Recours du privé | Gracieux, **interne** (si le profil le prévoit), médiation de la tutelle, juge judiciaire ; appel au recteur, hiérarchique et contentieux administratif refusés ; jamais formé par le chef. Gel, issue et réforme : ceux de D5. |
| Suivi | `GET /discipline/procedures/{id}/avis-conseil` (dernier avis) ; `GET /discipline/conseil/decisions-apres-avis` (procédures avec avis qui attendent la décision du chef). |
| Public | Un établissement EPLE ne rend pas d'avis : avis et décision après avis refusés (« dans le public, le conseil décide lui-même »). |

## Architecture (faits)

- `ent-discipline` : `conseil.rs` (composition et quorum du privé, calendrier des délais, recours selon le cadre, convocation et PV « consultatifs ») ; `procedures.rs` (notification après avis, droits du privé) ; cinq refus (`InstancePublique`, `AvisManquant`, `AvisDejaRendu`, `ConseilDecisionnel`, `EcartAvisNonMotive`) ; un événement (`CONSEIL_AVIS`). Tests de la crate : 55.
- `ent-db` : `discipline_d6.rs` (avis, décision après avis, suivi) ; `discipline_d5.rs` adapté au cadre par `ProfilConseil` et découpé en briques partagées (`prononcer_tx`, `classer_tx`, `parties_decision`, `exemplaires_decision`).
- `ent-api` : quatre chemins ajoutés au fichier de routes de D5 (pas de nouveau fichier de routes).

## Tests

`crates/ent-db/src/tests_discipline_d6.rs` (labo, établissements supplémentaires au profil privé sous contrat, jours ouvrés, recours interne) :
- **T1** : conseil départemental refusé ; date de séance contrôlée en jours ouvrés ; trois membres, ouverture à deux présents ; convocation « avis » ; vote adopté ; décision du conseil refusée ; décision après avis refusée sans avis ; avis (tiers refusé, vote et motif ensemble refusés, double avis refusé, événement) ; PV « Avis du conseil », pas de copie au recteur ; décision du chef qui s'écarte (CPE refusée, écart non motivé refusé, instance et écart enregistrés, notification qui vise l'avis et l'écart, sans recteur, deuxième décision refusée, lien figé) ; appel au recteur et hiérarchique refusés, recours interne admis, gel, confirmé.
- **T2** : EPLE : décision après avis refusée ; avis sans sanction (motif vide refusé), lecture de l'avis, PV ; exclusion définitive par le chef malgré l'avis (écart motivé), remise en main propre, événement `prive`, plus rien à décider.

## Choix prudents, à confirmer

1. **Le conseil du privé est toujours consultatif** dans ScolIA (le profil `conseil_consultatif` est exigé hors EPLE par la conception) ; la décision est un acte distinct du chef.
2. **Tout écart** avec l'avis, y compris plus clément, demande un motif écrit, joint à la notification.
3. **Composition minimale** : un président et deux membres qui siègent ; quorum : majorité des membres appelés.
4. **Délai de convocation** compté en jours du profil, jamais moins de cinq (plancher de la base).
5. **Hors contrat** traité comme sous contrat ; délais plus courts que ceux du public non ouverts (S-1301 reste fermé).
6. **Réémission générique** d'une notification (D3) : elle perd la phrase « après avis » (à reprendre avec les gabarits du socle 7).

## Ce qui reste hors du lot

1. **Non-réinscription** comme suite disciplinaire (DIS-280, soumis).
2. **Information de la tutelle** (F-DS7) : seul l'événement part.
3. Écrans Leptos, PDF du socle 7, avis du socle 8 : comme D1 à D7.

## Contre-revue (2026-11-30)

Rapport : `revues/13_D5_D6_D7_DISCIPLINE_CONTRE_REVUE.md`. Constats du périmètre D6 et leur sort :

| Constat | Sort |
|---|---|
| **M1** Avis « sans sanction » rendu alors qu'une proposition avait été adoptée au vote. | **Corrigé** (même contrôle que D5). Assertion ajoutée au test T1. |
| F3 L'écart avec l'avis ignore le service et les jours de sursis partiel (le vote ne les porte pas). | Noté. |
| F4 Le délai de convocation du privé est compté en jours du profil (ouvrés ou ouvrables) ; la conception corrigée (RG-20) dit calendaires, le règlement intérieur fixant le sien. Plus protecteur, donc sans risque. | Noté, à confirmer par Florian. |
