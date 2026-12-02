-- 6428 — Socle 35 inclusion, lot IN11b « mes mesures expliquées, retour de l'élève »
-- (`35_INCLUSION.md` §13.12 ; INC-282, 283).
--
-- `ent_inc_retour_eleve` : l'élève dit d'une mesure qui lui est appliquée qu'elle l'aide, le gêne ou qu'il ne sait pas ;
-- aucun texte libre (un code de mesure et un avis codé) ; ajout seul ; l'historique des avis est conservé, le dernier fait foi.
-- Donnée de santé indirecte (elle désigne une mesure d'aménagement). Additive et rejouable ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_inc_retour_eleve (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    code TEXT NOT NULL CHECK (char_length(code) BETWEEN 1 AND 60),
    avis TEXT NOT NULL CHECK (avis IN ('aide', 'gene', 'ne_sait_pas')),
    donne_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    CONSTRAINT ent_inc_retour_eleve_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_inc_retour_eleve_idx ON public.ent_inc_retour_eleve (etablissement_id, eleve_id, code, cree_le DESC);
DROP TRIGGER IF EXISTS ent_inc_retour_eleve_ajout_seul_trg ON public.ent_inc_retour_eleve;
CREATE TRIGGER ent_inc_retour_eleve_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_retour_eleve
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();

SELECT public.ent_rls_poser(ARRAY['ent_inc_retour_eleve']);
