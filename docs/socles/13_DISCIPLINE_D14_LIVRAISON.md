# Socle 13, lot D14 : retrait de l'ancienne génération de la discipline (livraison)

**Date :** 2026-11-30. **Branche :** `claude/project-thread-15wjyk`, à la suite des lots D7, D5, D6, D8, D9, D10 et D13 (même PR 196). **Statut :** implémenté et testé en local (labo PostgreSQL 16), à relire par Florian.

**Décision de Florian (2026-11-30)** : « On va pas garder des trucs en doublon si ça sert plus […] il n'y a pas de production, il n'y a rien actuellement. » Il n'y a aucune donnée réelle à reprendre : l'ancienne génération est retirée, sans archive ni reprise.

## Ce qui est retiré

| Couche | Retrait |
|---|---|
| Base (migration **2279**, seule migration destructrice du socle) | Tables `ent_incident`, `ent_incident_type`, `ent_sanction`, `ent_sanction_type`, `ent_sanction_motif`, `ent_punition`, `ent_punition_type`, `ent_procedure_disciplinaire`, `ent_regle_effacement`, `ent_vs_commission`, `ent_vs_commission_dossier`, `ent_alerte_cpe`, `ent_edition_vs`, `ent_dis_reprise_correspondance` ; colonnes `ent_absence_signal.commission_dossier_id` et `ent_dis_commission_cas.repris_de` (et son index) ; fonctions de garde `ent_vs_commission_dossier_gel_d0()` et `ent_dis_reprise_correspondance_garde()`. Pas de `CASCADE` : une dépendance inattendue fait échouer la migration. |
| Domaine (`domain-eleve`) | Modules `sanction`, `commission`, `alerte_cpe`, `edition_vs` ; champs `DossierEleve.sanctions` et `incidents`, `SignalAbsence.commission_dossier_id` ; sept variantes de `DomainError`. |
| Brique pure (`ent-discipline`) | Reprise de l'ancienne génération (`reprise.rs` ne garde que le contrôle d'une sanction prononcée hors ScolIA) ; vocabulaire `StatutReprise`, `RaisonReprise` ; refus `RepriseDejaTraitee`. |
| Droits (`ent-auth`) | Action `discipline.reprise.conduire` ; `Action::TOUTES` 308 → 307. |
| Dépôt (`ent-db`) | `sanction_repo`, `alerte_cpe_repo`, `edition_vs_repo` ; services des incidents, sanctions, motifs, types, commissions, alertes CPE, éditions, points de vie scolaire, punitions et procédures S2-4 ; reprise D13 ; requalification des anciens dossiers de commission (D8) ; vue famille des anciennes procédures (D1) ; amorces du jeu de démonstration. |
| API (`ent-api`) | Chemins `/vs/commissions*`, `/vs/signaux/{id}/commission`, `/eleves/{id}/commissions`, `/eleves/{id}/points-vs`, `/vs/incident-types`, `/vs/sanction-types*`, `/vs/sanction-motifs`, `/eleves/{id}/incidents`, `/eleves/{id}/sanctions`, `/vs/sanctions/*`, `/eleves/{id}/alertes-cpe`, `/vs/alertes-cpe*`, `/editions-vs*`, `/vs/punition-types*`, `/eleves/{id}/punitions`, `/vs/punitions/*`, `/vs/regles-effacement/*`, `/vs/procedures*`, `/eleves/{id}/procedures`, `/eleves/{id}/discipline/procedures` (D1), `/discipline/reprise*`, `/discipline/commission/anciens-dossiers*`. Champs `sanctions` et `incidents` du dossier élève, du résumé de la fiche et `commission_dossier_id` des signaux. |
| Web Leptos | Écran `/discipline` (module `discipline_vs`) et son entrée de navigation ; le résumé « Vie scolaire » de la fiche ne compte plus que le carnet. |

Restent : `GET /vs/effacements` (registre sans texte, D0), les signalements d'assiduité, l'enregistrement d'une sanction prononcée hors ScolIA (`POST /discipline/sanctions-enregistrees`, D13).

## Choix par défaut (D-069), à relire

1. **Question « alertes CPE » de l'assistant** : elle lit maintenant les alertes de vigilance ouvertes du lot D10 (même droit que l'écran de vigilance), au lieu de l'ancienne table.
2. **Tableau des sanctions à effacer** (RGPD G1) et **compte des sanctions au conseil de classe** : ils lisent `ent_dis_sanction` (ni annulée ni effacée ; échéance `efface_prevu_le` calculée au prononcé).
3. **Chronologie** : les filtres des événements de l'ancienne génération sont retirés avec elle ; ceux de la brique restent.
4. **Signal d'assiduité** : la CPE le prend en charge puis le clôt ; la convocation d'une commission depuis le signal disparaît avec l'ancienne commission (la commission éducative du lot D8 a ses propres chemins).
5. **Ancienne interface `ui.rs`** : non modifiée (F-001, elle est remplacée module par module) ; ses appels aux chemins retirés reçoivent un 404.
6. **RLS** : toutes les tables `ent_dis_*` étaient déjà sous RLS forcée ; aucune migration 2278, un test le vérifie. Le numéro 2278 reste libre.

## Tests

- `tests_rls_lots::d14_discipline_anciennes_tables_retirees_et_brique_sous_rls` (nouveau) : les 14 tables et les 2 colonnes n'existent plus ; chaque table `ent_dis_*` (79 aujourd'hui) passe le contrôle RLS stricte commun (RLS activée et forcée, politique, isolation en lecture et en écriture).
- Adaptés : `tests_rgpd_g1` (sanctions de la brique), `tests_notifications_n0a` (blâme enregistré par D13), `tests_roles` (lecture des membres de la commission éducative), `tests_rls_lots` (lots 580–587 sans les 6 tables retirées), `tests_rls` (− 14), `tests_discipline_d1`, `d8`, `d13`, `tests_vie_scolaire`, `scenarios`, labo (`ent-lab`).
- Retirés avec leur code : tests des punitions et procédures S2-4, de l'effacement automatique des anciennes sanctions, de la reprise D13, de la requalification des anciens dossiers, du parcours incident → sanction de l'ancienne génération.

## Compteurs (règle 28)

Tables avec RLS **− 14**, registre des données **− 14**, liste de `migrate.rs` **+ 1** (2279, plus une garde de rejeu qui repose `repris_de` avant 2270), `Action::TOUTES` **308 → 307**, `MIGRATION_TAG` inchangé (3808).
