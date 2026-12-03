# Socle 35 — IN8b suite : prévenir les professeurs d'accueil (INC-232)

Conception : `35_INCLUSION_IN8B_SUITE_CONCEPTION.md` (avec ses corrections après contre-revue). Migration 6431.

## Livré (implémenté, testé en CI)
- **Classe d'accueil** (`classe_accueil_id`, facultative, figée par la garde SQL) sur une inclusion. Elle doit appartenir à l'établissement et à une année non clôturée, sinon refus.
- **Prévenance de début** : à la planification, les intervenants (titulaire, co-enseignant, suppléant) à la date du jour des services **ouverts** de la classe et de ses groupes, dont la matière du référentiel porte le libellé saisi (casse et accents ignorés), reçoivent un avis « Nouvel accueil dans votre cours ». Dédoublonnés par compte ; agents fusionnés, sans compte ou hors établissement ignorés.
- **Prévenance de fin** : au retrait de l'inclusion et à la sortie du dispositif (une inclusion close, un avis par professeur).
- **Réponse** : `POST /inclusion/collectifs/{membre}/inclusions` renvoie `{ id, professeurs_prevenus }` ; `0` n'est pas une erreur (matière libre sans service correspondant).
- **Confidentialité** : le texte ne contient ni nom d'élève, ni nature du dispositif, ni la matière saisie librement ; canal push seulement ; les deux genres (`inclusion_accueil`, `inclusion_accueil_fin`) sont dans `canal_externe_neutre`. Une erreur d'envoi annule l'opération.

## Limites connues
- Un suppléant qui arrive après la planification n'est pas prévenu.
- Sans `matiere_id` choisi dans une liste, l'appariement peut tomber à 0 professeur.
- Corriger une erreur de classe = retirer puis recréer (deux avis).

## Pas fait
- **INC-237** (modèles traduits) : conception seulement ; décisions de modèle à prendre avec la direction (validation, langue, catalogue).
