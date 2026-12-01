-- 6418 — Socle 35 inclusion, lot IN2a « dossiers en préparation, besoins signalés, avis du médecin »
-- (`35_INCLUSION.md` §9.1, §9.2, §13.2 ; INC-110, INC-113, INC-115, INC-116, INC-118, INC-119 ; R-INC1, R-INC3, R-INC4).
--
-- 1. `ent_inc_besoin_signale` : besoin signalé sans diagnostic ; le texte court est scellé au repos (champs chiffrés).
-- 2. `ent_inc_dossier` : cycle à étapes d'un dossier (préparation, avis, rédaction ; signature, vigueur et révision
--    viennent en IN2b) ; clôture motivée ; jamais supprimé.
-- 3. `ent_inc_dossier_etape` : étapes datées, ajout seul.
-- 4. `ent_inc_avis` : demande d'avis du médecin (PAP) et réponse favorable / défavorable, **sans motif** (R-S : aucun
--    motif dans le 35).
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_inc_dossier (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    piste TEXT NOT NULL CHECK (piste IN ('ppre', 'pap', 'mdph')),
    etape TEXT NOT NULL DEFAULT 'preparation'
        CHECK (etape IN ('preparation', 'avis', 'redaction', 'signature', 'en_vigueur', 'revision', 'clos')),
    echeance DATE,
    ouvert_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    ouvert_par UUID NOT NULL,
    clos_le TIMESTAMPTZ,
    clos_par UUID,
    motif_fin TEXT CHECK (motif_fin IS NULL OR motif_fin IN ('besoin_couvert', 'depart', 'passage_pps', 'refus', 'sans_suite')),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    CONSTRAINT ent_inc_dossier_clos_chk CHECK ((etape = 'clos') = (clos_le IS NOT NULL)
        AND (clos_le IS NULL) = (motif_fin IS NULL) AND (clos_le IS NULL) = (clos_par IS NULL)),
    CONSTRAINT ent_inc_dossier_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_inc_dossier_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_inc_dossier_eleve_idx ON public.ent_inc_dossier (etablissement_id, eleve_id);
-- Un seul dossier ouvert par élève et par piste, défendu en base.
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_dossier_ouvert_uq ON public.ent_inc_dossier (etablissement_id, eleve_id, piste) WHERE etape <> 'clos';

CREATE OR REPLACE FUNCTION public.ent_inc_dossier_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_inc_dossier : suppression interdite (clôture motivée seulement)' USING ERRCODE = '23514';
    END IF;
    IF OLD.etape = 'clos'
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id OR NEW.piste IS DISTINCT FROM OLD.piste
       OR NEW.ouvert_le IS DISTINCT FROM OLD.ouvert_le OR NEW.ouvert_par IS DISTINCT FROM OLD.ouvert_par THEN
        RAISE EXCEPTION 'ent_inc_dossier : dossier clos ou champ figé' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_dossier_garde_trg ON public.ent_inc_dossier;
CREATE TRIGGER ent_inc_dossier_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_dossier
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_dossier_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_dossier_etape (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    dossier_id UUID NOT NULL,
    etape TEXT NOT NULL CHECK (etape IN ('preparation', 'avis', 'redaction', 'signature', 'en_vigueur', 'revision', 'clos')),
    le TIMESTAMPTZ NOT NULL DEFAULT now(),
    par UUID NOT NULL,
    CONSTRAINT ent_inc_dossier_etape_dossier_fk FOREIGN KEY (etablissement_id, dossier_id)
        REFERENCES public.ent_inc_dossier (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_inc_dossier_etape_idx ON public.ent_inc_dossier_etape (etablissement_id, dossier_id, le);
DROP TRIGGER IF EXISTS ent_inc_dossier_etape_ajout_seul_trg ON public.ent_inc_dossier_etape;
CREATE TRIGGER ent_inc_dossier_etape_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_dossier_etape
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();

CREATE TABLE IF NOT EXISTS public.ent_inc_besoin_signale (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    signale_par UUID NOT NULL,
    signale_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Texte court scellé au repos (`enc:v1:…`) ; jamais lu hors des gestionnaires.
    texte TEXT NOT NULL CHECK (char_length(texte) BETWEEN 1 AND 2000),
    traite_le TIMESTAMPTZ,
    traite_par UUID,
    dossier_id UUID,
    CONSTRAINT ent_inc_besoin_traite_chk CHECK ((traite_le IS NULL) = (traite_par IS NULL)),
    CONSTRAINT ent_inc_besoin_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_inc_besoin_dossier_fk FOREIGN KEY (etablissement_id, dossier_id)
        REFERENCES public.ent_inc_dossier (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_inc_besoin_file_idx ON public.ent_inc_besoin_signale (etablissement_id, signale_le) WHERE traite_le IS NULL;

CREATE OR REPLACE FUNCTION public.ent_inc_besoin_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_inc_besoin_signale : suppression interdite' USING ERRCODE = '23514';
    END IF;
    IF OLD.traite_le IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id OR NEW.signale_par IS DISTINCT FROM OLD.signale_par
       OR NEW.signale_le IS DISTINCT FROM OLD.signale_le OR NEW.texte IS DISTINCT FROM OLD.texte THEN
        RAISE EXCEPTION 'ent_inc_besoin_signale : seul le traitement s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_besoin_garde_trg ON public.ent_inc_besoin_signale;
CREATE TRIGGER ent_inc_besoin_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_besoin_signale
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_besoin_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_avis (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    dossier_id UUID NOT NULL,
    demande_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    demande_par UUID NOT NULL,
    sens TEXT CHECK (sens IS NULL OR sens IN ('favorable', 'defavorable')),
    rendu_le TIMESTAMPTZ,
    rendu_par UUID,
    CONSTRAINT ent_inc_avis_rendu_chk CHECK ((sens IS NULL) = (rendu_le IS NULL) AND (sens IS NULL) = (rendu_par IS NULL)),
    CONSTRAINT ent_inc_avis_dossier_fk FOREIGN KEY (etablissement_id, dossier_id)
        REFERENCES public.ent_inc_dossier (etablissement_id, id) ON DELETE RESTRICT
);
-- Une seule demande en attente de réponse par dossier.
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_avis_attente_uq ON public.ent_inc_avis (etablissement_id, dossier_id) WHERE rendu_le IS NULL;

CREATE OR REPLACE FUNCTION public.ent_inc_avis_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_inc_avis : suppression interdite' USING ERRCODE = '23514';
    END IF;
    IF OLD.rendu_le IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.dossier_id IS DISTINCT FROM OLD.dossier_id OR NEW.demande_le IS DISTINCT FROM OLD.demande_le
       OR NEW.demande_par IS DISTINCT FROM OLD.demande_par THEN
        RAISE EXCEPTION 'ent_inc_avis : seule la réponse s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_avis_garde_trg ON public.ent_inc_avis;
CREATE TRIGGER ent_inc_avis_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_avis
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_avis_garde();

SELECT public.ent_rls_poser(ARRAY['ent_inc_dossier', 'ent_inc_dossier_etape', 'ent_inc_besoin_signale', 'ent_inc_avis']);
