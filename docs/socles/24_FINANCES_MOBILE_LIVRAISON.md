# Socle 24 (finances) : factures et solde de la famille sur mobile (fil 56)

**Branche :** `claude/project-thread-aqe2fc`. **Dépend de :** `GET /finances/famille` (déjà dans ENT). Aucune migration, aucun changement de serveur.

## Ce qui est livré

- Écran « Factures et solde » (famille seulement, rangé dans « Plus ») sur Android (Compose) et iOS (SwiftUI) : solde ou crédit du foyer, mode de paiement, mandat (IBAN déjà masqué par le serveur), échéances à régler (retards d'abord), factures émises. Les brouillons ne sont jamais montrés.
- Lecture seule : payer, signer un mandat et demander une répartition restent sur le web (D-003). Un parent qui n'est pas payeur voit « Aucun compte de paiement n'est rattaché à votre accès » (le serveur répond une liste vide, ou 403 traité de même).
- Données financières : jamais en cache hors ligne (la route n'entre pas dans la liste des routes mises en cache).
- Contrat MB2 : `GET /finances/famille` ajoutée à `routes.txt`, jouée par le banc (`finances_famille`), exclue du banc de parité avec sa raison (propre à la session, aucun objet d'autrui visé).

## Choix par défaut, à relire

1. L'élève ne voit pas les comptes de ses parents (module réservé au profil famille).
2. Les quittances (`GET /facturation/famille/quittances`) et le PDF de facture restent sur le web.
3. Le paiement en ligne (désactivé côté serveur) n'est pas modélisé : clé `paiement_en_ligne` déclarée dans `cles_ignorees.txt`.

## Tests

- Kotlin `FinancesTest` (5) : décodage du JSON du serveur, montants en euros sans locale, libellés, brouillons cachés, ordre des échéances, module réservé à la famille.
- Swift `FinancesTests` (5), miroir (non compilés en conteneur : passe Mac / CI `mobile-ios-coeur`).
- `ContratMb2Test` / `ContratMb2Tests` : la fixture `finances_famille` est consommée par le client réel.
