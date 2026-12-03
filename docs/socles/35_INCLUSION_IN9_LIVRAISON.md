# Socle 35 (inclusion) : lot IN9 — transitions, dossier de liaison, livraison

**Date :** 2026-12-03. **Branche :** `claude/inclusion-in9`, empilée sur IN6 (`claude/project-thread-fivabx`, PR 228). **Conception :** `35_INCLUSION.md` §9.11, §13.11 (INC-250 à 253, 280), R-INC17, CINC-01. **Migration :** **6430** (`MIGRATION_TAG` passe à 6430). **Statut :** implémenté et testé en local ; non validé, pas prêt pilote.

## Ce qui est livré

| Besoin | Réalisation |
|---|---|
| INC-250 proposer au départ | `POST /inclusion/liaisons` (direction ou référent) : établissement de destination ; les **mesures en vigueur** de l'élève sont figées par une empreinte SHA-256 ; un dossier de départ vivant par élève ; refusé sans mesure en vigueur |
| INC-251, 280 accord, opposition | `POST …/{id}/reponse` : le titulaire de l'autorité parentale pour un mineur, l'élève pour un majeur (la famille n'a plus la main), sur l'empreinte lue ; une réponse par personne ; `GET /inclusion/mes-liaisons?eleve=` |
| INC-252 transmettre | `POST …/{id}/transmission` : papier ou lien ; **accord obligatoire, aucune opposition** (gardé aussi en SQL) ; une fois |
| INC-253, CINC-01 arrivée | `POST /inclusion/liaisons/arrivee` : codes du catalogue reçus d'un autre établissement ; `POST …/{id}/relecture` : après relecture de la gestion, les mesures deviennent des aménagements saisis (cours et examen), sans toucher un aménagement déjà actif |
| Gestion | `GET /inclusion/liaisons` (départs et arrivées avec les réponses) ; `POST …/{id}/abandon` avant transmission ou relecture |

Jamais de santé, de suivi social ni de texte libre : des codes du catalogue seulement. Les personnels sans droit reçoivent « introuvable », les rôles non personnels « interdit ». Élèves sous confidentialité renforcée : filtrés des listes, actions refusées. Journal des accès : objet `liaison`. Événements à enveloppe neutre.

## Décisions prises par défaut (D-069)

1. Seule la gestion (direction, référent en fonction) propose, transmet, reçoit et relit.
2. Une opposition d'un titulaire est définitive pour cet établissement de destination (un dossier vers un autre établissement peut être proposé) ; un accord de la bonne partie suffit s'il n'y a aucune opposition : un seul titulaire suffit, et l'élève devenu majeur avant la transmission doit redonner lui-même son accord.
3. Le contenu transmis est limité aux mesures en vigueur (pas de dossier, de bilan ni d'historique).
4. Un dossier reçu s'applique après relecture comme aménagements saisis ; la nouvelle signature se fait à la première révision (CINC-01).

## Contre-revue (2026-12-03)

Aucun élevé. Corrigés : accord de la bonne partie exigé à la transmission (majorité atteinte entre-temps) ; opposition durable pour un même établissement ; verrou du dossier dans la garde SQL des réponses. Restent : pas de FK des auteurs vers `ent_user`, interdictions non revérifiées à la lecture famille, pas d'événements pour la relecture et l'abandon, aménagements relus rattachés à aucune version.

## Limites connues

- Pas de transmission technique à un autre établissement (lien court, échange entre instances) : la gestion marque le mode ; le bordereau se lit dans l'API.
- INC-254 (liste des arrivants de la commission de juin) : la liste des dossiers reçus à relire en tient lieu ; pas de liste anticipée des arrivants sans contenu.
- Pas de notification de la famille ni de la gestion ; écrans web et mobiles : à faire (IN10).
- Un élève sorti ou fusionné garde son dossier ; le référent le revoit.

## Tests

`tests_inclusion_in9.rs` : proposition (droits, forme, sans mesure, doublon), accord (titulaire, autre parent, gestion, empreinte, une fois), garde SQL de transmission, transmission (droits, mode, une fois, trop tard), opposition (définitive), abandon, arrivée (droits, catalogue), relecture (rien d'appliqué avant, aménagements après, une fois). Compteur RLS +3.
