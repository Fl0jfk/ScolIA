# Socle 35 — IN8b suite : prévenir les professeurs d'accueil (INC-232)

Conception : `35_INCLUSION_IN8B_SUITE_CONCEPTION.md` (avec ses corrections après contre-revue). Migration 6431.

## Livré (implémenté, testé en CI)
- **Classe d'accueil** (`classe_accueil_id`, facultative, figée par la garde SQL) sur une inclusion. Elle doit appartenir à l'établissement et à une année non clôturée, sinon refus.
- **Prévenance de début** : à la planification, les intervenants (titulaire, co-enseignant, suppléant) à la date du jour des services **ouverts** de la classe et de ses groupes, dont la matière du référentiel porte le libellé saisi (casse et accents ignorés), reçoivent un avis « Nouvel accueil dans votre cours ». Dédoublonnés par compte ; agents fusionnés, sans compte ou hors établissement ignorés.
- **Prévenance de fin** : au retrait de l'inclusion et à la sortie du dispositif (une inclusion close, un avis par professeur).
- **Réponse** : `POST /inclusion/collectifs/{membre}/inclusions` renvoie `{ id, professeurs_prevenus }` ; `0` n'est pas une erreur (matière libre sans service correspondant).
- **Confidentialité** : le texte ne contient ni nom d'élève, ni nature du dispositif, ni la matière saisie librement ; canal push seulement ; les deux genres (`inclusion_accueil`, `inclusion_accueil_fin`) sont dans `canal_externe_neutre`. Une erreur d'envoi annule l'opération.

## Limites connues
- Un suppléant qui arrive après la planification n'est pas prévenu.
- Sans `matiere_id` choisi dans une liste, l'appariement peut tomber à 0 professeur.
- Corriger une erreur de classe = retirer puis recréer (deux avis).

## INC-237 : modèles de documents traduits (migration 6434)
Décisions par défaut prises sans la direction (réversibles, à confirmer au pilote) : **validation à la création** (le créateur, direction ou référent, est le validateur ; pas de circuit de relecture à deux) ; langue = code ISO 639 en minuscules (2 ou 3 lettres) ; catalogue fermé de cinq documents (`convocation_reunion`, `invitation_ess`, `information_dispositif`, `accord_famille`, `compte_rendu_reunion`) ; texte générique **non scellé** (aucune donnée d'élève, 8000 caractères au plus).
- `POST /inclusion/modeles-traduits` (direction ou référent) crée la version suivante ; ajout seul en SQL (le texte validé ne change jamais).
- `GET /inclusion/modeles-traduits?code=&langue=` : dernière version de chaque modèle ; direction, référent, coordonnateur d'un dispositif UPE2A ouvert ; lecture tracée ; un modèle absent rend une liste vide (le document part dans la langue de l'établissement). Aucune traduction automatique, aucune IA.
- Limites : le **branchement à l'envoi d'un document** (joindre la traduction à côté d'un document signé, avec la mention « seul le texte français fait foi ») n'est pas fait : aucun envoi de document d'inclusion n'existe encore ; les écrans web et mobiles ne sont pas faits.
- Test : `tests_inclusion_in8d.rs::in8d_inc237_modeles_traduits_valides`.


## INC-237 suite : branchement du modèle à la convocation (lot optionnel 1)
- `GET /inclusion/mes-convocations?langue=ar` : pour la **famille** et l'**élève** convoqués, chaque convocation porte en plus `modele_traduit` (`{ id, code, langue, version, texte, valide_le }`), dernière version validée du modèle `convocation_reunion` dans cette langue. Sans modèle validé, ou langue mal formée, le champ est **absent** (pas d'erreur) : l'appli garde la langue de l'établissement. Le personnel convoqué ne le reçoit pas.
- Le texte est générique (aucune donnée d'élève) ; la convocation française reste la référence (l'appli affiche la mention « seul le texte français fait foi »). Pas de traduction automatique ni d'IA.
- Choix : le branchement se fait à la **lecture** de la convocation, seul « envoi » de document de l'inclusion aujourd'hui (la notification effective des convoqués viendra avec le socle 8). Les quatre autres documents du catalogue seront branchés de la même façon quand leur envoi existera. La langue vient de l'appli (langue d'interface), faute de langue de la famille enregistrée dans l'ENT.
- Test : suite du test `tests_inclusion_in5a.rs` (modèle absent, v2 prise, langue inconnue ou malformée, personnel exclu, appel sans langue).

## Liste « mes élèves à aménagement » du professeur (lot optionnel 3, lève R1 de l'IN10a)
- `GET /inclusion/mes-eleves-amenages` (`inclusion_mes_eleves_amenages_for_actor`, dans `inclusion_in3b.rs`) : les élèves que l'acteur peut lire (`amenagements.lire`, portée du moteur de droits) et qui ont au moins une mesure **en vigueur** diffusée par un dossier d'inclusion ; pour chacun : nom, prénom, classe, libellés de mesures du catalogue (ni dispositif, ni piste, ni diagnostic) et `lu` (accusé de lecture de l'acteur sur toutes les versions en vigueur). Les non lus passent en premier, puis l'ordre alphabétique. 500 élèves au plus.
- Refus (403) sans le droit ; lecture tracée par élève (`in2_tracer_lot`). Différence avec `/sante/…` « mes aménagements » : pas besoin du module santé actif, et seules les mesures issues de l'inclusion y figurent.
- Pas de nouvelle migration. Test : suite de `tests_inclusion_in3b.rs` (non lu puis lu, famille et compta refusées).

## Retour de l'élève sur mobile (lot optionnel 4, lève une limite de l'IN10a)
- **Android et iOS** : sur « Mes aménagements » de l'élève, chaque mesure porte trois touches (« Cette mesure m'aide », « Cette mesure me gêne », « Je ne sais pas ») qui appellent `POST /inclusion/mesures/retour` ; la liste se recharge et affiche « Mon avis : … ». La famille n'a **ni les touches ni l'avis** (confidentialité de l'élève, déjà imposée par le serveur).
- Chaque envoi prend une clé d'idempotence neuve (un avis peut se répéter : le dernier fait foi côté serveur). Erreur de transport : message sobre, l'élève peut réessayer. Une session perdue renvoie à la connexion.
- Libellés et ordre des avis : `Inclusion.AVIS` / `libelleAvis` (Kotlin) et `Inclusion.avis` / `libelleAvis` (Swift) ; une valeur inconnue est rendue telle quelle.
- Tests : `InclusionTest` (corps du retour, 201, libellés), `InclusionComposeTest` (l'élève touche « me gêne », le corps part), `InclusionTests` Swift. L'UI SwiftUI n'est pas compilée par la CI Linux ; le cœur Swift l'est.
- Reste ailleurs : avis détaillé en texte libre (non prévu), lecture des avis par le référent sur mobile (reste sur le web).
