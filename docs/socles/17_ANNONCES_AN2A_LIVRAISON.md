# Socle 17, lot AN2a : validation à quatre yeux (livraison)

**Date :** 2026-12-05. **Conception :** §9.2, R-PB10, CP-28. **Statut :** implémenté et testé en local (labo PostgreSQL 16) ; non validé par un utilisateur. **Migration :** 2344. Empilé sur AN1c.

## Règles tenues

- **Seuil (S17-01)** : une validation est exigée si la publication vise tout l'établissement ou plus de 200 personnes. En dessous, l'auteur publie directement. L'aperçu rend `validation_requise`.
- **Pas de publication directe au-dessus du seuil** : `publier` sur un brouillon soumis au seuil est refusé (« se valide d'abord par une autre personne »).
- **Quatre yeux** : `POST /publications/{id}/soumettre` (auteur), file `GET /publications/a-valider`, aperçu exact `POST …/apercu-validation`, `POST …/valider`, `POST …/renvoyer` (commentaire obligatoire). Le valideur est une **autre personne** qui publie pour tout l'établissement ; l'auteur est refusé (403) ; le CHECK `validee_par_user_id IS DISTINCT FROM auteur_user_id` le garde aussi en base.
- **Ce que le valideur a vu est ce qui part** : la validation retient l'empreinte de diffusion (texte, critères, destinataires). Si le texte ou l'audience change ensuite, la publication est refusée et se soumet de nouveau.
- **Renvoi** : l'auteur lit le commentaire, corrige (la modification repasse la publication en brouillon, nouvelle version) puis soumet de nouveau. Une publication validée n'est plus modifiable : elle se publie ou se retire.
- **Retrait** possible depuis chaque état avant diffusion (motif obligatoire). Journal : `soumise`, `validee`, `renvoyee`.
- **Jamais de validation automatique** au bout d'un délai.

## Écran

La page Publications affiche, pour qui valide, la section « À valider » (relire l'aperçu, valider ou renvoyer avec un commentaire) ; pour l'auteur, le bouton de l'aperçu devient « Demander la validation… » au-dessus du seuil, et le commentaire d'un renvoi s'affiche sur la ligne.

## Hors lot

Délégation de la validation par rubrique (« la CPE valide la vie scolaire », R-PB11) et suppléance du valideur absent ; notification neutre au valideur à la soumission ; modification d'un brouillon renvoyé depuis l'écran (l'API existe) ; programmation, épingle, corrections de forme et de fond (AN2b et suivants).

Tests : `ent-db/src/tests_publications_an2a.rs` (parcours complet : refus direct, soumission, auteur refusé, aperçu identique, empreinte fausse, renvoi, correction, validation, publication, garde en base, journal), 1 test de domaine, 1 test de modèle d'écran.
