# Socle 35 — IN12 : RLS stricte des tables d'inclusion (livraison partielle)

Plan : IN12 = « test strict » (2718) et « retraits » (2719). Cette livraison ne couvre que le test, sans migration.

## Livré (implémenté, testé en CI)
- `in12_toutes_les_tables_d_inclusion_sont_sous_rls_forcee` : toute table `ent_inc_*` (39 aujourd'hui) a RLS activée **et forcée** et la politique `ent_rls_etablissement`. Une table ajoutée plus tard sans `ent_rls_poser` fait échouer le test.
- `in12_isolation_stricte_entre_etablissements` : sous le rôle applicatif strict (sans contournement), sans contexte aucune ligne n'est visible ; avec le contexte d'un autre établissement, ni lecture, ni modification, ni suppression, ni insertion au nom d'autrui ; la ligne est intacte vue par le propriétaire.

## Pas fait (sur décision)
- **Migration 2719 : retrait des tables héritées (212) et des routes de l'ancienne interface** : destructif, après la durée d'archive et une sauvegarde vérifiée (E8). Je ne le fais pas sans décision.
- Isolation vérifiée sur une table représentative ; la garde statique couvre les 39 pour la configuration RLS.
