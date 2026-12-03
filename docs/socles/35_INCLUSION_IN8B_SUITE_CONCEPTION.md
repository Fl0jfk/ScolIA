# Socle 35 inclusion, lot IN8b suite : prévenance des professeurs d'accueil (INC-232) et documents traduits (INC-237) — conception

Statut : conception **rédigée par le fil de code, à contre-relire** (le dossier projet ne contient pas de conception pour ces deux actions ; `35_INCLUSION.md` §9.9 les nomme seulement). Faits, hypothèses [H] et décisions par défaut (D-069) sont séparés. Lot suivant d'IN8a (migration 6427) ; migration visée **6431** (6428 à 6430 sont prises sur ENT).

## 1. Besoin

- **INC-232** « Prévenir les professeurs d'accueil » (acteur SYS) : quand un élève d'un dispositif collectif (ULIS, UPE2A) est inclus dans une matière, le professeur de la classe d'accueil l'apprend par l'ENT, sans que le coordonnateur ait à le lui dire. Aujourd'hui l'inclusion est planifiée (événement `inclusion.inclusion_planifiee`) mais **personne n'est prévenu** et la matière est un texte libre sans lien avec les cours réels (limite connue d'IN8a).
- **INC-237** « Envoyer les documents dans la langue de la famille » (REF, UPE) : jamais de traduction automatique d'un document signé (R-INC24) ; seuls des **modèles traduits validés** sont proposés.

## 2. Règles retenues

- **R-232-1 Enveloppe neutre.** La notification ne nomme aucun élève et ne dit rien du dispositif ni de la santé : « Un élève est accueilli dans votre cours de {matière} ({classe}) à partir du {date}. Sa fiche d'accueil est dans l'ENT. » `eleve_id` de la notification reste vide (R-INC12). Le professeur lit le détail par les lectures existantes (`inclusion_inclusions_eleve_for_actor`, journalisées).
- **R-232-2 Destinataires.** Les intervenants **en cours** (titulaire, co-enseignant, suppléant) des services d'enseignement non annulés de la **classe d'accueil** dont la matière correspond. Sans classe d'accueil renseignée, personne n'est prévenu et l'appelant en est informé (nombre de professeurs prévenus = 0). Aucun envoi externe (e-mail, SMS) : ENT et push seulement, par les préférences du destinataire.
- **R-232-3 Deux moments.** Planification d'une inclusion (« est accueilli ») et fin d'une inclusion (« n'est plus accueilli à partir du »). Une notification par professeur et par fait (clé de dédoublonnage `inc8:{inclusion_id}:{debut|fin}`).
- **R-232-4 Pas de blocage.** Un échec de prévenance (aucun professeur trouvé) n'empêche jamais l'inclusion : l'inclusion s'enregistre, le résultat dit combien de professeurs ont été prévenus.
- **R-232-5 Famille.** La prévenance de la famille (volet de INC-232 dans IN8a « limites connues ») **n'est pas traitée** : elle dépend de l'accord des titulaires et de la langue (INC-302). Hors lot.
- **R-237-1 Modèle validé.** Un modèle de document traduit est une ligne (`code` du document, `langue` ISO 639, texte) avec **validation datée par une personne** (`valide_par`, `valide_le`) ; seul un modèle validé est proposable. Le texte validé est figé (ajout seul : une correction crée une nouvelle version).
- **R-237-2 Pas de traduction à la volée.** Aucun appel à un service de traduction, aucune IA (R-INC19, R-INC24). Pas de modèle validé dans la langue : le document part dans la langue de l'établissement, et l'écran le dit.
- **R-237-3 Document signé.** Un document qui porte une signature (versions IN2b) n'est jamais réécrit : la traduction est jointe **à côté**, avec la mention « traduction à titre d'information, seul le texte français fait foi ».

## 3. Modèle de données (migration 6431)

1. `ent_inc_inclusion.classe_accueil_id UUID NULL` avec clé étrangère composite `(etablissement_id, classe_accueil_id)` vers `ent_classe`, `ON DELETE RESTRICT`. La garde d'IN8a (`ent_inc_inclusion_garde`) est **réécrite** : elle refuse aussi toute modification de cette colonne (seule la fin s'écrit, une fois).
2. `ent_inc_modele_traduit` (INC-237) : `id`, `etablissement_id`, `code` (catalogue fermé de documents), `langue` (2 ou 3 lettres), `version`, `texte` (scellé au repos), `valide_par`, `valide_le`, `cree_par`, `cree_le`. Unique `(etablissement_id, code, langue, version)` ; ajout seul (garde SQL) ; RLS par `ent_rls_poser`. Registre des données : santé indirecte, exportable.

Aucune colonne JSON. Rejouable (`IF NOT EXISTS`, `CREATE OR REPLACE`).

## 4. Service et API

- `inclusion_inclusion_planifier_for_actor` : paramètre optionnel `classe_accueil_id` (la classe doit exister dans l'établissement et être active) ; après l'insertion, `prevenir_professeurs_accueil` (même transaction) ; la réponse devient `{ id, professeurs_prevenus }`.
- `inclusion_inclusion_retirer_for_actor` : même prévenance de fin.
- INC-237 : `POST /inclusion/modeles-traduits` (création et validation, gestion seulement), `GET /inclusion/modeles-traduits?code=…&langue=…` (validés seulement).

## 5. Cas limites

- Classe d'accueil sans service de la matière : 0 professeur prévenu, inclusion enregistrée.
- Suppléant sur une période couvrant la date : prévenu, comme le titulaire (au jour de la planification).
- Inclusion retirée le jour même de sa planification : deux notifications distinctes (clés différentes).
- Professeur fusionné : le service suit l'agent cible ; pas de double envoi grâce à la clé de dédoublonnage par destinataire.
- Élève devenu protégé pour le professeur : sans effet, la notification est neutre et le détail passe par les lectures gardées.

## 6. Tests

Notifications créées pour les bons professeurs seulement (titulaire, co-enseignant ; pas d'un autre cours ni d'une autre classe), texte sans nom ni mot de santé, une seule fois par fait, fin d'inclusion notifiée, classe d'accueil d'un autre établissement refusée, garde SQL sur `classe_accueil_id`, modèle non validé non servi, modèle validé figé, aucun appel externe.

## 7. Hypothèses à confirmer [H]

La correspondance de matière se fait sur le libellé (insensible à la casse) tant que l'inclusion ne porte pas de `matiere_id` ; le lien vers les cours réels (EDT, socle 10) reste à faire. Les langues proposées (codes ISO 639) et le catalogue de documents (convocation d'équipe de suivi, notification de décision) sont à valider par la direction.
