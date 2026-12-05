# Socle 35 — Inclusion sur le web Leptos (conception, 2026-12-03)

Aujourd'hui le serveur expose une centaine de routes `/inclusion/…` (IN0 à IN12) et les deux applis mobiles en lisent une dizaine ; **le web Leptos n'a aucun module inclusion** (ni types, ni client, ni entrée de navigation, ni droit). Or D-003 réserve au web les tâches complexes : dossiers et signatures, ESS, bilans, examens, liaisons, pilotage. Cette conception définit le module web, en **tranches livrables** (D-021 : conception, contre-revue, puis code).

Niveau : **proposé**. Les faits ci-dessous (routes, gardes) viennent du code d'`ent-api` et d'`ent-db` à la date du jour.

## 1. Faits qui contraignent la conception
- F1 Le serveur contrôle par **rôle et relation**, pas par code du moteur de droits : `in1_gestionnaire` = direction (`accompagnement.gerer`) **ou** référent inclusion en fonction ; coordonnateur UPE2A = agent désigné sur un dispositif ouvert ; AESH = affectation en cours ; lecture des mesures = `amenagements.lire` + relation à l'élève (`staff_eleve`) ; famille = titulaire d'un élève mineur ; élève = lui-même.
- F2 Le web décide l'affichage des entrées de menu avec `DroitsMoteur` (`/roles/mes-droits`). Celui-ci voit la gestion (`accompagnement.gerer`, `peut_gerer_accompagnement`) et la lecture des aménagements (`amenagements.lire`), mais **pas** le référent en fonction, le coordonnateur UPE2A ni l'AESH : un menu bâti sur lui seul cacherait l'inclusion à ces trois profils.
- F2bis **Cohabitation** : le web a déjà `/web/accompagnement` (direction : PAP, PPS, aménagements, générations antérieures), `/web/amenagements` (professeur : « mes élèves aménagés », route `/accompagnement/mes-amenagements`) et `/web/sante-enfant` (famille). Le module inclusion **ne les remplace pas** en W0 à W2 : chemins disjoints (`/web/inclusion…`, le `lien_actif` fonctionne par préfixe), liens croisés depuis l'accueil Inclusion, et convergence décidée plus tard (Q3).
- F6 Dépendances : `?langue=` sur `mes-convocations` (PR 248) et `GET /inclusion/mes-eleves-amenages` (PR 250) ne sont **sur ENT qu'une fois ces PR versées** ; W2 ne démarre qu'après elles. Aujourd'hui **aucun écran ne consomme les modèles traduits** hormis cette jointure : l'écran W1 doit le dire (voir §4).
- F3 Règle R-INC29 : aucun contrôle de rôle codé en dur côté web. L'interface n'est qu'un affichage ; chaque 403 doit être traité.
- F4 Les DTO serveur (`ent-db`) ne dérivent que `Serialize` ; le web vit dans un workspace séparé et partage `ent-types` avec `ent-api`.
- F5 Les réponses `/inclusion/` sont `no-store` et leur rejeu d'idempotence est refusé (409, réponse non conservée). Le web ne doit ni les mettre en cache ni les rejouer.

## 2. Socle web (tranche W0)
### 2.1 Une sonde serveur : `GET /inclusion/mes-acces`
Seule addition serveur de cette conception ; c'est une **règle d'affichage nouvelle**, pas une réutilisation pure des gardes (correction de la contre-revue). Réponse, en **capacités** de l'appelant lui-même :
```
{ "gestion": "droit" | "referent" | null,   // accompagnement.gerer, ou référent en fonction (jamais « un rôle »)
  "coordonnateur_upe2a": bool,              // dispositif UPE2A ouvert, agent non fusionné
  "accompagnant": bool,                     // affectation AESH en cours (EXISTS, sans verrou FOR SHARE)
  "lecture_mesures": bool,                  // pré-filtre : amenagements.lire avec une portée quelconque ; la route juge par élève
  "famille": bool,                          // au moins un élève mineur dont je suis titulaire (EXISTS, une requête)
  "eleve": bool }                           // compte élève lié
```
- Chaque champ ne concerne que l'appelant ; rien de plus n'est appris qu'en essayant les routes. `lecture_mesures` est un **pré-filtre** (la route reste juge, 403 traité).
- Calcul : requêtes `EXISTS` nommées dans `ent-db` (la requête du coordonnateur d'`inclusion_in8d.rs` est factorisée en `pub(crate)` ; l'AESH est réécrite sans verrou ; famille et élève : une requête, pas une par enfant). Réponse `no-store` (couche `sans_cache` des autres routes inclusion). Pas de trace nominative (aucun élève) ; la consultation de la sonde n'est pas journalisée.
- Tests serveur par rôle sur base de labo : direction, référent, référent retiré, coordonnateur (dispositif ouvert puis fermé), agent fusionné, AESH (affectation en cours, future), professeur, famille (titulaire d'un mineur, sans autorité, enfant majeur), élève, compta : seul l'attendu est vrai.
- Pourra servir aux mobiles pour remplacer l'heuristique `Capacites` (hors périmètre).
### 2.2 Types et client
- `ent-types/src/inclusion.rs` : DTO `Deserialize` + `Serialize` des écrans livrés, champs optionnels en `#[serde(default)]` (un champ serveur ajouté ne casse pas le web) ; **un test de parité** dans `ent-api` sérialise le DTO serveur et le désérialise en DTO web. Les listes fermées (les 5 documents) sont comparées à `ent_db::inclusion_in8d::DOCUMENTS` par un test de `ent-web-server` (précédent : `listes_fermees_alignees_sur_le_serveur`).
- `ent-web-api/src/inclusion.rs` : méthodes `ApiClient` typées, une par route, erreurs `ApiError` (le 403/404 sont des états d'écran, pas des pannes).
### 2.3 Navigation et accès
- Un contexte `AccesInclusion` (signal) vit dans `noyau/` (un module n'en dépend pas d'un autre), à côté de `DroitsMoteur`, qui reste la source des droits du moteur ; il est chargé après la connexion **et rafraîchi à l'entrée de `/web/inclusion`** (un référent peut être désigné en cours de session) ; vidé à la déconnexion. **Échec de la sonde = aucune entrée de menu** (jamais « tout afficher »), et l'accueil Inclusion affiche « Impossible de vérifier vos accès » avec « Réessayer ».
- Entrée de menu **« Inclusion »** (`/web/inclusion`) si l'un des champs est vrai : **la sonde est l'unique source** (pas de `droits.portail_famille` en parallèle, qui contredirait `famille`). Tests de menu pour chaque profil existant, parent et élève compris (`navigation.rs`).
- Page d'accueil `/web/inclusion` : cartes selon `AccesInclusion` (gestion, UPE2A, accompagnant, mes élèves, mes aménagements) et liens vers `/web/accompagnement`, `/web/amenagements`, `/web/sante-enfant`. Une carte absente = route inaccessible, mais l'URL directe affiche l'état « accès refusé » du serveur (403), jamais une page blanche.
### 2.4 Conventions (FRONTEND_LEPTOS.md)
Un module `modules/inclusion/` à sous-modules par écran ; chacun : `modele.rs` (logique pure testée en natif) + vues. Aucune dépendance entre modules. Libellés français, composants `ent-web-ui` seuls. Aucune donnée d'élève hors des écrans dédiés ; aucun stockage navigateur.

## 3. Écrans par acteur (cible) et tranches
| Tranche | Acteur | Écrans | Routes |
|---|---|---|---|
| **W0** | tous | socle §2 + accueil Inclusion | `mes-acces` |
| **W1** | direction, référent | **Modèles de documents traduits** (liste par document et langue, création d'une version, aperçu) ; **Paramètres** ; **Référents** | `modeles-traduits`, `parametres`, `referents` |
| **W2** | professeur, AESH, élève, famille | « Mes élèves à aménagement » (PR 250 ; non lus d'abord, accusé de lecture à l'ouverture avec confirmation ; lien croisé avec `/web/amenagements`) ; « Mes accompagnés » + notes ; « Mes aménagements » (+ avis de l'élève ; `?eleve=` obligatoire : l'élève passe son identifiant, la famille choisit d'abord l'enfant avec le composant `choix_enfant` existant) ; « Mes convocations » avec le modèle traduit choisi par `?langue=` (PR 248) | `mes-eleves-amenages`, `mesures/lecture`, `mes-accompagnes`, `mes-mesures`, `mesures/retour`, `mes-convocations` |
| W3 | gestion | Dossiers et versions : ouverture, rédaction, soumission, **signatures** (empreinte), reconduction, clôture ; besoins signalés ; accès et journal | `dossiers…`, `versions…`, `besoins…`, `journal` |
| W4 | gestion, professeurs | Réunions (ESS) : planifier, convoquer, tenir, comptes rendus, diffusion, bilans demandés/rédigés | `reunions…`, `mes-bilans-a-rediger`, `avis-a-rendre` |
| W5 | gestion, secrétariat | Examens (sessions, demandes, décisions), liaisons inter-établissements, tutorat, dispositifs collectifs et UPE2A, pilotage (conformité, cycle, statistiques) | `examens…`, `liaisons…`, `tutorats…`, `collectifs…`, `pilotage…` |
Chaque tranche est une PR (ou deux) indépendante, derrière W0.

## 4. Détail de W1 (écran des modèles traduits)
- **Entrée** : `gestion != null` ou `coordonnateur_upe2a`. Création : direction ou référent seulement (le coordonnateur reçoit 403 ; l'écran masque le formulaire pour lui mais traite le 403).
- **Honnêteté de l'écran** : bandeau « Ces modèles ne sont utilisés pour l'instant que dans la convocation aux réunions, pour la famille et l'élève qui demandent cette langue. Les autres documents partent dans la langue de l'établissement. »
- **Liste** : on charge **une fois** (200 lignes au plus, dernière version de chaque couple document × langue ; il n'existe pas d'historique des versions) ; **filtres locaux** document et langue dans `modele.rs` (un GET écrit une ligne d'audit : pas de requête par changement de filtre, pas de rafraîchissement automatique). Tableau document × langue avec `<th scope>`, légende, cellule vide = « aucun modèle ». Chaque texte porte `lang="{code}"` et `dir="rtl"` pour ar, fa, he, ur, ps, ku, sd (sinon `dir="auto"`).
- **Création**, contrôle local pur aligné **exactement** sur le serveur : document dans la liste fermée de 5 ; langue = 2 ou 3 lettres ASCII minuscules, **sans** trim ni mise en minuscules (`FR` et ` fr` sont refusés) et format seulement (pas d'appartenance à l'ISO 639) ; texte : trim, puis 1 à 8000 **points de code** (pas d'unités UTF-16, pas de `maxlength` HTML seul), compteur affiché, texte trimmé envoyé. Un texte vide affiche « Le texte est vide » (le message serveur « 8000 caractères au plus » serait trompeur). Rappels à la saisie : texte générique **sans donnée d'élève** (non contrôlé par le serveur) ; **inaltérable** une fois validé (ajout seul : une donnée saisie par erreur ne se retire pas par l'interface) ; seul le texte français fait foi ; aucune traduction automatique.
- **Envoi** : confirmation (« ce texte sera validé et ne pourra plus être modifié ; une correction crée une version »), bouton désactivé pendant l'envoi (une écriture à la fois), « version N créée » au 201. **Après une erreur réseau ou un délai dépassé, recharger la liste avant de proposer de réessayer** (la version a pu être créée). Le web n'envoie pas d'`Idempotency-Key` : deux envois = deux versions, d'où ces garde-fous.
- **Erreurs réelles** : 403 (« Vous n'avez pas accès »), 422 (texte du serveur rattaché au champ concerné, `aria-describedby`, `aria-invalid`), 5xx et réseau (réessayer), session perdue (reconnexion). Pas de 404 ni de 409.
- **Rendu** : texte échappé, `white-space: pre-wrap`, jamais de HTML (`inner_html` interdit). Dialogue de confirmation : titre statique, focus rendu au bouton d'origine, résultat annoncé en `aria-live`, longue prévisualisation sans piège de focus.
- **Paramètres** (lecture `in1_gestionnaire`) et **Référents** (désignation et retrait : à vérifier avant de dessiner les boutons, probablement direction seule via `in1_direction`) : détaillés avant leur code, dans la même PR de conception.

## 5. Détail de W2 (écrans quotidiens sur le web)
Mêmes règles que sur mobile (IN10a, IN8b suite) : l'ouverture des mesures d'un élève par un professeur **vaut accusé de lecture** et est confirmée ; la famille ne voit jamais l'avis de l'élève et n'a pas les touches d'avis ; le modèle traduit n'est joint qu'à la famille et à l'élève ; pas de rafraîchissement automatique des écrans qui tracent à chaque appel. Le web ne réécrit aucune règle : il affiche ce que le serveur rend.

## 6. Sécurité, accessibilité, tests
- **Sécurité** : pas de clé ni de logique d'autorisation côté client ; pas de cache navigateur des réponses `/inclusion/` ; aucun identifiant d'élève dans l'URL des écrans de liste (seulement sur les écrans de détail, comme le reste du web) ; en-têtes `no-store` conservés ; la déconnexion vide l'état du contexte `AccesInclusion`.
- **Accessibilité** : composants `ent-web-ui` (étiquettes, focus, contrastes) ; formulaires étiquetés, erreurs liées au champ ; tableau avec en-têtes de colonnes ; confirmation en dialogue accessible.
- **Tests** (FRONTEND_LEPTOS.md §9) : un test **contre le vrai backend** (`ent-web-server/tests/`, base labo : rendu, parcours principal, erreurs API, **un rôle refusé**) et un parcours navigateur (clavier, 375 px, axe-core) quand l'outillage le permet ; logique pure en natif (bornes, filtres, libellés, tri non lus d'abord) ; parité JSON serveur/web ; test serveur de `mes-acces` par rôle (direction, référent, coordonnateur UPE2A, AESH, professeur, famille, élève, compta : seul l'attendu est vrai) ; test web : le menu n'affiche « Inclusion » que si `mes-acces` le permet, et échec de la sonde = aucune entrée.

## 7. Risques et questions
- R1 **Aucune vérification locale du web** (pas de cible wasm ni de navigateur dans cet environnement) : on s'appuie sur `cargo check` natif des crates web et sur la CI (clippy, tests, build wasm). Annoncé comme tel.
- R2 `mes-acces` suppose une lecture par rôle ; un rôle paramétrable (moteur) pourrait donner `amenagements.lire` : couvert par `lecture_mesures` calculé avec `a_action_quelconque`, comme `inclusion_mes_eleves_amenages_for_actor`.
- R3 Volume : W3 à W5 sont de gros lots (dossiers signés, ESS, examens) ; chacun mérite sa propre conception détaillée avant code. Seules W0 à W2 sont figées ici.
- Q3 Convergence avec `/web/accompagnement`, `/web/amenagements` et `/web/sante-enfant` : à trancher avant W3 (qui remplace quoi).
- Q1 (direction, pilote) Qui lit les modèles traduits : coordonnateur UPE2A en lecture seule (comportement serveur actuel) ; faut-il aussi l'enseignant d'accueil ? Le web suit le serveur.
- Q2 (direction) Le **retour de l'élève** sur ses mesures (porté sur mobile et à porter sur le web en W2) supposait, selon la conception IN10a, une décision sur l'âge et l'accord des responsables : le serveur le limite à l'élève lui-même ; la décision reste à confirmer au pilote.

## 8. Niveau et suite
Conception : proposé. W0 à W2 : à implémenter et tester (natif + CI), non validés dans un navigateur. W3 à W5 : à concevoir.

## Livraison W0 (2026-12-04)
- Serveur : `GET /inclusion/mes-acces` (versé, PR 257). Web : `ent-types::inclusion::MesAccesInclusionDto`, `ent-web-api::inclusion`, `noyau/acces_inclusion.rs` (source unique de l'entrée de menu), `navigation::avec_inclusion`, page `/web/inclusion` (redemande la sonde à chaque ouverture, « Réessayer » en cas d'échec), tests natifs (7).
- Écart assumé par rapport à la conception : la sonde est aussi lue **une fois au chargement de la coquille** pour poser l'entrée de menu (une requête de plus après l'identité) ; la page, elle, la relit à chaque ouverture.
- Non vérifié ici : rendu navigateur (pas de wasm ni de navigateur en local), parcours clavier et lecteur d'écran ; compilation SSR et tests natifs seulement.

## Livraison W1a (2026-12-04) : modèles de documents traduits
- Écran `/web/inclusion/modeles-traduits` (lien depuis l'accueil pour la gestion et le coordonnateur UPE2A) : bandeau d'honnêteté, liste chargée une fois (filtres locaux), tableau avec `<th scope>`, texte échappé en `pre-wrap` avec `lang` et `dir`, formulaire de création pour direction et référent seulement, confirmation avant envoi, rechargement de la liste après erreur réseau ou 5xx (avertissement « la version a peut-être été créée »).
- Contrôles purs alignés sur le serveur (`modeles_modele.rs`) : langue 2 à 3 lettres ASCII minuscules sans trim, texte trimmé de 1 à 8000 points de code ; parité de la liste des documents et de la borne vérifiée par `in8d_parite_documents_et_borne_avec_ent_types` (ent-db).
- Non vérifié ici : rendu navigateur, clavier, lecteur d'écran, 375 px ; test contre le vrai backend (`ent-web-server/tests/`) non écrit dans cette PR.

## Livraison W1b-1 (2026-12-05) : réglages de l'inclusion
- Écran `/web/inclusion/parametres` (lien depuis l'accueil pour la gestion) : mode du document (direction seule ; le référent le voit, le serveur refuse son changement), rappel (1 à 365 jours), délai de convocation (0 à 90), organisation des AESH (type + nom facultatif d'une ligne de 120 caractères au plus). Lecture chargée une fois (tracée) ; bouton « Relire les réglages » après un conflit (409 : réglages modifiés ailleurs) ; confirmation avant de changer le mode ; `version` 0 = défauts, dit à l'écran.
- Contrôles purs alignés sur le serveur (`parametres_modele.rs`, 6 tests natifs).
- Reste de W1b : **référents** (désignation et retrait : direction seule via `in1_direction`, sélecteur d'agent à brancher sur l'annuaire du personnel, un référent ne se désigne pas lui-même).
- Non vérifié ici : rendu navigateur, clavier, lecteur d'écran ; pas de test contre le vrai backend.

## Livraison W1b-2 (2026-12-05) : référents de l'inclusion
- Écran `/web/inclusion/referents` (lien depuis l'accueil pour la gestion) : référents en fonction (depuis le…), anciens référents (du… au…), lecture chargée une fois (tracée). **Direction seule** : désigner (choix dans l'annuaire du personnel, filtré localement, 20 candidats au plus, comptes de connexion et agents en poste, jamais un référent déjà en fonction) et retirer (confirmation nommant la personne, historique conservé). Le serveur reste juge (direction seule, jamais soi-même, agent fusionné, déjà référent) ; après erreur réseau ou 5xx, la liste est rechargée et un avertissement dit que la désignation a peut-être été faite.
- Logique pure testée en natif (`referents_modele.rs`, 4 tests) ; 726 tests natifs du crate au total.
- Limite : on ne se désigne pas soi-même, mais l'écran ne sait pas quel agent est « moi » (pas de lien compte → agent côté web) : l'agent de la direction est proposé et le serveur répond 409 avec son message.
- Non vérifié ici : rendu navigateur, clavier, lecteur d'écran ; pas de test contre le vrai backend.

## Livraison W2a (2026-12-05) : mes élèves à aménagement
- Écran `/web/inclusion/mes-eleves` (lien depuis l'accueil pour qui peut lire les mesures) : les élèves de mon périmètre avec une mesure en vigueur, **non lus d'abord (ordre du serveur conservé)**, état « À lire » / « Mesures lues » en toutes lettres (badge doublé par la couleur, phrase complète pour le lecteur d'écran), recherche sans accent, filtre de classe, « à lire seulement ». Chargement **une fois** (lecture tracée par élève, dite à l'écran), aucun identifiant d'élève dans l'adresse.
- **Pas encore** : le détail des mesures d'un élève, l'accusé de lecture et l'avis ; ils viennent avec W2b (« mes accompagnés » et « mes aménagements » suivent la même logique que sur mobile).
- Q3 (convergence) : `/web/amenagements` (Santé S2-11) et cet écran coexistent ; ce dernier ne lit que les mesures diffusées par un dossier d'inclusion. À trancher avant W3.
- 749 tests natifs d'`ent-web-app` OK ; non vérifié : rendu navigateur, clavier, lecteur d'écran ; pas de test contre le vrai backend.

## Livraison W2b (2026-12-05) : « Mes accompagnés »
- Écran `/web/inclusion/mes-accompagnes` (capacité `accompagnant`) : élèves de mes accompagnements en cours, plages (jour, heures, nature) et libellés des mesures ; notes chargées **à la demande** par élève (lecture tracée côté serveur, aucun rafraîchissement) ; nouvelle note contrôlée comme le serveur (1 à 600 points de code après trim), confirmation « inaltérable », rappel « ni trouble ni diagnostic » (le serveur refuse) ; après erreur réseau ou 5xx, les notes sont rechargées avant de proposer de réessayer (pas d'`Idempotency-Key`).
- Types partagés `ent-types::inclusion` (`MonAccompagneDto`, `PlageAccompagnementDto`, `NoteAccompagnementDto`, `NouvelleNoteAccompagnementDto`) ; client `ent-web-api::inclusion`.
- Non vérifié ici : rendu navigateur, clavier, lecteur d'écran, 375 px ; test contre le vrai backend non écrit.

## Livraison W2c (2026-12-05) : « Mes convocations »
- Écran `/web/inclusion/mes-convocations` : réunions (équipe éducative, ESS, suivi, bilan) où la personne est convoquée, à venir d'abord, décisions des réunions tenues pour le personnel ; famille et élève peuvent demander le texte générique de la convocation dans une langue (`?langue=`, 2 ou 3 lettres minuscules comme le serveur), affiché échappé avec `lang` et `dir` ; liste chargée une fois, rechargée seulement quand la langue change.
- Entrée de l'accueil pour la famille et l'élève ; `mes-convocations` reste lisible par le personnel convoqué (le serveur décide).
- Non vérifié ici : rendu navigateur, clavier, lecteur d'écran ; test contre le vrai backend non écrit. Restent W2d (« Mes aménagements » et avis de l'élève, `?eleve=` et choix de l'enfant), puis W3 à W5.

## Livraison W2d (2026-12-05) : « Mes aménagements »
- Écran `/web/inclusion/mes-amenagements` : mesures de l'élève expliquées en mots simples. L'élève voit son propre dossier et donne son avis (« Ça m'aide », « Ça me gêne », « Je ne sais pas ») ; la famille choisit d'abord l'enfant (`ChoixEnfant`) et n'a ni l'avis ni les touches d'avis (le serveur ne lui rend jamais l'avis). Une lecture par enfant choisi (tracée côté serveur) ; l'avis donné s'affiche localement sans relire ; aucun identifiant d'élève dans l'adresse (le web passe `?eleve=` à l'API seulement).
- Reste : W3 à W5 (dossiers et signatures, réunions, examens, liaisons, tutorat, collectifs, pilotage), chacun après sa conception détaillée ; Q2 (âge et accord des responsables pour l'avis de l'élève) toujours à confirmer au pilote.
- Non vérifié ici : rendu navigateur, clavier, lecteur d'écran ; test contre le vrai backend non écrit.

## Conception et livraison W3a (2026-12-05) : besoins signalés et dossiers
**Conception (W3 découpée en W3a, W3b, W3c).** W3a : file des besoins et dossiers sans leurs versions. W3b : versions (création, rédaction, soumission, abandon, reconduction) et signatures (`a-signer`, empreinte). W3c : avis du médecin rendu (`avis-a-rendre`), accès et journal, invités. Q3 (convergence avec `/web/accompagnement` et `/web/amenagements`) reste à trancher avant W3b : W3a n'en remplace aucun.
- **Accès** : `gere()` (direction ou référent) ; les autres rôles reçoivent un refus affiché (le serveur renvoie 403). Le signalement d'un besoin par un professeur, la vie scolaire ou l'AESH n'est pas dans W3a : il demande le choix d'un élève hors de la gestion (périmètre par rôle) et sera conçu avec W3c.
- **Besoins** (`/web/inclusion/besoins`) : file chargée une fois (200 au plus, lecture tracée par élève), « Ouvrir un dossier » (piste fermée, échéance facultative `AAAA-MM-JJ`, confirmation, `besoin_id` joint) ou « Sans suite » (confirmation). Après chaque écriture la file est rechargée.
- **Dossiers** (`/web/inclusion/dossiers`) : liste (clos en option, une requête par bascule), filtres locaux piste et nom ; détail (étapes, avis, versions) **à la demande** ; gestes proposés selon piste et étape (`gestes`, aligné sur le serveur : PAP seulement avec avis, rédaction pour PPRE et MDPH en préparation), chacun confirmé ; clôture avec motif fermé (les mesures cessent à la date de clôture).
- **Honnêteté** : pas d'`Idempotency-Key` ; une erreur réseau sur l'ouverture d'un dossier laisse le serveur refuser un doublon (409 « déjà ouvert sur cette piste »). Le message du serveur est affiché tel quel.
- Types : `BesoinDto`, `DossierDto` et associés dans `ent-types::inclusion` ; `PISTES_DOSSIER` et `MOTIFS_CLOTURE` répliquent `ent-db` (parité à tester côté `ent-db`, non fait ici).
- Non vérifié : rendu navigateur, clavier, lecteur d'écran, 375 px ; test contre le vrai backend non écrit.

## Conception et livraison W3b (2026-12-05) : versions et signatures
- **Versions** (dans le détail d'un dossier, gestion) : liste, « Voir » charge la version à la demande (lecture tracée) avec mesures, signatures attendues et données, **empreinte** en groupes de 8 ; création (cases du catalogue de 14 mesures, 1 à 30, ordre du catalogue, confirmation) seulement en rédaction, signature ou vigueur, piste ≠ MDPH et aucune version en cours ; reconduction de la version en vigueur ; soumettre (brouillon) et abandonner (brouillon ou en signature), chacun confirmé. Après une erreur réseau ou 5xx sur une création ou une reconduction, le détail est rechargé avant de réessayer (pas d'`Idempotency-Key`).
- **À signer** (`/web/inclusion/a-signer`) : direction (partie `chef`), responsable légal d'un mineur (`titulaire`), élève majeur (`eleve`) ; la partie est déduite des accès (direction d'abord), le serveur revérifie. La signature envoie l'**empreinte lue à l'écran** ; un 409 (« la version a changé… ») impose de relire. La liste est chargée une fois, rechargée après une signature.
- **Parité** : `CATALOGUE_MESURES`, `MESURES_VERSION_MAX`, `PISTES_DOSSIER`, `MOTIFS_CLOTURE` et `NOTE_ACCOMPAGNEMENT_MAX` d'`ent-types` sont comparés à `ent-db` dans `inclusion_parite_listes_fermees_avec_ent_types` (module `labo`). **Ce test n'a pas pu être exécuté ici** : la compilation du test `labo` d'`ent-db` a été tuée faute de mémoire ; `cargo check -p ent-db` passe. À vérifier en CI.
- Non vérifié : rendu navigateur, clavier, lecteur d'écran ; l'élève majeur et le titulaire n'ont pas été éprouvés contre le vrai backend.

## Conception et livraison W3c (2026-12-05) : journal et invités
- **Journal** (`/web/inclusion/journal`, gestion) : 200 derniers accès chargés une fois (lire le journal est tracé), tableau « date, accès » avec `<th scope>`, filtres locaux par rôle et action ; **jamais de nom** (rôle, geste, objet : « Un professeur a lu des mesures »).
- **Invités** (`/web/inclusion/invites`, gestion) : liste avec état (active, à venir, expirée, révoquée) et nombre d'élèves ; révocation confirmée pour les invitations actives ou à venir.
- **Reporté (Q4)** : l'**avis du médecin** (`avis-a-rendre`, `avis/reponse`) n'a pas d'entrée de menu fiable : la sonde `mes-acces` ne dit pas si la personne est médecin du cercle de soin. Il faut étendre la sonde côté serveur avant l'écran. L'**invitation** d'un nouvel intervenant demande un annuaire des personnes (aujourd'hui seul l'annuaire des agents existe) ; le **signalement d'un besoin** par un professeur, la vie scolaire ou l'AESH demande un choix d'élève par périmètre. Ces trois points sont à concevoir avec le serveur.
- Non vérifié : rendu navigateur ; test contre le vrai backend non écrit.

## Livraison W3d (2026-12-05) : les trois points reportés de W3c
- **Médecin dans la sonde** : `GET /inclusion/mes-acces` rend `medecin` (soignant du cercle de soin, fonction « medecin », calculé dans la même transaction) ; indice de menu seulement, `avis-a-rendre` et `avis/reponse` revérifient. Écran `/web/inclusion/avis-a-rendre` : élève et date de la demande, rien d'autre, avis favorable ou défavorable **définitif** confirmé. Champ ajouté avec `#[serde(default)]` : les clients mobiles (qui ignorent les champs inconnus) ne sont pas touchés.
- **Invitation d'un intervenant** : nouvelle route `GET /inclusion/personnes-invitables?q=` (gestion seule ; 2 à 60 caractères ; comptes avec identité, jamais soi-même ; 20 résultats ; nom et prénom seulement ; recherche tracée « lister » sur les invités). Formulaire dans `/web/inclusion/invites` : personne, qualité (enseignant référent ou autre), dernier jour (un an au plus, pas de passé), 1 à 50 élèves choisis avec la recherche du personnel ; contrôle local aligné sur le serveur, confirmation, rechargement de la liste après une erreur réseau.
- **Signalement d'un besoin** : aucun changement serveur (la règle par rôle et par élève est déjà dans `in2_peut_signaler`) ; écran `/web/inclusion/signaler-un-besoin`, l'élève se choisit avec la recherche du personnel, texte de 1 à 300 caractères sans trouble ni diagnostic (rappel, le serveur refuse), confirmation. Le lien du menu apparaît pour la gestion, les accompagnants et les personnes qui lisent les mesures ; la vie scolaire, l'infirmerie et le psychologue n'ont pas de capacité dédiée dans la sonde et passent par l'adresse directe (à compléter dans la sonde si la direction le souhaite).
- **Non exécuté ici** : tests `labo` d'`ent-db` (mémoire insuffisante), dont la parité étendue (`ELEVES_MAX_PAR_INVITE`, `DUREE_MAX_INVITATION`, `TEXTE_MAX`) ; aucun test serveur pour `medecin` ni pour `personnes-invitables` n'est écrit. À faire en CI avant versement.

## Complément W3e (2026-12-05) : tests serveur et capacité de signalement
- La sonde `mes-acces` rend aussi `signalement` (gestion, accompagnant, lecture des mesures, ou suivi des élèves : vie scolaire, infirmerie, psychologue) ; le menu « Signaler un besoin » le suit. Le serveur juge toujours élève par élève.
- **Tests exécutés contre PostgreSQL 16 local** (modules `tests_*` hors lot retirés localement pour tenir en mémoire, `lib.rs` restauré avant commit) : `in1_sonde_medecin_et_signalement`, `in1_personnes_invitables` (portes fermées aux autres rôles, bornes 2 à 60, jamais soi-même, jokers littéraux, personnes sans compte exclues), les cinq tests IN1 existants, et les deux tests de parité (`inclusion_parite_listes_fermees_avec_ent_types`, `in8d_parite_documents_et_borne_avec_ent_types`) : 8 réussis. Variable nécessaire : `ENT_ENV=labo` en plus de `ENT_DATABASE_URL`.
