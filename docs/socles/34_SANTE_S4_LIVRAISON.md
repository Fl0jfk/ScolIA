# Socle 34 santé, lot S4 « Inaptitudes à l'EPS » : livraison

**Conception de référence :** `34_SANTE.md` §10.8, §14.10 ; SAN-237, SAN-240 à SAN-246 ; R-S21 ; CS-30, CS-31, CS-32 ; code de l'éducation R312-2, R312-3, D312-4.
**Migration :** `6415_sante_s4_inaptitudes` (réserve 6410–6489 du socle 34, au-dessus de 6414), en fin de tableau (règle 38) ; `MIGRATION_TAG` passe à 6415.

## Ce que fait le lot

| Besoin | Ce que fait ScolIA |
|---|---|
| Enregistrer une inaptitude d'après un certificat (SAN-240) | Le **cercle de soins** saisit : nature **totale** ou **partielle**, incapacités d'une **liste fermée** (course, saut, lancer, port de charge, effort prolongé ou intense, contact, natation, sport collectif, gymnastique, station debout prolongée, chaleur ou froid), dates. **Aucun diagnostic, aucun texte libre.** Un test garde la liste sans nom de maladie. |
| Jamais rétroactive (R-S21, D312-4, CS-30) | Un certificat remis en mars et daté de septembre est **enregistré à partir de sa remise** (le résultat dit que la période passée est écartée) ; un certificat entièrement périmé est refusé. La base refuse `du < remise` pour un certificat. |
| Fin d'année (R312-2) | La fin ne dépasse pas la fin de l'**année scolaire** qui contient le début. |
| Plus de trois mois (R312-3, SAN-244, CS-31) | L'**avis du médecin** est demandé automatiquement (événement `sante.avis_demande`) ; **file du médecin** du cercle ; avis donné **une fois**. |
| Modifier ou lever (SAN-245) | Une modification **remplace** : l'ancienne est levée (datée), la nouvelle la remplace ; rien ne se réécrit ni ne se supprime. Une levée est datée, une fois. Pas de chevauchement. |
| Qui lit (SAN-242, SAN-246) | **Cercle** : tout (origine, remise, avis). **Professeur d'EPS de l'élève** (service d'EPS de l'année × affectation de l'élève) : nature, incapacités, dates de ce qui s'applique ou s'appliquera. **Direction** (accompagnement) : nature et dates, **sans les incapacités**. Les autres professeurs, le CPE, la comptabilité, les familles : rien. Chaque lecture est tracée avant d'être servie. |
| Port vers 12, 21, 38 (SAN-243) | `sante_inaptitude_statuts_au(etab, élèves, jour)` : « dispensé » (totale ou partielle) **sans motif ni incapacités**, à lire par l'appel, la grille de notes et le contrôle en cours de formation après leur propre contrôle de droit. |
| Reprise de l'existant | Les dispenses « médicales » actives de Vie scolaire deviennent des inaptitudes **totales « reprise »**, à régulariser par un certificat (le commentaire en clair n'est pas repris) ; rejouable, exécutée à la pose et à la lecture du cercle. |
| Dispense ponctuelle (CS-32) | Reste au socle 12 (mot des parents, le professeur décide) : jamais une inaptitude. |

## Routes

`POST /sante/inaptitudes`, `GET /sante/inaptitudes/annee`, `GET /sante/inaptitudes/avis`, `POST /sante/inaptitudes/{id}/levee`, `POST /sante/inaptitudes/{id}/avis`, `GET /sante/eleves/{id}/inaptitudes`. `no-store`, fermées en N-0, aucun contrôle de rôle dans `ent-api` (autorité : `ent-db`).

## Défauts prudents (D-069)

- **Saisie par le cercle seulement** : la conception cite aussi le secrétariat (« ADF ») ; il faut une action dédiée (`sante.inaptitudes.saisir`), non créée ici pour ne pas toucher à la matrice des droits. Le secrétariat transmet le certificat à l'infirmerie.
- **Certificat (pli C3, SAN-241)** : dates seules ; le dépôt au pli viendra avec le pli (socle 7), comme pour les pièces du PAI.
- **Avis du médecin** : demandé par événement et file ; pas d'avis de notification dédié ; le médecin scolaire de secteur rattaché à plusieurs établissements (CS-51) vient avec S9.
- **Avis donné** : accusé de lecture une fois, sans contenu.
- **Notification `sante.inaptitude_transmise`** au professeur d'EPS : non émise (événements `sante.inaptitude_enregistree` et `sante.inaptitude_modifiee` pour les consommateurs) ; le professeur lit l'inaptitude à l'appel du jour.
- **Matière** : EPS seule (`matiere = 'eps'`) ; un professeur est « d'EPS » si l'un de ses services de l'année porte la matière EPS (code ou libellé).
- **Famille et élève** : ne lisent pas l'inaptitude par cette route (le certificat vient d'eux) ; à ouvrir si le besoin se confirme.
- **Journal des accès** : catégorie `consignes` réutilisée (pas de nouvelle catégorie).
- **Liste de l'année** : cercle et direction ; le coordonnateur d'EPS n'a pas de vue propre.

## Contre-revue indépendante (2026-12-01)

| # | Constat | Suite |
|---|---|---|
| 1 | Date de remise antidatée : contournait la non-rétroactivité. | **Corrigé** : la remise date d'aujourd'hui ou de sept jours au plus. Testé. |
| 2 | Deux saisies simultanées pour un élève pouvaient se chevaucher. | **Corrigé** : verrou consultatif par élève avant le contrôle de chevauchement. |
| 3 | Reprise : erreur en cas de lectures simultanées. | **Corrigé** : `ON CONFLICT DO NOTHING`. |
| 4 | Reprise : sans avis au-delà de 3 mois, par-dessus un certificat, jamais levée à la clôture de la dispense. | **Corrigé** : avis demandé, pas de reprise sur une période déjà couverte, levée quand la dispense n'est plus active. |
| 5 | Chaîne de certificats de moins de 3 mois évitant l'avis. | **Corrigé** : la durée continue de la chaîne de remplacements compte. |
| 6 | Professeur d'un groupe : voyait toute la classe. | **Corrigé** : un service de groupe ne vaut que pour les élèves de ce groupe. |
| 7 | Critère « matière EPS » par libellé. | **Assumé** : code `EPS` ou libellé commençant par « EPS » ou « éducation physique » ; à remplacer par le code de matière du référentiel quand il sera normalisé. |
| 8 | Liste de l'année dupliquée si deux années se chevauchent ; direction voyait des inaptitudes terminées. | **Corrigé** : `EXISTS` sur l'année, direction limitée aux inaptitudes en cours ou à venir. |
| 9 | Trace d'écriture en échec masquait le succès. | **Corrigé** : journalisée sans masquer ; les lectures restent fermées sur échec. |
| 10 | Fusion d'élèves. | **Aligné sur S3a** : la table reste sur la fiche absorbée (registre de fusion, SD-16), l'infirmerie la reprend sur la fiche conservée. |
| 11 | Direction également professeur d'EPS : reçoit la vue professeur. | **Assumé** : vue plus précise, accordée par le service d'EPS de l'élève. |
| 12 | Catégorie de trace identique pour tous les lecteurs. | **Corrigé** : la direction est tracée `pai_organisation`. |
| 13 | Remplacement d'une inaptitude terminée. | **Corrigé** : refusé. |
| 14, 16 | Reprise signée par l'auteur de la dispense ; avis sans contenu. | **Assumés** : la reprise garde l'auteur de la dispense ; l'avis est un accusé (défaut prudent). |
| 15 | Certificat remis en été sans année suivante créée. | **Assumé** : refusé tant que l'année n'existe pas ; la direction crée l'année. |
| 17 | Liste fermée d'incapacités non protégée en base. | **Corrigé** : contrainte `incapacites <@ liste`. |
| 18 | Date de levée arbitraire. | **Assumé** : écrite par le service (jour de l'établissement). |

## Tests

- Règles pures : non-rétroactivité, avis au-delà de trois mois, états, liste d'incapacités sans maladie.
- Labo (`s4_inaptitudes_eps_non_retroactives_avis_lecteurs_reprise`) : refus de forme ; saisie réservée au cercle ; CS-30 (période passée écartée, certificat périmé refusé) ; chevauchement ; CS-31 (remplacement, avis demandé, événements) ; lecteurs (cercle, direction sans incapacités, professeur d'EPS, refus des autres) ; port « dispensé » ; file et avis du médecin (une fois) ; levée ; inaptitude à venir et liste de l'année ; reprise d'une dispense médicale ; défense en base (suppression et réécriture refusées).
