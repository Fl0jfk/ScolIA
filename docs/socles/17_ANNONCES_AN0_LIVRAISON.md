# Socle 17, lot AN0 : correctifs urgents des annonces (livraison)

**Date :** 2026-12-04. **Conception :** `docs/socles/17_ANNONCES.md` §29. **Statut :** implémenté et testé en local (labo PostgreSQL 16). **Migration :** 2340 (plage 2340–2359 du socle 17). `MIGRATION_TAG` inchangé (6434).

## Ce qui change

| PD | Défaut | Correctif |
|---|---|---|
| PD-01 | `POST /annonces` avec `confirmer: true` publiait sans aperçu | Refusé (422) : l'aperçu chiffré puis `POST /annonces/{id}/confirmer` est le seul chemin. |
| PD-02 | Un compte élève lisait les annonces « parents » et « classe » | Le compte élève ne lit que les annonces « tous ». |
| PD-03 | Un parent sous interdiction de communication lisait encore les annonces | Lecture famille fondée sur `ent_eleve_lien_communicant` (lien suspendu, échu ou interdit : liste vide). |
| PD-04 | Les aperçus (brouillons) étaient visibles de tout le personnel | `GET /annonces` : un aperçu n'est visible que de son auteur. |
| PD-06, ANN-257 | Un aperçu ne périmait jamais, le public pouvait changer | Échéance 24 h (`apercu_expire_le`, aperçus existants rattrapés) ; à la confirmation le public est recompté, tout écart refuse (« refaites l'aperçu »). |
| ANN-256 | Une annonce aux familles pouvait n'atteindre personne | Refusée dès l'aperçu si aucun élève ou aucun responsable joignable. |
| PD-11 | `ON DELETE CASCADE` sur destinataires de campagne et envois de notification | `RESTRICT` : supprimer un compte n'efface plus la preuve d'envoi. |
| PD-13 | Longueurs en octets (un titre accentué était refusé trop tôt) | En caractères (titre 1–200, corps 1–10 000), plus CHECK en base. |

## Reste du lot AN0 (repris au lot suivant)

PD-05 (portée), PD-07 (élève majeur destinataire), PD-08 (retrait d'une campagne lancée), PD-09 (journal), PD-12 (classe par libellé).

## Tests

`ent-db/src/tests_annonces_an0.rs` : brouillons privés, zéro destinataire, longueurs, aperçu périmé, public changé, compte élève, parent sous interdiction, suppression d'un destinataire refusée. Les tests existants (`tests_messagerie_m0b`, `tests_roles`, contrat mobile) sont adaptés à l'aperçu obligatoire.
