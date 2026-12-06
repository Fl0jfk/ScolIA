-- 6414 — Socle 34 santé, lot S3b « PAI v2 : renouvellement, reconduction provisoire, adultes formés » (`34_SANTE.md`
-- §10.6, §14.6, §30.10 ; SAN-184, SAN-185, SAN-191, SAN-313, SAN-314, SAN-321 ; S-188 ; CS-05, CS-23). Réserve
-- 6410–6489 du socle 34, au-dessus de 6413.
--
-- 1. Reconduction provisoire (`ent_san_pai_reconduction`, ajout seul, SAN-184, CS-23) : l'infirmier ou le médecin du
--    cercle maintient les soins d'un PAI jusqu'à une date proche (deux mois au plus), dans l'attente de l'ordonnance ;
--    le médecin la revoit (`revue_le`, une fois, S-188).
-- 2. `ent_san_pai_valide_jusqu` : date jusqu'à laquelle le volet soins est couvert (dernière ordonnance ou dernière
--    reconduction) ; lue par la fiche d'urgence, le registre et le passage quotidien (R-S22).
-- 3. Adultes formés (`ent_san_pai_formation`, SAN-321) : adultes de l'établissement formés au geste du PAI ; lus par la
--    fiche d'urgence ; seul le retrait (une fois) est permis.
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_san_pai_reconduction (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    pai_id UUID NOT NULL,
    motif TEXT NOT NULL CHECK (motif IN ('rentree', 'autre_etablissement', 'ordonnance_en_attente')),
    debut DATE NOT NULL,
    jusqu_au DATE NOT NULL,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    revue_le TIMESTAMPTZ,
    revue_par UUID,
    CONSTRAINT ent_san_pai_reconduction_dates_chk CHECK (jusqu_au > debut AND jusqu_au <= debut + 62),
    CONSTRAINT ent_san_pai_reconduction_revue_chk CHECK ((revue_le IS NULL) = (revue_par IS NULL)),
    CONSTRAINT ent_san_pai_reconduction_pai_fk FOREIGN KEY (etablissement_id, pai_id)
        REFERENCES public.ent_san_pai (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_san_pai_reconduction_idx ON public.ent_san_pai_reconduction (etablissement_id, pai_id, jusqu_au);

CREATE OR REPLACE FUNCTION public.ent_san_pai_reconduction_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_pai_reconduction : suppression interdite' USING ERRCODE = '23514';
    END IF;
    IF OLD.revue_le IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.pai_id IS DISTINCT FROM OLD.pai_id OR NEW.motif IS DISTINCT FROM OLD.motif
       OR NEW.debut IS DISTINCT FROM OLD.debut OR NEW.jusqu_au IS DISTINCT FROM OLD.jusqu_au
       OR NEW.cree_par IS DISTINCT FROM OLD.cree_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_san_pai_reconduction : seule la revue du médecin s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_pai_reconduction_garde_trg ON public.ent_san_pai_reconduction;
CREATE TRIGGER ent_san_pai_reconduction_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_pai_reconduction
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_pai_reconduction_garde();

CREATE OR REPLACE FUNCTION public.ent_san_pai_valide_jusqu(p_etab UUID, p_pai UUID) RETURNS DATE
LANGUAGE sql STABLE
SET search_path = pg_catalog, public, pg_temp
AS $$
    SELECT greatest(
        (SELECT max(o.echeance) FROM public.ent_san_pai_ordonnance o WHERE o.etablissement_id = p_etab AND o.pai_id = p_pai),
        (SELECT max(r.jusqu_au) FROM public.ent_san_pai_reconduction r WHERE r.etablissement_id = p_etab AND r.pai_id = p_pai))
$$;

CREATE TABLE IF NOT EXISTS public.ent_san_pai_formation (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    pai_id UUID NOT NULL,
    adulte_user_id UUID NOT NULL,
    formee_le DATE NOT NULL,
    valable_jusqu DATE,
    saisie_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    retire_le TIMESTAMPTZ,
    retire_par UUID,
    CONSTRAINT ent_san_pai_formation_dates_chk CHECK (valable_jusqu IS NULL OR valable_jusqu >= formee_le),
    CONSTRAINT ent_san_pai_formation_retrait_chk CHECK ((retire_le IS NULL) = (retire_par IS NULL)),
    CONSTRAINT ent_san_pai_formation_pai_fk FOREIGN KEY (etablissement_id, pai_id)
        REFERENCES public.ent_san_pai (etablissement_id, id) ON DELETE RESTRICT
);
-- Un adulte formé une fois par PAI à la fois.
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_pai_formation_active_uniq
    ON public.ent_san_pai_formation (etablissement_id, pai_id, adulte_user_id) WHERE retire_le IS NULL;

CREATE OR REPLACE FUNCTION public.ent_san_pai_formation_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_pai_formation : suppression interdite (retrait daté seulement)' USING ERRCODE = '23514';
    END IF;
    IF OLD.retire_le IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.pai_id IS DISTINCT FROM OLD.pai_id OR NEW.adulte_user_id IS DISTINCT FROM OLD.adulte_user_id
       OR NEW.formee_le IS DISTINCT FROM OLD.formee_le OR NEW.valable_jusqu IS DISTINCT FROM OLD.valable_jusqu
       OR NEW.saisie_par IS DISTINCT FROM OLD.saisie_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_san_pai_formation : seul le retrait s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_pai_formation_garde_trg ON public.ent_san_pai_formation;
CREATE TRIGGER ent_san_pai_formation_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_pai_formation
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_pai_formation_garde();

SELECT public.ent_rls_poser(ARRAY['ent_san_pai_reconduction', 'ent_san_pai_formation']);
