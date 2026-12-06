-- 6427 — Socle 35 inclusion, lot IN8a « dispositifs collectifs : ULIS, UPE2A, SEGPA »
-- (`35_INCLUSION.md` §9.9 ; INC-230, 233, 234, 235, 236, 238).
--
-- 1. `ent_inc_collectif` : un dispositif collectif de l'établissement (nature ulis / upe2a / segpa), son coordonnateur.
-- 2. `ent_inc_collectif_eleve` : l'appartenance d'un élève (dates, bilan de sortie scellé) ; seule la sortie s'écrit, une fois.
-- 3. `ent_inc_inclusion` : une inclusion de l'élève dans une matière (classe d'accueil) ; seule la fin s'écrit, une fois.
-- 4. `ent_inc_inclusion_bilan` : bilan par période, texte scellé, ajout seul.
-- 5. `ent_inc_positionnement` : positionnement UPE2A par compétence (langue de scolarisation antérieure, niveau CECRL) ;
--    ni nationalité ni pays d'origine (R-INC25) ; ajout seul.
-- 6. Le journal des accès accepte l'objet `collectif`.
-- Additive et rejouable ; fonctions à `search_path` fixé ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_inc_collectif (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    nature TEXT NOT NULL CHECK (nature IN ('ulis', 'upe2a', 'segpa')),
    libelle TEXT NOT NULL CHECK (char_length(libelle) BETWEEN 1 AND 120),
    coordonnateur_agent_id UUID,
    ferme_le DATE,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_collectif_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_inc_collectif_agent_fk FOREIGN KEY (etablissement_id, coordonnateur_agent_id)
        REFERENCES public.ent_agent (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_collectif_libelle_uq
    ON public.ent_inc_collectif (etablissement_id, nature, lower(libelle)) WHERE ferme_le IS NULL;

CREATE OR REPLACE FUNCTION public.ent_inc_collectif_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.ferme_le IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.nature IS DISTINCT FROM OLD.nature OR NEW.libelle IS DISTINCT FROM OLD.libelle
       OR NEW.cree_par IS DISTINCT FROM OLD.cree_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_inc_collectif : seuls le coordonnateur et la fermeture s''écrivent, tant que le dispositif est ouvert'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_collectif_garde_trg ON public.ent_inc_collectif;
CREATE TRIGGER ent_inc_collectif_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_collectif
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_collectif_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_collectif_eleve (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    collectif_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    du DATE NOT NULL,
    au DATE,
    bilan TEXT CHECK (bilan IS NULL OR char_length(bilan) BETWEEN 1 AND 24000),
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_collectif_eleve_periode_chk CHECK (au IS NULL OR au >= du),
    CONSTRAINT ent_inc_collectif_eleve_bilan_chk CHECK (bilan IS NULL OR au IS NOT NULL),
    CONSTRAINT ent_inc_collectif_eleve_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_inc_collectif_eleve_collectif_fk FOREIGN KEY (etablissement_id, collectif_id)
        REFERENCES public.ent_inc_collectif (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_inc_collectif_eleve_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_collectif_eleve_actif_uq
    ON public.ent_inc_collectif_eleve (etablissement_id, collectif_id, eleve_id) WHERE au IS NULL;
CREATE INDEX IF NOT EXISTS ent_inc_collectif_eleve_eleve_idx ON public.ent_inc_collectif_eleve (etablissement_id, eleve_id);

CREATE OR REPLACE FUNCTION public.ent_inc_collectif_eleve_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        IF EXISTS (SELECT 1 FROM public.ent_inc_collectif c WHERE c.etablissement_id = NEW.etablissement_id
                      AND c.id = NEW.collectif_id AND c.ferme_le IS NOT NULL) THEN
            RAISE EXCEPTION 'ent_inc_collectif_eleve : dispositif fermé' USING ERRCODE = '23514';
        END IF;
        RETURN NEW;
    END IF;
    IF TG_OP = 'DELETE' OR OLD.au IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.collectif_id IS DISTINCT FROM OLD.collectif_id OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id
       OR NEW.du IS DISTINCT FROM OLD.du OR NEW.cree_par IS DISTINCT FROM OLD.cree_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_inc_collectif_eleve : seule la sortie s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_collectif_eleve_garde_trg ON public.ent_inc_collectif_eleve;
CREATE TRIGGER ent_inc_collectif_eleve_garde_trg BEFORE INSERT OR UPDATE OR DELETE ON public.ent_inc_collectif_eleve
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_collectif_eleve_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_inclusion (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    membre_id UUID NOT NULL,
    matiere TEXT NOT NULL CHECK (char_length(matiere) BETWEEN 1 AND 80),
    du DATE NOT NULL,
    au DATE,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_inclusion_periode_chk CHECK (au IS NULL OR au >= du),
    CONSTRAINT ent_inc_inclusion_membre_fk FOREIGN KEY (etablissement_id, membre_id)
        REFERENCES public.ent_inc_collectif_eleve (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_inclusion_active_uq
    ON public.ent_inc_inclusion (etablissement_id, membre_id, lower(matiere)) WHERE au IS NULL;

-- Une inclusion ou un bilan ne s'ajoute qu'à une appartenance en cours.
CREATE OR REPLACE FUNCTION public.ent_inc_membre_actif_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM public.ent_inc_collectif_eleve m WHERE m.etablissement_id = NEW.etablissement_id
                      AND m.id = NEW.membre_id AND m.au IS NULL) THEN
        RAISE EXCEPTION '% : l''élève a quitté le dispositif', TG_TABLE_NAME USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION public.ent_inc_inclusion_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.au IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.membre_id IS DISTINCT FROM OLD.membre_id OR NEW.matiere IS DISTINCT FROM OLD.matiere
       OR NEW.du IS DISTINCT FROM OLD.du OR NEW.cree_par IS DISTINCT FROM OLD.cree_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_inc_inclusion : seule la fin s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_inclusion_garde_trg ON public.ent_inc_inclusion;
CREATE TRIGGER ent_inc_inclusion_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_inclusion
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_inclusion_garde();
DROP TRIGGER IF EXISTS ent_inc_inclusion_membre_trg ON public.ent_inc_inclusion;
CREATE TRIGGER ent_inc_inclusion_membre_trg BEFORE INSERT ON public.ent_inc_inclusion
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_membre_actif_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_inclusion_bilan (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    membre_id UUID NOT NULL,
    periode TEXT NOT NULL CHECK (char_length(periode) BETWEEN 1 AND 40),
    texte TEXT NOT NULL CHECK (char_length(texte) BETWEEN 1 AND 24000),
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_inclusion_bilan_membre_fk FOREIGN KEY (etablissement_id, membre_id)
        REFERENCES public.ent_inc_collectif_eleve (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_inclusion_bilan_uq
    ON public.ent_inc_inclusion_bilan (etablissement_id, membre_id, lower(periode));
DROP TRIGGER IF EXISTS ent_inc_inclusion_bilan_ajout_seul_trg ON public.ent_inc_inclusion_bilan;
CREATE TRIGGER ent_inc_inclusion_bilan_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_inclusion_bilan
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();
DROP TRIGGER IF EXISTS ent_inc_inclusion_bilan_membre_trg ON public.ent_inc_inclusion_bilan;
CREATE TRIGGER ent_inc_inclusion_bilan_membre_trg BEFORE INSERT ON public.ent_inc_inclusion_bilan
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_membre_actif_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_positionnement (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    membre_id UUID NOT NULL,
    le DATE NOT NULL,
    langue_scolarisation TEXT NOT NULL CHECK (langue_scolarisation ~ '^[a-z]{2,3}$'),
    competence TEXT NOT NULL CHECK (competence IN ('comprehension_orale', 'expression_orale', 'comprehension_ecrite', 'expression_ecrite')),
    niveau TEXT NOT NULL CHECK (niveau IN ('pre_a1', 'a1', 'a2', 'b1', 'b2', 'c1')),
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_positionnement_membre_fk FOREIGN KEY (etablissement_id, membre_id)
        REFERENCES public.ent_inc_collectif_eleve (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_positionnement_uq
    ON public.ent_inc_positionnement (etablissement_id, membre_id, le, competence);
DROP TRIGGER IF EXISTS ent_inc_positionnement_ajout_seul_trg ON public.ent_inc_positionnement;
CREATE TRIGGER ent_inc_positionnement_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_positionnement
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();
DROP TRIGGER IF EXISTS ent_inc_positionnement_membre_trg ON public.ent_inc_positionnement;
CREATE TRIGGER ent_inc_positionnement_membre_trg BEFORE INSERT ON public.ent_inc_positionnement
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_membre_actif_garde();

-- Le journal accepte l'objet `collectif`.
ALTER TABLE public.ent_inc_acces DROP CONSTRAINT IF EXISTS ent_inc_acces_objet_check;
ALTER TABLE public.ent_inc_acces ADD CONSTRAINT ent_inc_acces_objet_check
    CHECK (objet IN ('parametre', 'referent', 'invite', 'journal', 'dossier', 'mesure', 'accompagnement', 'reunion', 'collectif'));

SELECT public.ent_rls_poser(ARRAY['ent_inc_collectif', 'ent_inc_collectif_eleve', 'ent_inc_inclusion', 'ent_inc_inclusion_bilan', 'ent_inc_positionnement']);
