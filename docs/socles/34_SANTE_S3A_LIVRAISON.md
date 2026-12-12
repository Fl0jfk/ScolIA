# Socle 34 santé, lot S3a « PAI v2 : registre, versions figées, signatures, opposition, ordonnances » : livraison

**Conception de référence :** `34_SANTE.md` §10.6, §14.6, §30.10 ; SAN-171 à 193 pour leur partie N-1 ; R-S10, R-S14, R-S22, R-S49 ; CS-02, CS-03, CS-22, CS-24, CS-25, CS-26, CS-66.
**Migration :** `6413_sante_s3a_pai_registre` (réserve 6410–6489 du socle 34, au-dessus de 6412), en fin de tableau (règle 38) ; `MIGRATION_TAG` passe à 6413.
**Découpage :** S3 est livré en deux lots. **S3a** (celui-ci) pose le registre et le cycle de signature ; **S3b** apportera le renouvellement (avis de juin et septembre, reconduction provisoire, CS-23), le tableau de rentrée, la vue d'organisation du chef avec signature en série et relevé de conformité (SAN-313, SAN-314), les adultes formés (SAN-321), l'impression de la conduite à tenir et le passage à la majorité (CS-05).

## Ce que fait le lot

| Besoin | Ce que fait ScolIA |
|---|---|
| Un registre des PAI (SAN-190, circulaire 2021) | **Un PAI par élève** (CS-25 : sections dans le contenu, plusieurs médecins signataires possibles) : état (en préparation, en vigueur, retiré), origine (demande de la famille, proposition, autre établissement, reprise), version en vigueur, dates, échéance. Liste du cercle : version à signer, ordonnance et échéance, **volet soins suspendu**, oppositions ouvertes, **reprises à régulariser**. Tracée. |
| Le contenu médical reste au cabinet | En N-1, une version ne porte que ce que l'établissement doit **organiser** : sorties (sans nuitée, avec nuitée, avec conditions — lu par le socle 42), ordonnance requise, **consignes du catalogue fermé** et leurs audiences, médecin externe. Aucun texte. Le contenu viendra du cabinet (N-2). |
| Aucune version modifiable (R-S10, CS-24) | Toute modification crée une version, **figée** dès sa création, avec l'**empreinte SHA-256** de son contenu canonique (vérifiée à chaque lecture). L'ancienne version reste en vigueur jusqu'aux signatures de la nouvelle ; une version encore à signer remplacée par une autre est **abandonnée** (ses signatures portaient sur autre chose). |
| Version lue = version signée | Chaque signature recopie l'empreinte lue ; un écart est refusé (« relisez avant de signer ») et la base refuse une empreinte différente ou une version close. |
| Qui signe (SAN-173 à 178, R-S14) | **Médecin** du cercle depuis son compte ; **médecin sans compte** consigné par le cercle d'après le document signé, nom et date (CS-26). **Chaque titulaire** de l'autorité parentale depuis son compte (lien actif, non visé par une interdiction ; une signature par personne) ou consigné d'après le papier. **Élève** depuis son compte (obligatoire s'il est majeur). **Chef d'établissement** : la direction qui gère l'accompagnement de l'élève, sans diagnostic (vue d'organisation). **Infirmier** et **collectivité** (consignée) facultatifs. |
| Mise en vigueur (SAN-180) | Automatique quand **le médecin, un titulaire (l'élève s'il est majeur) et le chef** ont signé : l'ancienne version est remplacée, les **consignes de la version sont publiées** (source PAI) et celles de l'ancienne retirées ; une consigne manuelle de même code (« PAI en préparation ») est remplacée par celle du PAI. |
| CS-02 : l'autre titulaire informé | À la signature du médecin, avis **« PAI à signer »** (U0, dans l'application) aux titulaires ayant accès à la santé et à l'élève majeur. Un titulaire ne lit **aucun nom** d'un autre signataire. |
| Opposition (SAN-179, R-S49, CS-03, CS-66) | Le cercle enregistre l'opposition écrite d'un titulaire et les mesures **non urgentes** contestées ; la **partie urgence** (trousse, appeler le 15, prévenir l'infirmerie, ne pas laisser seul…) ne se suspend jamais. Les mesures contestées sont **retirées des consignes** jusqu'à la décision du **médecin** ou de la **direction** : maintenues ou opposition retirée (republiées), abandonnées (restent suspendues ; nouvelle version à préparer). L'opposition n'est lue que du cercle et de la direction ; ni la famille ni l'adulte qui agit ne la voient. |
| Ordonnance et volet soins (SAN-186, SAN-187, R-S22, CS-22) | Le cercle enregistre la réception et l'**échéance** (un an au plus). Si la version en vigueur exige une ordonnance et qu'aucune n'est valide, le **volet soins est suspendu** : la fiche d'urgence affiche « Soins prévus au PAI suspendus (ordonnance échue) : en cas de besoin, appeler le 15. » Passage quotidien : événement `sante.pai_soins_suspendus` et avis **« ordonnance à renouveler »** à la famille (U0), **une fois par échéance**. |
| Retrait (SAN-183 ★) | Médecin ou infirmier du cercle, motif codé (fin de besoin, départ de l'élève, erreur de saisie) ; version ouverte abandonnée ; consignes du PAI retirées ; PAI figé. Un nouveau PAI peut ensuite s'ouvrir. |
| Qui lit (SAN-182, SAN-192) | **Cercle** : tout, brouillons abandonnés et noms compris. **Direction** (accompagnement de l'élève) : vue d'organisation, versions, signatures sans noms, oppositions. **Titulaire** et **élève** : versions en vigueur ou à signer, leurs propres signatures, jamais les oppositions. Personne d'autre (professeur, restauration : leurs consignes seulement, par S2c). Chaque lecture est tracée avant d'être servie (`pai`, `pai_organisation`). |
| Reprise de l'existant (SAN-193) | Chaque `ent_pai` devient un PAI du registre **sous le même identifiant** (les consignes déjà tirées de ce PAI restent rattachées), version 1 figée sur l'**instantané scellé de S0** (720), signatures de la version courante recopiées en mode « reprise » ; un ancien PAI inactif ou terminé est repris comme retiré. Rejouable (`ent_san_pai_reprendre`), exécutée à la pose. Le registre signale ces PAI **« à régulariser »** (sorties à préciser) jusqu'à une nouvelle version signée. |
| Fusion d'élèves | Le PAI reste sur sa fiche (SD-16) et **se lit depuis la fiche conservée** ; l'infirmerie le reprend sur la fiche conservée. |

## Défense en base

- 6 tables, RLS posée, clés composites, aucune cascade : `ent_san_pai`, `ent_san_pai_version`, `ent_san_pai_version_consigne` (ajout seul), `ent_san_pai_signature` (ajout seul), `ent_san_pai_opposition`, `ent_san_pai_ordonnance` (ajout seul).
- Un PAI non retiré par élève ; une version ouverte à la signature à la fois ; une signature par titulaire, une du chef, une de l'élève par version.
- PAI : jamais supprimé, figé une fois retiré, identité et origine non réécrites, version en vigueur jamais en arrière. Version : seules ses dates de mise en vigueur, de remplacement ou d'abandon s'écrivent, une fois. Signature : empreinte égale à celle d'une version ni remplacée ni abandonnée. Opposition : seule la décision s'écrit, une fois.
- Les consignes d'une version passent, à la publication, par la liste fermée de `ent_san_consigne` (6412).
- Consignes v2 (S2c) : une consigne « source PAI » est en vigueur tant que **le registre v2** dit son PAI en vigueur (ou, pour un ancien PAI pas encore repris, tant que `ent_pai` est actif).

## Routes

`POST /sante/pai-v2`, `GET /sante/pai-v2/registre?retires=`, `GET /sante/eleves/{id}/pai-v2`, `POST /sante/pai-v2/{id}/versions`, `POST /sante/pai-v2/{id}/signatures`, `POST /sante/pai-v2/{id}/oppositions`, `POST /sante/pai-v2/{id}/oppositions/{opposition}/decision`, `POST /sante/pai-v2/{id}/ordonnances`, `POST /sante/pai-v2/{id}/retrait`. Toutes en `Cache-Control: no-store`, fermées en N-0.

## Droits

Aucune nouvelle action : le **cercle de soins** (S1) écrit ; la direction lit et signe par `accompagnement.gerer` (vue d'organisation de S0) ; familles par la règle unique `ent_san_famille_autorisee` (S0) ; élève par son compte.

## Défauts prudents (D-069)

- **Contenu du PAI** : aucun texte en N-1 ; l'ancienne UI (`ui.rs`, PAI à ligne unique) reste en lecture pour le contenu repris, sans être étendue.
- **Décision sur une opposition** : le médecin du cercle **ou** la direction l'enregistre (la conception dit « le médecin et la direction » : la décision commune est consignée par l'un d'eux). Une opposition ouverte suspend la mesure dans toute version du PAI jusqu'à cette décision.
- **Ancien flux** : il reste actif pour le contenu (UI historique) ; il peut **éteindre** un PAI repris (ses consignes s'éteignent), jamais le rallumer ni modifier une version signée.
- **Transmission de l'opposition** au médecin et à la direction : par l'événement et le registre, sans avis dédié.
- **Pièces** (ordonnance, document signé du médecin externe) : dates seules en S3a ; le dépôt au pli C3 (socle 7) viendra avec le pli.
- **Signature « S2 » du socle 7** : la preuve est l'empreinte recopiée et le compte authentifié ; la signature qualifiée viendra avec le socle 7.
- **Élève mineur** : peut signer (« selon l'âge ») ; sa signature ne remplace pas celle d'un titulaire.
- **Avis** : dans l'application seulement, comme les autres avis de santé.
- **Majorité en cours d'année (CS-05)** : la règle de mise en vigueur demande déjà la signature de l'élève majeur ; la nouvelle version proposée et l'information unique des parents viendront en S3b.

## Contre-revue indépendante (2026-12-01)

| # | Constat | Suite |
|---|---|---|
| 1 | Une opposition ouverte sur une version ne suivait pas la version suivante : la mesure contestée était republiée sans décision. | **Corrigé** : une opposition ouverte suspend la mesure dans **toute** version du PAI ; elle reste décidable après le remplacement de sa version, et la décision resynchronise la version en vigueur. Testé. |
| 2 | L'ancien flux (`ent_pai`, UI historique) peut encore éteindre un PAI repris sans que le registre le voie. | **Corrigé pour la sécurité** : pendant la transition, une consigne tirée d'un PAI repris s'éteint dès que le registre **ou** l'ancienne ligne l'éteint. Testé. Une réactivation par l'ancien flux ne rallume rien : il faut une version signée. |
| 3 | Une consigne « source PAI » publiée à la main contournait versions, signatures et oppositions. | **Corrigé** : refusée pour un PAI du registre ; ses consignes ne viennent que de sa version signée. Testé. |
| 4 | « Soins du PAI suspendus (ordonnance échue) » lu hors cercle révélait un traitement. | **Corrigé** : hors cercle, la fiche dit seulement « En cas de besoin : appeler le 15 d'abord, puis l'infirmerie ». Testé. |
| 5 | Signature du médecin consignée d'après document possible sur toute version. | **Corrigé** : seulement pour une version déclarée « médecin externe » (CS-26). Testé. |
| 6 | Retrait par la remplaçante ; décision d'opposition par un seul acteur. | **Corrigé** pour le retrait (infirmier ou médecin du cercle) ; décision : défaut prudent documenté. |
| 7 | Version à signer lue (et signée) par la famille et la direction avant la signature du médecin. | **Corrigé** : hors cercle, une version à signer n'apparaît qu'une fois signée par le médecin ; les autres parties signent après lui. Testé. |
| 8 | Un titulaire voit la partie et la date de signature de l'autre. | **Assumé** : ni nom, ni adresse, ni téléphone (CS-02) ; savoir qu'« un titulaire a signé » est nécessaire pour comprendre que le PAI est en vigueur. |
| 9 | Volet soins de la vue sans la date de fin du PAI. | **Corrigé**. |
| 10 | Reprise : ancien PAI créé après la migration hors registre (doublon possible) ; PAI repris sans instantané ; début futur. | **Corrigé** : reprise rejouée à l'ouverture d'un PAI et à la lecture du registre ; marque « reprise » sur la version 1 reprise ; une consigne de PAI n'est en vigueur qu'à partir du début du PAI. |
| 11 | Oppositions d'un PAI retiré comptées ouvertes au registre. | **Corrigé**. |
| 12 | Avis « PAI à signer » non émis signalé au niveau debug seulement. | **Corrigé** : avertissement journalisé. |

## Tests

- Règles pures (`sante_s3::tests`) : contenu canonique stable et ordonné, empreinte ; consignes de version (catalogue, audiences permises, doublons) ; signatures minimales (mineur, majeur) ; opposition jamais sur l'urgence ; volet soins.
- Labo (`tests_sante_s3.rs`) : N-0 et hors cercle refusés ; un PAI par élève ; versions invalides refusées ; lecteurs (titulaire, direction, refus du professeur, de la restauration et d'un autre parent) ; empreinte fausse refusée ; chacun sa partie ; avis « PAI à signer » ; noms masqués ; mise en vigueur et consignes publiées ; volet soins suspendu (fiche, registre), ordonnance, passage quotidien une fois par échéance ; opposition (urgence refusée, non-titulaire refusé, mesure suspendue puis republiée, invisible du titulaire, visible de la direction, décision par le médecin, une fois) ; nouvelle version (ancienne en vigueur, brouillon abandonné, médecin externe consigné, remplacement, consignes resynchronisées) ; base (réécriture, suppression, empreinte différente refusées) ; retrait ; reprise (rejouable, empreinte SQL = Rust, signatures recopiées, à régulariser, consigne de l'ancien PAI gouvernée par le registre).
