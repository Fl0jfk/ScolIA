# Socle 40, lot R5 (première tranche) : les allergènes des menus (livraison)

**Date :** 2026-12-05. **Branche :** `claude/sante-mobile` (empilée). **Conception :** `docs/socles/40_RESTAURATION.md` §11 et §11.2 (branche `ent-mc0hoe`). **Migration :** 2805 (plage 2800–2819). `MIGRATION_TAG` inchangé.

Les familles voient les menus ; il leur manquait les allergènes (règlement UE 1169/2011, annexe II : information écrite des 14 allergènes pour les repas servis en collectivité). Cette tranche ajoute **la déclaration par ligne de menu** et **la lecture famille**, sans refondre les menus en plats réutilisables (reste du lot R5).

## Ce qui change

| Élément | Livré |
|---|---|
| Table `ent_menu_cantine_allergenes` (2805) | une ligne par (menu, entrée / plat / dessert) : `presents`, `traces` (CHECK : seuls les 14 codes, jamais présent et en traces), clé composite vers le menu, RLS. |
| Fraîcheur | un déclencheur efface la déclaration d'une ligne dont le texte change (CRS-24) : jamais d'allergènes périmés sous un autre plat ; republier le même texte n'efface rien. |
| `PUT /menus-cantine/{id}/allergenes` | gestion de la restauration (`repas.gerer`) : `{ "lignes": [{ "ligne": "plat", "presents": [...], "traces": [...] }] }` ; remplace la déclaration des lignes envoyées ; une ligne vide du menu ne se déclare pas ; « aucun allergène » est une déclaration (listes vides). |
| `GET /menus-cantine/allergenes?debut&fin` | **route famille** : mêmes accès que `GET /menus-cantine` (famille et élève : menus **publiés** seulement ; personnel : tout). Chaque ligne non vide du menu porte `declare` : `false` se lit « **non renseigné** », jamais « sans allergène ». Période de 93 jours au plus. |
| Les 14 codes | `gluten`, `crustaces`, `oeufs`, `poissons`, `arachides`, `soja`, `lait`, `fruits_a_coque`, `celeri`, `moutarde`, `sesame`, `sulfites`, `lupin`, `mollusques`. |

Aucune donnée d'élève ni de santé : ce sont des faits du menu. Le filtre personnel des familles (« signaler les plats contenant du lait ») reste **sur l'appareil** (R-RS17) : le serveur ne le voit ni ne le garde.

## Choix par défaut, à relire

1. **Publication non bloquée** : R-RS20 (un menu n'est pas publiable tant qu'un allergène est « non renseigné ») est **reportée** avec les plats réutilisables ; en attendant, l'application montre « Allergènes non renseignés » en toutes lettres. Bloquer maintenant casserait la publication existante (graine, laboratoire, Next.js) sans plats.
2. **Pas de catalogue servi** : les libellés des 14 allergènes sont ceux des applications (liste réglementaire fermée).

## Reste du lot R5

Plats réutilisables, blocage à la publication (R-RS20), contrôles végétarien et fréquences, avis aux familles quand un plat change d'allergènes (CRS-24), signal « plat contenant l'allergène d'une consigne » pour la cuisine.

## Tests

`ent-db` `tests_restauration_r5` (4, base locale) : « non renseigné » par défaut et brouillon invisible pour une famille ; déclaration dédoublonnée et triée, « aucun allergène » distinct de l'oubli, lecture élève identique à la famille ; refus (allergène hors des 14, présent et en traces, ligne inconnue ou doublée, ligne vide, aucune ligne, période) ; droits (parent, élève, professeur ne déclarent pas) ; texte changé = déclaration effacée, texte identique = conservée ; CHECK et clé composite en base.

## Compteurs (règle 28)

Tables avec RLS **+ 1** (`ent_menu_cantine_allergenes`), registre des données **+ 1**, liste de `migrate.rs` **+ 1** (2805, en fin de tableau), `Action::TOUTES` inchangé.
