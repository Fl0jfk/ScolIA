-- Socle 35 inclusion, IN8b suite (INC-232) : classe d'accueil d'une inclusion, pour prévenir les professeurs.
ALTER TABLE public.ent_inc_inclusion ADD COLUMN IF NOT EXISTS classe_accueil_id UUID;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ent_inc_inclusion_classe_fk') THEN
        ALTER TABLE public.ent_inc_inclusion ADD CONSTRAINT ent_inc_inclusion_classe_fk
            FOREIGN KEY (etablissement_id, classe_accueil_id)
            REFERENCES public.ent_classe (etablissement_id, id) ON DELETE RESTRICT;
    END IF;
END $$;

CREATE OR REPLACE FUNCTION public.ent_inc_inclusion_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.au IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.membre_id IS DISTINCT FROM OLD.membre_id OR NEW.matiere IS DISTINCT FROM OLD.matiere
       OR NEW.classe_accueil_id IS DISTINCT FROM OLD.classe_accueil_id
       OR NEW.du IS DISTINCT FROM OLD.du OR NEW.cree_par IS DISTINCT FROM OLD.cree_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_inc_inclusion : seule la fin s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
