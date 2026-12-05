# Socle 17, lot AN2c : corrections après publication (livraison)

**Date :** 2026-12-05. **Conception :** §9.4, ANN-115, ANN-145. **Statut :** implémenté et testé en local (labo PostgreSQL 16) ; non validé par un utilisateur. **Migration :** 2346. Empilé sur AN2b. Back-end seulement.

- `POST /publications/{id}/corriger` `{titre, chapeau, corps, type_correction, motif}` (auteur, ou publieur d'établissement) : publication **diffusée** seulement ; l'audience ne change pas ; motif obligatoire ; une correction qui ne change rien est refusée. Nouvelle version en ajout seul.
- **Forme** : rien n'est renvoyé, la lecture déjà faite reste valable.
- **Fond** : la publication redevient « à lire » pour ceux qui l'avaient lue (`version_fond`, la lecture compare sa version) et le correctif est notifié aux **seuls lecteurs et notifiés** (avis neutre, comme toute notification d'annonce) ; ceux qui n'ont rien vu n'ont rien à rectifier.
- `GET /publications/{id}/versions` : historique complet (plus récente d'abord, type et motif de chaque correction) ; l'ancienne version reste lisible. Le fil indique le numéro de version (plus de 1 = corrigée).
- Journal : acte `corrigee` (type et motif).

Hors lot : écran de correction et d'historique (versions barrées) ; correction au nom du valideur avec co-auteur (§9.2) ; avis de retrait neutre aux notifiés (R-PB14) ; calcul des « notifiés » sur les envois réellement partis uniquement (en test, seuls les lecteurs sont atteints).

Tests : `ent-db/src/tests_publications_an2c.rs` (refus, forme silencieuse, fond notifié, relecture, historique, journal), 1 test de domaine.
