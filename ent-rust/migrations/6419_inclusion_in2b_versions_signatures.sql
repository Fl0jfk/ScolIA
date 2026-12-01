-- 6419 — Socle 35 inclusion, lot IN2b « versions figées, signatures, mise en vigueur »
-- (`35_INCLUSION.md` §9.2, §13.3 ; INC-120 à INC-128 ; R-INC4, R-INC9).
--
-- 1. `ent_inc_version` : version d'un dossier, numérotée, avec empreinte ; figée dès sa création (seuls s'écrivent, une
--    fois chacun, la soumission aux signatures, l'abandon, le début et la fin de vigueur).
-- 2. `ent_inc_version_mesure` : mesures de la version (codes du catalogue d'aménagements) ; ajout seul, refusé une fois
--    la version soumise.
-- 3. `ent_inc_signature` : signatures d'une version (chef, titulaire, élève) liées à son empreinte ; ajout seul.
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_inc_version (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    dossier_id UUID NOT NULL,
    numero INTEGER NOT NULL CHECK (numero >= 1),
    empreinte TEXT NOT NULL CHECK (empreinte ~ '^[0-9a-f]{64}$'),
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    soumise_le TIMESTAMPTZ,
    soumise_par UUID,
    abandonnee_le TIMESTAMPTZ,
    en_vigueur_du DATE,
    en_vigueur_au DATE,
    CONSTRAINT ent_inc_version_uniq UNIQUE (etablissement_id, dossier_id, numero),
    CONSTRAINT ent_inc_version_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_inc_version_soumise_chk CHECK ((soumise_le IS NULL) = (soumise_par IS NULL)),
    CONSTRAINT ent_inc_version_vigueur_chk CHECK (en_vigueur_du IS NULL OR soumise_le IS NOT NULL),
    CONSTRAINT ent_inc_version_dates_chk CHECK (en_vigueur_au IS NULL OR (en_vigueur_du IS NOT NULL AND en_vigueur_au >= en_vigueur_du)),
    CONSTRAINT ent_inc_version_abandon_chk CHECK (abandonnee_le IS NULL OR en_vigueur_du IS NULL),
    CONSTRAINT ent_inc_version_dossier_fk FOREIGN KEY (etablissement_id, dossier_id)
        REFERENCES public.ent_inc_dossier (etablissement_id, id) ON DELETE RESTRICT
);
-- Une seule version « en cours » (ni abandonnée, ni échue) à signer ou en vigueur par dossier.
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_version_en_cours_uq ON public.ent_inc_version (etablissement_id, dossier_id)
    WHERE abandonnee_le IS NULL AND en_vigueur_au IS NULL AND en_vigueur_du IS NULL;
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_version_en_vigueur_uq ON public.ent_inc_version (etablissement_id, dossier_id)
    WHERE en_vigueur_du IS NOT NULL AND en_vigueur_au IS NULL;

CREATE OR REPLACE FUNCTION public.ent_inc_version_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_inc_version : suppression interdite' USING ERRCODE = '23514';
    END IF;
    IF NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.dossier_id IS DISTINCT FROM OLD.dossier_id OR NEW.numero IS DISTINCT FROM OLD.numero
       OR NEW.empreinte IS DISTINCT FROM OLD.empreinte OR NEW.cree_par IS DISTINCT FROM OLD.cree_par
       OR NEW.cree_le IS DISTINCT FROM OLD.cree_le
       OR (OLD.soumise_le IS NOT NULL AND (NEW.soumise_le IS DISTINCT FROM OLD.soumise_le OR NEW.soumise_par IS DISTINCT FROM OLD.soumise_par))
       OR (OLD.abandonnee_le IS NOT NULL AND NEW.abandonnee_le IS DISTINCT FROM OLD.abandonnee_le)
       OR (OLD.en_vigueur_du IS NOT NULL AND NEW.en_vigueur_du IS DISTINCT FROM OLD.en_vigueur_du)
       OR (OLD.en_vigueur_au IS NOT NULL AND NEW.en_vigueur_au IS DISTINCT FROM OLD.en_vigueur_au) THEN
        RAISE EXCEPTION 'ent_inc_version : version figée (seuls la soumission, l''abandon et la vigueur s''écrivent, une fois)' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_version_garde_trg ON public.ent_inc_version;
CREATE TRIGGER ent_inc_version_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_version
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_version_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_version_mesure (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    version_id UUID NOT NULL,
    code TEXT NOT NULL CHECK (char_length(code) BETWEEN 1 AND 60),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_version_mesure_uniq UNIQUE (etablissement_id, version_id, code),
    CONSTRAINT ent_inc_version_mesure_version_fk FOREIGN KEY (etablissement_id, version_id)
        REFERENCES public.ent_inc_version (etablissement_id, id) ON DELETE RESTRICT
);

CREATE OR REPLACE FUNCTION public.ent_inc_version_mesure_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP <> 'INSERT' THEN
        RAISE EXCEPTION 'ent_inc_version_mesure : ajout seul' USING ERRCODE = '23514';
    END IF;
    IF EXISTS (SELECT 1 FROM public.ent_inc_version v WHERE v.etablissement_id = NEW.etablissement_id AND v.id = NEW.version_id
                  AND (v.soumise_le IS NOT NULL OR v.abandonnee_le IS NOT NULL)) THEN
        RAISE EXCEPTION 'ent_inc_version_mesure : version soumise ou abandonnée, figée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_version_mesure_garde_trg ON public.ent_inc_version_mesure;
CREATE TRIGGER ent_inc_version_mesure_garde_trg BEFORE INSERT OR UPDATE OR DELETE ON public.ent_inc_version_mesure
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_version_mesure_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_signature (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    version_id UUID NOT NULL,
    partie TEXT NOT NULL CHECK (partie IN ('chef', 'titulaire', 'eleve')),
    personne_id UUID,
    signe_par UUID NOT NULL,
    signe_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    empreinte TEXT NOT NULL CHECK (empreinte ~ '^[0-9a-f]{64}$'),
    CONSTRAINT ent_inc_signature_titulaire_chk CHECK ((partie = 'titulaire') = (personne_id IS NOT NULL)),
    CONSTRAINT ent_inc_signature_version_fk FOREIGN KEY (etablissement_id, version_id)
        REFERENCES public.ent_inc_version (etablissement_id, id) ON DELETE RESTRICT
);
-- Une signature par partie (et par titulaire) et par version.
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_signature_partie_uq ON public.ent_inc_signature (etablissement_id, version_id, partie)
    WHERE partie <> 'titulaire';
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_signature_titulaire_uq ON public.ent_inc_signature (etablissement_id, version_id, personne_id)
    WHERE partie = 'titulaire';
-- La base refuse une signature sur une version non soumise, abandonnée, déjà en vigueur, ou d'une autre empreinte (R-INC9).
CREATE OR REPLACE FUNCTION public.ent_inc_signature_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM public.ent_inc_version v
                    WHERE v.etablissement_id = NEW.etablissement_id AND v.id = NEW.version_id
                      AND v.soumise_le IS NOT NULL AND v.abandonnee_le IS NULL AND v.en_vigueur_du IS NULL
                      AND v.empreinte = NEW.empreinte) THEN
        RAISE EXCEPTION 'ent_inc_signature : version non signable ou empreinte périmée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_signature_garde_trg ON public.ent_inc_signature;
CREATE TRIGGER ent_inc_signature_garde_trg BEFORE INSERT ON public.ent_inc_signature
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_signature_garde();
DROP TRIGGER IF EXISTS ent_inc_signature_ajout_seul_trg ON public.ent_inc_signature;
CREATE TRIGGER ent_inc_signature_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_signature
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();

SELECT public.ent_rls_poser(ARRAY['ent_inc_version', 'ent_inc_version_mesure', 'ent_inc_signature']);
