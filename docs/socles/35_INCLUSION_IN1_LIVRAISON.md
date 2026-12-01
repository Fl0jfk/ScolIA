# Socle 35 (inclusion) : lot IN1 « droits, cercles, journal », livraison

**Date :** 2026-12-01. **Branche :** `claude/inclusion-in1`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` (branche `ent-mc0hoe`) §13.1, §14, §15, §22.
**Migration :** **6417** (`MIGRATION_TAG` passe à 6417). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| INC-100 désigner les référents | `POST /inclusion/referents` (direction seule, jamais soi-même, un seul rôle actif par agent), retrait daté `DELETE /inclusion/referents/{id}` |
| INC-101, 102, 106 réglages | `GET/PUT /inclusion/parametres` : mode du document (direction seule), rappels, délai de convocation, organisation des AESH ; version lue obligatoire |
| INC-103, 104, CINC-32, CINC-38 invités | `POST /inclusion/invites` (1 à 50 élèves actifs, durée ≤ 366 jours, compte obligatoire, une invitation en cours par personne ; une invitation échue est close à la suivante), `POST …/revocation` immédiate |
| R-INC14 invité | `GET /inclusion/mes-eleves`, `GET /inclusion/mes-eleves/{id}` : ses élèves seulement, 403 sinon, aucun oracle |
| INC-270, R-INC11 journal | `ent_inc_acces` en ajout seul, **sans contenu**, écrit dans la transaction de l'acte (fail-closed) ; `GET /inclusion/journal` pour les gestionnaires, lecture elle-même tracée |
| R-INC34 lecture massive | `inc_tracer_lecture` : 30 élèves distincts par heure et par personne = alerte (événement neutre), 60 = blocage |
| R-INC29 service unique | toutes les routes appellent `ent-db` ; test statique : aucun rôle codé en dur dans la route |

## Décisions prises par défaut (D-069)

1. **Gestionnaires** : la direction (`accompagnement.gerer`) et les référents en fonction. Aucune nouvelle action du moteur de droits : les droits fins `inclusion.*` et les alias arrivent avec les dossiers (IN2), quand il y a quelque chose à protéger.
2. **Un référent peut inviter** (INC-103) n'importe quel compte de l'établissement pour 50 élèves au plus ; chaque invitation est tracée. À resserrer (compte « invité » dédié, notification à la direction) quand le fournisseur d'identité fédérée existera.
3. **Seuil de lecture massive** : 30 (conception). Le blocage ne laisse pas de ligne (la transaction est annulée) ; l'alerte, elle, est tracée. Aucun consommateur de l'événement `inclusion.lecture_massive` n'existe encore : la notification du référent et du DPO est à brancher.
4. **Événements** : agrégat `Eleve` par défaut (aucun agrégat dédié), charge réduite à l'identifiant.
5. Les lectures de réglages, de référents et d'invités sont tracées (bruit assumé) ; pas de purge du journal avant le lot de conservation (IN11).

## Contre-revue indépendante

14 constats ; corrigés : seuil aligné sur 30 et compté par élève distinct (1, 3), message honnête sur la notification (2), élève inactif refusé (5), élève inconnu du journal refusé proprement (8), invitation échue qui ne bloque plus la suivante (9). Documentés, non corrigés : référent qui invite librement (4, D-069 n°2), suspension d'accès de l'agent (5), refus non journalisés (6), historique des réglages (7), ordre validation/autorisation (10), connexion de droits hors transaction (11), agrégat d'événement (12), purge (13), signal après fusion (14).

## Tests

`tests_inclusion_in1.rs` : matrice des droits (sept profils sans accès), réglages versionnés, référent (désignation, auto-désignation refusée, pouvoirs du référent, retrait immédiat, ajout seul), invité (saisies refusées, ses élèves, élève non désigné, journal, alerte puis blocage, révocation immédiate, successeur), journal sans colonne de contenu. Registre, RLS (+5), fusion mis à jour.
