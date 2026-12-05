# Socle 34 santé, lot S2b « famille appelée, remise contrôlée » : livraison

**Conception de référence :** `34_SANTE.md` §10.3, §14.3 ; SAN-140 à 147 ; R-S12, R-S13, R-S16, R-S18 ; CS-01, CS-04, CS-35.
**Migration :** `6411_sante_s2b_famille_remise` (plage 6410–6412 du lot S2, voir la livraison de S2a), en fin de tableau (règle 38) ; `MIGRATION_TAG` passe à 6411.

## Ce que fait le lot

Quand un élève est à l'infirmerie, l'infirmière du cercle ouvre l'écran **« famille et remise »** :

| Besoin | Ce que fait ScolIA |
|---|---|
| Qui appeler, dans quel ordre (SAN-140) | Titulaires de l'autorité parentale au lien actif, puis contacts d'urgence validés, avec leurs numéros. **Une personne interdite n'est jamais proposée.** Chaque appel est journalisé : personne, heure, résultat (joint, messagerie, sans réponse, numéro erroné). |
| La famille ne répond pas (SAN-141) | « Merci de rappeler l'établissement » : avis **U3** à enveloppe neutre (ni « infirmerie » ni « santé »), une fois par passage, aux titulaires selon la règle de santé des familles. |
| Qui peut prendre l'élève (SAN-143) | « Peut récupérer » est lu par la **règle unique du socle 4** (`ent_internat_remise`) : titulaire, personne autorisée, tiers autorisé ; interdiction toujours prioritaire, chaîne de fusions comprise. Les interdictions s'affichent **en rouge, nom seulement**. |
| Remise | Personne autorisée aujourd'hui + **pièce d'identité contrôlée** + **signature sur tablette ou « remis à »**. Sinon refus. |
| Une personne interdite se présente (CS-01) | Remise refusée, **présentation tracée**, événement pour la direction, consigne : « Ne remettez pas l'élève. Gardez-le à l'infirmerie et appelez la direction. » Une personne inconnue se trace aussi (sans nom saisi : pas de texte libre). |
| Absence des séances restantes (SAN-145, R-S16) | La remise publie à l'appel une situation **« sortie anticipée »** (absent prévenu), sans motif de santé visible ; la situation « à l'infirmerie » se termine. Pour un passage confidentiel, la situation ne porte ni lien ni auteur. |
| Élève majeur (SAN-144, R-S13) | Peut partir seul sur décision de l'infirmière ; sa famille n'est appelée, rappelée ou informée **qu'avec son accord**, consigné. Un mineur ne part **jamais** seul. |
| Interne (SAN-146) | Remise à l'internat seulement s'il y est **attendu ce soir** (attendu calculé du socle 41). |
| Informer la famille (SAN-147) | Avis neutre existant (`sante.passage_infirmerie`), une fois par passage ; jamais motif ni issue. |
| Passage confidentiel (R-S12) | Ni appel, ni rappel, ni information ; l'écran le dit. |

## Défense en base

- Trois tables en **ajout seul** (`ent_san_appel_famille`, `ent_san_remise`, `ent_san_presentation_refusee`), RLS posée.
- Une remise par mouvement ; contraintes de cohérence (personne, pièce et preuve pour une remise accompagnée ; rien de tout cela pour un départ seul ou à l'internat).
- **Une issue de remise (domicile, transport par la famille, internat) n'est acceptée en base que si sa remise est écrite** (déclencheur `ent_san_mouvement_remise_garde`) : impossible de contourner le contrôle des interdictions par une écriture directe.

## Droits

Aucune nouvelle action : `sante.registre.saisir` (infirmerie) et le cercle de soins (infirmier ou remplaçante en fonction). La vie scolaire et la direction n'ouvrent pas cet écran.

## Routes

`GET /sante/mouvements/{id}/famille`, `POST …/famille/appels`, `POST …/famille/rappel`, `POST …/famille/information`, `POST …/remise`, `POST …/remise/refus`.

## Défauts prudents (D-069)

- **Remise par l'accueil** (SAN-143 cite INF et ACC) : réservée à l'infirmière dans ce lot ; l'accueil n'a pas d'accès au cercle. À ouvrir avec un écran d'accueil dédié.
- **Appel par la vie scolaire** (SAN-140 cite INF et CPE) : réservé à l'infirmière du cercle ; la vie scolaire garde la fiche d'urgence.
- **Motif d'absence « santé »** : aucun motif d'établissement codé `sante` n'existe ; la situation est publiée sans motif (absent prévenu, neutre). À relier quand le référentiel des motifs aura le code.
- **Interdiction sans personne identifiée** : toute remise accompagnée est refusée (règle du socle 4) ; l'écran affiche la consigne « appeler la direction ».
- **Avis U3** : canaux par défaut ENT et notification ; pas de SMS par défaut (consentement et coût).
- **Vue parent (SAN-148)** : non livrée dans ce lot.

## Tests

- Règles pures (`sante_s2b::tests`) : cohérence d'une remise, issue selon le mode.
- Labo (`tests_sante_s2b.rs`) : écran réservé au cercle ; appel journalisé et personne inconnue refusée ; rappel une fois, un seul avis U3 ; information idempotente ; confidentiel sans contact ; interdiction posée : personne retirée, en rouge, remise refusée et tracée, consigne ; garde en base ; remise réussie, sortie anticipée publiée, situation terminée, remise figée ; issue de remise refusée par la route de S2a.

## Contre-revue (avant versement)

Corrigé :
- Élève majeur : une remise accompagnée exige son accord consigné ; « merci de rappeler » et l'information automatique sont refusés (aucun avis automatique n'atteint la famille d'un majeur, R-S13) ; l'appel reste possible avec son accord.
- La cause d'une présentation refusée est calculée par le serveur (interdite, non autorisée, inconnue), jamais reçue du client ; la personne doit exister dans l'établissement.
- Une interdiction de communication (chaîne de fusions comprise) retire la personne de la liste à appeler et refuse l'appel.
- La remise doit être datée du jour local du passage.
- La situation « sortie anticipée » ne porte ni origine ni auteur (aucun lien lisible vers l'infirmerie, comme le passage confidentiel de S2a).
- Un échec du rafraîchissement de l'appel est journalisé sans annuler la remise ; l'accès est tracé (`tracer_acces_sante`) après la remise.

Défauts prudents ajoutés (D-069) :
- **Accord du majeur** : consigné sur l'appel ou la remise, pas conservé comme préférence durable ; il est redemandé à chaque passage.
- **Remise à l'internat** : proposée seulement à un élève interne attendu ce jour-là ; aucune personne ni pièce.
- **« Ne pas solliciter »** : n'exclut pas un titulaire de l'appel d'un enfant malade ; seule une interdiction de communication l'exclut.
- **Appel** : chaque appel est une écriture distincte (plusieurs tentatives dans le passage), sans regroupement transactionnel entre elles.
