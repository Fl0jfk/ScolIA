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
  des tentatives terminées des années ouvertes sont recalculés (une tentative d'une année close garde son score et le numéro du
  corrigé qui l'a notée, R-C28) ; le journal `ent_cdt_exercice_correction` (ajout seul) garde la version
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
- **Réponses au fil de l'eau** (CC-66) ; une coupure de plus d'une minute est créditée au chronomètre à la reprise **sur un autre
  appareil**, **10 minutes au plus** par tentative et jamais plus de la moitié de la durée accordée. À l'expiration, la tentative
  est close « par le temps » avec les réponses déjà enregistrées (et l'événement `cahier.tentative_terminee` est publié).
- **Temps majoré appliqué seul** (CC-65) : la durée accordée tient compte du fait utile `temps_majore` (socle 35, simulé), sans
  jamais servir le motif ni le pourcentage. Un temps majoré **sans pourcentage** connu supprime le chronomètre pour cet élève
  (§15 : jamais de temps limité sans la majoration).
- **Correction côté serveur**, déterministe : tout ou rien pour les choix et les réponses écrites ; au prorata pour les trous,
  les associations et l'ordre ; casse et accents ignorés sauf réglage ; apostrophes typographiques tolérées ; virgule
  décimale acceptée. Corrigé servi selon le réglage : après chaque question (CC-85 : la question répondue seule, et sa réponse
  ne change plus), à la remise, après la **clôture du ramassage la plus tardive du travail** (mode « après l'échéance »), ou
  jamais (le score proposé reste visible). Tant que l'élève peut encore repasser l'exercice (une autre tentative possible),
  les modes « question » et « remise » ne servent que le verdict de chaque question (`correcte`, points, `complete = false`),
  sans bons choix, réponses acceptées ni explication ; le corrigé complet vient avec la dernière tentative.
- Un travail retiré de la diffusion, ou un élève sorti de son public, n'accepte plus de réponse (la remise reste possible).
- Une tentative terminée ne se rouvre pas ; ses réponses sont gelées en base ; rien ne se supprime.
- **Aucune note** (R-C20) : un score est une proposition ; rien n'est écrit dans le socle 21.

**Événements** : `cahier.tentative_terminee` (agrégat tentative, élève, sans score) et `cahier.exercice_corrige`.

**Routes** : 9 côté professeur, 5 côté élève, sous `/cahier/c10/*` (inventaire des routes, matrice 401, cloisonnement entre
établissements dans `separation.rs`).

## Choix par défaut (D-069)

1. Choix multiple noté **tout ou rien** (pas de points partiels ni de pénalité) ; trous, associations et ordre **au prorata**.
2. Un élève peut commencer une tentative jusqu'à la **clôture du ramassage** du travail (S20-09, 14 jours après l'échéance
   effective par défaut), pas seulement jusqu'à l'échéance ; une tentative ouverte à la clôture est close « par l'échéance ».
3. Crédit de coupure : interruption de plus de 60 secondes, plafond de **10 minutes** par tentative et de la moitié de la durée
   accordée, **seulement à la reprise sur un autre appareil** (contre-revue M2, voir plus bas).
4. La famille ne voit ni les tentatives ni les scores dans ce lot (prudence, comme les copies du lot C5 avant retour).
5. Le partage à la discipline exige que l'auteur enseigne la discipline à la date ; un collègue lit l'exercice partagé
   seulement s'il l'enseigne aussi à la date.
6. On ne joint à un travail que ses propres exercices (copie d'abord) : un exercice d'un collègue pourrait changer de version
   ou être archivé sans que le professeur du travail le sache.
7. Mode « après chaque question » : une question corrigée ne se rerépond pas.
8. La question « facultative » est enregistrée, mais ne change ni la passation ni le barème tant que les variantes allégées
   du lot C7 ne la lisent pas.
9. Mode « après l'échéance » (contre-revue E1) : le corrigé est servi après la clôture du ramassage **la plus tardive** du
   travail (clôture fixée du travail, sinon échéance effective la plus tardive, délais individuels compris, plus le délai de
   ramassage), pas après l'échéance de l'élève : plus personne ne peut alors commencer ni écrire. Un camarade à délai
   prolongé retarde donc le corrigé de toute la classe. **À trancher par Florian** : l'autre voie est de refuser le début
   d'une tentative après l'échéance effective en ce mode (corrigé plus tôt, mais passation plus courte).
10. Modes « remise » et « question » avec plusieurs tentatives (contre-revue M1) : verdict seul tant qu'une tentative reste
   possible (toutes faites et closes, ou ramassage clos : corrigé complet). **À trancher par Florian** : autres voies, refuser
   ces modes avec plus d'une tentative, ou seulement avertir le professeur dans l'éditeur.
11. Crédit de coupure (contre-revue M2) : `dernier_signe_le` n'avance qu'aux enregistrements ; un silence sur le même appareil
   n'est pas une coupure démontrée (un élève qui réfléchit sans enregistrer aurait doublé un temps court). Défaut prudent :
   pas de crédit sur le même appareil (un rechargement de page après une coupure réseau ne crédite donc rien), plafond à la
   moitié de la durée accordée. **À trancher par Florian, avec l'écran (C11)** : un vrai signe de vie (battement toutes les
   20 s qui avance `dernier_signe_le`, seule une absence de battements étant une coupure) rendrait le crédit au même appareil.

## Ce qui n'est pas fait (suite)

- **Verser un score au socle 21** (CDT-197, EVA-265) : attend le barème détaillé V3f (PR 181, pas encore sur ENT). Le score
  proposé et la version du corrigé sont prêts à être lus par ce versement ; CC-64 « proposition de mise à jour d'un résultat
  déjà versé » viendra avec lui.
- Exercices dans une **variante** (C7) ; images et sons par le socle 7 ; QCM proposés par l'IA (CDT-237, lot C12).
- **Écrans** Leptos (éditeur, passation au clavier, statistiques) et **mobile** (lot C11).
- Notifications : les événements sont publiés, aucun avis n'est encore branché.

## Contre-revue (2026-11-28) et correctifs

Contre-revue indépendante : `revues/20_C10_EXERCICES_AUTO_CONTRE_REVUE.md` (code relu à `40a3e6594`), verdict « versable après
correctifs ». Sort de chaque constat :

| Constat | Sort |
|---|---|
| **E1** corrigé « après l'échéance » servi alors que la passation reste ouverte jusqu'à la clôture | Corrigé : corrigé servi après la clôture du ramassage la plus tardive du travail (`cloture_la_plus_tardive`), fenêtre du camarade à délai prolongé fermée par défaut (D-069 point 9). Test `c10_correction_apres_echeance_attend_la_cloture_du_ramassage`. |
| **M1** corrigé servi entre deux tentatives (modes « remise », « question ») | Corrigé, défaut prudent (D-069 point 10) : verdict seul (`complete = false`) tant qu'une tentative reste possible. Tests `c10_corrige_reserve_a_la_derniere_tentative`, `correction_incomplete_sans_rien_du_corrige`. |
| **M2** crédit de coupure gagné sans coupure, même appareil | Corrigé, défaut prudent (D-069 point 11) : crédit à la reprise sur un autre appareil seulement, plafond 10 min et moitié de la durée accordée (`credit_coupure`). Test pur `credit_de_coupure_seulement_sur_un_autre_appareil_et_plafonne` ; le scénario base vérifie qu'une reprise sur le même appareil ne crédite rien. |
| **M3** « ordre » à deux éléments toujours servi à l'envers | Corrigé : pas de rotation sous trois éléments. Test pur `ordre_a_deux_elements_les_deux_ordres_sont_servis`. |
| **M4** rectification bloquée par une tentative d'année close | Corrigé : seules les tentatives des années non gelées sont recalculées (`tentatives_recalculees` ne compte qu'elles). Test `c10_rectification_epargne_les_tentatives_d_une_annee_close`. |
| **M5** temps majoré sans pourcentage : chronomètre normal | Corrigé : pas de chronomètre pour cet élève (`majoration` rend `None`). Tests `temps_majore_sans_pourcentage_pas_de_chronometre` (pur) et `c10_temps_majore_sans_pourcentage_sans_chronometre`. |
| F1 réponses après retrait du travail ou sortie du public | Corrigé : `repondre` refuse (409) ; la remise reste. Test `c10_travail_retire_plus_de_reponse`. |
| F2 pas d'événement à la clôture par le temps ou l'échéance | Corrigé : `c10_expirer` publie `cahier.tentative_terminee` ; `terminer` ne le publie plus en double. Vérifié dans le scénario de coupure (compte des événements). |
| F3 numéro de corrigé lu avant le verrou | Corrigé : numéro pris du rechargement fait sous verrou. La remise concurrente notée sur l'ancien corrigé reste (repérable par `version_corrige`) : ordre des verrous à revoir avec CDT-197. |
| F4 statistiques « en cours » pour une tentative échue | Non corrigé (écriture dans une lecture à décider) : la tentative est close au prochain geste de l'élève ; à reprendre avec l'écran des statistiques (C11), qui pourra afficher « temps écoulé, non remise ». |
| F5 ordre attendu d'une question « ordre » non rectifiable | Non corrigé (nouvelle colonne d'ordre attendu, hors correctif sûr) : une erreur d'ordre se corrige par une nouvelle version, sans recalcul des tentatives passées. |
| F6 corrigé exportable dans l'extrait d'un élève | Corrigé : `ent_cdt_choix`, `ent_cdt_question`, `ent_cdt_reponse_attendue` déclarées `hors_export_par_eleve` (raison écrite, sans `eleve_id`, vérifié en base par `hors_export_par_eleve_est_justifie_et_sans_eleve`). |
| F7 coût de la banque et de la rectification | Non corrigé (performance, pas de déni de service par un élève) : requête agrégée pour la banque et mise à jour groupée à faire si une banque réelle le demande. |
| F8 l'auteur parti du cours rectifie encore | Non corrigé (rien n'est versé au 21) : à revoir avec CDT-197. |
| F9 tests manquants | Ajoutés pour E1, M1, M2, M3, M4, M5, F1, F2 ; le test du joint d'un exercice de collègue crée vraiment l'exercice (`if let Ok` retiré). |
| F10 séparation HTTP sur identifiants inexistants | Complété côté service : `c10_un_autre_etablissement_ne_voit_ni_n_ecrit_rien` vise depuis B un vrai exercice, un vrai travail joint et une vraie tentative de A (introuvable ou refus, rien d'écrit). La graine HTTP de B reste sans exercice. |

## Tests

- Base (feature `labo`, `tests_cahier::c10`) : 13 scénarios (dont 6 de la contre-revue, ci-dessus) — banque privée, éditeur, figeage, nouvelle version ; passation,
  sujet sans corrigé, réponses au fil de l'eau, score, gel, statistiques ; tentative unique, reprise sur un autre appareil,
  coupure créditée et plafonnée, expiration, nombre de tentatives, exercice passé non retirable ; temps majoré sans motif ;
  correction après chaque question ; corrigé faux rectifié et recalcul journalisé ; public, rôles et cloisonnement.
- Purs (`cahier_c10::tests`) : normalisation, chaque type de question, sujet sans corrigé et ordre toujours mélangé, ordre à
  deux éléments, temps majoré (avec et sans pourcentage), crédit de coupure, correction incomplète.
- Gardes communes : registre des tables, RLS (+9), fusion d'élèves, séparation HTTP (14 routes avec identifiants de B, 2 routes
  bornées à l'établissement de la session).
