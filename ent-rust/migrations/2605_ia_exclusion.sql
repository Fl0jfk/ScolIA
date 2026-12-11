-- 2605 — Socle 30, lot CH4 (suite) : marque « hors IA » d'un élève (`30_ASSISTANT_IA.md` §26.1, R-CH31, AST-242, Q-IA6).
-- Tant que la marque est active, aucune donnée de l'élève n'entre dans un contexte envoyé à un modèle, pour tous les
-- profils (personnels compris). La marque se lève sans s'effacer : l'historique des poses et des levées reste lisible.
-- Pas de colonne libre (aucun motif saisi), aucune colonne JSON, aucun tableau, aucun BYTEA (D-036).
-- Additive, rejouable, RLS. Règle 38 : en fin de tableau MIGRATIONS ; aucune fonction créée.

CREATE TABLE IF NOT EXISTS public.ent_ia_exclusion (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    demandee_par TEXT NOT NULL,
    posee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    posee_par_user_id UUID NOT NULL,
    levee_le TIMESTAMPTZ,
    levee_par_user_id UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_ia_exclusion_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_ia_exclusion_demandee_chk CHECK (demandee_par IN ('responsable', 'eleve_majeur', 'etablissement')),
    CONSTRAINT ent_ia_exclusion_levee_chk CHECK ((levee_le IS NULL) = (levee_par_user_id IS NULL)),
    CONSTRAINT ent_ia_exclusion_ordre_chk CHECK (levee_le IS NULL OR levee_le >= posee_le),
    CONSTRAINT ent_ia_exclusion_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT
);
-- Une seule marque active par élève ; les marques levées s'accumulent comme historique.
CREATE UNIQUE INDEX IF NOT EXISTS ent_ia_exclusion_active_uq
    ON public.ent_ia_exclusion (etablissement_id, eleve_id) WHERE levee_le IS NULL;
CREATE INDEX IF NOT EXISTS ent_ia_exclusion_eleve_idx
    ON public.ent_ia_exclusion (etablissement_id, eleve_id, posee_le);

SELECT ent_rls_poser(ARRAY['ent_ia_exclusion']);
