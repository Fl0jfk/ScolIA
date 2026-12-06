-- 2273 — Socle 13, lot D13 « reprise » (`13_DISCIPLINE.md` §26, §32 n° 2 ; DIS-274 ; Q-DS1). Sanctions prononcées
-- hors ScolIA (historique, année de doublon) : procédure d'instance `hors_scolia` et autorité de la décision ;
-- correspondance rejouable entre les anciennes tables (P0, S2-4) et la brique `discipline`, avec la file de
-- requalification pour la direction.
-- Additive et rejouable (E8) ; à la fin de `migrate.rs` (règle 38) ; aucune colonne JSON ni tableau (D-036) ; aucun
-- DELETE (E6) ; RLS par `ent_rls_poser` ; fonctions avec `search_path` fixé ; listes élargies `NOT VALID`. Les
-- anciennes tables ne sont ni modifiées ni supprimées (retrait au lot D14, migration 2279).

-- ── Listes élargies ─────────────────────────────────────────────────────────────────────────────────────────
ALTER TABLE public.ent_dis_journal DROP CONSTRAINT IF EXISTS ent_dis_journal_objet_type_chk;
ALTER TABLE public.ent_dis_journal ADD CONSTRAINT ent_dis_journal_objet_type_chk CHECK (objet_type IN ('profil',
    'categorie', 'observation', 'incident', 'implique', 'suite', 'piece', 'rapport', 'texte_famille', 'punition',
    'procedure', 'sanction', 'punition_type', 'retenue_gabarit', 'retenue_seance', 'retenue_affectation',
    'exclusion_cours', 'confiscation', 'contestation', 'destinataire', 'piece_procedure', 'exemplaire', 'defense',
    'mesure_conservatoire', 'demande_procedure', 'demande_saisine', 'bordereau', 'eleve',
    'structure', 'responsabilisation', 'alternative', 'revocation', 'etat_attendu', 'suspension_acces',
    'accueil_exclusion', 'remise_eleve',
    'gel', 'demande_effacement', 'fin_scolarite', 'archive', 'contestation_faits', 'purge',
    'instance_membre', 'seance', 'siege', 'audition', 'vote', 'recours',
    'mesure_type', 'suivi', 'suivi_membre', 'suivi_entree', 'mesure', 'commission_membre', 'commission_seance',
    'commission_cas',
    'signalement', 'situation', 'situation_personne', 'situation_referent', 'situation_etape', 'situation_mesure',
    'eloignement', 'situation_lien', 'transmission',
    'vigilance_regle', 'alerte', 'eleve_suivi_adulte', 'signalement_externe', 'pilotage',
    'reprise')) NOT VALID;

-- §32 n° 2 : une procédure peut être « hors ScolIA » (sanction enregistrée, aucune pièce émise).
ALTER TABLE public.ent_dis_procedure DROP CONSTRAINT IF EXISTS ent_dis_procedure_instance_check;
ALTER TABLE public.ent_dis_procedure ADD CONSTRAINT ent_dis_procedure_instance_check
    CHECK (instance IN ('chef', 'conseil', 'conseil_departemental', 'hors_scolia')) NOT VALID;

-- ── Autorité d'une sanction prononcée hors ScolIA (DIS-274) ────────────────────────────────────────────────
ALTER TABLE public.ent_dis_sanction ADD COLUMN IF NOT EXISTS autorite_externe TEXT;
ALTER TABLE public.ent_dis_sanction DROP CONSTRAINT IF EXISTS ent_dis_sanction_autorite_externe_chk;
ALTER TABLE public.ent_dis_sanction ADD CONSTRAINT ent_dis_sanction_autorite_externe_chk
    CHECK ((autorite_externe IS NULL OR autorite_externe IN ('chef', 'conseil', 'conseil_departemental', 'recteur'))
       AND (autorite_externe IS NULL OR prononcee_par_instance = 'hors_scolia')
       -- Le chef seul ne prononce jamais l'exclusion définitive, hors ScolIA non plus (R511-14).
       AND (autorite_externe IS DISTINCT FROM 'chef'
            OR categorie NOT IN ('exclusion_definitive', 'exclusion_definitive_service'))) NOT VALID;
CREATE OR REPLACE FUNCTION public.ent_dis_sanction_autorite_figee() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF NEW.autorite_externe IS DISTINCT FROM OLD.autorite_externe THEN
        RAISE EXCEPTION 'ent_dis_sanction : l''autorité d''une sanction enregistrée est figée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_sanction_autorite_figee_trg ON public.ent_dis_sanction;
CREATE TRIGGER ent_dis_sanction_autorite_figee_trg BEFORE UPDATE ON public.ent_dis_sanction
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_sanction_autorite_figee();

-- ── Correspondance de reprise (§26, E8) ────────────────────────────────────────────────────────────────────
-- Une ligne par ligne ancienne : reprise (avec le nouvel objet), à requalifier (file de la direction) ou non reprise.
-- La raison signale ce que la direction doit savoir ; une ligne à requalifier se traite une fois (reprise ou non).
CREATE TABLE IF NOT EXISTS public.ent_dis_reprise_correspondance (
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    ancienne_table TEXT NOT NULL CHECK (ancienne_table IN ('ent_incident', 'ent_punition', 'ent_sanction',
        'ent_procedure_disciplinaire')),
    ancien_id UUID NOT NULL,
    statut TEXT NOT NULL CHECK (statut IN ('reprise', 'a_requalifier', 'ignoree')),
    raison TEXT CHECK (raison IS NULL OR raison IN ('sans_categorie', 'categorie_autre', 'duree_manquante',
        'heures_manquantes', 'procedure_ouverte', 'procedure_sans_sanction', 'effacee_avant_echeance',
        'deja_effacable')),
    nouvel_objet_type TEXT CHECK (nouvel_objet_type IS NULL OR nouvel_objet_type IN ('incident', 'punition',
        'sanction')),
    nouvel_id UUID,
    reprise_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    reprise_par UUID NOT NULL,
    requalifiee_le TIMESTAMPTZ,
    requalifiee_par UUID,
    CONSTRAINT ent_dis_reprise_correspondance_pk PRIMARY KEY (etablissement_id, ancienne_table, ancien_id),
    CONSTRAINT ent_dis_reprise_correspondance_objet_chk CHECK ((statut = 'reprise')
        = (nouvel_objet_type IS NOT NULL AND nouvel_id IS NOT NULL)),
    CONSTRAINT ent_dis_reprise_correspondance_requalif_chk CHECK ((requalifiee_le IS NULL) = (requalifiee_par IS NULL)
        AND (requalifiee_le IS NULL OR statut IN ('reprise', 'ignoree')))
);
CREATE INDEX IF NOT EXISTS ent_dis_reprise_correspondance_statut_idx ON public.ent_dis_reprise_correspondance
    (etablissement_id, statut);
CREATE OR REPLACE FUNCTION public.ent_dis_reprise_correspondance_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_reprise_correspondance : la correspondance ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    -- Seule une ligne « à requalifier » se traite, une fois : reprise (requalifiée) ou classée sans reprise.
    IF OLD.statut <> 'a_requalifier' OR NEW.statut NOT IN ('reprise', 'ignoree') OR NEW.requalifiee_le IS NULL
       OR (NEW.etablissement_id, NEW.ancienne_table, NEW.ancien_id, NEW.raison, NEW.reprise_le, NEW.reprise_par)
          IS DISTINCT FROM (OLD.etablissement_id, OLD.ancienne_table, OLD.ancien_id, OLD.raison, OLD.reprise_le,
                            OLD.reprise_par) THEN
        RAISE EXCEPTION 'ent_dis_reprise_correspondance : seule une ligne à requalifier se requalifie, une fois'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_reprise_correspondance_garde_trg ON public.ent_dis_reprise_correspondance;
CREATE TRIGGER ent_dis_reprise_correspondance_garde_trg BEFORE UPDATE OR DELETE
    ON public.ent_dis_reprise_correspondance FOR EACH ROW EXECUTE FUNCTION public.ent_dis_reprise_correspondance_garde();

SELECT ent_rls_poser(ARRAY['ent_dis_reprise_correspondance']);
