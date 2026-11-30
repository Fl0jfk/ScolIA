# Socle 34 santé, lot S1 « droits, cercles, niveaux, journal » : livraison

**Date :** 2026-11-30. **Branche :** `sante-s1`, **locale** (pas encore poussée), partie de la tête du lot S0 (`claude/project-thread-6l364g`, PR 190). **Statut :** implémenté et testé en local (labo PostgreSQL 16), à relire par Florian ; **pas prêt pilote** (aucun écran Leptos ; N-1 suppose l'avis écrit réel du DPO, Q-S2).
**Conception de référence :** `34_SANTE.md` §6 (niveaux), §15 (R-S1, R-S2, R-S8, R-S13, R-S29, R-S31, R-S32), §16.1 (catalogue), §17 (journal des accès), §22 (modèle), §23 (MIG-6), §24.1 et §30.10 (ligne S1), SAN-100 à 113, SAN-305, 307, 322, 324.
**Migration :** **721** `sante_s1_niveaux_cercle` (plage d'extension 720–721 du socle 34, vérifiée libre sur les 373 branches distantes le 2026-11-30), en fin de `MIGRATIONS` (règle 38, après 720) ; `MIGRATION_TAG` inchangé.

## Principe

La santé n'est ouverte qu'à trois conditions, vérifiées par le serveur et par la base : un **niveau** choisi par la direction, l'**avis favorable du DPO** attesté et en vigueur, et un **cercle de soins** non vide. La direction gère le module **sans aucun droit sur le contenu** (R-S1). Chaque lecture de santé est **tracée avant d'être servie** dans un journal propre, sans contenu, lu par l'infirmerie du cercle et par le DPO, plus par le journal d'audit général (R-S8). N-2 (cabinet) reste fermé tant que l'hébergement HDS n'existe pas (R-S2).

## Ce qui est livré

| Besoin | Livré |
|---|---|
| Niveaux (SAN-100 à 104, 113) | `ent_san_niveau` : **N-0 par défaut** ; la direction (`sante.module.gerer`) demande N-1, l'active, le désactive (motif). N-1 exige une **attestation favorable du DPO non révoquée** et un **cercle non vide** ; N-2 est refusé (service et base). Journal de configuration en ajout seul (demande, attestation, révocation, activation, désactivation, membres du cercle), écrit dans la transaction du geste. |
| Avis du DPO (SAN-102) | `ent_san_attestation` : niveau, avis favorable ou défavorable, référence sur une ligne, date (jamais future, un an au plus), document facultatif. **Personne ne l'a par défaut** : l'établissement confie `sante.module.attester` au compte de son DPO par un rôle paramétrable. La révocation d'un avis en vigueur **ramène en N-0** dans la même transaction (et la base refuse de révoquer un avis en vigueur sans ce retour). |
| Ancienne bascule | `PUT /sante/module` passe par les niveaux : activer = N-1 avec ses conditions ; désactiver = N-0. L'administrateur (`securite.politique`) ne l'ouvre plus. **MIG-6** : un établissement dont l'ancien module était actif passe en N-0 avec une demande de N-1 en attente de l'avis. |
| Cercle de soins (SAN-107, 108, 305, 322) | `ent_san_cercle_membre` : infirmier, médecin, remplaçante (fin obligatoire, un an au plus), référent PAI (mode sans infirmière, seulement sans infirmière en fonction) ; **jamais soi-même** (aussi en base) ; rôle admis par fonction ; aucune désignation rétroactive ; retrait motivé, une fois. Un membre n'est actif que dans ses dates et tant qu'il est membre de l'établissement. L'état signale le **cercle vide** et le mode sans infirmière. |
| Journal des accès (R-S8, §17) | `ent_san_acces` : lecteur, casquette, catégorie, élève, contexte, motif d'urgence ; ajout seul. Les lectures de santé existantes (fiche, résumé PDF, PAI et ses pièces, vue d'organisation du chef, PAI à réviser, passages, fiche d'urgence minimale ou complète) y sont tracées **à la place** du journal d'audit général. Lecture par l'infirmerie **membre du cercle** et par le DPO ; jamais la direction ; la lecture du journal est elle-même tracée. |
| Urgence (SAN-307) | La vie scolaire (`sante.urgence.ouvrir`) ouvre la **fiche minimale** de tout élève avec un motif d'une liste fermée (malaise, blessure, crise, évacuation, recherche de la famille, autre urgence) ; tracée en contexte « urgence » ; comptée dans l'état pour le cercle, qui en accuse réception (une fois). Au-delà de 5 ouvertures en 24 heures par la même personne, l'accès est **signalé, jamais refusé**. |
| Majorité (R-S13) | À la majorité ou à l'émancipation, l'accès des titulaires se ferme (S0) ; l'**élève rouvre** l'accès d'un compte qui lui est lié (lien actif), et le révoque. `ent_san_famille_autorisee` en tient compte ; interdiction en cours : jamais. |
| Dossier d'avis du DPO (SAN-324) | Niveau, attestations, cercle, ce que N-1 contient et ne contient jamais, **matrice des droits santé** par profil (tirée du modèle par défaut), données de santé indirectes des autres socles, hébergement, garanties. Lecture tracée. |
| Un seul service (R-S32) | Test statique : aucune source hors `infirmerie_repo.rs`, `sante_acc.rs` et `sante_s1.rs` n'écrit dans une table de santé. |

## Droits (catalogue D-017, `Action::TOUTES` 286 → 292)

| Droit | Par défaut |
|---|---|
| `sante.module.lire` | Direction, Infirmerie |
| `sante.module.gerer` ★ | Direction |
| `sante.module.attester` | personne (rôle paramétrable du DPO) |
| `sante.cercle.gerer` | Direction |
| `sante.journal.lire` | Infirmerie (membre du cercle, contrôlé par le service) |
| `sante.urgence.ouvrir` | Vie scolaire (CPE) |

## Routes (`ent-api/src/sante_s1.rs`, 16 chemins)

`GET /sante/module/etat`, `POST /sante/module/demande`, `/activation`, `/desactivation`, `/attestations`, `/attestations/{id}/revocation`, `GET /sante/module/dossier-dpo`, `POST /sante/module/cercle`, `/cercle/{id}/retrait`, `GET /sante/module/journal-acces`, `POST /sante/module/journal-acces/{id}/accuse`, `POST /sante/eleves/{id}/urgence`, `GET|POST /sante/majorite/acces`, `POST /sante/majorite/acces/{id}/revocation`. Les routes `/sante/module/*` et `/sante/majorite/*` ne portent aucune donnée de santé : elles servent en N-0 ; l'urgence est gardée comme toute route santé. Labo seulement : `POST /labo/sante/niveau` (N-1 fictif pour les recettes HTTP).

## Tests

- `ent-db/src/sante_s1.rs` (sans base) : règles du cercle et des avis ; matrice sans contenu hors du cercle, personne n'atteste par défaut ; **garde R-S32**.
- `ent-db/src/tests_sante_s1.rs` (labo) :
  - **`s1_niveaux_avis_du_dpo_et_cercle`** : lecture du module ; N-2 refusé ; demande ; activation refusée sans avis, avec un avis défavorable, avec un cercle vide ; l'avis n'est attesté ni par la direction ni dans le futur ni sur deux lignes ; règles du cercle ; activation ; journal ; défenses en base (jamais N-2, jamais supprimé, avis en vigueur non révocable directement, journal et cercle en ajout seul) ; l'administrateur ne bascule plus ; révocation et retour en N-0 ; ancienne bascule par la direction ; désactivation ; retrait d'un membre et mode sans infirmière ; dossier d'avis du DPO.
  - **`s1_journal_des_acces_urgence_et_majorite`** : lecture tracée dans le journal santé et plus dans le journal général ; journal lu par l'infirmerie du cercle seulement ; urgence (motif inconnu, professeur refusé, fiche minimale, seuil signalé à la sixième, accusé une fois, ajout seul en base) ; majorité (fermé, rouvert par l'élève, compte non lié refusé, révoqué).
- Tests réalignés : `tests_sante.rs`, `tests_sante_s0.rs`, `tests_roles.rs`, `tests_l6.rs`, `tests_rgpd_g0.rs` (traces lues, et pannes de trace simulées, dans `ent_san_acces`) ; `tests_eleve_e9.rs`, `tests_eleve_revue_securite.rs` (bascule de labo au lieu de l'administrateur) ; registre de fusion (`domain-eleve`, journal des accès et accès majeur restent sur la fiche lue) ; conservation (avis, cercle et journal de configuration en `rgpd.gouvernance`), `ent-api` `tests_sante_module.rs` (activation après l'avis du DPO et le cercle), recettes HTTP (`separation`, `recette_personas_1`, `audit_correctifs_1` : N-1 de labo).

## Choix prudents, à confirmer (D-069)

1. **Trois gestes** pour ouvrir N-1 : la direction demande et active, le DPO atteste ; l'activation exige aussi un cercle non vide.
2. L'avis se date d'un an au plus ; un nouvel avis est demandé au-delà. Le document joint est facultatif (le coffre du socle 7 n'est pas branché).
3. La **révocation** d'un avis en vigueur ferme aussitôt le module (retour en N-0).
4. Le **cercle ne conditionne pas encore l'accès au contenu** : le profil infirmerie reste la clé des lectures (S0) ; le cercle conditionne la lecture du journal, l'accusé des urgences et l'activation. Le rattachement complet aux fonctions du socle 6 vient avec S2.
5. Référent PAI : un personnel non soignant, seulement quand aucune infirmière ni remplaçante n'est en fonction.
6. Urgence : la vie scolaire (profil CPE) ; seuil de 5 ouvertures en 24 heures, signalé, jamais refusé.
7. Majorité : l'élève rouvre l'accès compte par compte, à tout le volet santé ; pas de portée partielle.
8. Les événements de configuration (`sante.niveau_*`, `sante.cercle_modifie`) ne sont pas publiés dans l'outbox : le journal de configuration en tient lieu, sans abonné à ce jour.

## Ce qui reste hors du lot

1. **Clé santé par établissement et par niveau** (SAN-329, KMS, séquestre séparé) : exploitation, avec le socle 27 et D-042.
2. **Journal des destructions** (`ent_san_destruction`) : avec la conservation (S9).
3. Catalogue complet du §16.1 et alias des droits historiques : chaque droit arrive avec son lot (S2 et suivants).
4. Fin de fonction pilotée par le socle 6 (événement de départ) : aujourd'hui, un membre qui n'est plus membre de l'établissement cesse d'être actif, sans alerte poussée.
5. Public / privé (R-S31) : N-2 étant refusé partout, la distinction EPLE n'a pas encore d'effet.
6. Fiche de traitement RGPD et AIPD générées (SAN-112) : le dossier d'avis du DPO en donne la matière, pas le document.
7. Alertes du §17.5 (lecture massive, remplaçante expirée) et écrans Leptos.
