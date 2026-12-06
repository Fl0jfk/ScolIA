# Socle 14 « Accueil, sorties et sûreté » : conception compacte et plan des lots

**Statut :** conception minimale rédigée au démarrage du lot AC0 (aucune conception détaillée n'existait dans le dépôt ; la carte `docs/SOCLES.md` §14 donne le périmètre). À reprendre par une conception Opus complète avant AC2. **Plage de migrations :** 2280–2299 (règle 2000 + 20 × numéro du socle).

## 1. Besoins réels (déduits, à valider)

| Acteur | Ce qui lui fait perdre du temps, ce qu'il redoute |
|---|---|
| Accueil | Cahier papier des visiteurs illisible ; ne sait pas qui est encore dans les murs ; prévenir la personne visitée par téléphone ; badges non rendus. |
| Direction | En cas d'alerte (intrusion, incendie), ignorer combien d'adultes et d'élèves sont présents ; preuve des exercices PPMS pour la commission de sécurité. |
| Vie scolaire | Remise d'un élève à un adulte non autorisé ; sorties anticipées mal tracées ; élèves qui sortent sans droit. |
| Personnel | Être alerté sur son téléphone et savoir qui il doit avoir avec lui. |
| Familles | Savoir qui peut venir chercher l'enfant, être prévenues d'une sortie anticipée. |

## 2. Lots

| Lot | Contenu | État |
|---|---|---|
| **AC0** | Registre des visiteurs : arrivée, départ, badge, personne visitée, pièce vue (oui / non), accompagnants, visiteurs présents, relecture journalisée, anonymisation à 6 mois. | **Fait** (`14_ACCUEIL_SURETE_AC0_LIVRAISON.md`) |
| AC1 | Avis à la personne visitée à l'arrivée (notification, consommateur dédié) ; rendez-vous attendus (lien avec l'agenda, socle 19) ; pré-enregistrement ; export CSV du registre. | à faire |
| AC2 | Remise d'un élève à une personne autorisée, vérifiée contre le socle 4 (liens, interdictions, autorité) ; sortie anticipée avec avis aux responsables. | à faire |
| AC3 | Régimes et autorisations de sortie (niveau, régime, emploi du temps), contrôle aux portes (reprend sorties 062–065 et badge 036). | à faire |
| AC4 | **AC4a fait** (alerte, appel d'urgence par adulte, situation ; `14_ACCUEIL_SURETE_AC4A_LIVRAISON.md`) ; reste AC4b (élèves attendus par groupe via l'appel du socle 12, personnels sur site, hors-ligne). Mise en sûreté PPMS : déclenchement d'une alerte, liste des présents en temps réel (élèves via l'appel du socle 12, internes via le port d'I5, visiteurs via AC0, personnels), appel d'urgence par adulte. | à faire |
| AC5 | Comptes rendus d'exercice PPMS et registre de sécurité ; rappels des exercices obligatoires. | à faire |
| AC6 | Main courante de l'accueil. | à faire |
| AC7 | Écrans Leptos (accueil, présents, alerte), mobile. | à faire |
| AC8 | Appel d'un parent transformé en déclaration d'absence (existant 131). | à faire |

## 3. Règles du lot AC0

* **R-AC1** Un visiteur a un motif codé (`rendez_vous`, `parent`, `candidat_famille`, `livraison`, `prestataire`, `intervenant`, `inspection`, `officiel`, `autre`) et une personne (membre du personnel) ou un service visité.
* **R-AC2** La pièce d'identité est « vue » oui / non : ni numéro ni copie. Le badge visiteur est un numéro court libre.
* **R-AC3** Registre en ajout seul : le départ s'enregistre une fois (heure du serveur ou régularisation entre l'arrivée et maintenant) ; l'identité (nom, prénom, organisme) est effacée 6 mois après l'arrivée ; une visite ne se supprime jamais (déclencheur).
* **R-AC4** Une visite ouverte depuis plus de 18 h n'est plus comptée « sur site » : elle est listée « départ non enregistré ».
* **R-AC5** Enregistrer et voir les présents : `accueil.visiteurs` (administration, direction, secrétariat, vie scolaire, accueil). Relire le registre (noms d'adultes) : `accueil.registre` (administration, direction), 31 jours et 1000 lignes au plus, lecture journalisée. Les événements (`accueil.visite_arrivee`, `accueil.visite_depart`) ne portent ni nom ni organisme.
* **R-AC6** (AC4) Les visiteurs présents et leurs accompagnants comptent dans les adultes présents en cas d'alerte.

## 4. Choix par défaut (D-069)

6 mois de conservation de l'identité ; 18 h de visite ouverte ; accueil sans droit de relecture du registre.

## 5. Règles du lot AC4a (alerte de mise en sûreté)

* **R-AC9** Une seule alerte ouverte à la fois par établissement (`confinement`, `evacuation`, `intrusion` ; réelle ou exercice). La consigne officielle est un texte fixe selon le type (« EXERCICE. » en tête pour un exercice) ; la direction peut y ajouter une précision de 200 caractères, visible de tous. L'accueil des portails (socle 29) la lit par le port `PortAlerte`.
* **R-AC10** Une alerte ne se supprime jamais ; sa levée (une fois, avec un bilan sans nom) est la seule modification. Droit `accueil.alerte` (administration, direction, secrétariat, vie scolaire, accueil).
* **R-AC11** Tout adulte du personnel (`accueil.appel_urgence`) signale l'effectif de son groupe, les élèves manquants (identifiants vérifiés dans l'établissement), les blessés et son besoin (`rien`, `aide`, `secours`). Son dernier appel fait foi ; les précédents restent (ajout seul).
* **R-AC12** La situation en direct (appels classés secours puis aide puis manquants, totaux, visiteurs et accompagnants sur site, présents de l'internat par le port du socle 41) est réservée à `accueil.alerte` et journalisée ; la liste nominative des visiteurs exige aussi `accueil.visiteurs`.
* **R-AC13** Les événements (`accueil.alerte_declenchee`, `accueil.alerte_appel`, `accueil.alerte_levee`) portent des codes et des effectifs, jamais un nom, un lieu ni un identifiant d'élève.
