# Socle 17, lot AN2b : programmation, épingle, expiration (livraison)

**Date :** 2026-12-05. **Conception :** §9.3. **Statut :** implémenté et testé en local (labo PostgreSQL 16) ; non validé par un utilisateur. **Migration :** 2345. Empilé sur AN2a. Back-end seulement : les écrans suivent dans un lot d'écrans AN2.

## Programmation (ANN-142, ANN-143)

- `POST /publications/{id}/programmer` `{quand, empreinte, nb_destinataires}` : mêmes garde-fous qu'une publication immédiate (aperçu confirmé, validation à quatre yeux au-dessus du seuil, empreinte validée). Date : dans 5 minutes au moins, 90 jours au plus. La publication retient l'empreinte et le nombre confirmés.
- `POST /publications/{id}/annuler-programmation` : retour à « validée » si la validation porte encore sur cette audience, sinon à « brouillon ».
- **À l'heure dite** (tâche planifiée toutes les minutes, rejouable) : l'audience est **recalculée avec les droits actuels de l'auteur**. Variation de 5 % au plus et audience non vide : diffusion (mêmes écritures que la publication immédiate : destinataires, événement, avis neutres). Sinon, ou si l'auteur a perdu son droit ou son périmètre : retour en brouillon avec l'explication (« Programmation suspendue : … »), journal `reconfirmation`, avis à l'auteur. Rien n'est diffusé sans confirmation valable.

## Épingle (ANN-141)

`POST /publications/{id}/epingler` `{jusqu_au}` (auteur, ou publieur d'établissement) : publication diffusée seulement, **2 épingles au plus par public**, 30 jours au plus. Le fil place les épinglées en tête (`epinglee`), puis l'important, puis le plus récent. `POST …/desepingler`.

## Expiration (PD-14)

Une publication dont `affiche_jusqu_au` est passée passe à « expirée » (tâche planifiée) et quitte le fil ; ses destinataires et ses lectures sont conservés (historique de la personne).

Hors lot : écrans (date de programmation, épingle, file « programmées ») ; fenêtre veille / matin des avis du lendemain (R-PB55) ; limite d'épingles « par enfant » (ici par public) ; corrections de forme et de fond (AN2c).

Tests : `ent-db/src/tests_publications_an2b.rs` (programmation, annulation, diffusion à l'heure, rejouabilité, reconfirmation, refus d'un tiers ; épingles, fil, expiration), 1 test de domaine.
