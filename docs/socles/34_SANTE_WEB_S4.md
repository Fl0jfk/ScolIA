# Socle 34 santé, web : inaptitudes à l'EPS (S4) — conception et livraison (2026-12-05)

- **Écran** `/web/infirmerie/inaptitudes` (entrée de menu « Inaptitudes EPS » pour qui a `sante.lire`) : liste de l'année chargée une fois (lecture tracée côté serveur), filtres locaux état et nom ; enregistrement d'un certificat (élève par la recherche du personnel, nature, incapacités de la liste fermée, dates, remise facultative) ; levée confirmée ; avis du médecin attendus (accusé une fois, confirmé).
- **Contrôles locaux alignés sur le serveur** : une partielle nomme au moins une incapacité, une totale aucune ; fin non avant début ; remise d'aujourd'hui ou de sept jours au plus ; jamais de diagnostic ni de texte libre. Non-rétroactivité, chevauchement, fin d'année : serveur seul ; le résultat dit si la période passée a été écartée ou si l'avis du médecin est demandé.
- **Direction** : le serveur ne rend ni incapacités ni remise ; l'écran n'affiche que ce qu'il reçoit. **Professeur d'EPS** : lit l'inaptitude à l'appel du jour (écran à part, non couvert ici). Famille et élève : aucune lecture par cette route.
- **Honnêteté** : pas d'`Idempotency-Key` ; après une erreur réseau ou 5xx l'écran avertit que l'inaptitude a peut-être été enregistrée. Remplacer un certificat (`remplace_id`) n'est pas encore proposé : un chevauchement renvoie le message du serveur.
- **Parité** : `NATURES_INAPTITUDE` et `INCAPACITES_INAPTITUDE` d'`ent-types::sante` comparées à `ent-db` (`sante_s3::inaptitudes::parite_web`, test non labo, réussi).
- Non vérifié : rendu navigateur, clavier, lecteur d'écran ; test contre le vrai backend non écrit.
- Reste dans le web santé (hors SW1 et SW2 en PR) : PAI v2 (S3a, S3b), famille appelée et remise (S2b), consignes, protocoles et trousses (S2c), sorties (S7min).
