# Socle 17, lot AN4a : campagnes à réponse attendue, attente « formulaire » (livraison)

**Date :** 2026-12-05. **Conception :** §12, ANN-150, 151, 155, 156, 157, 160. **Statut :** implémenté et testé en local (labo PostgreSQL 16) ; non validé par un utilisateur. **Migration :** 2348. Empilé sur AN3. Back-end seulement.

- `POST/GET /publications/{id}/attentes` : lier un formulaire **publié** du socle 18 (libellé, échéance future) ; cinq attentes au plus ; pas de doublon. La cible et l'unité de réponse sont celles du formulaire. Le 17 ne lit que « répondu / pas répondu » (soumission envoyée), jamais le contenu.
- Suivi : par attente, effectifs, détail par classe, élèves sans réponse nommés (200 au plus).
- `POST /attentes/{id}/prolonger` (motif obligatoire, échéance postérieure, 5 au plus, tracé) et `POST /attentes/{id}/cloturer`.
- `GET /attentes/{id}/export` : « à jour / pas à jour » par élève et classe, sans contenu ; journalisé (`suivi_exporte`).
- Tâche planifiée (60 s) : relance des **seuls non-répondants** au jalon J-7, J-3 ou J-1, une seule fois par jalon, publications diffusées et attentes ouvertes ; répondant = parents titulaires joignables (hors « ne pas solliciter »), ou l'élève qui décide seul ; plage calme et canaux par le socle 8 ; avis neutre.

Hors lot : attentes pièce (7), créneau (19), paiement (25) ; coupon papier et saisie au guichet ; invitations avec liste importée et lien nominatif ; réarmement des jalons après prolongation (un jalon déjà parti ne repart pas) ; écrans.

Tests : `ent-db/src/tests_publications_an4.rs` (refus, suivi, droits, export, prolongation, jalon J-1 unique, clôture, journal).
