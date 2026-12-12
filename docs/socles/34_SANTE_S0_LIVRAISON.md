# Socle 34 santé — lot S0 « correctifs urgents » : livraison

Date : 2026-11-28. Branche `claude/project-thread-6l364g`, partie de `origin/ENT` (06333a59). Migration **720**
(`720_sante_s0_correctifs`, plage d'extension 720–721 ; la plage 580 de la conception a été prise depuis par le registre
RLS). Référence : `docs/socles/34_SANTE.md` §2.2 (défauts SD-01 à SD-28), §16.2 (pièges de minimisation), §23 (MIG-1 à
MIG-5), §24.1 et §30.10 (lot S0).

## 1. Recalage sur la tête d'ENT

La conception date du 10-11. Avant de coder, chaque défaut a été relu sur ENT. Plusieurs étaient déjà fermés par des
lots postérieurs et ne sont pas retouchés :

| Défaut | État sur ENT avant S0 | Par |
|---|---|---|
| SD-02 interdictions de remise | **déjà corrigé** : la clôture et la fiche d'urgence passent par la fonction unique de remise de l'internat | I3 suites (M2) |
| SD-06 avis perdus hors ENT | **déjà corrigé** : `droit_requis = lien` | socle 8 N0b |
| SD-10 RLS de `ent_dispense_vs`, `ent_eleve_dispositif` | **déjà corrigé** | migrations 580, 581 |
| SD-11 trace « fail-open » | **déjà corrigé** pour les lectures tracées (`tracer_acces_sensible` refuse en cas d'échec) ; S0 ajoute la trace du résumé PDF et de la vue d'organisation | audit D-01 |

## 2. Ce que S0 corrige

| Défaut | Correction | Où |
|---|---|---|
| **SD-01** direction et administrateur lisent la santé | `sante.lire`, `sante.saisir` réservés à l'infirmerie ; `psy.lire`, `psy.saisir` au psychologue (« même schéma ») | `ent-auth/src/roles.rs` (`can_saisir_infirmerie`, `can_saisir_psy`) |
| SD-01 (suite) signature du chef d'établissement | la direction qui gère l'accompagnement de l'élève (`accompagnement.gerer`) signe sa partie du PAI **sans droit de santé** et lit une **vue d'organisation** (mesures d'accueil, conduite à tenir, trousse, signatures ; ni motif, ni note interne, ni pièce), tracée. L'administrateur ne signe plus pour le chef | `sante_acc.rs` (`vue_organisation_pai`, `pai_complet_for_actor`, `signer_pai_version_for_actor`) |
| **SD-03** garde du module seulement HTTP | verrou du module dans le service pour le résumé PDF de la fiche santé et pour la section « dispositifs » du dossier élève | `service.rs` |
| **SD-04** motif médical de la liste du jour | la liste du jour suit la même minimisation que la liste par élève ; hors infirmerie, ni commentaire ni motif « médical » (servi comme « autre »), gestionnaires des dispenses compris | `sante_acc.rs::masquer_dispenses_vs` |
| **SD-05** secrétariat sur les pièces de santé | `documents.lire_sante` à l'infirmerie seule (le secrétariat dépose, ne relit pas) | `roles.rs::can_read_sante_docs` |
| **SD-07** texte de l'avis | enveloppe neutre « Information concernant {prénom} … Contactez la vie scolaire. » (ancien chemin et gabarit de la brique) | `reactions.rs`, `ntf/catalogue.rs` |
| **SD-08** familles | règle unique en base `ent_san_famille_autorisee` (720) : lien actif **avec autorité parentale**, personne non visée par une interdiction en cours (chaîne de fusions comprise, tout objet), élève **mineur non émancipé** (majeur sous tutelle : le tuteur garde l'accès). Appliquée à la fiche, au PAI, aux pièces, aux passages, au résumé PDF, à la signature « famille », au dépôt d'ordonnance et aux avis de santé de l'ancien chemin. `visible_famille` forcé à faux, aucun passage servi à la famille ni à l'élève tant que le cabinet (S5) n'existe pas | `sante_acc.rs::famille_sante_autorisee`, `service.rs`, `reactions.rs` |
| **SD-12** PAI sans versions | chaque version écrite est figée dans `ent_pai_version_instantane` (ajout seul, contenu scellé copié tel quel, lisible avec la clé et l'AAD de `ent_pai`) ; une écriture de contenu **sans** nouvelle version est refusée ; versions courantes reprises à la pose | 720 |
| **SD-14** passage réécrivable | `cloture_le` posé une seule fois ; une deuxième clôture rend un conflit ; un passage clôturé ne change plus que par une **correction** motivée (`POST /sante/passages/{id}/corriger`, champ `issue`, `soins` ou `heure_sortie`), tracée en ajout seul dans `ent_infirmerie_passage_correction` (soins avant / après scellés) ; le déclencheur refuse toute autre réécriture ; jamais de renvoi au domicile par correction | 720, `sante_acc.rs::corriger_passage_for_actor`, `ent-api/src/sante.rs` |
| **SD-17** portées des contraintes | `contraintes.lire` et `sante.urgence_lire` retirés à l'administrateur et au secrétariat ; restent la direction (sorties, accueil), la vie scolaire et l'infirmerie | `actions.rs::modele_par_defaut` |
| **SD-21** libellé de dispositif | la section « dispositifs » du dossier est servie à la direction, à l'infirmerie et au psychologue seulement, jamais module inactif | `service.rs::get_dossier_for_actor` |

## 3. Choix pris par défaut (D-069)

1. **Psychologue** : le retrait de `psy.*` à la direction et à l'administrateur est fait dans S0 (la conception le range
   sous SD-01 : « même schéma pour `psy.lire` »). Le socle 36 reprendra le modèle complet.
2. **Vue d'organisation du chef** : mesures d'accueil et conduite à tenir restent lisibles de la direction, parce
   qu'elle signe et organise le PAI (circulaire du 10/02/2021) ; motif, note interne et pièces ne le sont pas.
3. **Dispenses** : le commentaire libre et le motif « médical » ne sont lus que de l'infirmerie, y compris par la
   personne qui a posé la dispense (secrétariat, CPE) : ce qu'elle a saisi ne lui est plus rendu.
4. **Interdiction** : toute interdiction en cours visant la personne coupe l'accès à la santé, quel que soit son objet
   (remise, communication, visite, contact).
5. **Majorité** : même source de vérité que l'internat (`ent_internat_eleve_majeur` : majorité, émancipation,
   tutelle).
6. **Passages hérités** : ils ne sont pas réputés clôturés (aucune donnée modifiée par la migration) ; la règle
   s'applique dès leur prochaine clôture.
7. **Délégation** : la direction ne détient plus `sante.*` ni `psy.*` ; par la règle anti-escalade des rôles, elle ne
   peut donc plus créer, attribuer ni retirer un rôle personnalisé qui porte ces droits (une infirmière vacataire, par
   exemple). C'est voulu : le profil « infirmerie » intégré reste attribuable, et la gestion des rôles soignants
   délégués viendra avec les remplacements (socle 6) et les niveaux d'activation (S1).

## 4. Tests

`crates/ent-db/src/tests_sante_s0.rs` (feature `labo`) :
- `s0_modele_par_defaut_tient_le_secret_medical` : aucun profil non soignant ne détient `sante.*`, `psy.*`,
  `documents.lire_sante` ; admin et secrétariat sans contraintes ni fiche d'urgence.
- `s0_aucun_profil_non_soignant_ne_lit_la_sante` : admin, direction, secrétariat, CPE, professeur : ni fiche, ni PAI,
  ni pièces, ni résumé PDF, ni passages (élève ou tableau du jour, deux routes), ni écriture ; vue d'organisation de la
  direction sans motif ni note, signature du chef, refus pour l'admin et l'infirmière, trace.
- `s0_familles_sans_autorite_interdites_ou_d_un_majeur_ne_lisent_rien` : parent sans autorité, titulaire visé par une
  interdiction (puis levée), élève émancipé (puis levée) ; avis neutre reçu du seul titulaire autorisé.
- `s0_passage_cloture_une_fois_et_corrections_tracees` : double clôture, réécriture directe, réouverture, correction
  sans motif, vers le renvoi, par la direction, d'un passage ouvert ; corrections scellées et en ajout seul.
- `s0_versions_du_pai_figees` : une version par écriture, instantanés immuables, contenu non réécrivable sans version,
  signature toujours possible.
- `s0_dispenses_et_dispositifs_masques_hors_cercle_de_soins` : listes du jour et par élève, dossier par profil, module
  inactif.

Tests existants réalignés : `actions.rs` (matrice historique : 11 droits retirés), `roles.rs`, `tests_sante.rs`
(avis neutre, vue famille vide, AAD), `tests_eleve_e9.rs` (pastille « protocole » : direction oui, secrétariat non).

## 5. Reste à faire (lots suivants)

- **SD-23** activation du module : attestation (contrat HDS, avis du DPO), confirmation renforcée, journal dans la
  transaction ; prévu avec les niveaux N-0 / N-1 / N-2 (S1).
- **SD-09** chiffrement des pièces du PAI dans le magasin d'objets (MIG-5) et des colonnes `trousse_lieu`,
  `recupere_par_nom`, commentaire de dispense, libellé de dispositif.
- **SD-15** historique de la fiche santé (écrasable par un parent) : avec les propositions de la famille (S5).
- **SD-16** fusion d'élèves pour la santé ; **SD-22** jeu de démonstration sans pathologie ; **SD-24** résumé PDF retiré
  des applis ; **SD-25** clés étrangères composites des signatures ; **SD-28** statut neutre en N-0.
- Avis de santé servis par la **brique de notifications** (socle 8) : le droit `lien` y suffit encore ; à aligner sur
  `ent_san_famille_autorisee` (le texte, lui, est déjà neutre).
- Accès des parents au dossier du **psychologue** (même règle d'autorité) : socle 36.

## 6. Livraison

Vérifications locales et état de la CI : voir la PR.

## 7. Contre-revue (2026-11-30)

Rapport : `revues/34_S0_SANTE_URGENTS_CONTRE_REVUE.md` (tête relue `ba4ed56db`). Verdict : versable après correctifs ;
aucun élevé, trois moyens corrigés sur la branche, huit faibles notés. Migration 720 **non modifiée**.

| Constat | Sort |
|---|---|
| **M1** l'avis d'infirmerie servi par la brique de notifications (socle 8, `via_brique`) ne suivait que le lien actif et l'interdiction de communication : parent sans autorité, visé par une autre interdiction ou parent d'un émancipé informé | corrigé : `DroitRequis::Sante` porté par `PASSAGE_INFIRMERIE`, `sante_ok` calculé par personne (même définition que `ent_san_famille_autorisee`), relu à la remise ; toujours indépendant de `peut_voir_vs` (SD-06) |
| **M2** dispense : un parent sans accès à la santé lisait le commentaire et le motif « médical » | corrigé : dispense masquée comme pour le personnel non soignant ; le titulaire autorisé la lit entière |
| **M3** traces de consultation santé (`pai`, `pai_piece`, `fiche_sante`, `fiche_sante_pdf`, `pai_organisation`, `passages_infirmerie`…) et psy (`dossier_psy`, `entretiens_psy`) lues par tout `audit.lire` (admin, direction, secrétariat) : révèlent un PAI ou un suivi | corrigé (§30.10, SD-11) : journal de l'élève, journal par domaine et journal de consultation ne les servent qu'avec `sante.lire` (santé) ou `psy.lire` (psy) ; les traces restent écrites |
| F1 valeur « avant » d'une correction lue hors verrou ; F2 signature du chef sans `exiger_eleve_visible` ; F3 déclencheur des versions muet sur `trousse_*` / `actif` / `date_revision` et sur un numéro réécrit ; F4 course de création du PAI (version intermédiaire illisible) ; F5 élève majeur non averti « à la place » par l'ancien chemin ; F6 interdiction future coupe déjà l'accès (prudent, D-069) ; F7 rôles personnalisés antérieurs à S0 portant `sante.*` ; F8 720 à consigner dans `MIGRATIONS.md` à l'intégration (évite un conflit avec S1) | notés, lots suivants |

Choix par défaut (D-069) ajouté : 8. **Journal d'audit** : le détenteur d'`audit.lire` sans `sante.lire` ne voit plus
les consultations de santé ; l'audit des accès du cercle de soins par le DPO viendra avec S1 (journal propre au socle).

Test ajouté : `tests_sante_s0::s0_contre_revue_avis_brique_dispenses_et_traces_sante` ; unitaire
`ntf::destinataires::tests::classement_par_gravite_et_droit_du_lien` complété.
