-- 6423 — Socle 35 inclusion, lot IN5a « réunions : équipe éducative, ESS, suivi »
-- (`35_INCLUSION.md` §9.7, §13.8 ; INC-200, 201, 204 à 209).
--
-- 1. `ent_inc_reunion` : réunion autour d'un élève (planifiée, tenue, annulée) ; jamais supprimée ; une fois tenue, seule la
--    diffusion du relevé s'écrit (une fois).
-- 2. `ent_inc_reunion_participant` : convoqués (famille, élève, agent, intervenant extérieur sans compte) ; seuls la présence
--    (une fois) et le retrait s'écrivent.
-- 3. `ent_inc_reunion_decision` : relevé de décisions **codé** (mesure ajoutée ou retirée, demande MDPH, orientation) ; ajout seul.
-- 4. `ent_inc_reunion_compte_rendu` : compte rendu scellé, compléments ajoutés, ajout seul.
-- 5. Le journal des accès accepte l'objet `reunion`.
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_inc_reunion (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    dossier_id UUID,
    nature TEXT NOT NULL CHECK (nature IN ('equipe_educative', 'ess', 'suivi', 'bilan')),
    jour DATE NOT NULL,
    heure TIME,
    lieu TEXT CHECK (lieu IS NULL OR char_length(lieu) BETWEEN 1 AND 120),
    statut TEXT NOT NULL DEFAULT 'planifiee' CHECK (statut IN ('planifiee', 'tenue', 'annulee')),
    annulee_motif TEXT CHECK (annulee_motif IS NULL OR annulee_motif IN ('indisponibilite', 'famille_absente', 'sans_objet', 'autre')),
    reports SMALLINT NOT NULL DEFAULT 0 CHECK (reports BETWEEN 0 AND 5),
    tenue_le TIMESTAMPTZ,
    diffuse_le TIMESTAMPTZ,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_reunion_etat_chk CHECK (
        (statut = 'annulee') = (annulee_motif IS NOT NULL)
        AND (statut = 'tenue') = (tenue_le IS NOT NULL)
        AND (diffuse_le IS NULL OR statut = 'tenue')),
    CONSTRAINT ent_inc_reunion_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_inc_reunion_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_inc_reunion_dossier_fk FOREIGN KEY (etablissement_id, dossier_id)
        REFERENCES public.ent_inc_dossier (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_inc_reunion_eleve_idx ON public.ent_inc_reunion (etablissement_id, eleve_id, jour DESC);

CREATE OR REPLACE FUNCTION public.ent_inc_reunion_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE'
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id OR NEW.dossier_id IS DISTINCT FROM OLD.dossier_id
       OR NEW.nature IS DISTINCT FROM OLD.nature OR NEW.cree_par IS DISTINCT FROM OLD.cree_par
       OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_inc_reunion : suppression et changement d''identité interdits' USING ERRCODE = '23514';
    END IF;
    IF OLD.statut = 'annulee' THEN
        RAISE EXCEPTION 'ent_inc_reunion : une réunion annulée ne change plus' USING ERRCODE = '23514';
    END IF;
    IF OLD.statut = 'tenue' AND (NEW.statut IS DISTINCT FROM OLD.statut OR NEW.jour IS DISTINCT FROM OLD.jour
       OR NEW.heure IS DISTINCT FROM OLD.heure OR NEW.lieu IS DISTINCT FROM OLD.lieu OR NEW.reports IS DISTINCT FROM OLD.reports
       OR NEW.tenue_le IS DISTINCT FROM OLD.tenue_le OR OLD.diffuse_le IS NOT NULL) THEN
        RAISE EXCEPTION 'ent_inc_reunion : une réunion tenue ne change plus (sauf la diffusion du relevé, une fois)' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_reunion_garde_trg ON public.ent_inc_reunion;
CREATE TRIGGER ent_inc_reunion_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_reunion
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_reunion_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_reunion_participant (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    reunion_id UUID NOT NULL,
    qualite TEXT NOT NULL CHECK (qualite IN ('famille', 'eleve', 'enseignant_referent', 'professeur', 'aesh', 'cpe', 'infirmiere', 'psychologue', 'direction', 'autre')),
    agent_id UUID,
    user_id UUID,
    nom_externe TEXT CHECK (nom_externe IS NULL OR char_length(nom_externe) BETWEEN 1 AND 80),
    convoque_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    present BOOLEAN,
    retire_le TIMESTAMPTZ,
    cree_par UUID NOT NULL,
    CONSTRAINT ent_inc_reunion_participant_qui_chk CHECK (
        (agent_id IS NOT NULL)::int + (user_id IS NOT NULL)::int + (nom_externe IS NOT NULL)::int = 1),
    CONSTRAINT ent_inc_reunion_participant_fk FOREIGN KEY (etablissement_id, reunion_id)
        REFERENCES public.ent_inc_reunion (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_inc_reunion_participant_agent_fk FOREIGN KEY (etablissement_id, agent_id)
        REFERENCES public.ent_agent (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_inc_reunion_participant_uq UNIQUE (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_reunion_participant_agent_uq
    ON public.ent_inc_reunion_participant (etablissement_id, reunion_id, agent_id) WHERE retire_le IS NULL AND agent_id IS NOT NULL;
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_reunion_participant_user_uq
    ON public.ent_inc_reunion_participant (etablissement_id, reunion_id, user_id) WHERE retire_le IS NULL AND user_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS ent_inc_reunion_participant_user_idx
    ON public.ent_inc_reunion_participant (etablissement_id, user_id) WHERE retire_le IS NULL AND user_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS ent_inc_reunion_participant_agent_idx
    ON public.ent_inc_reunion_participant (etablissement_id, agent_id) WHERE retire_le IS NULL AND agent_id IS NOT NULL;

CREATE OR REPLACE FUNCTION public.ent_inc_reunion_participant_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE'
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.reunion_id IS DISTINCT FROM OLD.reunion_id OR NEW.qualite IS DISTINCT FROM OLD.qualite
       OR NEW.agent_id IS DISTINCT FROM OLD.agent_id OR NEW.user_id IS DISTINCT FROM OLD.user_id
       OR NEW.nom_externe IS DISTINCT FROM OLD.nom_externe OR NEW.convoque_le IS DISTINCT FROM OLD.convoque_le
       OR NEW.cree_par IS DISTINCT FROM OLD.cree_par
       OR (OLD.retire_le IS NOT NULL AND NEW.retire_le IS DISTINCT FROM OLD.retire_le)
       OR (OLD.present IS NOT NULL AND NEW.present IS DISTINCT FROM OLD.present) THEN
        RAISE EXCEPTION 'ent_inc_reunion_participant : seuls la présence et le retrait s''écrivent, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_reunion_participant_garde_trg ON public.ent_inc_reunion_participant;
CREATE TRIGGER ent_inc_reunion_participant_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_reunion_participant
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_reunion_participant_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_reunion_decision (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    reunion_id UUID NOT NULL,
    decision TEXT NOT NULL CHECK (decision IN ('mesure_ajoutee', 'mesure_retiree', 'demande_mdph', 'orientation', 'autre')),
    mesure_code TEXT CHECK (mesure_code IS NULL OR char_length(mesure_code) BETWEEN 1 AND 60),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_reunion_decision_mesure_chk CHECK ((decision IN ('mesure_ajoutee', 'mesure_retiree')) = (mesure_code IS NOT NULL)),
    CONSTRAINT ent_inc_reunion_decision_fk FOREIGN KEY (etablissement_id, reunion_id)
        REFERENCES public.ent_inc_reunion (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_inc_reunion_decision_idx ON public.ent_inc_reunion_decision (etablissement_id, reunion_id);
DROP TRIGGER IF EXISTS ent_inc_reunion_decision_ajout_seul_trg ON public.ent_inc_reunion_decision;
CREATE TRIGGER ent_inc_reunion_decision_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_reunion_decision
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();

CREATE TABLE IF NOT EXISTS public.ent_inc_reunion_compte_rendu (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    reunion_id UUID NOT NULL,
    par UUID NOT NULL,
    -- Texte scellé au repos (`enc:v1:…`).
    texte TEXT NOT NULL CHECK (char_length(texte) BETWEEN 1 AND 24000),
    le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_reunion_compte_rendu_fk FOREIGN KEY (etablissement_id, reunion_id)
        REFERENCES public.ent_inc_reunion (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_inc_reunion_compte_rendu_idx ON public.ent_inc_reunion_compte_rendu (etablissement_id, reunion_id, le);
DROP TRIGGER IF EXISTS ent_inc_reunion_compte_rendu_ajout_seul_trg ON public.ent_inc_reunion_compte_rendu;
CREATE TRIGGER ent_inc_reunion_compte_rendu_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_reunion_compte_rendu
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();

-- Défense en profondeur : les convoqués ne changent que tant que la réunion est planifiée, le relevé ne s'écrit qu'à la
-- tenue, le compte rendu qu'une fois la réunion tenue.
CREATE OR REPLACE FUNCTION public.ent_inc_reunion_enfant_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    attendu TEXT := TG_ARGV[0];
    courant TEXT;
BEGIN
    SELECT statut INTO courant FROM public.ent_inc_reunion WHERE etablissement_id = NEW.etablissement_id AND id = NEW.reunion_id;
    IF courant IS DISTINCT FROM attendu THEN
        RAISE EXCEPTION '% : la réunion doit être % (état : %)', TG_TABLE_NAME, attendu, coalesce(courant, 'inconnu') USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_reunion_participant_etat_trg ON public.ent_inc_reunion_participant;
CREATE TRIGGER ent_inc_reunion_participant_etat_trg BEFORE INSERT OR UPDATE ON public.ent_inc_reunion_participant
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_reunion_enfant_garde('planifiee');
DROP TRIGGER IF EXISTS ent_inc_reunion_decision_etat_trg ON public.ent_inc_reunion_decision;
CREATE TRIGGER ent_inc_reunion_decision_etat_trg BEFORE INSERT ON public.ent_inc_reunion_decision
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_reunion_enfant_garde('planifiee');
DROP TRIGGER IF EXISTS ent_inc_reunion_compte_rendu_etat_trg ON public.ent_inc_reunion_compte_rendu;
CREATE TRIGGER ent_inc_reunion_compte_rendu_etat_trg BEFORE INSERT ON public.ent_inc_reunion_compte_rendu
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_reunion_enfant_garde('tenue');

-- Le journal accepte l'objet `reunion`.
ALTER TABLE public.ent_inc_acces DROP CONSTRAINT IF EXISTS ent_inc_acces_objet_check;
ALTER TABLE public.ent_inc_acces ADD CONSTRAINT ent_inc_acces_objet_check
    CHECK (objet IN ('parametre', 'referent', 'invite', 'journal', 'dossier', 'mesure', 'accompagnement', 'reunion'));

SELECT public.ent_rls_poser(ARRAY['ent_inc_reunion', 'ent_inc_reunion_participant', 'ent_inc_reunion_decision', 'ent_inc_reunion_compte_rendu']);
