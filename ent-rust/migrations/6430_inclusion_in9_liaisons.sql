-- 6430 — Socle 35 inclusion, lot IN9 « transitions : dossier de liaison » (`35_INCLUSION.md` §9.11, §13.11 ; INC-250 à 253, 280 ; R-INC17).
--
-- 1. `ent_inc_liaison` : un dossier de liaison. Sens `depart` (proposé par la gestion, transmis seulement avec l'accord de
--    la famille ou de l'élève majeur) ou `arrivee` (reçu d'un autre établissement, à relire par la gestion). Le contenu
--    (élève, sens, correspondant, empreinte) est figé ; seules les étapes s'écrivent, dans l'ordre.
-- 2. `ent_inc_liaison_mesure` : les codes du catalogue d'aménagements transmis ou reçus ; ajout seul, à la création.
--    Jamais de santé, de suivi social ni de texte libre.
-- 3. `ent_inc_liaison_reponse` : accord ou opposition d'un titulaire ou de l'élève majeur ; ajout seul.
-- 4. Le journal des accès accepte l'objet `liaison`.
-- Additive et rejouable ; fonctions à `search_path` fixé ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_inc_liaison (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    sens TEXT NOT NULL CHECK (sens IN ('depart', 'arrivee')),
    correspondant TEXT NOT NULL CHECK (char_length(correspondant) BETWEEN 1 AND 120),
    empreinte TEXT NOT NULL CHECK (empreinte ~ '^[0-9a-f]{64}$'),
    statut TEXT NOT NULL CHECK (statut IN ('proposee', 'accordee', 'opposee', 'transmise', 'recue', 'relue', 'abandonnee')),
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    mode_transmission TEXT CHECK (mode_transmission IS NULL OR mode_transmission IN ('papier', 'lien')),
    transmise_le DATE,
    transmise_par UUID,
    relue_le DATE,
    relue_par UUID,
    abandonnee_le TIMESTAMPTZ,
    CONSTRAINT ent_inc_liaison_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_inc_liaison_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_inc_liaison_sens_chk CHECK (
        (sens = 'depart' AND statut IN ('proposee', 'accordee', 'opposee', 'transmise', 'abandonnee'))
        OR (sens = 'arrivee' AND statut IN ('recue', 'relue', 'abandonnee'))),
    CONSTRAINT ent_inc_liaison_etapes_chk CHECK (
        ((statut = 'transmise') = (transmise_le IS NOT NULL AND transmise_par IS NOT NULL AND mode_transmission IS NOT NULL))
        AND ((statut = 'relue') = (relue_le IS NOT NULL AND relue_par IS NOT NULL))
        AND ((statut = 'abandonnee') = (abandonnee_le IS NOT NULL)))
);
CREATE INDEX IF NOT EXISTS ent_inc_liaison_eleve_idx ON public.ent_inc_liaison (etablissement_id, eleve_id);
-- Une proposition de départ vivante par élève.
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_liaison_depart_vivant_uq
    ON public.ent_inc_liaison (etablissement_id, eleve_id) WHERE sens = 'depart' AND statut IN ('proposee', 'accordee');

CREATE OR REPLACE FUNCTION public.ent_inc_liaison_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        IF NEW.statut NOT IN ('proposee', 'recue') THEN
            RAISE EXCEPTION 'ent_inc_liaison : un dossier de liaison naît proposé ou reçu' USING ERRCODE = '23514';
        END IF;
        RETURN NEW;
    END IF;
    IF TG_OP = 'DELETE'
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id OR NEW.sens IS DISTINCT FROM OLD.sens
       OR NEW.correspondant IS DISTINCT FROM OLD.correspondant OR NEW.empreinte IS DISTINCT FROM OLD.empreinte
       OR NEW.cree_par IS DISTINCT FROM OLD.cree_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_inc_liaison : le contenu du dossier de liaison ne change pas' USING ERRCODE = '23514';
    END IF;
    IF NOT ((OLD.statut = 'proposee' AND NEW.statut IN ('accordee', 'opposee', 'abandonnee'))
         OR (OLD.statut = 'accordee' AND NEW.statut IN ('transmise', 'opposee', 'abandonnee'))
         OR (OLD.statut = 'recue' AND NEW.statut IN ('relue', 'abandonnee'))) THEN
        RAISE EXCEPTION 'ent_inc_liaison : étape impossible (% vers %)', OLD.statut, NEW.statut USING ERRCODE = '23514';
    END IF;
    IF NEW.statut = 'transmise' AND NOT EXISTS (SELECT 1 FROM public.ent_inc_liaison_reponse r
                                                  WHERE r.etablissement_id = NEW.etablissement_id AND r.liaison_id = NEW.id AND r.reponse = 'accord') THEN
        RAISE EXCEPTION 'ent_inc_liaison : aucune transmission sans accord' USING ERRCODE = '23514';
    END IF;
    IF NEW.statut = 'transmise' AND EXISTS (SELECT 1 FROM public.ent_inc_liaison_reponse r
                                              WHERE r.etablissement_id = NEW.etablissement_id AND r.liaison_id = NEW.id AND r.reponse = 'opposition') THEN
        RAISE EXCEPTION 'ent_inc_liaison : aucune transmission malgré une opposition' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_liaison_garde_trg ON public.ent_inc_liaison;
CREATE TRIGGER ent_inc_liaison_garde_trg BEFORE INSERT OR UPDATE OR DELETE ON public.ent_inc_liaison
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_liaison_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_liaison_mesure (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    liaison_id UUID NOT NULL,
    code TEXT NOT NULL CHECK (code ~ '^[a-z][a-z0-9_]{2,39}$'),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_liaison_mesure_liaison_fk FOREIGN KEY (etablissement_id, liaison_id)
        REFERENCES public.ent_inc_liaison (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_liaison_mesure_uq ON public.ent_inc_liaison_mesure (etablissement_id, liaison_id, code);

CREATE OR REPLACE FUNCTION public.ent_inc_liaison_mesure_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP <> 'INSERT' THEN
        RAISE EXCEPTION 'ent_inc_liaison_mesure : ajout seul' USING ERRCODE = '23514';
    END IF;
    IF NOT EXISTS (SELECT 1 FROM public.ent_inc_liaison l WHERE l.etablissement_id = NEW.etablissement_id
                      AND l.id = NEW.liaison_id AND l.statut IN ('proposee', 'recue')) THEN
        RAISE EXCEPTION 'ent_inc_liaison_mesure : les mesures se fixent à la création du dossier de liaison' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_liaison_mesure_garde_trg ON public.ent_inc_liaison_mesure;
CREATE TRIGGER ent_inc_liaison_mesure_garde_trg BEFORE INSERT OR UPDATE OR DELETE ON public.ent_inc_liaison_mesure
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_liaison_mesure_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_liaison_reponse (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    liaison_id UUID NOT NULL,
    partie TEXT NOT NULL CHECK (partie IN ('titulaire', 'eleve')),
    reponse TEXT NOT NULL CHECK (reponse IN ('accord', 'opposition')),
    repondu_par UUID NOT NULL,
    repondu_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_liaison_reponse_liaison_fk FOREIGN KEY (etablissement_id, liaison_id)
        REFERENCES public.ent_inc_liaison (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_liaison_reponse_uq ON public.ent_inc_liaison_reponse (etablissement_id, liaison_id, repondu_par);
DROP TRIGGER IF EXISTS ent_inc_liaison_reponse_ajout_seul_trg ON public.ent_inc_liaison_reponse;
CREATE TRIGGER ent_inc_liaison_reponse_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_liaison_reponse
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();

CREATE OR REPLACE FUNCTION public.ent_inc_liaison_reponse_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    -- Le verrou sur le dossier sérialise une réponse et une transmission concurrentes.
    IF NOT EXISTS (SELECT 1 FROM public.ent_inc_liaison l WHERE l.etablissement_id = NEW.etablissement_id
                      AND l.id = NEW.liaison_id AND l.sens = 'depart' AND l.statut IN ('proposee', 'accordee') FOR SHARE) THEN
        RAISE EXCEPTION 'ent_inc_liaison_reponse : on ne répond qu''à une proposition de départ en cours' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_liaison_reponse_garde_trg ON public.ent_inc_liaison_reponse;
CREATE TRIGGER ent_inc_liaison_reponse_garde_trg BEFORE INSERT ON public.ent_inc_liaison_reponse
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_liaison_reponse_garde();

ALTER TABLE public.ent_inc_acces DROP CONSTRAINT IF EXISTS ent_inc_acces_objet_check;
ALTER TABLE public.ent_inc_acces ADD CONSTRAINT ent_inc_acces_objet_check
    CHECK (objet IN ('parametre', 'referent', 'invite', 'journal', 'dossier', 'mesure', 'accompagnement', 'reunion', 'collectif', 'examen', 'liaison'));

SELECT public.ent_rls_poser(ARRAY['ent_inc_liaison', 'ent_inc_liaison_mesure', 'ent_inc_liaison_reponse']);
