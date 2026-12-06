-- 6429 — Socle 35 inclusion, lot IN6 « aménagements d'examens » (`35_INCLUSION.md` §5.6, §9.8, §13.9 ; INC-215 à 224).
--
-- 1. `ent_inc_session_examen` : une campagne (examen, date limite d'inscription) ; seule la fermeture s'écrit, une fois.
-- 2. `ent_inc_demande_examen` : la demande d'un élève pour une campagne, de sa préparation à la décision ; le contenu
--    (élève, campagne, procédure, empreinte) est figé, seules les étapes s'écrivent, dans l'ordre, une fois chacune :
--    préparée → signée → déposée → décidée, ou abandonnée avant le dépôt.
-- 3. `ent_inc_demande_examen_mesure` : les mesures demandées (codes du catalogue d'aménagements, aucun texte libre ni
--    diagnostic) ; seule la décision (accordée ou non) s'écrit, une fois, quand la demande est déposée.
-- 4. Le journal des accès accepte l'objet `examen`.
-- Additive et rejouable ; fonctions à `search_path` fixé ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_inc_session_examen (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    examen TEXT NOT NULL CHECK (examen IN ('dnb', 'bac', 'cap', 'bts', 'autre')),
    libelle TEXT NOT NULL CHECK (char_length(libelle) BETWEEN 1 AND 120),
    date_limite DATE NOT NULL,
    date_examen DATE,
    ferme_le DATE,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_session_examen_dates_chk CHECK (date_examen IS NULL OR date_examen >= date_limite),
    CONSTRAINT ent_inc_session_examen_uq UNIQUE (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_session_examen_libelle_uq
    ON public.ent_inc_session_examen (etablissement_id, examen, lower(libelle)) WHERE ferme_le IS NULL;

CREATE OR REPLACE FUNCTION public.ent_inc_session_examen_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.ferme_le IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.examen IS DISTINCT FROM OLD.examen OR NEW.libelle IS DISTINCT FROM OLD.libelle
       OR NEW.date_limite IS DISTINCT FROM OLD.date_limite OR NEW.date_examen IS DISTINCT FROM OLD.date_examen
       OR NEW.cree_par IS DISTINCT FROM OLD.cree_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_inc_session_examen : seule la fermeture s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_session_examen_garde_trg ON public.ent_inc_session_examen;
CREATE TRIGGER ent_inc_session_examen_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_session_examen
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_session_examen_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_demande_examen (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    session_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    procedure TEXT NOT NULL CHECK (procedure IN ('simplifiee', 'complete')),
    empreinte TEXT NOT NULL CHECK (empreinte ~ '^[0-9a-f]{64}$'),
    reconduite_de UUID,
    statut TEXT NOT NULL DEFAULT 'preparee' CHECK (statut IN ('preparee', 'signee', 'deposee', 'decidee', 'abandonnee')),
    prepare_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    signee_le TIMESTAMPTZ,
    signee_par UUID,
    signee_partie TEXT CHECK (signee_partie IS NULL OR signee_partie IN ('titulaire', 'eleve')),
    depose_le DATE,
    depose_par UUID,
    decision_le DATE,
    decision_par UUID,
    abandonnee_le TIMESTAMPTZ,
    CONSTRAINT ent_inc_demande_examen_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_inc_demande_examen_session_fk FOREIGN KEY (etablissement_id, session_id)
        REFERENCES public.ent_inc_session_examen (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_inc_demande_examen_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_inc_demande_examen_reconduite_fk FOREIGN KEY (etablissement_id, reconduite_de)
        REFERENCES public.ent_inc_demande_examen (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_inc_demande_examen_etapes_chk CHECK (
        (statut = 'preparee' AND signee_le IS NULL AND depose_le IS NULL AND decision_le IS NULL AND abandonnee_le IS NULL)
        OR (statut = 'signee' AND signee_le IS NOT NULL AND signee_par IS NOT NULL AND signee_partie IS NOT NULL
            AND depose_le IS NULL AND decision_le IS NULL AND abandonnee_le IS NULL)
        OR (statut = 'deposee' AND signee_le IS NOT NULL AND depose_le IS NOT NULL AND depose_par IS NOT NULL
            AND decision_le IS NULL AND abandonnee_le IS NULL)
        OR (statut = 'decidee' AND signee_le IS NOT NULL AND depose_le IS NOT NULL AND decision_le IS NOT NULL
            AND decision_par IS NOT NULL AND abandonnee_le IS NULL)
        OR (statut = 'abandonnee' AND abandonnee_le IS NOT NULL AND depose_le IS NULL AND decision_le IS NULL)
    )
);
-- Une demande vivante par élève et par campagne (une demande abandonnée se refait).
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_demande_examen_vivante_uq
    ON public.ent_inc_demande_examen (etablissement_id, session_id, eleve_id) WHERE statut <> 'abandonnee';
CREATE INDEX IF NOT EXISTS ent_inc_demande_examen_eleve_idx ON public.ent_inc_demande_examen (etablissement_id, eleve_id);

CREATE OR REPLACE FUNCTION public.ent_inc_demande_examen_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        IF NEW.statut <> 'preparee' THEN
            RAISE EXCEPTION 'ent_inc_demande_examen : une demande naît préparée' USING ERRCODE = '23514';
        END IF;
        IF EXISTS (SELECT 1 FROM public.ent_inc_session_examen s WHERE s.etablissement_id = NEW.etablissement_id
                      AND s.id = NEW.session_id AND s.ferme_le IS NOT NULL) THEN
            RAISE EXCEPTION 'ent_inc_demande_examen : campagne fermée' USING ERRCODE = '23514';
        END IF;
        RETURN NEW;
    END IF;
    IF TG_OP = 'DELETE'
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.session_id IS DISTINCT FROM OLD.session_id OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id
       OR NEW.procedure IS DISTINCT FROM OLD.procedure OR NEW.empreinte IS DISTINCT FROM OLD.empreinte
       OR NEW.reconduite_de IS DISTINCT FROM OLD.reconduite_de
       OR NEW.prepare_par IS DISTINCT FROM OLD.prepare_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_inc_demande_examen : le contenu de la demande ne change pas' USING ERRCODE = '23514';
    END IF;
    -- Étapes dans l'ordre, une fois chacune ; une étape passée ne se réécrit pas.
    IF NOT ((OLD.statut = 'preparee' AND NEW.statut IN ('signee', 'abandonnee'))
         OR (OLD.statut = 'signee' AND NEW.statut IN ('deposee', 'abandonnee'))
         OR (OLD.statut = 'deposee' AND NEW.statut = 'decidee')) THEN
        RAISE EXCEPTION 'ent_inc_demande_examen : étape impossible (% vers %)', OLD.statut, NEW.statut USING ERRCODE = '23514';
    END IF;
    IF NEW.statut = 'signee' AND NOT EXISTS (SELECT 1 FROM public.ent_inc_demande_examen_mesure m
                                              WHERE m.etablissement_id = NEW.etablissement_id AND m.demande_id = NEW.id) THEN
        RAISE EXCEPTION 'ent_inc_demande_examen : une demande sans mesure ne se signe pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.statut = 'decidee' AND EXISTS (SELECT 1 FROM public.ent_inc_demande_examen_mesure m
                                           WHERE m.etablissement_id = NEW.etablissement_id AND m.demande_id = NEW.id AND m.accordee IS NULL) THEN
        RAISE EXCEPTION 'ent_inc_demande_examen : chaque mesure reçoit sa décision' USING ERRCODE = '23514';
    END IF;
    IF (OLD.signee_le IS NOT NULL AND (NEW.signee_le IS DISTINCT FROM OLD.signee_le OR NEW.signee_par IS DISTINCT FROM OLD.signee_par
                                      OR NEW.signee_partie IS DISTINCT FROM OLD.signee_partie))
       OR (OLD.depose_le IS NOT NULL AND (NEW.depose_le IS DISTINCT FROM OLD.depose_le OR NEW.depose_par IS DISTINCT FROM OLD.depose_par)) THEN
        RAISE EXCEPTION 'ent_inc_demande_examen : une étape passée ne se réécrit pas' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_demande_examen_garde_trg ON public.ent_inc_demande_examen;
CREATE TRIGGER ent_inc_demande_examen_garde_trg BEFORE INSERT OR UPDATE OR DELETE ON public.ent_inc_demande_examen
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_demande_examen_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_demande_examen_mesure (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    demande_id UUID NOT NULL,
    code TEXT NOT NULL CHECK (code ~ '^[a-z][a-z0-9_]{2,39}$'),
    accordee BOOLEAN,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_demande_examen_mesure_demande_fk FOREIGN KEY (etablissement_id, demande_id)
        REFERENCES public.ent_inc_demande_examen (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_demande_examen_mesure_uq
    ON public.ent_inc_demande_examen_mesure (etablissement_id, demande_id, code);

CREATE OR REPLACE FUNCTION public.ent_inc_demande_examen_mesure_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    v_statut TEXT;
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_inc_demande_examen_mesure : seule la décision s''écrit, une fois, sur une demande déposée' USING ERRCODE = '23514';
    END IF;
    SELECT d.statut INTO v_statut FROM public.ent_inc_demande_examen d
     WHERE d.etablissement_id = NEW.etablissement_id AND d.id = NEW.demande_id;
    IF TG_OP = 'INSERT' THEN
        IF v_statut IS DISTINCT FROM 'preparee' OR NEW.accordee IS NOT NULL THEN
            RAISE EXCEPTION 'ent_inc_demande_examen_mesure : les mesures ne se fixent qu''à la préparation' USING ERRCODE = '23514';
        END IF;
        RETURN NEW;
    END IF;
    IF TG_OP = 'DELETE' OR OLD.accordee IS NOT NULL OR NEW.accordee IS NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.demande_id IS DISTINCT FROM OLD.demande_id OR NEW.code IS DISTINCT FROM OLD.code
       OR NEW.cree_le IS DISTINCT FROM OLD.cree_le OR v_statut IS DISTINCT FROM 'deposee' THEN
        RAISE EXCEPTION 'ent_inc_demande_examen_mesure : seule la décision s''écrit, une fois, sur une demande déposée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_demande_examen_mesure_garde_trg ON public.ent_inc_demande_examen_mesure;
CREATE TRIGGER ent_inc_demande_examen_mesure_garde_trg BEFORE INSERT OR UPDATE OR DELETE ON public.ent_inc_demande_examen_mesure
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_demande_examen_mesure_garde();

-- Le journal accepte l'objet `examen`.
ALTER TABLE public.ent_inc_acces DROP CONSTRAINT IF EXISTS ent_inc_acces_objet_check;
ALTER TABLE public.ent_inc_acces ADD CONSTRAINT ent_inc_acces_objet_check
    CHECK (objet IN ('parametre', 'referent', 'invite', 'journal', 'dossier', 'mesure', 'accompagnement', 'reunion', 'collectif', 'examen'));

SELECT public.ent_rls_poser(ARRAY['ent_inc_session_examen', 'ent_inc_demande_examen', 'ent_inc_demande_examen_mesure']);
