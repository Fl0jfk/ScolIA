# Socle 35 (inclusion) : lot IN6 — aménagements d'examens, livraison

**Date :** 2026-12-03. **Branche :** `claude/project-thread-fivabx`, partie d'`ENT`. **Conception :** `35_INCLUSION.md` §5.6, §9.8, §13.9 (INC-215 à 224). **Migration :** **6429** (`MIGRATION_TAG` passe à 6429). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| INC-215 campagne | `POST /inclusion/examens/sessions` (direction ou référent) : examen (DNB, bac, CAP, BTS, autre), libellé, date limite d'inscription (pas dans le passé), date d'examen facultative ; `GET` pour les lister ; `POST …/{id}/fermeture` quand toutes les demandes sont décidées ou abandonnées |
| INC-216 candidats | `GET …/sessions/{id}/candidats` : élèves actifs ayant des aménagements en place de portée examen ou cours et examen, sans demande dans la campagne |
| INC-217 demande | `POST …/sessions/{id}/demandes` : pré-remplie des mesures d'examen de la scolarité ce jour ; procédure simplifiée si toutes viennent d'une version signée, complète sinon ; contenu figé par une empreinte SHA-256 ; une demande vivante par élève et par campagne |
| INC-224 reconduction | même route avec `reconduire_de` : seule une demande décidée du même élève, avec ses mesures accordées |
| INC-218 signature | `POST …/demandes/{id}/signature` : le titulaire de l'autorité parentale pour un mineur, l'élève pour un majeur (la famille n'a plus la main) ; l'empreinte lue est exigée ; `GET /inclusion/mes-demandes-examen?eleve=` pour la famille et l'élève |
| INC-219 dépôt | `POST …/demandes/{id}/depot` : demande signée seulement ; date du jour de l'établissement |
| INC-220 décision | `POST …/demandes/{id}/decision` : une réponse (accordée ou non) pour chaque mesure demandée, une fois ; `POST …/abandon` avant le dépôt |
| INC-221 port vers le 38 | `GET …/sessions/{id}/accordes` : mesures accordées par élève |
| INC-222 alerte | `GET /inclusion/examens/a-faire` : campagnes ouvertes à 15 jours ou moins de leur date limite, avec les élèves sans demande, à signer et à déposer |

Gardes SQL : une demande ne change ni d'élève, ni de campagne, ni de contenu ; ses étapes vont dans l'ordre, une fois chacune ; les mesures ne se fixent qu'à la préparation et ne reçoivent leur réponse qu'une fois, sur une demande déposée ; rien n'entre dans une campagne fermée. Les personnels sans droit reçoivent « introuvable », les rôles non personnels « interdit ». Les élèves sous confidentialité renforcée n'existent pas pour un tiers (listes filtrées, actions refusées). Journal des accès : objet `examen`, sans contenu. Événements à enveloppe neutre.

## Décisions prises par défaut (D-069)

1. Pilotage réservé à la gestion (direction, référent inclusion en fonction) ; la signature revient à la famille ou à l'élève majeur.
2. Procédure simplifiée = toutes les mesures proviennent d'une version signée du socle 35 ; une mesure saisie à la main fait passer en procédure complète (avis médical hors ScolIA).
3. Une date limite passée interdit de préparer une nouvelle demande ; la signature, le dépôt et la décision restent possibles après.
4. Aucun texte libre dans le lot : des codes du catalogue d'aménagements seulement, donc rien à sceller.

## Contre-revue (2026-12-03)

Aucun élevé. Corrigés : compteurs et fermeture de campagne qui révélaient une demande d'élève protégé (M1) ; garde SQL des étapes (pas de signature sans mesure, pas de décision sans réponse par mesure) et suppression de mesure (M2) ; alerte maintenue après la date limite tant que la campagne est ouverte ; aménagement non encore en vigueur écarté ; reconduction limitée aux mesures encore en place ; plus d'oracle d'existence ni de verrou avant l'autorisation pour le personnel. Restent : lectures N+1 des filtres de visibilité, signature possible après la date limite, signature d'un parent non invalidée si l'élève devient majeur avant le dépôt.

## Limites connues

- Aucune notification automatique de la famille ni de l'équipe (la liste « à faire » se consulte) ; pas de rappel envoyé à J-15.
- Pas de pièce de décision au coffre (socle 7) ni de dépôt sur la plateforme académique : la date de dépôt est saisie.
- Le port vers le socle 38 est une lecture : le socle 38 (épreuves, salles, surveillances) n'est pas codé ; l'application aux examens blancs (INC-223) reste à faire avec lui.
- Le niveau de scolarité (4e pour le DNB, 2de pour le bac) n'est pas contrôlé ; les candidats sont ceux qui ont des mesures d'examen en place.
- Un élève devenu inactif ou fusionné garde sa demande ; le référent la revoit.
- Écrans web et mobiles : à faire (IN10).

## Tests

`tests_inclusion_in6.rs` : campagnes (droits, formes, doublon, dates), candidats (portée), alerte J-15, préparation (droits, élève inconnu, sans mesure, doublon), reconduction (même élève, décidée), signature (titulaire, autre parent, gestion, empreinte, une fois), dépôt, décision (couverture des mesures, une fois), port, fermeture, abandon et reprise, gardes SQL ; élève majeur (la famille ne signe plus). Compteur RLS +3.
