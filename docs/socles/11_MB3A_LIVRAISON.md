# Socle 11 — lot MB3a « Associations de domaine des applis » : livraison

Conception : `11_APPLICATIONS_MOBILES.md` §9 (MB3), `MOBILE.md` M1, MEN-09. Statut : **implémenté et testé en local (serveur)** ; cœurs Kotlin et Swift modifiés mais **non exécutés ici** (SDK Android et Mac indisponibles) : la CI Android les rejoue, iOS reste en passe Mac. Pas prêt pilote.

## Fait
| Réf. | Livrable | Où |
|---|---|---|
| M1 | `GET /.well-known/assetlinks.json` (relations `handle_all_urls` et `get_login_creds`, une déclaration par paquet, empreintes réunies) et `GET /.well-known/apple-app-site-association` (+ ancien chemin `/apple-app-site-association`) : liens universels limités à `/rejoindre` et `/invitation-personnel` (aucun joker), `webcredentials` | `ent-api/src/mobile_domaines.rs` |
| Configuration | `ENT_MOBILE_ANDROID_APPS` (`paquet:EMPREINTE_SHA256`, séparées par des virgules) et `ENT_MOBILE_IOS_APPS` (`ÉQUIPE.bundle`). Aucun littéral dans le code. Entrée mal formée, ignorée ; rien de valide, `404` (jamais de fichier vide) | idem |
| Domaine nu | Les trois chemins sont exemptés de la résolution d'établissement (le domaine nu `scolia.fr`, rp_id des passkeys, n'est celui d'aucun établissement) | `tenant.rs` |
| Rattachement | Les deux lecteurs (Kotlin, Swift) lisent le lien réellement envoyé aux agents, `/invitation-personnel?token=…` (96 caractères hexadécimaux), en plus de `/rejoindre?invitation=…` ; le paramètre n'est lu que sur son chemin | `Rattachement.kt`, `Rattachement.swift` |

## Tests
- `ent-api` `mobile_domaines` : 5 verts (rien configuré, regroupement par paquet, doublons, entrées approximatives refusées, liens limités aux chemins d'invitation). Clippy (`--features labo --all-targets`) sans avertissement, rustfmt ciblé.
- Kotlin `lien_d_invitation_d_agent`, Swift `testInvitationAgent` écrits ; non exécutés ici.

## À faire pour la suite de MB3
- Renseigner les deux variables en labo et en production (paquet `fr.scolia.mobile` et build Debug, empreintes de signature, identifiant d'équipe Apple : **comptes à fournir**) ; ajouter l'origine `android:apk-key-hash:…` à `ENT_RP_ORIGINS` (déjà supporté).
- **Constat** : le lien d'e-mail `/invitation-personnel` n'a **aucune page web** (Leptos) ; sans appli installée, il mène nulle part. Page web d'acceptation ou appel des routes `POST /invitations/personnel/consulter|accepter` depuis l'appli : lots suivants.
- Codes de rattachement famille et élève, annuaire public (dépendent du socle 9 §22 ou d'un repli local avec migration 2221+).
