# Socle 27, palier G9 — **questionnaire, AIPD assistée, revue et rapport annuels** (livraison)

Branche `claude/project-thread-0nxwk0`, partie d'`origin/ENT` (06333a59). Migration **715**.
Conception : `docs/socles/27_RGPD_ARCHIVES.md` §8.9, §14.1 (RGP-116, RGP-117), §14.7 (RGP-200, RGP-205 à
RGP-209), §14.9 (RGP-237, RGP-239), §17.1, §20 (lot G9). Dépend de G2 (registre, documents), versé sur ENT.

---

## 1. En bref

| | |
|---|---|
| Migration | **715** (`715_rgpd_g9_aipd_questionnaire.sql`), numéro attribué par le coordinateur (la conception réservait 2552, qui reste libre) ; **fin** du tableau de `migrate.rs` (règle 38) |
| Tables créées | `rgp_questionnaire_reponse`, `rgp_aipd`, `rgp_aipd_critere`, `rgp_aipd_traitement`, `rgp_revue_annuelle`, `rgp_revue_annuelle_point` (6, RLS) |
| Actions ajoutées | **aucune** : `conformite.lire`, `conformite.gerer`, `conformite.valider` (G1, G2) suffisent ; `Action::TOUTES` inchangé |
| `MIGRATION_TAG` | **inchangé** |
| Code serveur | `ent-db/src/conformite_aipd.rs` (service) ; `gouvernance_rgpd.rs` : points ouverts de l'AIPD ajoutés au tableau de bord |
| Routes, écrans | **aucun** (comme G2, dont les écrans viennent avec le frontend de conformité) |
| Tests | 4 sur base (`tests_rgpd_g9.rs`, labo, verts en mode permissif **et** en RLS stricte) + 6 natifs (`conformite_aipd::tests`) = **10** |
| Compteurs (règle 28) | `tests_rls.rs` **+6** ; registre des données **+6** (domaine `conformite`) |
| Avertissements ajoutés | **0** (clippy 1.99 `-D warnings`) ; aucun `#[allow]`, aucun `#[ignore]` |

---

## 2. Fait

### 2.1 Questionnaire pré-rempli (RGP-200, RGP-205, RGP-206)

- Catalogue de 16 questions en 5 étapes (profil, traitements sensibles, éléments de l'analyse d'impact,
  mesures, synthèse), reprise de NX27-01 sans l'étape « outils », que G2 porte déjà.
- **Ce que ScolIA sait n'est pas demandé** : le profil (seulement quand la gouvernance G1 est posée : sinon ce
  n'est qu'une valeur par défaut, la question reste « à répondre » et se renseigne dans la gouvernance) et le DPO
  (G1), la santé quand le module est actif. Ces valeurs sont **recalculées** à chaque lecture, jamais copiées en
  base. Une réponse saisie pour une question connue, ou pour le profil, est refusée (`ConflitDossier` : « la
  corriger à sa source »).
- Valeur **typée** (oui / non, texte, nombre) : une seule colonne remplie, contrainte en base.
- **Reprise** à la première étape qui a une question obligatoire sans réponse ; `synthese` quand tout est rempli.
- Effacer une réponse (`None`) la remet « à répondre ».

### 2.2 AIPD assistée (RGP-116, RGP-117, RGP-207 à RGP-209)

- **Neuf critères** (lignes directrices WP248 du CEPD, reprises par la CNIL), chacun `deduit`, `declare` ou
  `a_declarer`. L'AIPD est **requise dès deux critères remplis**.
  - Toujours remplis, déduits : évaluation des élèves, personnes vulnérables (mineurs). L'AIPD est donc requise
    dans tout établissement scolaire, même avant le questionnaire.
  - Jamais remplis du fait de ScolIA, déduits : décision automatisée (§10.2), obstacle à un droit.
  - Données sensibles : module santé actif (déduit) ; sinon santé ou biométrie déclarée.
  - Surveillance systématique : vidéosurveillance. Technologie innovante : biométrie ou outils d'IA. Grande
    échelle, croisement : déclarés.
- **Fiches concernées** (RGP-116) : évaluations, discipline, assiduité ; santé si le module est actif ; dossier
  de scolarité si croisement ou technologie innovante ; comptes et sécurité si vidéosurveillance.
- **Rédiger** (`rediger_aipd`, `conformite.gerer`) : refusé tant qu'une question qui fonde un critère est sans
  réponse. Crée le brouillon, ou le recalcule s'il existe (même version ; `None` garde les mesures locales). Le
  brouillon est lié aux fiches concernées initialisées à chaque rédaction (une fiche déjà liée le reste). Mesures de la plateforme pré-remplies (`MESURES_SECURITE`), mesures
  locales en texte.
- **Lier / délier une fiche** (`lier_traitement_aipd`, RGP-117) : seulement sur un brouillon.
- **Valider** (`valider_aipd`, `conformite.valider`) : refusé sans brouillon, tant qu'une question qui fonde un
  critère reste à renseigner, si les critères ont changé depuis la rédaction, ou si l'AIPD requise ne couvre aucune fiche. La version précédente passe « remplacée » ; le
  document `aipd` du catalogue G2 passe « validé ». Verrou des versions de l'établissement pendant la validation.
- **Réviser au changement** (`reviser_aipd_si_change`, appel système, RGP-209, R-RG26) : la version validée dont
  l'empreinte des critères ne correspond plus passe « à revoir », motif `module_active` (le critère « données sensibles »
  est désormais déduit du module santé, ce qu'il n'était pas dans la version validée) ou `criteres_changes`.
  Idempotent. L'empreinte ne dépend que de « rempli » et des fiches concernées : préciser une source ne rouvre pas
  l'AIPD ; activer le module santé alors que la santé était déjà déclarée la rouvre (la fiche santé devient
  concernée).
- **En base** : un brouillon et une version en vigueur au plus par établissement (index uniques partiels) ; une
  version non brouillon est **figée**, critères et fiches liées compris (déclencheurs) ; aucune suppression.

### 2.3 Tableau de bord (G2)

`points_ouverts` gagne trois **avertissements** : `aipd_non_validee` (requise, aucune version en vigueur),
`aipd_a_revoir`, `questionnaire_incomplet`. Ils ne bloquent pas l'état « prêt pour les données réelles » :
l'AIPD est signée par l'établissement (§24.2), ScolIA ne peut pas l'exiger de lui-même.

### 2.4 Revue annuelle (RGP-237)

- `preparer_revue_annuelle` (`conformite.lire`) : quatre points avec leurs faits, **sans nom** : rôles qui lisent
  des données personnelles, règles de conservation validées, sous-traitants (dont ceux sans accord connu), état
  de l'AIPD ; plus la revue déjà enregistrée de l'année.
- `enregistrer_revue_annuelle` (`conformite.valider`) : les quatre points, une fois chacun ; « suite à donner »
  exige un commentaire. **Une revue par année scolaire** (année de la rentrée, 1er septembre), figée en base.

### 2.5 Rapport annuel de conformité (RGP-239)

`rapport_annuel_conformite` (`conformite.lire`), pour le CA ou l'OGEC : fiches validées, règles, mentions
publiées, documents, demandes de droits de l'année (reçues, closes, **hors délai** prolongation comprise, en
cours), AIPD, revue faite ou non, sous-traitants. Que des chiffres. Le texte finit par « ne vaut pas
attestation de conformité » (R-RG9). Année future refusée. Seules les demandes et la revue portent sur l'année ;
le reste est l'état courant, daté (`etat_au`, « État au JJ/MM/AAAA » dans le texte).

---

## 3. Choix pris par défaut (D-069)

1. **Numéro de migration 715** au lieu de 2552 (consigne du coordinateur, pour éviter les collisions entre fils).
2. **AIPD requise dans tout établissement** : les deux critères toujours remplis (évaluation et mineurs) suffisent,
   selon la règle CNIL des deux critères. C'est la lecture prudente ; le DPO peut en décider autrement par écrit.
3. **Grande échelle déclarée**, pas calculée sur un nombre d'élèves (la CNIL ne fixe pas de seuil).
4. **Avertissements, pas points bloquants**, pour l'AIPD dans le tableau de bord.
5. **Pas d'événement de domaine** (`conformite.aipd_validee`, `conformite.aipd_a_revoir`,
   `conformite.revue_annuelle`) : aucun événement `conformite.*` n'existe encore (G2 n'en émet pas) ; l'état est
   porté par les tables. À brancher avec le socle 8 quand les notifications de conformité seront conçues.
6. **Pas de PDF figé** (`document_id` du socle 7) pour l'AIPD : reporté comme en G2.
7. **Année scolaire au 1er septembre** pour la revue et le rapport.

## 4. Pas fait (suite de G9)

- RGP-210 à RGP-229 hors AIPD : catalogue étendu à 15 documents, mentions « visiteurs » et « candidats », page
  « Tes données » de l'élève, mesures de sécurité générées, chartes à adapter, import, export PDF, lien
  formulaire ↔ mentions (socle 18).
- Routes HTTP et écrans (avec le frontend de conformité de G2).
- Tâche planifiée qui appelle `reviser_aipd_si_change` (avec le socle 31) et appel depuis l'activation du module
  santé.

## 5. Vérifications locales

PostgreSQL 16 local, base neuve `ent_test_g9`, `ENT_ENV=test`, `ENT_EXIGER_BASE=1`, toolchain 1.99.0.
- `cargo clippy --locked -p ent-db --all-targets --features labo -- -D warnings` : 0 avertissement.
- `cargo clippy --locked --workspace --all-targets [--features ent-api/labo,ent-lab/labo] -- -D warnings` : 0 avertissement, avec et sans labo (`ent-types` inchangé).
- `cargo metadata --locked` dans `ent-rust/web` : correct (aucune crate ajoutée).
- `tests_rls::` (compteur des tables avec RLS, +6) : vert.
- Tests G9 (4 sur base, 6 natifs) : verts, en mode permissif et avec `ENT_RLS_MODE=strict`.
- Tests voisins (G2, registre des tables, migrations, gardes, conservation, JSON) : 162 verts (deux échecs dus
  au lancement en parallèle, verts une fois rejoués seuls, comme en CI qui tourne sur un fil).
- `rustfmt --check` sur les deux fichiers nouveaux.

## 6. Livraison

Tête et CI : renseignées dans la PR brouillon vers `ENT`.

## 7. Contre-revue (`revues/27_G9_AIPD_RAPPORT_CONTRE_REVUE.md`, dossier du projet)

Verdict de la revue : versable après un correctif (un élevé, cinq moyens). Correctifs dans `2855e048b`, sauf M3
(commit suivant, 715 non versée modifiée).

| Réf. | Sort | Preuve |
|---|---|---|
| **E1** santé déclarée puis module activé : AIPD « validée et à jour » | **corrigé** : fiches concernées dans l'empreinte, motif `module_active` | `g9_sante_declaree_puis_module_active_rouvre_l_aipd` |
| M1 recalcul du brouillon efface les mesures locales | **corrigé** : `None` garde les mesures | `g9_*` (« mesures locales gardées (M1) ») |
| M2 brouillon recalculé non lié aux nouvelles fiches | **corrigé** : liaison à chaque rédaction | idem (« vidéosurveillance → comptes et sécurité, M2 ») |
| M3 garde de base : « à revoir » → « validée », rédacteur réécrit | **corrigé** : `rgp_aipd_garde` refuse `a_revoir → validee` et fige `redige_par_compte_id` hors brouillon | `715_*.sql` ; assertions sur `pool_verif` dans le test de cycle de l'AIPD |
| M4 rapport d'une année passée avec l'état d'aujourd'hui | **corrigé** : état courant daté (`etat_au`) | assertion « M4 » du test du rapport |
| M5 profil « connu » quand il n'est qu'une valeur par défaut | **corrigé** : connu seulement si la gouvernance G1 est posée | assertion « M5 » |
| F1, F10 | corrigés (questionnaire complet exigé à la validation ; droits et cloisonnement) | `g9_droits_complets_et_inter_etablissements`, `g9_rapport_compte_les_demandes` |
