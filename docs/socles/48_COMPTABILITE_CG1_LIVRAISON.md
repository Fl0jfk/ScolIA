# Socle 48 — lot CG1 : moteur d'écritures (livraison)

Migrations **2961 à 2964** (plage 2960–2979). Couche base de données et service ; routes HTTP et écrans : lot suivant (CG1b).

* **2961** entité (une par établissement, R-CG4), exercices (contigus, sans chevauchement, 18 mois au plus), périodes mensuelles (une période close ne se rouvre pas).
* **2962** plan de comptes ANC 2018-06 livré (l'établissement n'ajoute que des sous-comptes, D-048), journaux, tiers (numéros `C000123`, `F000001`…, aucun nom, R-CG21), compteurs monotones, journal des gestes en ajout seul.
* **2963** schémas comptables livrés, versionnés, figés (16 types de fait : facture et avoir aux familles, chèque, remise, espèces, banque, rejet, remboursement, facture fournisseur charge et immobilisation, paiement fournisseur, factures non parvenues, dotation, subvention, frais bancaires). **À valider par l'expert-comptable** (§9.2).
* **2964** écritures et lignes ; gardes en base : équilibre et au moins deux lignes à la validation, période ouverte (R-CG8), pièce (R-CG13), aucune opération diverse sur un tiers famille (R-CG12), écriture validée immuable (UPDATE, DELETE, ajout de ligne refusés ; seul le lettrage évolue).

Service (`ent-db/src/comptabilite.rs`) : `comptabiliser` idempotent par (type, fait, version) et recalcul du brouillard seulement (R-CG1, R-CG9) ; report d'une pièce tardive dans la première période ouverte, date d'origine conservée (R-CG8) ; saisie manuelle en brouillard ; validation tout ou rien, numéro continu par journal et exercice (compteur verrouillé), empreinte SHA-256 chaînée (§9.3) ; saisie sensible ou au dessus du seuil non validable par son auteur (R-CG23) ; contrepassation unique et liée (R-CG11) ; clôture de période dans l'ordre ; balance ; contrôle d'intégrité (trou, empreinte, chaînage, équilibre).

Droits : `comptabilite.lire`, `.saisir`, `.valider`, `.parametrer`, **sans rôle par défaut** (D-017) : un rôle paramétré les ouvre ; la lecture est incluse dans les trois autres.

Reste (suites) : routes et écrans web, analytique (2965, avec CG11), branchement des faits des socles 24 et 25 sur `comptabiliser`, contrôles nocturnes planifiés, rôles par défaut Compta et Direction.

Vérification : migrations 2960 à 2964 appliquées deux fois sur PostgreSQL 16 local sans erreur ; gardes d'immuabilité rejouées en SQL ; tests de service (`tests_comptabilite.rs`) à jouer en CI (le binaire de test dépasse la mémoire de l'environnement de développement).

## Lot CG1b : routes HTTP et écran web

* **Serveur** (`ent-api/src/comptabilite.rs`) : `/comptabilite/entite`, `exercices`, `exercices/{id}/integrite`, `periodes/{id}/cloturer`, `plan`, `plan/comptes`, `plan/comptes/{numero}/actif`, `tiers`, `operations-diverses`, `ecritures` (liste, détail, `valider`, `{id}/contrepasser`), `balance`. Aucune règle dans la route.
* **Web** (`/web/comptabilite/ecritures`, entrée « Écritures » avec `comptabilite.lire`) : création de l'entité, exercices et clôture des périodes, écritures filtrées par état, saisie d'une opération diverse avec totaux en direct, validation de la sélection, contrepassation motivée, balance, contrôle d'intégrité, plan de comptes et sous-comptes. L'écran n'ajoute aucune règle.
* **CG1c, faits des socles 24 et 25** (`ent-db/src/comptabilite_faits.rs`, `POST /comptabilite/faits/finances`, bouton « Comptabiliser la période ») : factures et avoirs émis, règlements (espèces, chèque, banque) et rejets de prélèvements déjà encaissés deviennent des écritures en brouillard, idempotentes par (type, fait, version 1), sur un tiers « famille » créé au besoin (`C000123`, sans nom). Le branchement est un **rattrapage** appelé à la demande plutôt que dans la transaction du fait : une comptabilité absente ou refusée ne bloque jamais une facturation ni un encaissement ; un fait qui ne passe pas est listé avec son motif, sans rien écrire (point de sauvegarde par fait). **Non couverts** (à valider avec l'expert-comptable) : bourses et aides affectées (compte 441), remise de chèques en banque, remboursements, frais de rejet.
* **CG8, fichier des écritures comptables (FEC)** (`ent-db/src/comptabilite_fec.rs`, `GET /comptabilite/exercices/{id}/fec`, droit nouveau `comptabilite.exporter`, KD-07, sans rôle par défaut, la lecture y est incluse) : les 18 champs de l'article A47 A-1 dans l'ordre, une ligne par ligne d'écriture **validée**, classées par ordre de validation, montants à virgule décimale, dates `AAAAMMJJ`, tabulation, UTF-8, tiers par numéro (`Payeur C000123`), nom `SirenFECAAAAMMJJ.txt`, provisoire tant que l'exercice n'est pas clos. Un validateur de format relit le fichier produit (champs, dates, montants, équilibre par écriture et global, continuité de la numérotation par journal, ordre de validation) et joint ses anomalies sans empêcher la remise. Geste journalisé et accès tracé. **Reste** (CG8 suite, CG13, CG16) : conservation du FEC définitif en objet immuable, à-nouveaux en première écriture, encodage ISO 8859-15 (S-4834), outil Test Compta Demat, annulation d'export, formats d'éditeur.
* Reste dans CG1 : contrôles nocturnes planifiés, droit `comptabilite.exporter`, rôles par défaut Compta et Direction, branchement des faits des socles 24 et 25.

## Analytique à axes fixes (migration 2965)

Quatre axes fixes (activité, séjour, pôle, site) sont semés à la création de l'entité ; huit sections d'activité sont fournies (enseignement, restauration, internat, pastorale, séjours, périscolaire, location, administration). Les lignes de charges et produits (classes 6 et 7) portent une répartition analytique, par défaut sur la section d'activité choisie ; une écriture ne peut être validée que si chaque ligne de classe 6/7 est répartie à 100 %. Le réalisé par section est exposé (`/analytique/realise`) et affiché dans l'écran Comptabilité. Sections activables ou désactivables par le droit `parametrer`. Vérification sur base laissée à la CI (la compilation des tests dépasse la mémoire de l'environnement local).

## Budget en versions (lot CG2, migration 2966)

Trois droits sans rôle par défaut : `budget.lire` (inclus dans les deux autres), `budget.preparer` (créer une version, saisir les lignes, proposer, renvoyer, supprimer un brouillon) et `budget.voter` (enregistrer le vote). Une version naît en brouillon, se propose, puis se vote avec date, instance et référence de la délibération ; la version votée est figée et devient le **budget courant** ; une décision modificative est une nouvelle version copiée de la dernière version votée ; une seule version est en cours par exercice. Une ligne budgète un compte de charge ou de produit (classes 6 et 7). Le **suivi** compare le voté au réalisé des écritures validées : disponible, taux, alerte à 80 % puis 100 %, « hors budget » pour un réalisé sans ligne votée. Garde de base : lignes immuables hors brouillon, version votée figée, transitions limitées (brouillon → proposé → voté, proposé → brouillon).

Hors de ce lot : enveloppes et crédits par discipline (CGA-131 à CGA-138), engagements (CG4), pré-remplissage depuis le simulateur du 24 et la masse salariale du 49, scénarios de simulation, document de présentation au CA, budget par section analytique. Vérification sur base laissée à la CI (la compilation des tests de `ent-db` dépasse la mémoire de l'environnement local).

## FEC conservé (lot CG8b, migration 2975)

`POST /comptabilite/exercices/{id}/fec/enregistrer` produit le FEC et le **conserve** : numéro continu par exercice, contenu à l'octet près, empreinte SHA-256, nombre d'anomalies. `GET /comptabilite/exercices/{id}/fec/exports` liste les exports, `GET /comptabilite/fec/{id}` les relit **à l'identique** (l'empreinte est revérifiée : une altération en base est refusée), `POST /comptabilite/fec/{id}/annuler` les annule avec un motif (l'export reste consultable, le suivant prend le numéro suivant). Un export ne se modifie ni ne se supprime (déclencheur). Droit `comptabilite.exporter` partout, gestes journalisés. Le validateur gagne des contrôles liés à l'exercice (date d'écriture dans l'exercice, lettrage et date de lettrage ensemble, devise vide).

**Reste de CG8b** : à-nouveaux en première écriture (avec CG13a), encodage ISO 8859-15, outil « Test Compta Demat » (recette), imports du doublon (ventes Charlemagne, OD et paie, comparaison mensuelle : formats à obtenir, [NV]). Vérification sur base laissée à la CI (la compilation des tests de `ent-db` dépasse la mémoire de l'environnement local).

## Clôture d'exercice et à-nouveaux (lot CG13a, migration 2976)

`GET /comptabilite/exercices/{id}/preparation-cloture` (`comptabilite.lire`) rend les contrôles de pré-clôture (exercice non clos, périodes toutes closes, aucun brouillard, débits égaux aux crédits, exercice suivant ouvert et contigu, à-nouveaux pas encore générés) et le résultat provisoire. `POST /comptabilite/exercices/{id}/cloturer` (`comptabilite.parametrer`) refuse tant qu'un contrôle est rouge, puis, **en une transaction**, génère l'écriture d'à-nouveaux validée (journal des à-nouveaux, premier jour de l'exercice suivant, solde de chaque compte de bilan par tiers, résultat en 120 ou 129) et passe l'exercice à `clos` (immuable, déclencheur de 2961). Idempotente : l'écriture porte l'origine `cg_a_nouveaux` de l'exercice clos.

**Reste de CG13a** : écritures d'inventaire proposées (charges à payer, produits constatés d'avance depuis le 24, provisions de congés payés depuis le 49, dotations CG10), arrêté intermédiaire, livre d'inventaire, affectation du résultat (CG13b).

## Comptes annuels (lot CG13b, migration 2977)

`POST /comptabilite/exercices/{id}/comptes-annuels` (`comptabilite.valider`) calcule une version de travail du bilan et du compte de résultat depuis les écritures validées (à-nouveaux compris) : postes agrégés, bilan équilibré par construction (actif = passif, contrôlé en base), résultat en excédent (passif) ou en déficit (actif), colonne N-1 reprise telle quelle de l'état figé de l'exercice précédent. `GET` rend l'état figé, sinon la dernière version. `POST /comptabilite/comptes-annuels/{id}/figer` (`comptabilite.parametrer`) fige la dernière version, seulement après la clôture de l'exercice ; un état figé est immuable (déclencheurs) et n'admet plus de nouvelle version.

**Reste de CG13b** : annexe détaillée (fonds dédiés, contributions volontaires en nature classe 87), affectation du résultat par délibération, paquet de publication, validation par l'expert-comptable (K-CG3, jalon externe). Vérification sur base laissée à la CI.

## Analytique : clés, unités d'œuvre, coûts de revient, synthèses (lot CG11, migration 2978)

`PUT /comptabilite/analytique/cles` (`comptabilite.parametrer`) définit une clé (surface, effectifs ou manuelle) : un poids par section, toutes d'un même axe et actives. `POST /comptabilite/analytique/lignes/{id}/cle` (`comptabilite.saisir`) l'applique à une ligne de charge ou de produit en brouillard : parts au prorata des poids, **somme exacte** (plus grand reste). `PUT /comptabilite/exercices/{id}/unites` saisit une unité d'œuvre (repas, nuitée, élève, jour) d'une section ; `GET /comptabilite/analytique/synthese?exercice=&axe=` rend, par section, charges, produits, résultat et **coût de revient** par unité, avec les montants non répartis (invariant somme analytique = somme comptable). Aucune donnée nominative.

**Reste de CG11** : répartition automatique des faits des socles 24 et 25 par nature d'article, indicateurs au pilotage (47) avec seuil de diffusion, emploi des contributions (APEL), écrans web (CG-W). Vérification sur base laissée à la CI.

## Sceaux d'inaltérabilité (lot CG16a, migration 2979)

`POST /comptabilite/exercices/{id}/sceller` (`comptabilite.parametrer`) fige la tête de chaque journal (dernier numéro et empreinte chaînée) dans un sceau numéroté dont l'empreinte globale est signée (HMAC-SHA256, secret serveur) ; refusé si l'intégrité de l'exercice n'est pas propre ou si rien n'est validé. Sceau et têtes sont en ajout seul (déclencheur). `GET /comptabilite/exercices/{id}/sceaux` (`comptabilite.lire`) contrôle chaque sceau : empreinte globale, signature, tête de chaque journal au numéro scellé, exhaustivité. **Reste** : horodatage qualifié optionnel (Q-CG31), rôle de base propriétaire distinct (infrastructure), CG16b (outil de vérification autonome, archive par exercice, numérisation conforme A102 B-2).

## Reprise à la bascule (lot CG18, sans migration)

`POST /comptabilite/exercices/{id}/reprise` (`comptabilite.parametrer`) reprend la balance d'ouverture de l'ancien outil comme **une écriture d'à-nouveaux validée**, datée du premier jour de l'exercice : comptes de bilan seulement, tiers par numéro, totaux calculés égaux aux totaux déclarés de la balance de clôture officielle (écart zéro), exercice ouvert et vierge, une seule fois. **Reste** : reprise des immobilisations en plan d'amortissement (CG10), historique N-1 des comptes annuels, import de fichier.
