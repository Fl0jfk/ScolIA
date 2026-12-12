-- 6422 — Socle 35 inclusion, lot IN4a « accompagnement humain : affectation, plages, notes »
-- (`35_INCLUSION.md` §9.6 ; INC-180, 181, 183, 186, 189, 190 ; R-INC10, R-INC26).
--
-- 1. `ent_inc_accompagnement` : un agent (socle 6, avec compte) accompagne un élève (individuelle, mutualisée, collective),
--    minutes hebdomadaires notifiées, début, fin motivée par un code ; jamais supprimé ; seule la fin s'écrit.
-- 2. `ent_inc_plage` : créneaux hebdomadaires de l'accompagnement (cours ou pause méridienne, loi 2024-475) ; remplacer
--    les plages retire les anciennes (`retire_le`), la ligne reste.
-- 3. `ent_inc_note_accompagnement` : observation de l'accompagnant (« ce qui aide »), texte scellé, ajout seul.
-- 4. Le journal des accès (`ent_inc_acces`) accepte l'objet `accompagnement`.
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_inc_accompagnement (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    agent_id UUID NOT NULL,
    type TEXT NOT NULL CHECK (type IN ('individuelle', 'mutualisee', 'collective')),
    minutes_notifiees INTEGER NOT NULL CHECK (minutes_notifiees BETWEEN 0 AND 3600),
    du DATE NOT NULL,
    au DATE,
    motif_fin TEXT CHECK (motif_fin IS NULL OR motif_fin IN ('fin_notification', 'depart_eleve', 'changement_accompagnant', 'fin_mission', 'autre')),
    temporaire BOOLEAN NOT NULL DEFAULT false,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_accompagnement_fin_chk CHECK ((au IS NULL) = (motif_fin IS NULL) AND (au IS NULL OR au >= du)),
    CONSTRAINT ent_inc_accompagnement_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_inc_accompagnement_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_inc_accompagnement_agent_fk FOREIGN KEY (etablissement_id, agent_id)
        REFERENCES public.ent_agent (etablissement_id, id) ON DELETE RESTRICT
);
-- Un même agent n'accompagne un même élève qu'une fois à la fois.
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_accompagnement_actif_uq
    ON public.ent_inc_accompagnement (etablissement_id, eleve_id, agent_id) WHERE au IS NULL;
CREATE INDEX IF NOT EXISTS ent_inc_accompagnement_agent_idx
    ON public.ent_inc_accompagnement (etablissement_id, agent_id) WHERE au IS NULL;

CREATE OR REPLACE FUNCTION public.ent_inc_accompagnement_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.au IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id OR NEW.agent_id IS DISTINCT FROM OLD.agent_id
       OR NEW.type IS DISTINCT FROM OLD.type OR NEW.minutes_notifiees IS DISTINCT FROM OLD.minutes_notifiees
       OR NEW.du IS DISTINCT FROM OLD.du OR NEW.temporaire IS DISTINCT FROM OLD.temporaire
       OR NEW.cree_par IS DISTINCT FROM OLD.cree_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_inc_accompagnement : seule la fin s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_accompagnement_garde_trg ON public.ent_inc_accompagnement;
CREATE TRIGGER ent_inc_accompagnement_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_accompagnement
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_accompagnement_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_plage (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    accompagnement_id UUID NOT NULL,
    nature TEXT NOT NULL CHECK (nature IN ('cours', 'pause_meridienne')),
    jour_semaine SMALLINT NOT NULL CHECK (jour_semaine BETWEEN 1 AND 7),
    debut TIME NOT NULL,
    fin TIME NOT NULL,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    retire_le TIMESTAMPTZ,
    CONSTRAINT ent_inc_plage_ordre_chk CHECK (fin > debut),
    CONSTRAINT ent_inc_plage_accompagnement_fk FOREIGN KEY (etablissement_id, accompagnement_id)
        REFERENCES public.ent_inc_accompagnement (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_inc_plage_acc_idx ON public.ent_inc_plage (etablissement_id, accompagnement_id) WHERE retire_le IS NULL;

CREATE OR REPLACE FUNCTION public.ent_inc_plage_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.retire_le IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.accompagnement_id IS DISTINCT FROM OLD.accompagnement_id OR NEW.nature IS DISTINCT FROM OLD.nature
       OR NEW.jour_semaine IS DISTINCT FROM OLD.jour_semaine OR NEW.debut IS DISTINCT FROM OLD.debut
       OR NEW.fin IS DISTINCT FROM OLD.fin OR NEW.cree_par IS DISTINCT FROM OLD.cree_par
       OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_inc_plage : seul le retrait s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_plage_garde_trg ON public.ent_inc_plage;
CREATE TRIGGER ent_inc_plage_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_plage
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_plage_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_note_accompagnement (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    accompagnement_id UUID NOT NULL,
    auteur UUID NOT NULL,
    -- Texte court scellé au repos (`enc:v1:…`).
    texte TEXT NOT NULL CHECK (char_length(texte) BETWEEN 1 AND 8000),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_note_accompagnement_fk FOREIGN KEY (etablissement_id, accompagnement_id)
        REFERENCES public.ent_inc_accompagnement (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_inc_note_accompagnement_idx ON public.ent_inc_note_accompagnement (etablissement_id, accompagnement_id, cree_le DESC);
DROP TRIGGER IF EXISTS ent_inc_note_accompagnement_ajout_seul_trg ON public.ent_inc_note_accompagnement;
CREATE TRIGGER ent_inc_note_accompagnement_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_note_accompagnement
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();

-- Le journal accepte l'objet `accompagnement`.
ALTER TABLE public.ent_inc_acces DROP CONSTRAINT IF EXISTS ent_inc_acces_objet_check;
ALTER TABLE public.ent_inc_acces ADD CONSTRAINT ent_inc_acces_objet_check
    CHECK (objet IN ('parametre', 'referent', 'invite', 'journal', 'dossier', 'mesure', 'accompagnement'));

SELECT public.ent_rls_poser(ARRAY['ent_inc_accompagnement', 'ent_inc_plage', 'ent_inc_note_accompagnement']);
