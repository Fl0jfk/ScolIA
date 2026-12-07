# Socle 24 — écrans web des comptes payeurs (livraison)

Statut : implémenté et testé (unitaires, clippy SSR et wasm32). Non validé par un utilisateur, pas prêt pilote.

## Fait
- **Guichet financier** `/web/guichet` (`facturation.guichet`) : preuve d'identité du payeur (présentiel, espace connecté, rappel au numéro enregistré), recherche par nom et prénom complets, un seul compte à la fois (solde en phrase, échéances, documents selon le rôle ; l'accueil n'a pas les documents). L'écran prévient que chaque recherche et chaque consultation est journalisée et comptée dans le quota quotidien ; aucune relance automatique. 403 affiché comme information.
- **Payeurs d'un élève** `/web/payeurs` : répartition en vigueur par catégorie et par date (parts en pourcentage, rang, origine, alerte si catégorie non facturée) ; proposition d'une répartition (jusqu'à 4 payeurs, pièce de répartition facultative : avec pièce effective, sans pièce en attente d'acceptation) ; conséquences sur les pièces déjà émises, regroupées par changement de payeur : appliquer (confirmation, brouillons à émettre ailleurs) ou refuser (motif obligatoire).
- Client `ent-web-api/src/finances_comptes.rs` (types partagés d'`ent-types`, ré-exportés en `finances_comptes_types`), modèle pur `modules/finances_comptes/modele.rs` (parts en points de base, validation de forme, regroupement), CSS `finances-comptes.css`, menu (« Guichet financier », « Payeurs d'un élève »).

## Règles tenues
Aucune règle métier côté écran : somme des parts, pièce exigée, comptes liés à l'élève, quota et droits restent au serveur. Montants en centimes, parts en points de base, jamais de flottant. Aucune adresse ni IBAN affichés.

## Reste à faire (lots suivants)
- Espace famille : mes comptes (`/finances/mes-comptes`), acceptation ou refus d'une désignation, demande de répartition d'un parent seul.
- Pièce jointe d'un jugement (document), transfert à l'élève majeur, prises en charge d'organismes, tâches, journal financier, réglage du quota du guichet, création de compte d'organisme.
