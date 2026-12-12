-- 6425 — Socle 35 inclusion, lot IN7a « PPRE : objectifs, actions, bilan »
-- (`35_INCLUSION.md` §9.4 ; INC-150, 153 ; R-INC19).
--
-- `ent_inc_ppre_objectif` : un objectif d'un dossier de piste PPRE (compétence du socle, texte court, action, échéance) ;
-- jamais supprimé ; seuls le bilan (une fois : atteint, en progrès, non atteint) et le retrait (une fois, avant tout bilan)
-- s'écrivent ; refusé sur un dossier qui n'est pas un PPRE ouvert. Pas de donnée de santé, aucune proposition automatique.
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_inc_ppre_objectif (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    dossier_id UUID NOT NULL,
    competence TEXT CHECK (competence IS NULL OR char_length(competence) BETWEEN 1 AND 40),
    texte TEXT NOT NULL CHECK (char_length(texte) BETWEEN 1 AND 300),
    action TEXT CHECK (action IS NULL OR char_length(action) BETWEEN 1 AND 300),
    echeance DATE NOT NULL,
    bilan_code TEXT CHECK (bilan_code IS NULL OR bilan_code IN ('atteint', 'en_progres', 'non_atteint')),
    bilan_le TIMESTAMPTZ,
    bilan_par UUID,
    retire_le TIMESTAMPTZ,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_ppre_objectif_bilan_chk CHECK (
        (bilan_code IS NULL) = (bilan_le IS NULL) AND (bilan_code IS NULL) = (bilan_par IS NULL)
        AND (retire_le IS NULL OR bilan_code IS NULL)),
    CONSTRAINT ent_inc_ppre_objectif_dossier_fk FOREIGN KEY (etablissement_id, dossier_id)
        REFERENCES public.ent_inc_dossier (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_inc_ppre_objectif_dossier_idx ON public.ent_inc_ppre_objectif (etablissement_id, dossier_id, cree_le);

CREATE OR REPLACE FUNCTION public.ent_inc_ppre_objectif_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    d RECORD;
BEGIN
    IF TG_OP = 'INSERT' THEN
        SELECT piste, etape INTO d FROM public.ent_inc_dossier WHERE etablissement_id = NEW.etablissement_id AND id = NEW.dossier_id;
        IF d.piste IS DISTINCT FROM 'ppre' OR d.etape = 'clos' THEN
            RAISE EXCEPTION 'ent_inc_ppre_objectif : le dossier doit être un PPRE ouvert' USING ERRCODE = '23514';
        END IF;
        RETURN NEW;
    END IF;
    IF TG_OP = 'DELETE' OR OLD.bilan_code IS NOT NULL OR OLD.retire_le IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.dossier_id IS DISTINCT FROM OLD.dossier_id OR NEW.competence IS DISTINCT FROM OLD.competence
       OR NEW.texte IS DISTINCT FROM OLD.texte OR NEW.action IS DISTINCT FROM OLD.action
       OR NEW.echeance IS DISTINCT FROM OLD.echeance OR NEW.cree_par IS DISTINCT FROM OLD.cree_par
       OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_inc_ppre_objectif : seuls le bilan et le retrait s''écrivent, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_ppre_objectif_garde_trg ON public.ent_inc_ppre_objectif;
CREATE TRIGGER ent_inc_ppre_objectif_garde_trg BEFORE INSERT OR UPDATE OR DELETE ON public.ent_inc_ppre_objectif
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ppre_objectif_garde();

SELECT public.ent_rls_poser(ARRAY['ent_inc_ppre_objectif']);
