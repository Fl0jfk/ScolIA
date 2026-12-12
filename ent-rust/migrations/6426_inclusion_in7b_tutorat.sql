-- 6426 — Socle 35 inclusion, lot IN7b « tutorat : tuteur adulte ou pair, rencontres, clôture »
-- (`35_INCLUSION.md` §9.10 ; INC-154, 155, 156).
--
-- 1. `ent_inc_tutorat` : un élève suivi par un tuteur (un agent avec compte, ou un élève pair avec l'accord attesté des
--    deux familles), un objectif court, une période ; jamais supprimé ; seule la fin s'écrit, une fois.
-- 2. `ent_inc_tutorat_rencontre` : une rencontre (date, note courte facultative sans donnée sensible) ; ajout seul.
-- Pas une donnée de santé. Additive et rejouable ; fonctions à `search_path` fixé ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_inc_tutorat (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    tuteur_agent_id UUID,
    tuteur_eleve_id UUID,
    objectif TEXT NOT NULL CHECK (char_length(objectif) BETWEEN 1 AND 300),
    du DATE NOT NULL,
    au DATE,
    accord_le TIMESTAMPTZ,
    accord_par UUID,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_tutorat_tuteur_chk CHECK ((tuteur_agent_id IS NULL) <> (tuteur_eleve_id IS NULL)),
    CONSTRAINT ent_inc_tutorat_accord_chk CHECK (tuteur_eleve_id IS NULL OR (accord_le IS NOT NULL AND accord_par IS NOT NULL)),
    CONSTRAINT ent_inc_tutorat_pair_chk CHECK (tuteur_eleve_id IS NULL OR tuteur_eleve_id <> eleve_id),
    CONSTRAINT ent_inc_tutorat_periode_chk CHECK (au IS NULL OR au >= du),
    CONSTRAINT ent_inc_tutorat_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_inc_tutorat_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_inc_tutorat_agent_fk FOREIGN KEY (etablissement_id, tuteur_agent_id)
        REFERENCES public.ent_agent (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_inc_tutorat_pair_fk FOREIGN KEY (etablissement_id, tuteur_eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT
);
-- Un même tuteur ne suit un même élève qu'une fois à la fois.
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_tutorat_agent_actif_uq
    ON public.ent_inc_tutorat (etablissement_id, eleve_id, tuteur_agent_id) WHERE au IS NULL AND tuteur_agent_id IS NOT NULL;
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_tutorat_pair_actif_uq
    ON public.ent_inc_tutorat (etablissement_id, eleve_id, tuteur_eleve_id) WHERE au IS NULL AND tuteur_eleve_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS ent_inc_tutorat_agent_idx ON public.ent_inc_tutorat (etablissement_id, tuteur_agent_id) WHERE au IS NULL;

CREATE OR REPLACE FUNCTION public.ent_inc_tutorat_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.au IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id OR NEW.tuteur_agent_id IS DISTINCT FROM OLD.tuteur_agent_id
       OR NEW.tuteur_eleve_id IS DISTINCT FROM OLD.tuteur_eleve_id OR NEW.objectif IS DISTINCT FROM OLD.objectif
       OR NEW.du IS DISTINCT FROM OLD.du OR NEW.accord_le IS DISTINCT FROM OLD.accord_le
       OR NEW.accord_par IS DISTINCT FROM OLD.accord_par OR NEW.cree_par IS DISTINCT FROM OLD.cree_par
       OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_inc_tutorat : seule la fin s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_tutorat_garde_trg ON public.ent_inc_tutorat;
CREATE TRIGGER ent_inc_tutorat_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_tutorat
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_tutorat_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_tutorat_rencontre (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    tutorat_id UUID NOT NULL,
    le DATE NOT NULL,
    note TEXT CHECK (note IS NULL OR char_length(note) BETWEEN 1 AND 300),
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_tutorat_rencontre_fk FOREIGN KEY (etablissement_id, tutorat_id)
        REFERENCES public.ent_inc_tutorat (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_inc_tutorat_rencontre_idx ON public.ent_inc_tutorat_rencontre (etablissement_id, tutorat_id, le DESC);
DROP TRIGGER IF EXISTS ent_inc_tutorat_rencontre_ajout_seul_trg ON public.ent_inc_tutorat_rencontre;
CREATE TRIGGER ent_inc_tutorat_rencontre_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_tutorat_rencontre
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();

SELECT public.ent_rls_poser(ARRAY['ent_inc_tutorat', 'ent_inc_tutorat_rencontre']);
