-- 6420 — Socle 35 inclusion, lot IN3a « diffusion des mesures de la version en vigueur » (R-INC5, DINC-12).
-- Les mesures d'une version en vigueur sont poussées dans `ent_amenagement`, que lisent déjà l'appel, le cahier de
-- textes, les évaluations et la liste des élèves aménagés. `inc_version_id` marque les lignes issues d'une version :
-- seules celles-là sont retirées par la fin de vigueur ou la clôture (jamais un aménagement saisi à la main).
-- Additive et rejouable.

ALTER TABLE public.ent_amenagement ADD COLUMN IF NOT EXISTS inc_version_id UUID;
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ent_amenagement_inc_version_fk') THEN
        ALTER TABLE public.ent_amenagement ADD CONSTRAINT ent_amenagement_inc_version_fk
            FOREIGN KEY (etablissement_id, inc_version_id) REFERENCES public.ent_inc_version (etablissement_id, id) ON DELETE RESTRICT;
    END IF;
END $$;
CREATE INDEX IF NOT EXISTS ent_amenagement_inc_version_idx ON public.ent_amenagement (etablissement_id, inc_version_id)
    WHERE inc_version_id IS NOT NULL;
