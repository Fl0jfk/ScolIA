# Socle 32 — rapport du lot ET2 (code) : espaces de cours

**Date :** 2026-12-05 — **Branche :** `claude/project-thread-c9nqd6` (partie de `origin/ENT`).
**Conception :** `docs/socles/32_BUREAUTIQUE.md` (sur `origin/ent-mc0hoe`) §6.4, §8.1 à §8.3, §17.1, §18, §19.1, §24, §27.
**Niveau atteint :** *implémenté et testé* en local (voir §5). **Non validé** par Florian, **pas prêt pilote**, rien déployé, aucune donnée de production touchée.

## 1. Ce qui est livré

| ETR | Action | Où |
|---|---|---|
| 100 | Proposer à la rentrée un espace par cours (tâche, idempotente, un cours = un espace, cours sans professeur ignoré) | `espaces_proposer_cours` |
| 101 | Ouvrir l'espace aux élèves à une date choisie (défaut : rentrée, ou aujourd'hui) | `espaces_cours_ouvrir` |
| 102 | Reconduire la **structure de dossiers** d'une année antérieure (sans contributions) | `espaces_cours_reconduire` |
| 108, 109 | Archiver (lecture seule) ; rouvrir (animateur ou direction, un an après la fin d'année) | `espaces_cours_archiver`, `_rouvrir` |
| 140 | Membres effectifs ; l'origine (calculé, ajouté) n'est servie qu'aux animateurs | `espaces_cours_membres` |
| 141, 145 | Ajouter un membre nominatif (collègue actif ; élève seulement s'il est en cours chez l'animateur, R-ET12) | `espaces_cours_membre_ajouter` |
| 142 | Retirer un membre ajouté ou **exclure** un membre calculé (motif codé, daté) | `espaces_cours_membre_retirer` |
| 143 | Changer le rôle d'un membre ajouté ; un élève n'est jamais animateur | `espaces_cours_membre_role` |
| 144 | Ce que voit un élève arrivé en cours d'année (réglage) | `espaces_cours_visibilite_arrivant` |
| 146 | Transférer l'animation | `espaces_cours_transferer` |
| 147 | Historique des membres (journal) | `espaces_cours_historique_membres` |

**Migration 2644** (plage 2640–2659 du socle 32, imposée par la conception ; aucune collision avec 2900+ ni 2960+) : réglages sur `ent_espace`, un cours = un espace (index unique), clés composites vers `ent_cours` et `ent_annee_scolaire`, fonction `ent_espace_membres_a(établissement, espace, jour)` = **calculés − exclus + ajoutés** à la date (R-ET1, R-ET11). **Aucune table nouvelle** : compteurs RLS et registre des tables inchangés.

Membres calculés : professeurs = interventions actives du socle 6 (titulaire, co-enseignant, suppléant, intervenant : animateurs ; assistant : contributeur), repli sur le titulaire de compte d'un service sans intervention ; élèves = public du cours à la date (socle 5), à partir de la date d'ouverture, contributeurs (lecteurs si les contributions sont fermées). Un espace archivé garde les membres de l'année (calcul borné à la fin d'année). Les commandes ET1 lisent désormais cette fonction (espaces libres inchangés) ; l'ancienne vue ne contient plus que les ajoutés.

Cas limites couverts par test : CET-01 (élève qui quitte la classe), CET-02 (un seul espace), CET-04 (suppléance : transfert, titulaire garde l'animation), CET-05 (jamais sans animateur), archivage et réouverture, délai de réouverture.

## 2. Limites connues (honnêtes)

1. **Les élèves n'ont encore aucune porte d'entrée (ET2b).** Le droit `espaces.utiliser` n'est pas donné au rôle élève ; de plus, une **fiche « personne » d'élève n'existe que pour les majeurs** (`ent_personne.eleve_id`, migration 120) : les membres calculés élèves n'apparaissent que si cette fiche existe. ET2b doit créer la fiche à l'activation du compte, ouvrir le droit, appliquer R-ET22 (ZIP refusés), désarmer les PDF, journaliser les téléchargements, et le filtre « depuis son arrivée » (le réglage est stocké, pas encore appliqué à la liste).
2. **Reconduction des éléments** non faite : `ent_espace_version.objet_id` est unique ; partager un objet entre deux versions suppose de relâcher l'unicité et de compter les références avant l'effacement physique (purge de la corbeille). Seule la structure de dossiers est reconduite.
3. **Proposition** : tâche appelable (`espaces_proposer_cours`), pas encore branchée à l'ordonnanceur ni à une route ; l'avis aux professeurs est une notification neutre.
4. Gel d'élève, commentaires, signalements : lot ET6. Espaces `classe`, `groupe`, `projet`… : lot ET3. PP, CPE, AESH (rôles calculés autres que professeur et élève) : lots suivants (R-ET14 sur attestation du socle 35).
5. Aucun écran Leptos.
6. Pas de délai de grâce de 7 jours après la fin d'une intervention (alors que `ent_prof_sur_cours` en donne un en lecture) : à aligner si le pilote le souhaite.

## 3. Écarts et hypothèses (D-031)

- Un espace **proposé** se prépare déjà (les animateurs y déposent) ; seule l'**archive** est en lecture seule (`exiger_ouvert`).
- Réouverture : « dans l'année suivante » lu comme un an après la fin de l'année scolaire de l'espace.
- Plage de migrations : le pilote a demandé 2960–2979 ; non utilisée, la plage du socle 32 est propre et déjà au registre.

## 4. Routes

`POST /espaces/{id}/cours/ouvrir|archiver|rouvrir|transfert|arrivants|reconduire`, `GET|POST /espaces/{id}/cours/membres`, `GET …/membres/historique`, `DELETE …/membres/{personne}?motif=`, `POST …/membres/{personne}/role`. Droit et rôle d'espace relus en base dans chaque commande ; non-membre = 404.

## 5. Vérifications

Voir le message au pilote (résultats des tests de non-régression, CI de la PR).
