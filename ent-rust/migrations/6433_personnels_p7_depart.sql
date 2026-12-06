-- 6433 — Socle 6, lot P7 « départ guidé » (`06_PERSONNELS.md` §8.10, §10.3 ; PRS-30, PRS-31, PRS-35).
--
-- `ent_agent_depart` : le départ d'un agent, planifié à une date avec un motif **codé** (jamais de texte). Il se
-- planifie, puis s'exécute (une fois : fin de l'engagement, des interventions, des missions, des responsabilités, des
-- équipes et des délégations ; fin de l'accès) ou s'annule. Le contenu est figé ; seules les étapes s'écrivent, une fois.
-- Un seul départ planifié par agent. Additive et rejouable ; fonction à `search_path` fixé ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_agent_depart (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    agent_id UUID NOT NULL,
    engagement_id UUID NOT NULL,
    date_depart DATE NOT NULL,
    motif_fin TEXT NOT NULL CHECK (motif_fin IN (
        'fin_contrat', 'mutation', 'retraite', 'demission', 'deces', 'fin_mission', 'autre', 'fin_periode_essai',
        'rupture_conventionnelle', 'licenciement', 'abandon_de_poste', 'detachement', 'radiation')),
    statut TEXT NOT NULL DEFAULT 'planifie' CHECK (statut IN ('planifie', 'execute', 'annule')),
    planifie_par UUID NOT NULL,
    planifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    execute_par UUID,
    execute_le TIMESTAMPTZ,
    annule_par UUID,
    annule_le TIMESTAMPTZ,
    CONSTRAINT ent_agent_depart_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_agent_depart_agent_fk FOREIGN KEY (etablissement_id, agent_id)
        REFERENCES public.ent_agent (etablissement_id, id),
    CONSTRAINT ent_agent_depart_engagement_fk FOREIGN KEY (etablissement_id, engagement_id)
        REFERENCES public.ent_agent_engagement (etablissement_id, id),
    CONSTRAINT ent_agent_depart_etapes_chk CHECK (
        (statut = 'planifie' AND execute_le IS NULL AND annule_le IS NULL)
        OR (statut = 'execute' AND execute_le IS NOT NULL AND execute_par IS NOT NULL AND annule_le IS NULL)
        OR (statut = 'annule' AND annule_le IS NOT NULL AND annule_par IS NOT NULL AND execute_le IS NULL))
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_agent_depart_planifie_uq
    ON public.ent_agent_depart (etablissement_id, agent_id) WHERE statut = 'planifie';

CREATE OR REPLACE FUNCTION public.ent_agent_depart_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        IF NEW.statut <> 'planifie' THEN
            RAISE EXCEPTION 'ent_agent_depart : un départ naît planifié' USING ERRCODE = '23514';
        END IF;
        RETURN NEW;
    END IF;
    IF TG_OP = 'DELETE'
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.agent_id IS DISTINCT FROM OLD.agent_id OR NEW.engagement_id IS DISTINCT FROM OLD.engagement_id
       OR NEW.date_depart IS DISTINCT FROM OLD.date_depart OR NEW.motif_fin IS DISTINCT FROM OLD.motif_fin
       OR NEW.planifie_par IS DISTINCT FROM OLD.planifie_par OR NEW.planifie_le IS DISTINCT FROM OLD.planifie_le THEN
        RAISE EXCEPTION 'ent_agent_depart : le contenu d''un départ ne change pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.statut <> 'planifie' OR NEW.statut NOT IN ('execute', 'annule') THEN
        RAISE EXCEPTION 'ent_agent_depart : étape impossible (% vers %)', OLD.statut, NEW.statut USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_agent_depart_garde_trg ON public.ent_agent_depart;
CREATE TRIGGER ent_agent_depart_garde_trg BEFORE INSERT OR UPDATE OR DELETE ON public.ent_agent_depart
    FOR EACH ROW EXECUTE FUNCTION public.ent_agent_depart_garde();

SELECT public.ent_rls_poser(ARRAY['ent_agent_depart']);
