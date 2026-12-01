-- 6416 — Socle 34 santé, lot S7-min « Sorties et voyages » (`34_SANTE.md` §10.7, §14.8 ; SAN-220 à SAN-225 ; R-S40,
-- R-S42 ; CS-21, CS-38). Réserve 6410–6489 du socle 34, au-dessus de 6415.
--
-- 1. `ent_san_sortie_trousse` : trousse emportée par l'encadrant (SAN-222) puis rendue, une fois (SAN-225) ; ajout, seul
--    le retour s'écrit, une fois.
-- 2. `ent_san_sortie_fiche` : trace des fiches d'urgence hors ligne remises à l'encadrant, avec l'heure d'effacement
--    attendue côté appareil (fin de la sortie + 24 h, SEJ-08) ; ajout seul.
-- 3. `ent_san_sortie_volet` : clôture du volet santé de la sortie (trousses rendues, fiches effacées) ; ajout seul.
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_san_sortie_trousse (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    sortie_id UUID NOT NULL,
    trousse_id UUID NOT NULL,
    emportee_par UUID NOT NULL,
    emportee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    rendue_le TIMESTAMPTZ,
    rendue_par UUID,
    rendue_etat TEXT CHECK (rendue_etat IS NULL OR rendue_etat IN ('presente', 'manquante')),
    CONSTRAINT ent_san_sortie_trousse_uniq UNIQUE (etablissement_id, sortie_id, trousse_id),
    CONSTRAINT ent_san_sortie_trousse_retour_chk CHECK ((rendue_le IS NULL) = (rendue_par IS NULL)
        AND (rendue_le IS NULL) = (rendue_etat IS NULL)),
    CONSTRAINT ent_san_sortie_trousse_sortie_fk FOREIGN KEY (etablissement_id, sortie_id)
        REFERENCES public.ent_sortie (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_san_sortie_trousse_trousse_fk FOREIGN KEY (etablissement_id, trousse_id)
        REFERENCES public.ent_san_trousse (etablissement_id, id) ON DELETE RESTRICT
);

CREATE OR REPLACE FUNCTION public.ent_san_sortie_trousse_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_sortie_trousse : suppression interdite (retour daté seulement)' USING ERRCODE = '23514';
    END IF;
    IF OLD.rendue_le IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.sortie_id IS DISTINCT FROM OLD.sortie_id OR NEW.trousse_id IS DISTINCT FROM OLD.trousse_id
       OR NEW.emportee_par IS DISTINCT FROM OLD.emportee_par OR NEW.emportee_le IS DISTINCT FROM OLD.emportee_le THEN
        RAISE EXCEPTION 'ent_san_sortie_trousse : seul le retour s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_sortie_trousse_garde_trg ON public.ent_san_sortie_trousse;
CREATE TRIGGER ent_san_sortie_trousse_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_sortie_trousse
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_sortie_trousse_garde();

CREATE TABLE IF NOT EXISTS public.ent_san_sortie_fiche (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    sortie_id UUID NOT NULL,
    user_id UUID NOT NULL,
    nb_fiches INTEGER NOT NULL CHECK (nb_fiches >= 0),
    remise_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    efface_apres TIMESTAMPTZ NOT NULL,
    CONSTRAINT ent_san_sortie_fiche_sortie_fk FOREIGN KEY (etablissement_id, sortie_id)
        REFERENCES public.ent_sortie (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_san_sortie_fiche_idx ON public.ent_san_sortie_fiche (etablissement_id, sortie_id);
DROP TRIGGER IF EXISTS ent_san_sortie_fiche_ajout_seul_trg ON public.ent_san_sortie_fiche;
CREATE TRIGGER ent_san_sortie_fiche_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_sortie_fiche
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

CREATE TABLE IF NOT EXISTS public.ent_san_sortie_volet (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    sortie_id UUID NOT NULL,
    clos_par UUID NOT NULL,
    clos_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_san_sortie_volet_uniq UNIQUE (etablissement_id, sortie_id),
    CONSTRAINT ent_san_sortie_volet_sortie_fk FOREIGN KEY (etablissement_id, sortie_id)
        REFERENCES public.ent_sortie (etablissement_id, id) ON DELETE RESTRICT
);
DROP TRIGGER IF EXISTS ent_san_sortie_volet_ajout_seul_trg ON public.ent_san_sortie_volet;
CREATE TRIGGER ent_san_sortie_volet_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_sortie_volet
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

SELECT public.ent_rls_poser(ARRAY['ent_san_sortie_trousse', 'ent_san_sortie_fiche', 'ent_san_sortie_volet']);
