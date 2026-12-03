-- 6432 — Socle 6, lot P10 « revue des accès » (`06_PERSONNELS.md` §8.12, PRS-103).
--
-- 1. `ent_revue_acces` : une revue des accès du personnel ; une seule ouverte à la fois par établissement ; seule la
--    clôture s'écrit, une fois.
-- 2. `ent_revue_acces_ligne` : une ligne par accès de personnel, figée à l'ouverture ; seule la décision (conservé,
--    fermé, corrigé) s'écrit, une fois, tant que la revue est ouverte.
-- 3. `ent_revue_acces_constat` : les constats calculés à l'ouverture (codes fermés), ajout seul. Une table et non un
--    tableau : aucune colonne tableau ni JSON.
-- Additive et rejouable ; fonctions à `search_path` fixé ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_revue_acces (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    ouverte_le DATE NOT NULL,
    ouverte_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    close_le DATE,
    close_par UUID,
    CONSTRAINT ent_revue_acces_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_revue_acces_close_chk CHECK ((close_le IS NULL) = (close_par IS NULL)
        AND (close_le IS NULL OR close_le >= ouverte_le))
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_revue_acces_ouverte_uq
    ON public.ent_revue_acces (etablissement_id) WHERE close_le IS NULL;

CREATE OR REPLACE FUNCTION public.ent_revue_acces_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.close_le IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.ouverte_le IS DISTINCT FROM OLD.ouverte_le OR NEW.ouverte_par IS DISTINCT FROM OLD.ouverte_par
       OR NEW.cree_le IS DISTINCT FROM OLD.cree_le OR NEW.close_le IS NULL THEN
        RAISE EXCEPTION 'ent_revue_acces : seule la clôture s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    IF EXISTS (SELECT 1 FROM public.ent_revue_acces_ligne l
                WHERE l.etablissement_id = NEW.etablissement_id AND l.revue_id = NEW.id AND l.decision IS NULL) THEN
        RAISE EXCEPTION 'ent_revue_acces : toutes les lignes doivent être décidées avant la clôture' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TABLE IF NOT EXISTS public.ent_revue_acces_ligne (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    revue_id UUID NOT NULL,
    user_id UUID NOT NULL,
    role TEXT NOT NULL CHECK (char_length(role) BETWEEN 1 AND 40),
    decision TEXT CHECK (decision IN ('conserve', 'ferme', 'corrige')),
    decide_le DATE,
    decide_par UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_revue_acces_ligne_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_revue_acces_ligne_revue_fk FOREIGN KEY (etablissement_id, revue_id)
        REFERENCES public.ent_revue_acces (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_revue_acces_ligne_decision_chk CHECK ((decision IS NULL) = (decide_le IS NULL)
        AND (decision IS NULL) = (decide_par IS NULL))
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_revue_acces_ligne_user_uq
    ON public.ent_revue_acces_ligne (etablissement_id, revue_id, user_id);

CREATE OR REPLACE FUNCTION public.ent_revue_acces_ligne_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    v_close DATE;
BEGIN
    SELECT r.close_le INTO v_close FROM public.ent_revue_acces r
     WHERE r.etablissement_id = NEW.etablissement_id AND r.id = NEW.revue_id;
    IF TG_OP = 'INSERT' THEN
        IF v_close IS NOT NULL OR NEW.decision IS NOT NULL THEN
            RAISE EXCEPTION 'ent_revue_acces_ligne : les lignes se figent à l''ouverture' USING ERRCODE = '23514';
        END IF;
        RETURN NEW;
    END IF;
    IF TG_OP = 'DELETE' OR OLD.decision IS NOT NULL OR NEW.decision IS NULL OR v_close IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.revue_id IS DISTINCT FROM OLD.revue_id OR NEW.user_id IS DISTINCT FROM OLD.user_id
       OR NEW.role IS DISTINCT FROM OLD.role OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_revue_acces_ligne : seule la décision s''écrit, une fois, sur une revue ouverte' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TABLE IF NOT EXISTS public.ent_revue_acces_constat (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    ligne_id UUID NOT NULL,
    code TEXT NOT NULL CHECK (code IN ('sans_engagement', 'engagement_termine', 'sans_passkey', 'profil_admin',
                                       'inactif_90_jours', 'delegation_ouverte')),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_revue_acces_constat_ligne_fk FOREIGN KEY (etablissement_id, ligne_id)
        REFERENCES public.ent_revue_acces_ligne (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_revue_acces_constat_uq
    ON public.ent_revue_acces_constat (etablissement_id, ligne_id, code);

CREATE OR REPLACE FUNCTION public.ent_ajout_seul_revue() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP <> 'INSERT' THEN
        RAISE EXCEPTION '% : ajout seul', TG_TABLE_NAME USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

DROP TRIGGER IF EXISTS ent_revue_acces_garde_trg ON public.ent_revue_acces;
CREATE TRIGGER ent_revue_acces_garde_trg BEFORE UPDATE OR DELETE ON public.ent_revue_acces
    FOR EACH ROW EXECUTE FUNCTION public.ent_revue_acces_garde();
DROP TRIGGER IF EXISTS ent_revue_acces_ligne_garde_trg ON public.ent_revue_acces_ligne;
CREATE TRIGGER ent_revue_acces_ligne_garde_trg BEFORE INSERT OR UPDATE OR DELETE ON public.ent_revue_acces_ligne
    FOR EACH ROW EXECUTE FUNCTION public.ent_revue_acces_ligne_garde();
DROP TRIGGER IF EXISTS ent_revue_acces_constat_garde_trg ON public.ent_revue_acces_constat;
CREATE TRIGGER ent_revue_acces_constat_garde_trg BEFORE UPDATE OR DELETE ON public.ent_revue_acces_constat
    FOR EACH ROW EXECUTE FUNCTION public.ent_ajout_seul_revue();

SELECT public.ent_rls_poser(ARRAY['ent_revue_acces', 'ent_revue_acces_ligne', 'ent_revue_acces_constat']);
