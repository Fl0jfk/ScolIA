# Socle 35 inclusion, lot IN8b : alerte à l'échéance de la durée UPE2A (INC-236)

Lot partiel d'IN8 : le seul point de la liste « à faire » d'IN8a qui ne demande ni migration ni modèle de document.

## Livré

- `GET /inclusion/upe2a/echeances?jours=N` (60 par défaut, 0 à 366) : les élèves encore dans un dispositif UPE2A dont la date d'entrée + 12 mois tombe dans les `N` jours, échéances dépassées comprises (`jours_restants` négatif). Triée par échéance.
- Droits : la gestion (référent, direction) voit tous les dispositifs UPE2A, le coordonnateur les siens, un autre personnel une liste vide ; un rôle non personnel reçoit « interdit ». Les élèves que l'acteur ne voit pas (socle 2) sont omis. Lecture tracée (objet `collectif`).
- Aucune migration, aucune table, aucune donnée nouvelle ; aucune notification automatique.

## Hypothèse à confirmer [H]

La durée d'accueil de 12 mois, renouvelable, est la durée usuelle en UPE2A ; elle n'a pas été vérifiée sur le texte officiel. Elle est codée en dur dans la requête (`interval '12 months'`) : à rendre paramétrable si la direction doit la fixer.

## Reste à faire (IN8b)

- Prévenance automatique des professeurs d'accueil et de la famille (INC-232) et envoi de l'alerte d'échéance (aujourd'hui, simple lecture).
- Documents traduits pour la famille (INC-237), modèles validés, jamais de traduction automatique (R-INC24).

## Tests

`tests_inclusion_in8a.rs::in8b_echeances_upe2a_droits_et_fenetre` : droits, bornes du délai, fenêtre, ULIS exclu, coordonnateur, personnel sans dispositif.
