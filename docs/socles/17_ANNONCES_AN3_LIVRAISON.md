# Socle 17, lot AN3 : suivi de lecture, relances, prise de connaissance (livraison)

**Date :** 2026-12-05. **Conception :** §11. **Statut :** implémenté et testé en local (labo PostgreSQL 16) ; non validé par un utilisateur. **Migration :** 2347. Empilé sur AN2c. Back-end seulement.

- `GET /publications/{id}/suivi` : par élève, « touché » = au moins un titulaire a lu, « pleinement » = tous ; totaux, détail par classe, non-lecteurs nommés (200 au plus). Rien d'autre que la lecture et la prise de connaissance : ni durée, ni appareil, ni nombre d'ouvertures. Refusé avant la diffusion.
- `POST /publications/{id}/exiger-prise-de-connaissance` `{requise, echeance}` : l'auteur demande une prise de connaissance (échéance facultative, sans sens si non demandée). `POST /publications/{id}/prise-de-connaissance` : le destinataire l'accuse ; refusé si non demandée ou non destinataire ; comptée dans le suivi.
- Relances en deux temps (aperçu puis confirmation par empreinte recalculée) : `GET relance-apercu`, `POST relancer`. **Deux relances au plus**, au moins un jour après la diffusion ou la relance précédente, uniquement aux destinataires **encore joignables** (lien communicant et « ne pas solliciter » rejugés à l'instant) qui n'ont pas lu la version courante ; un envoi par personne ; avis neutre. Journal : acte `relancee`.
- Correctif de garde : `ent_pub_audience_critere` (colonne `eleve_id` ajoutée en AN1c) déclarée `Deplacer` dans le registre de fusion d'élèves.

Hors lot : écrans (suivi, relance, prise de connaissance) ; suivi agrégé par rubrique ; relance par un autre canal.

Tests : `ent-db/src/tests_publications_an3.rs` (suivi, relance trop tôt, empreinte fausse, 2 relances puis refus, prise de connaissance, journal).
