package fr.scolia.mobile.core

import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Factures et solde de la famille (socle 24) : décodage du JSON du serveur, libellés, règles d'affichage. */
class FinancesTest {
    private fun me(role: String) = Me("u", "x@y.fr", "e", role, null, 1, "complete", "passkey", "mobile", false)

    private val reponse = """{"comptes":[{"foyer_id":"f1","foyer":"Famille Potter","mode_paiement":"prelevement",
        "solde_centimes":123450,"credit_centimes":0,
        "factures":[
          {"id":"a","numero":"F-2027-001","type_piece":"facture","origine":null,"statut":"emise","foyer_id":"f1","foyer":"Famille Potter",
           "libelle":"Scolarité T2","annee_scolaire":"2026-2027","total_centimes":123450,"regle_centimes":0,"reste_centimes":123450,
           "facture_origine_id":null,"created_at":"2027-01-02T08:00:00Z","emise_at":"2027-01-03T08:00:00Z"},
          {"id":"b","numero":"","type_piece":"facture","statut":"brouillon","libelle":"Brouillon","total_centimes":500,"regle_centimes":0,"reste_centimes":500}],
        "echeances":[
          {"facture_id":"a","facture_numero":"F-2027-001","echeance":{"id":"x","rang":2,"libelle":"Échéance 2","date_echeance":"2027-02-05","montant_centimes":61725,"couvert_centimes":0,"etat":"a_venir","prelevement":null}},
          {"facture_id":"a","facture_numero":"F-2027-001","echeance":{"id":"y","rang":1,"libelle":"Échéance 1","date_echeance":"2027-01-05","montant_centimes":61725,"couvert_centimes":1000,"etat":"en_retard","prelevement":null}},
          {"facture_id":"a","facture_numero":"F-2026-009","echeance":{"id":"z","rang":0,"libelle":"Acompte","date_echeance":"2026-09-05","montant_centimes":5000,"couvert_centimes":5000,"etat":"payee","prelevement":"execute"}}],
        "mandats":[{"id":"m","rum":"RUM1","iban_masque":"FR76 •••• 0189","titulaire":"J. Potter","statut":"actif","signe_at":"2026-09-01T08:00:00Z"}]}],
        "paiement_en_ligne":{"actif":false,"prestataire":null,"message":"Paiement en ligne indisponible"}}"""

    @Test
    fun decode_la_reponse_du_serveur() = runTest {
        val s = FauxServeur(mapOf("GET /finances/famille" to ReponseHttp(200, reponse)))
        val e = ApiClient(FauxServeur.BASE, s, { "jeton" }).financesFamille()
        val c = e.comptes.single()
        assertEquals("Famille Potter", c.foyer)
        assertEquals(123450L, c.soldeCentimes)
        assertEquals("FR76 •••• 0189", c.mandats.single().ibanMasque)
        assertEquals(3, c.echeances.size)
    }

    @Test
    fun euros_sans_dependre_de_la_locale() {
        assertEquals("1 234,50 €", FinancesFamille.euros(123450))
        assertEquals("0,05 €", FinancesFamille.euros(5))
        assertEquals("1 234 567,00 €", FinancesFamille.euros(123456700))
        assertEquals("-12,00 €", FinancesFamille.euros(-1200))
    }

    @Test
    fun solde_credit_et_rien_a_payer() {
        val base = CompteFoyer("f", "Foyer")
        assertEquals("Reste à payer : 12,00 €", FinancesFamille.libelleSolde(base.copy(soldeCentimes = 1200)))
        assertEquals("Rien à payer · crédit de 3,00 €", FinancesFamille.libelleSolde(base.copy(creditCentimes = 300)))
        assertEquals("Rien à payer", FinancesFamille.libelleSolde(base))
        assertEquals("Prélèvement", FinancesFamille.libelleMode("prelevement"))
    }

    @Test
    fun brouillons_cachees_echeances_en_retard_d_abord() = runTest {
        val s = FauxServeur(mapOf("GET /finances/famille" to ReponseHttp(200, reponse)))
        val c = ApiClient(FauxServeur.BASE, s, { "jeton" }).financesFamille().comptes.single()
        assertEquals(listOf("F-2027-001"), FinancesFamille.facturesVisibles(c).map { it.numero }, "le brouillon n'est jamais montré")
        assertEquals("Facture à régler", FinancesFamille.libelleStatut(c.factures[0]))
        assertEquals(listOf("Échéance 1", "Échéance 2"), FinancesFamille.echeancesARegler(c).map { it.echeance.libelle })
        assertTrue(FinancesFamille.enRetard(c))
        assertEquals("En retard", FinancesFamille.libelleEtatEcheance("en_retard"))
        assertEquals("Avoir", FinancesFamille.libelleStatut(FactureResume("a", typePiece = "avoir", statut = "emise")))
    }

    @Test
    fun module_reserve_a_la_famille() {
        assertTrue(Capacites.espacePour(me("parent"), emptyList()).contient(Module.FINANCES))
        assertFalse(Capacites.espacePour(me("parent"), emptyList()).onglets.contains(Module.FINANCES), "rangé dans « Plus »")
        assertFalse(Capacites.espacePour(me("eleve"), emptyList()).contient(Module.FINANCES), "un élève ne voit pas les comptes de ses parents")
        assertFalse(Capacites.espacePour(me("prof"), listOf(Droit("absences.lire", "mes_classes"))).contient(Module.FINANCES))
        assertEquals(Module.PROFIL, Capacites.espacePour(me("parent"), emptyList()).modules.last())
    }
}
