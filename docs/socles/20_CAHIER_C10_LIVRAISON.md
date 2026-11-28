# Socle 20, lot C10 : exercices à correction automatique — livraison

Branche `claude/project-thread-l8uo51`, partie d'`origin/ENT` (06333a59), le 2026-11-28. Conception : `20_CAHIER_DE_TEXTES.md`
§15 (exercices), §18.8 (CC-64 à CC-67), §24.1 (modèle `ent_cdt_exercice*`), R-C20, R-C31, R-C43, CC-85 ; actions CDT-119,
CDT-138, CDT-173, CDT-198, CDT-267.

## Ce qui est fait

**Migration 713** (`713_cdt_c10_exercices.sql`, numéro attribué par le coordinateur, fin du tableau de `migrate.rs`, règle 38) :
9 tables, clés composites, RLS, registre, gardes en base. Détail dans `MIGRATIONS.md` (mise à jour du 2026-11-28).

**Professeur** (droit d'écriture du cahier ; pour un travail : intervenant en saisie du cours à la date) :
- **Banque** (CDT-119) : ses exercices, privés ou partagés à sa discipline. Un collègue qui enseigne la discipline aujourd'hui
  lit un exercice partagé (auteur affiché) et le **copie** dans sa banque ; il ne le modifie pas. Une banque privée ne se sonde
  pas (404, comme un exercice inexistant). La banque ne montre que la dernière version de chaque exercice.
- **Éditeur** : huit types de questions (choix unique, choix multiple, vrai/faux, réponse courte, numérique avec tolérance,
  association, ordre, texte à trous `[[1]]`…), points à deux décimales, explication, question facultative (CDT-267, marquée
  seulement), réglages (tentatives 1 à 10, mélange, correction affichée, temps limité facultatif). Validation complète (un
  seul bon choix pour un choix unique, trous numérotés dans l'ordre et tous pourvus, etc.). Pas de code exécutable, pas de
  média (texte seul dans ce lot).
- **Versions figées** : un exercice joint à un travail programmé ou publié est figé (déclencheurs). Le modifier crée une
  **nouvelle version** (racine, parent, numéro) ; les travaux publiés gardent la leur ; une ancienne version ne se modifie plus.
  En base : questions et choix d'un exercice figé ne s'ajoutent, ne se retirent ni ne se réécrivent ; un exercice ne se
  supprime jamais (archivage).
- **Corriger un corrigé faux** (CC-64) : sur une version figée, l'auteur rectifie choix corrects, appariements, réponses
  acceptées, tolérance, casse, accents, explication, avec un motif. Le corrigé rectifié est revalidé ; les scores **proposés**
  de toutes les tentatives terminées sont recalculés ; le journal `ent_cdt_exercice_correction` (ajout seul) garde la version
  du corrigé, le motif, l'auteur et le nombre de tentatives recalculées ; la réponse dit combien de scores ont changé.
- **Joindre à un travail** (CDT-138) : liste ordonnée, 20 au plus, seulement ses propres exercices (copier d'abord celui d'un
  collègue). Un exercice déjà passé par un élève ne se retire plus. Année close : refusé.
- **Statistiques** (CDT-198) : par question (réponses, réussites, taux, cinq réponses les plus fréquentes, sans nom) et par
  élève du public du travail (tentatives, en cours, meilleur et dernier score). Aucun indicateur cumulé dans le temps (R-C43).
  Détail des tentatives d'un élève (réponses et correction).

**Élève** (seul un élève passe un exercice ; famille et personnels : 403) :
- Le travail doit être publié, visible et l'élève dans son public (sinon 404, pas de sondage).
- **Sujet sans corrigé** (R-C31) : ni `correct`, ni appariement, ni réponse acceptée, ni explication. Les éléments à
  ordonner sont toujours mélangés ; la colonne de droite d'une association est triée. Mélange stable par tentative.
- **Une seule tentative ouverte** (CC-67) tenue par un jeton d'appareil ; commencer depuis un second appareil **reprend** la
  même tentative et lui transfère le jeton ; l'ancien appareil ne peut plus écrire (409).
- **Réponses au fil de l'eau** (CC-66) ; une coupure de plus d'une minute est créditée au chronomètre à la reprise, **10 minutes
  au plus** par tentative. À l'expiration, la tentative est close « par le temps » avec les réponses déjà enregistrées.
- **Temps majoré appliqué seul** (CC-65) : la durée accordée tient compte du fait utile `temps_majore` (socle 35, simulé), sans
  jamais servir le motif ni le pourcentage.
- **Correction côté serveur**, déterministe : tout ou rien pour les choix et les réponses écrites ; au prorata pour les trous,
  les associations et l'ordre ; casse et accents ignorés sauf réglage ; apostrophes typographiques tolérées ; virgule
  décimale acceptée. Corrigé servi selon le réglage : après chaque question (CC-85 : la question répondue seule, et sa réponse
  ne change plus), à la remise, après l'échéance effective de l'élève, ou jamais (le score proposé reste visible).
- Une tentative terminée ne se rouvre pas ; ses réponses sont gelées en base ; rien ne se supprime.
- **Aucune note** (R-C20) : un score est une proposition ; rien n'est écrit dans le socle 21.

**Événements** : `cahier.tentative_terminee` (agrégat tentative, élève, sans score) et `cahier.exercice_corrige`.

**Routes** : 9 côté professeur, 5 côté élève, sous `/cahier/c10/*` (inventaire des routes, matrice 401, cloisonnement entre
établissements dans `separation.rs`).

## Choix par défaut (D-069)

1. Choix multiple noté **tout ou rien** (pas de points partiels ni de pénalité) ; trous, associations et ordre **au prorata**.
2. Un élève peut commencer une tentative jusqu'à la **clôture du ramassage** du travail (S20-09, 14 jours après l'échéance
   effective par défaut), pas seulement jusqu'à l'échéance ; une tentative ouverte à la clôture est close « par l'échéance ».
3. Crédit de coupure : interruption de plus de 60 secondes, plafond de **10 minutes** par tentative.
4. La famille ne voit ni les tentatives ni les scores dans ce lot (prudence, comme les copies du lot C5 avant retour).
5. Le partage à la discipline exige que l'auteur enseigne la discipline à la date ; un collègue lit l'exercice partagé
   seulement s'il l'enseigne aussi à la date.
6. On ne joint à un travail que ses propres exercices (copie d'abord) : un exercice d'un collègue pourrait changer de version
   ou être archivé sans que le professeur du travail le sache.
7. Mode « après chaque question » : une question corrigée ne se rerépond pas.
8. La question « facultative » est enregistrée, mais ne change ni la passation ni le barème tant que les variantes allégées
   du lot C7 ne la lisent pas.

## Ce qui n'est pas fait (suite)

- **Verser un score au socle 21** (CDT-197, EVA-265) : attend le barème détaillé V3f (PR 181, pas encore sur ENT). Le score
  proposé et la version du corrigé sont prêts à être lus par ce versement ; CC-64 « proposition de mise à jour d'un résultat
  déjà versé » viendra avec lui.
- Exercices dans une **variante** (C7) ; images et sons par le socle 7 ; QCM proposés par l'IA (CDT-237, lot C12).
- **Écrans** Leptos (éditeur, passation au clavier, statistiques) et **mobile** (lot C11).
- Notifications : les événements sont publiés, aucun avis n'est encore branché.

## Tests

- Base (feature `labo`, `tests_cahier::c10`) : 7 scénarios — banque privée, éditeur, figeage, nouvelle version ; passation,
  sujet sans corrigé, réponses au fil de l'eau, score, gel, statistiques ; tentative unique, reprise sur un autre appareil,
  coupure créditée et plafonnée, expiration, nombre de tentatives, exercice passé non retirable ; temps majoré sans motif ;
  correction après chaque question ; corrigé faux rectifié et recalcul journalisé ; public, rôles et cloisonnement.
- Purs (`cahier_c10::tests`) : normalisation, chaque type de question, sujet sans corrigé et ordre toujours mélangé, temps
  majoré.
- Gardes communes : registre des tables, RLS (+9), fusion d'élèves, séparation HTTP (14 routes avec identifiants de B, 2 routes
  bornées à l'établissement de la session).
