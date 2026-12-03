# Socle 35 — IN10a : l'inclusion sur mobile (conception, 2026-12-03)

Lot IN10 du plan (`35_INCLUSION.md` : « mobile — AESH, professeur, famille, élève — écran sécurisé »). D-003 : une appli par plateforme, tous rôles, version quotidienne allégée ; le serveur décide de tout, l'appli n'affiche que ce qu'il rend. IN10a couvre les **trois usages quotidiens dont l'API existe déjà** ; aucune route n'est ajoutée.

## 1. Usages retenus (faits : routes existantes)
| Acteur | Écran | API | Droits décidés par le serveur |
|---|---|---|---|
| AESH | « Mes élèves accompagnés » : élève, type d'accompagnement, plages, mesures à appliquer ; **note du jour** | `GET /inclusion/mes-accompagnes`, `GET/POST /inclusion/accompagnements/{id}/notes` | l'affectation en cours de l'AESH ; une ligne de journal par heure |
| Professeur | « Aménagements de l'élève » depuis la fiche d'appel : liste des mesures à appliquer, accusé de lecture à l'ouverture | `POST /inclusion/mesures/lecture {eleve_id}` (rend les mesures, journalise, accuse) | `in3_personnel` : professeur de l'élève |
| Élève, famille | « Mes aménagements » : libellé, explication, avis | `GET /inclusion/mes-mesures?eleve=` | élève : les siens ; famille : l'enfant lié |

Hors périmètre (reste web, D-003) : dossiers, ESS, signature, pilotage, bilans, AESH hors note. **Retour de l'élève** (`POST /inclusion/mesures/retour`) : reporté, il suppose une décision sur l'âge et l'accord des responsables.

## 2. Confidentialité (sécurité par conception)
- Le contenu vient du serveur à chaque ouverture, **jamais** du cache de lecture hors ligne (`HorsLigne`) : un élève à aménagement est une donnée de santé indirecte. Aucune capture dans les notifications ni dans les journaux de l'appli.
- Écran protégé : verrou de l'appli déjà imposé (`Securite`) ; ajout de `FLAG_SECURE` (Android) et d'un masque de capture sur ces écrans (iOS : vue floutée en arrière-plan).
- Un 403 ou un 404 se traduit par « Aucun élève à afficher », sans dire s'il existe.
- La note de l'AESH est un texte libre : confirmation avant envoi, clé d'idempotence par intention (comme `Signaler`), longueur et caractères de contrôle contrôlés comme le serveur (même limites que `NouvelleNote`), aucune copie locale après envoi réussi.

## 3. Cœur (Kotlin `core` et Swift `ScolIACore`, miroirs)
- DTO : `PlageVue{nature,jour_semaine,debut,fin}`, `MesureServie{code,libelle}`, `MonAccompagne{accompagnement_id,eleve_id,nom,prenom,type_accompagnement,plages,mesures}`, `NoteAccompagnement{id,cree_le,texte}`, `MaMesure{code,libelle,explication,avis?}`. Décodage tolérant aux champs inconnus (déjà la règle) ; test de contrat à partir du JSON réel du serveur.
- `ApiClient` : `mesAccompagnes()`, `notesAccompagnement(id)`, `noterAccompagnement(id, texte, cle)`, `lireMesures(eleveId)`, `mesMesures(eleveId?)`.
- Logique pure `Inclusion` (comme `Signalement`) : `net`, `erreurNote`, `intention`, libellés des types et des jours.
- `Capacites` : module `aesh` (« Mes élèves ») proposé au **personnel** quand `/roles/mes-droits` porte l'action d'accompagnement ; le serveur reste juge (403 géré). Module `mesAmenagements` pour l'élève et la famille. Le professeur y accède par un bouton « Aménagements » sur la ligne d'élève de l'appel, pas par un module.

## 4. Interface
- Android (Compose) `ecrans/Inclusion.kt`, iOS (SwiftUI) `Inclusion.swift`, mêmes libellés ; liste, détail, saisie de note avec confirmation ; états vide, chargement, erreur, session perdue, mise à jour requise (426), via les composants communs (`Chargeur`, `Ligne`, `MessageErreur`).
- Tests : cœur (contrat JSON, règles de saisie, clé d'idempotence) sur les deux plateformes ; Compose/Robolectric pour l'écran de note et l'état vide. Les écrans SwiftUI ne sont pas compilés en CI Linux : annoncés comme tels.

## 5. Risques et questions
- R1 Le professeur n'a **pas** de liste « mes élèves à aménagement » côté serveur : l'accès passe par l'élève de la fiche d'appel. Une route de liste (élèves de mes cours ayant une mesure) est un lot serveur à part, non fait ici.
- R2 `FLAG_SECURE` et masque iOS ne remplacent pas la politique d'appareil ; limite assumée.
- R3 Le nom de l'élève apparaît à l'écran : c'est voulu (l'AESH et le professeur le connaissent) et il reste à l'écran.
- Q1 (direction) Faut-il l'accès des familles à `mes-mesures` dès le pilote ? Le serveur le décide déjà ; l'appli suit.

## 6. Niveau
Conception : proposé. À livrer : implémenté et testé (cœurs), écrans non validés sur appareil.

## 7. Corrections après contre-revue (sous-agent indépendant, lecture seule, 2026-12-03)
Les routes, verbes et DTO sont confirmés. Les points suivants **remplacent** les passages contraires des §1 à §5.
- **B1 Droit de l'AESH.** Il n'existe ni rôle AESH ni action serveur pour `mes-accompagnes` : la garde est « personnel + accompagnement en cours dont l'agent est l'acteur ». Décision : le module « Mes élèves » est proposé au personnel **non enseignant** (sans module Appel) ; un `[]` ou un 403 donne « Aucun élève accompagné ». Aucune action n'est inventée ; le serveur reste juge. Un droit dédié est une évolution serveur possible, hors lot.
- **B2 Élève et famille.** Pas de droits émis pour ces profils : le module « Mes aménagements » est ajouté sans condition aux deux. `eleve` est **obligatoire** : élève = `Me.eleveId` ; famille = `mesEnfants()` avec choix de l'enfant. Le serveur n'ouvre à la famille que pour un élève **mineur** : le 403 d'un parent d'élève majeur s'affiche comme « Information non disponible », pas comme une erreur. `avis` est toujours vide pour la famille : jamais affiché.
- **B3 Erreurs.** Lecture du professeur : 403 = élève hors de ses classes (« Information non disponible ») ; 404 ou liste vide = « Aucun aménagement en vigueur » (cas normal). Notes de l'AESH : 403 = accompagnement terminé ou inconnu (écran refermé, texte effacé).
- **B4 Idempotence.** `POST /inclusion/mesures/lecture` rend des mesures (donnée de santé indirecte) et `reponse_sensible` n'inclut pas `/inclusion/` : **correctif serveur dans ce lot**, `/inclusion/` ajouté aux chemins dont la réponse n'est pas conservée. Côté appli, une clé neuve à chaque ouverture ; la clé « par intention » ne vaut que pour la note.
- **C1** `POST …/notes` répond 201 `{id}` ; le DTO est `NoteVue{id,cree_le,texte}` ; `debut`/`fin` des plages sont `HH:MM:SS`, `jour_semaine` 1 à 7. Le serveur ne connaît pas « la note du jour » : choix d'interface (filtre local).
- **C2 Saisie de la note.** 1 à 600 caractères Unicode après trim ; **aucun** rejet de caractères de contrôle côté serveur (ne pas l'imiter) ; le refus « nomme un diagnostic » (422) est affiché tel que le serveur le renvoie et le texte saisi est conservé pour correction. Message de coupure propre à la note (« elle n'est peut-être pas partie ; renvoyez sans modifier »). Texte effacé à la fermeture, jamais dans l'état restauré du système.
- **C3 Hors ligne.** Aucune lecture `/inclusion/` ne passe par `LecteurHorsLigne` ; un test échoue si un tel chemin y entre. Un test de parité mobile côté serveur (`parite_mobile.rs`) est ajouté pour les trois routes lues.
- **C4 Journal.** Une ligne par heure seulement pour `mes-accompagnes` ; `notes` et `mesures/lecture` tracent à chaque appel : **pas de rafraîchissement automatique** sur ces écrans.
- **C5 Capture d'écran.** Android : `FLAG_SECURE` est déjà posé sur toute la fenêtre (rien à ajouter). iOS : masque de capture et de bascule en arrière-plan à créer.
- **C6 Professeur.** Droits : `amenagements.lire` (relation revérifiée par `staff_eleve`), plus large que « professeur de l'élève ». Le bouton « Aménagements » de la fiche d'appel exige une **confirmation** avant ouverture : l'ouverture vaut accusé de lecture (INC-164) et une touche accidentelle ne doit pas l'accuser.

## 8. Livraison IN10a (écrans)
- Cœurs et sécurité : PR 237 (versée). Écrans : Android `ecrans/Inclusion.kt`, iOS `ScolIAUI/Inclusion.swift` ; modules `AESH` et `MES_AMENAGEMENTS` (`Capacites`, deux plateformes), bouton « Aménagements » avec confirmation sur la fiche d'appel.
- Niveau : **implémenté**, cœurs et écrans Compose **testés** (CI Android) ; écrans SwiftUI **compilés seulement sur macOS** (non vérifiés par la CI Linux) ; **non validé sur appareil**.
- iOS : masque pendant la recopie d'écran ajouté (le masque du sélecteur d'applis existait déjà) ; Android : `FLAG_SECURE` déjà posé sur toute la fenêtre.
- Limites : pas de liste « mes élèves à aménagement » pour le professeur (R1, lot serveur à part) ; retour de l'élève sur ses mesures non porté sur mobile ; un rejeu de clé après coupure est refusé (409) : l'AESH vérifie la liste des notes avant de renvoyer.
