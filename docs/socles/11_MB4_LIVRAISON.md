# Socle 11 — lot MB4 : appareil et session liée (livraison, serveur)

Conception : `11_APPLICATIONS_MOBILES.md` §9 (MB4), `11_MOBILE.md` §9.4, §14, §26.1 (2221, 2222), R-MO3, R-MO5, R-MO9, R-MO48, MEN-03. Branche `claude/project-thread-alfc6b`, base `origin/ENT`.

**Périmètre de cette livraison : serveur seulement** (migrations, clé d'appareil, signature, durée mobile conditionnée, « Mes appareils », politique). Les cœurs Kotlin et Swift (génération de la clé dans le Keystore / la Secure Enclave, signature des requêtes, écran « Mes appareils », déverrouillage) et le banc de parité (fixtures dorées, `routes.txt`) viennent avec le lot client **MB4b** : les routes `/mobile/appareils` ne sont donc pas encore dans la liste blanche des routes appelées par les applis.

## Ce que le serveur garantit maintenant

| Garantie | Où |
|---|---|
| Une session « mobile » ouverte par passkey a la durée du **web** (12 h, inactivité) tant qu'aucune clé d'appareil n'est inscrite ; pas de prolongation glissante sans appareil (R-MO3, DS2). | `auth_repo.rs` (`issue_session`, `completer_session_apres_enrolement`, `resolve_bearer`) |
| L'inscription d'une clé d'appareil (passkey + clé + téléphone **verrouillé**) accorde la durée mobile (90 jours glissants, 365 au plus). Sans verrou : durée web (R-MO9). Session par mot de passe : durée web. | `mob_inscrire_appareil`, `POST /mobile/appareils` |
| **Preuve de possession** à l'inscription : la clé privée signe `scolia-enrol-v1 / session / clé / heure` ; heure dans ±120 s ; clé SPKI (Android) ou X9.62 (iOS), refusée si elle n'est pas sur P-256. | `ent-auth/src/appareil_signature.rs` |
| La clé ne s'inscrit que dans les **15 minutes** qui suivent l'ouverture de la session (preuve de passkey récente) : un jeton plus ancien reçoit `401 session.expiree` (« reconnectez-vous ») et ne peut pas se faire accorder la durée longue. La prolongation glissante n'est appliquée qu'à une session qui a reçu la durée longue (appareil lié, sans délai d'inactivité) : un téléphone sans verrou ou une session sans passkey garde la durée du web. | `INSCRIPTION_DELAI_MIN`, `resolve_bearer` |
| Une session **liée** n'écrit que par des requêtes **signées** : `X-ScolIA-Signature: v1; kid; t; p; sig` (ECDSA SHA-256 sur méthode, chemin avec requête, empreinte du corps, `Idempotency-Key`, heure, présence). Un jeton copié sans la clé : `403 appareil.non_lie`. Une écriture signée sans `Idempotency-Key` : `400 idempotence.requise`. | `mobile_appareils::signature_appareil` |
| **Lecture** sans signature : seulement dans les 15 minutes qui suivent la dernière requête signée de la session (R-MO5). L'heure signée doit être **strictement croissante** pour rouvrir la fenêtre : une signature rejouée ne la rouvre pas (`derniere_signature_t_ms`). | idem, `mob_noter_signature` |
| **Présence du titulaire** (R-MO48) : `p=1` n'est accepté que si la clé a été déclarée comme exigeant la présence ; l'extracteur `PresenceTitulaire` répond `403 presence.requise` pour un geste ★ d'une session liée. Une session sans appareil (web) n'est pas concernée. | `PresenceTitulaire` ; routes « révoquer un autre appareil » et « déclarer perdu » |
| **Mes appareils** : liste (sans la clé), révocation, perte. Révoquer ou perdre ferme **toutes** les sessions de l'appareil dans la même transaction ; les notifications de ces sessions sont coupées par le déclencheur de MB0 ; un appareil d'une autre personne est « introuvable » (pas d'oracle). | `GET /mobile/appareils`, `POST …/{id}/revoquer`, `POST …/{id}/perdu` |
| Un appareil n'a qu'une session vivante ; une session ne se lie qu'à un seul appareil ; un appareil révoqué ou perdu ne redevient jamais actif (nouvelle clé nécessaire, R-MO8) ; clé, titulaire et plateforme sont immuables ; aucune suppression physique. | 2221 (déclencheurs et contraintes) |
| Politique mobile de l'établissement (verrouillage, aperçus, postes partagés, appareil modifié, pause des élèves, délai de grâce de la présence S-1109), valeurs par défaut sans ligne. | 2222, `GET /mobile/politique` |

Plafond : 10 appareils actifs par personne et par établissement.

## Migrations (plage 2220–2239)

- **2221** `mob_mb4_appareil` : `ent_mob_appareil` (RLS), `ent_session.appareil_id` (FK, `ON DELETE SET NULL`) et `ent_session.derniere_signature_le`. Fonctions avec `search_path` posé (règle 38), ajoutées **en fin** de `migrate.rs`.
- **2222** `mob_mb4_politique` : `ent_mob_politique` (RLS).
- Aucune colonne JSON, aucun `BYTEA`. Registre des données : `ent_mob_appareil` exportée à la personne **sans** `cle_publique`, `cle_empreinte`, `session_id` ; `ent_mob_politique` simple.
- Reste de la plage : 2223–2239 inchangées.

## Choix et limites (à relire)

1. **Heure signée = heure du serveur estimée par l'appli** (en-tête `Date`), fenêtre ±120 s. Une signature capturée ne sert plus ensuite ; dans la fenêtre, l'`Idempotency-Key` signée empêche tout second effet (la même clé rejoue la réponse).
1 bis. **Sessions mobiles déjà ouvertes avant le déploiement** : elles gardent leur durée jusqu'à leur fin, sans signature, et ne sont plus prolongées (R-MO3) ; l'exposition d'un jeton volé avant la mise en service dure donc au plus 90 jours. Un plafonnement par migration est possible si Florian le demande.
2. **Compatibilité** : les applis MB1/MB2 déjà construites n'inscrivent pas d'appareil : leurs sessions mobiles passent à la durée du web jusqu'au lot client MB4b. C'est voulu (DS2), à annoncer.
3. **Attestation** (App Attest, Play Integrity) : colonne et état prévus, aucun contrôle encore (Q-MO4, signal seulement, désactivé par défaut).
4. **Hors lot** (lots suivants) : ordres de purge et baux (MB7, table `ent_mob_ordre_purge`), révocation par la direction (MOB-197) et inventaire des baux (MB14), avis de sécurité aux autres appareils d'une personne (socle 8), modification de la politique par l'établissement (route d'administration : action de catalogue à ajouter), `signal_modifie` alimenté par l'appli.
5. Les déclarations `verrou_configure`, `cle_presence`, `cle_materielle` viennent de l'appli : sans attestation (Q-MO4) elles ne prouvent rien. La parade actuelle est la fraîcheur de la session (point ci-dessus) et la passkey exigée pour la durée longue.
6. Heure de la fenêtre de lecture : comparée à l'horloge injectée de l'API ; écrite par la base (`now()`). En production les deux coïncident.

## Tests

- `ent-auth` (sans base) : 7 tests (formats de clé, courbe, signature liée à chaque composante, en-tête strict, fenêtre, preuve d'inscription).
- `ent-db/src/tests_mobile_mb4.rs` (base locale, feature `labo`) : inscription refusée sur session ancienne ; session liée sans durée longue jamais prolongée ; signature rejouée sans nouvelle fenêtre ; durée web sans appareil et sans prolongation ; durée mobile après inscription et prolongation ; sans verrou et sans passkey ; réinscription, unicité de clé, session unique par appareil ; session d'enrôlement refusée ; révocation (sessions et notifications) et perte ; immuabilité, suppression et état en base ; plafond d'appareils ; cloisonnement par établissement ; amortissement de la dernière signature ; politique et bornes.
- `ent-api/src/tests_mobile_mb4.rs` (HTTP, base locale, horloge injectée) : preuve de possession (autre clé, autre session, hors fenêtre, clé invalide, champs) ; jeton copié sans clé ; signature liée au corps, à la clé d'idempotence et au chemin ; rejeu ; fenêtre de lecture de 15 minutes ; sessions non liées inchangées ; présence (autre appareil, perte, appareil courant) ; appareil d'une autre personne ; clé sans présence ; appareil sans verrou.
- Tests de MB0 mis à jour : une session mobile passkey n'a la durée longue qu'**après** l'inscription d'un appareil.
