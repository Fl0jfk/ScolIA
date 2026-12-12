-- 6421 — Socle 35 inclusion, lot IN3b « lecture, application et non-application des mesures »
-- (`35_INCLUSION.md` §9.5 ; INC-164, 165, 167, 168, 169 ; R-INC23).
--
-- 1. `ent_inc_lecture_mesures` : accusé de lecture des mesures en vigueur d'une version par un membre du personnel ; ajout seul.
-- 2. `ent_inc_application` : « appliquée » ou « impossible aujourd'hui » (motif codé) par mesure, élève, professeur et jour ;
--    ajout seul, facultatif ; seul le référent en lit l'agrégat (jamais un classement de professeurs).
-- 3. `ent_inc_signalement` : une mesure non appliquée signalée par la famille ou l'élève ; une seule demande ouverte par
--    mesure ; le référent y répond par un code (seuls le traitement s'écrit, une fois).
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_inc_lecture_mesures (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    version_id UUID NOT NULL,
    user_id UUID NOT NULL,
    lu_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_lecture_mesures_uq UNIQUE (etablissement_id, version_id, user_id),
    CONSTRAINT ent_inc_lecture_mesures_version_fk FOREIGN KEY (etablissement_id, version_id)
        REFERENCES public.ent_inc_version (etablissement_id, id) ON DELETE RESTRICT
);
DROP TRIGGER IF EXISTS ent_inc_lecture_mesures_ajout_seul_trg ON public.ent_inc_lecture_mesures;
CREATE TRIGGER ent_inc_lecture_mesures_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_lecture_mesures
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();

CREATE TABLE IF NOT EXISTS public.ent_inc_application (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    code TEXT NOT NULL CHECK (char_length(code) BETWEEN 1 AND 60),
    user_id UUID NOT NULL,
    jour DATE NOT NULL,
    statut TEXT NOT NULL CHECK (statut IN ('appliquee', 'impossible')),
    motif TEXT CHECK (motif IS NULL OR motif IN ('materiel', 'temps', 'absence_accompagnant', 'autre')),
    note_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_application_motif_chk CHECK ((statut = 'impossible') = (motif IS NOT NULL)),
    CONSTRAINT ent_inc_application_uq UNIQUE (etablissement_id, eleve_id, code, user_id, jour),
    CONSTRAINT ent_inc_application_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_inc_application_jour_idx ON public.ent_inc_application (etablissement_id, jour);
DROP TRIGGER IF EXISTS ent_inc_application_ajout_seul_trg ON public.ent_inc_application;
CREATE TRIGGER ent_inc_application_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_application
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();

CREATE TABLE IF NOT EXISTS public.ent_inc_signalement (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    code TEXT NOT NULL CHECK (char_length(code) BETWEEN 1 AND 60),
    signale_par UUID NOT NULL,
    origine TEXT NOT NULL CHECK (origine IN ('famille', 'eleve')),
    signale_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    traite_le TIMESTAMPTZ,
    traite_par UUID,
    reponse TEXT CHECK (reponse IS NULL OR reponse IN ('corrigee', 'expliquee', 'sans_suite')),
    CONSTRAINT ent_inc_signalement_traite_chk CHECK ((traite_le IS NULL) = (traite_par IS NULL) AND (traite_le IS NULL) = (reponse IS NULL)),
    CONSTRAINT ent_inc_signalement_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT
);
-- Une seule demande ouverte par mesure et par élève.
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_signalement_ouvert_uq ON public.ent_inc_signalement (etablissement_id, eleve_id, code)
    WHERE traite_le IS NULL;

CREATE OR REPLACE FUNCTION public.ent_inc_signalement_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.traite_le IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id OR NEW.code IS DISTINCT FROM OLD.code
       OR NEW.signale_par IS DISTINCT FROM OLD.signale_par OR NEW.origine IS DISTINCT FROM OLD.origine
       OR NEW.signale_le IS DISTINCT FROM OLD.signale_le THEN
        RAISE EXCEPTION 'ent_inc_signalement : seul le traitement s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_signalement_garde_trg ON public.ent_inc_signalement;
CREATE TRIGGER ent_inc_signalement_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_signalement
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_signalement_garde();

SELECT public.ent_rls_poser(ARRAY['ent_inc_lecture_mesures', 'ent_inc_application', 'ent_inc_signalement']);
