-- 6424 — Socle 35 inclusion, lot IN5b « bilans des professeurs avant la réunion »
-- (`35_INCLUSION.md` §13.8 ; INC-202, 203).
--
-- 1. `ent_inc_bilan_demande` : le référent ouvre la collecte des bilans pour une réunion planifiée (une fois, avec une date
--    limite facultative) ; ajout seul.
-- 2. `ent_inc_reunion_bilan` : bilan de matière d'un professeur pour la réunion, texte scellé, un par auteur et matière,
--    ajout seul ; accepté seulement tant que la réunion est planifiée.
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_inc_bilan_demande (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    reunion_id UUID NOT NULL,
    limite DATE,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_bilan_demande_fk FOREIGN KEY (etablissement_id, reunion_id)
        REFERENCES public.ent_inc_reunion (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_bilan_demande_reunion_uq ON public.ent_inc_bilan_demande (etablissement_id, reunion_id);
DROP TRIGGER IF EXISTS ent_inc_bilan_demande_ajout_seul_trg ON public.ent_inc_bilan_demande;
CREATE TRIGGER ent_inc_bilan_demande_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_bilan_demande
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();
DROP TRIGGER IF EXISTS ent_inc_bilan_demande_etat_trg ON public.ent_inc_bilan_demande;
CREATE TRIGGER ent_inc_bilan_demande_etat_trg BEFORE INSERT ON public.ent_inc_bilan_demande
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_reunion_enfant_garde('planifiee');

CREATE TABLE IF NOT EXISTS public.ent_inc_reunion_bilan (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    reunion_id UUID NOT NULL,
    auteur UUID NOT NULL,
    matiere TEXT NOT NULL CHECK (char_length(matiere) BETWEEN 1 AND 80),
    -- Texte court scellé au repos (`enc:v1:…`).
    texte TEXT NOT NULL CHECK (char_length(texte) BETWEEN 1 AND 24000),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_reunion_bilan_fk FOREIGN KEY (etablissement_id, reunion_id)
        REFERENCES public.ent_inc_reunion (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_reunion_bilan_uq ON public.ent_inc_reunion_bilan (etablissement_id, reunion_id, auteur, lower(matiere));
DROP TRIGGER IF EXISTS ent_inc_reunion_bilan_ajout_seul_trg ON public.ent_inc_reunion_bilan;
CREATE TRIGGER ent_inc_reunion_bilan_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_reunion_bilan
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();
DROP TRIGGER IF EXISTS ent_inc_reunion_bilan_etat_trg ON public.ent_inc_reunion_bilan;
CREATE TRIGGER ent_inc_reunion_bilan_etat_trg BEFORE INSERT ON public.ent_inc_reunion_bilan
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_reunion_enfant_garde('planifiee');

SELECT public.ent_rls_poser(ARRAY['ent_inc_bilan_demande', 'ent_inc_reunion_bilan']);
