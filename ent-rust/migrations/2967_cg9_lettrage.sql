-- 2967 — Socle 48 (comptabilité), lot CG9 : lettrage des comptes de tiers (CGA-229). Aucune table nouvelle : les colonnes `lettrage_code` et
-- `lettre_le` existent depuis 2964 et sont la seule évolution permise d'une ligne validée. Cette migration étend la liste fermée du journal
-- des gestes. Additive et rejouable.
ALTER TABLE public.ent_cg_geste DROP CONSTRAINT IF EXISTS ent_cg_geste_action_check;
ALTER TABLE public.ent_cg_geste ADD CONSTRAINT ent_cg_geste_action_check CHECK (action IN (
    'entite_creee', 'exercice_ouvert', 'periode_close', 'compte_ajoute', 'compte_active', 'compte_desactive',
    'tiers_cree', 'ecriture_saisie', 'ecriture_recalculee', 'ecriture_validee', 'ecriture_contrepassee',
    'integrite_controlee', 'faits_finances_comptabilises', 'fec_produit', 'section_creee', 'section_activee',
    'section_masquee', 'ligne_repartie', 'budget_cree', 'budget_ligne_saisie', 'budget_ligne_retiree', 'budget_propose',
    'budget_renvoye', 'budget_vote', 'budget_supprime', 'lettrage_pose', 'lettrage_retire'));
