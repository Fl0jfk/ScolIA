-- 2268 — Socle 13, lot D6 « conseil du privé » (`13_DISCIPLINE.md` §27.1, S-1302, DIS-211). Dans un établissement
-- privé, le conseil de discipline prévu par le règlement intérieur rend un **avis** ; la décision appartient au chef
-- d'établissement, qui la prend dans un acte distinct (`prononcee_par_instance = 'chef_apres_avis'`) et motive tout
-- écart avec l'avis. Additive et rejouable (E8) ; à la fin de `migrate.rs` (règle 38) ; aucune colonne JSON ni
-- tableau (D-036) ; clés étrangères composites (E2) ; textes bornés ; listes élargies `NOT VALID` ; fonctions avec
-- `search_path` fixé.

-- ── Avis rendu sur une procédure inscrite (issue « avis ») ───────────────────────────────────────────────────
ALTER TABLE public.ent_dis_seance_procedure ADD COLUMN IF NOT EXISTS avis_vote_id UUID;
ALTER TABLE public.ent_dis_seance_procedure ADD COLUMN IF NOT EXISTS avis_motif TEXT;
ALTER TABLE public.ent_dis_seance_procedure DROP CONSTRAINT IF EXISTS ent_dis_seance_procedure_issue_check;
ALTER TABLE public.ent_dis_seance_procedure ADD CONSTRAINT ent_dis_seance_procedure_issue_check
    CHECK (issue IN ('sanction', 'sans_sanction', 'reportee', 'retiree', 'avis')) NOT VALID;
ALTER TABLE public.ent_dis_seance_procedure DROP CONSTRAINT IF EXISTS ent_dis_seance_procedure_avis_motif_chk;
ALTER TABLE public.ent_dis_seance_procedure ADD CONSTRAINT ent_dis_seance_procedure_avis_motif_chk
    CHECK (avis_motif IS NULL OR char_length(btrim(avis_motif)) BETWEEN 1 AND 1000) NOT VALID;
-- Un avis porte soit une proposition adoptée (le vote), soit un avis sans sanction motivé ; jamais les deux, et
-- rien hors d'une issue « avis ».
ALTER TABLE public.ent_dis_seance_procedure DROP CONSTRAINT IF EXISTS ent_dis_seance_procedure_avis_chk;
ALTER TABLE public.ent_dis_seance_procedure ADD CONSTRAINT ent_dis_seance_procedure_avis_chk CHECK (
    CASE WHEN issue = 'avis' THEN (avis_vote_id IS NULL) <> (avis_motif IS NULL)
         ELSE avis_vote_id IS NULL AND avis_motif IS NULL END) NOT VALID;
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ent_dis_seance_procedure_avis_vote_fk') THEN
        ALTER TABLE public.ent_dis_seance_procedure ADD CONSTRAINT ent_dis_seance_procedure_avis_vote_fk
            FOREIGN KEY (etablissement_id, avis_vote_id) REFERENCES public.ent_dis_conseil_vote (etablissement_id, id);
    END IF;
END;
$$;

-- ── Décision du chef après avis ─────────────────────────────────────────────────────────────────────────────
ALTER TABLE public.ent_dis_sanction ADD COLUMN IF NOT EXISTS avis_seance_id UUID;
ALTER TABLE public.ent_dis_sanction ADD COLUMN IF NOT EXISTS ecart_avis BOOLEAN;
ALTER TABLE public.ent_dis_sanction DROP CONSTRAINT IF EXISTS ent_dis_sanction_prononcee_par_instance_check;
ALTER TABLE public.ent_dis_sanction ADD CONSTRAINT ent_dis_sanction_prononcee_par_instance_check
    CHECK (prononcee_par_instance IN ('chef', 'conseil', 'conseil_departemental', 'recteur', 'hors_scolia',
        'chef_apres_avis')) NOT VALID;
-- Une décision après avis désigne la séance de l'avis et dit si elle s'en écarte ; aucune autre n'en porte.
ALTER TABLE public.ent_dis_sanction DROP CONSTRAINT IF EXISTS ent_dis_sanction_apres_avis_chk;
ALTER TABLE public.ent_dis_sanction ADD CONSTRAINT ent_dis_sanction_apres_avis_chk CHECK (
    (prononcee_par_instance = 'chef_apres_avis') = (avis_seance_id IS NOT NULL)
    AND (avis_seance_id IS NULL) = (ecart_avis IS NULL)) NOT VALID;
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ent_dis_sanction_avis_seance_fk') THEN
        ALTER TABLE public.ent_dis_sanction ADD CONSTRAINT ent_dis_sanction_avis_seance_fk
            FOREIGN KEY (etablissement_id, avis_seance_id) REFERENCES public.ent_dis_seance (etablissement_id, id);
    END IF;
END;
$$;
-- Le lien à l'avis se pose à la décision et ne change plus (la garde de 2265/2266 reste en place pour le reste).
CREATE OR REPLACE FUNCTION public.ent_dis_sanction_avis_fige() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF (NEW.avis_seance_id, NEW.ecart_avis) IS DISTINCT FROM (OLD.avis_seance_id, OLD.ecart_avis) THEN
        RAISE EXCEPTION 'ent_dis_sanction : le lien à l''avis du conseil est figé' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_sanction_avis_fige_trg ON public.ent_dis_sanction;
CREATE TRIGGER ent_dis_sanction_avis_fige_trg BEFORE UPDATE ON public.ent_dis_sanction
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_sanction_avis_fige();
