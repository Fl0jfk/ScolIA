# Socle 48 — lot CG1 : moteur d'écritures (livraison)

Migrations **2961 à 2964** (plage 2960–2979). Couche base de données et service ; routes HTTP et écrans : lot suivant (CG1b).

* **2961** entité (une par établissement, R-CG4), exercices (contigus, sans chevauchement, 18 mois au plus), périodes mensuelles (une période close ne se rouvre pas).
* **2962** plan de comptes ANC 2018-06 livré (l'établissement n'ajoute que des sous-comptes, D-048), journaux, tiers (numéros `C000123`, `F000001`…, aucun nom, R-CG21), compteurs monotones, journal des gestes en ajout seul.
* **2963** schémas comptables livrés, versionnés, figés (16 types de fait : facture et avoir aux familles, chèque, remise, espèces, banque, rejet, remboursement, facture fournisseur charge et immobilisation, paiement fournisseur, factures non parvenues, dotation, subvention, frais bancaires). **À valider par l'expert-comptable** (§9.2).
* **2964** écritures et lignes ; gardes en base : équilibre et au moins deux lignes à la validation, période ouverte (R-CG8), pièce (R-CG13), aucune opération diverse sur un tiers famille (R-CG12), écriture validée immuable (UPDATE, DELETE, ajout de ligne refusés ; seul le lettrage évolue).

Service (`ent-db/src/comptabilite.rs`) : `comptabiliser` idempotent par (type, fait, version) et recalcul du brouillard seulement (R-CG1, R-CG9) ; report d'une pièce tardive dans la première période ouverte, date d'origine conservée (R-CG8) ; saisie manuelle en brouillard ; validation tout ou rien, numéro continu par journal et exercice (compteur verrouillé), empreinte SHA-256 chaînée (§9.3) ; saisie sensible ou au dessus du seuil non validable par son auteur (R-CG23) ; contrepassation unique et liée (R-CG11) ; clôture de période dans l'ordre ; balance ; contrôle d'intégrité (trou, empreinte, chaînage, équilibre).

Droits : `comptabilite.lire`, `.saisir`, `.valider`, `.parametrer`, **sans rôle par défaut** (D-017) : un rôle paramétré les ouvre ; la lecture est incluse dans les trois autres.

Reste (suites) : routes et écrans web, analytique (2965, avec CG11), branchement des faits des socles 24 et 25 sur `comptabiliser`, contrôles nocturnes planifiés, droit `comptabilite.exporter` (KD-07), rôles par défaut Compta et Direction.

Vérification : migrations 2960 à 2964 appliquées deux fois sur PostgreSQL 16 local sans erreur ; gardes d'immuabilité rejouées en SQL ; tests de service (`tests_comptabilite.rs`) à jouer en CI (le binaire de test dépasse la mémoire de l'environnement de développement).

## Lot CG1b : routes HTTP et écran web

* **Serveur** (`ent-api/src/comptabilite.rs`) : `/comptabilite/entite`, `exercices`, `exercices/{id}/integrite`, `periodes/{id}/cloturer`, `plan`, `plan/comptes`, `plan/comptes/{numero}/actif`, `tiers`, `operations-diverses`, `ecritures` (liste, détail, `valider`, `{id}/contrepasser`), `balance`. Aucune règle dans la route.
* **Web** (`/web/comptabilite/ecritures`, entrée « Écritures » avec `comptabilite.lire`) : création de l'entité, exercices et clôture des périodes, écritures filtrées par état, saisie d'une opération diverse avec totaux en direct, validation de la sélection, contrepassation motivée, balance, contrôle d'intégrité, plan de comptes et sous-comptes. L'écran n'ajoute aucune règle.
* **CG1c, faits des socles 24 et 25** (`ent-db/src/comptabilite_faits.rs`, `POST /comptabilite/faits/finances`, bouton « Comptabiliser la période ») : factures et avoirs émis, règlements (espèces, chèque, banque) et rejets de prélèvements déjà encaissés deviennent des écritures en brouillard, idempotentes par (type, fait, version 1), sur un tiers « famille » créé au besoin (`C000123`, sans nom). Le branchement est un **rattrapage** appelé à la demande plutôt que dans la transaction du fait : une comptabilité absente ou refusée ne bloque jamais une facturation ni un encaissement ; un fait qui ne passe pas est listé avec son motif, sans rien écrire (point de sauvegarde par fait). **Non couverts** (à valider avec l'expert-comptable) : bourses et aides affectées (compte 441), remise de chèques en banque, remboursements, frais de rejet.
* Reste dans CG1 : contrôles nocturnes planifiés, droit `comptabilite.exporter`, rôles par défaut Compta et Direction, branchement des faits des socles 24 et 25.
