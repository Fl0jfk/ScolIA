-- 6417 — Socle 35 inclusion, lot IN1 « droits, cercles, journal » (`35_INCLUSION.md` §13.1, §20, §22 ; INC-100 à INC-106,
-- INC-270 ; R-INC11, R-INC14, R-INC34 ; CINC-32, CINC-38). Plage de 6417 : suite du 6416 (la plage 2700–2719 de la
-- conception n'est pas utilisée, comme pour la 722).
--
-- 1. `ent_inc_parametre` : réglages de l'établissement (mode du document, rappels, délai de convocation, organisation
--    des AESH), une ligne par établissement, versionnée.
-- 2. `ent_inc_referent` : référents inclusion désignés par la direction (agent, dates) ; retrait daté, jamais supprimé.
-- 3. `ent_inc_invite` et `ent_inc_invite_eleve` : invité extérieur (enseignant référent), durée bornée, élèves désignés,
--    révocation immédiate ; les lignes ne se suppriment pas.
-- 4. `ent_inc_acces` : journal des accès et des actes du socle, **sans aucun contenu**, en ajout seul (R-INC11).
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

CREATE OR REPLACE FUNCTION public.ent_inc_ajout_seul() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    RAISE EXCEPTION '% : ajout seul (aucune modification ni suppression)', TG_TABLE_NAME USING ERRCODE = '23514';
END;
$$;

CREATE TABLE IF NOT EXISTS public.ent_inc_parametre (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    mode_document TEXT NOT NULL DEFAULT 'scolia' CHECK (mode_document IN ('scolia', 'lpi')),
    rappel_jours INTEGER NOT NULL DEFAULT 30 CHECK (rappel_jours BETWEEN 1 AND 365),
    delai_convocation_jours INTEGER NOT NULL DEFAULT 15 CHECK (delai_convocation_jours BETWEEN 0 AND 90),
    organisation_aesh_code TEXT CHECK (organisation_aesh_code IS NULL OR organisation_aesh_code IN ('pial', 'pas', 'autre')),
    organisation_aesh_libelle TEXT CHECK (organisation_aesh_libelle IS NULL
        OR (char_length(btrim(organisation_aesh_libelle)) BETWEEN 1 AND 120 AND organisation_aesh_libelle !~ '[\r\n]')),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_par UUID,
    CONSTRAINT ent_inc_parametre_uniq UNIQUE (etablissement_id)
);

CREATE TABLE IF NOT EXISTS public.ent_inc_referent (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    agent_id UUID NOT NULL,
    du DATE NOT NULL,
    au DATE,
    designe_par UUID NOT NULL,
    designe_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    retire_par UUID,
    CONSTRAINT ent_inc_referent_dates_chk CHECK (au IS NULL OR au >= du),
    CONSTRAINT ent_inc_referent_retrait_chk CHECK ((au IS NULL) = (retire_par IS NULL)),
    CONSTRAINT ent_inc_referent_agent_fk FOREIGN KEY (etablissement_id, agent_id)
        REFERENCES public.ent_agent (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_referent_actif_uq ON public.ent_inc_referent (etablissement_id, agent_id) WHERE au IS NULL;

CREATE OR REPLACE FUNCTION public.ent_inc_referent_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_inc_referent : suppression interdite (retrait daté seulement)' USING ERRCODE = '23514';
    END IF;
    IF OLD.au IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.agent_id IS DISTINCT FROM OLD.agent_id OR NEW.du IS DISTINCT FROM OLD.du
       OR NEW.designe_par IS DISTINCT FROM OLD.designe_par OR NEW.designe_le IS DISTINCT FROM OLD.designe_le THEN
        RAISE EXCEPTION 'ent_inc_referent : seul le retrait s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_referent_garde_trg ON public.ent_inc_referent;
CREATE TRIGGER ent_inc_referent_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_referent
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_referent_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_invite (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    personne_id UUID NOT NULL,
    qualite TEXT NOT NULL CHECK (qualite IN ('enseignant_referent', 'autre')),
    du DATE NOT NULL,
    au DATE NOT NULL,
    invite_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoque_le TIMESTAMPTZ,
    revoque_par UUID,
    CONSTRAINT ent_inc_invite_duree_chk CHECK (au >= du AND au <= du + 366),
    CONSTRAINT ent_inc_invite_revocation_chk CHECK ((revoque_le IS NULL) = (revoque_par IS NULL)),
    CONSTRAINT ent_inc_invite_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_inc_invite_personne_fk FOREIGN KEY (etablissement_id, personne_id)
        REFERENCES public.ent_personne (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_inc_invite_actif_uq ON public.ent_inc_invite (etablissement_id, personne_id) WHERE revoque_le IS NULL;

CREATE OR REPLACE FUNCTION public.ent_inc_invite_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_inc_invite : suppression interdite (révocation datée seulement)' USING ERRCODE = '23514';
    END IF;
    IF OLD.revoque_le IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.personne_id IS DISTINCT FROM OLD.personne_id OR NEW.qualite IS DISTINCT FROM OLD.qualite
       OR NEW.du IS DISTINCT FROM OLD.du OR NEW.au IS DISTINCT FROM OLD.au
       OR NEW.invite_par IS DISTINCT FROM OLD.invite_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_inc_invite : seule la révocation s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_inc_invite_garde_trg ON public.ent_inc_invite;
CREATE TRIGGER ent_inc_invite_garde_trg BEFORE UPDATE OR DELETE ON public.ent_inc_invite
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_invite_garde();

CREATE TABLE IF NOT EXISTS public.ent_inc_invite_eleve (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    invite_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_invite_eleve_uniq UNIQUE (etablissement_id, invite_id, eleve_id),
    CONSTRAINT ent_inc_invite_eleve_invite_fk FOREIGN KEY (etablissement_id, invite_id)
        REFERENCES public.ent_inc_invite (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_inc_invite_eleve_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT
);
DROP TRIGGER IF EXISTS ent_inc_invite_eleve_ajout_seul_trg ON public.ent_inc_invite_eleve;
CREATE TRIGGER ent_inc_invite_eleve_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_invite_eleve
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();

-- Journal des accès et des actes du socle 35 : qui, quoi, quand, sur quel élève ; jamais de contenu (R-INC11).
CREATE TABLE IF NOT EXISTS public.ent_inc_acces (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    acteur_user_id UUID NOT NULL,
    acteur_role TEXT NOT NULL CHECK (char_length(acteur_role) BETWEEN 1 AND 40),
    eleve_id UUID,
    objet TEXT NOT NULL CHECK (objet IN ('parametre', 'referent', 'invite', 'journal', 'dossier', 'mesure')),
    action TEXT NOT NULL CHECK (action IN ('lire', 'lister', 'creer', 'modifier', 'retirer', 'revoquer', 'alerte')),
    le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_inc_acces_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_inc_acces_le_idx ON public.ent_inc_acces (etablissement_id, le DESC);
CREATE INDEX IF NOT EXISTS ent_inc_acces_acteur_idx ON public.ent_inc_acces (etablissement_id, acteur_user_id, le DESC);
CREATE INDEX IF NOT EXISTS ent_inc_acces_eleve_idx ON public.ent_inc_acces (etablissement_id, eleve_id, le DESC) WHERE eleve_id IS NOT NULL;
DROP TRIGGER IF EXISTS ent_inc_acces_ajout_seul_trg ON public.ent_inc_acces;
CREATE TRIGGER ent_inc_acces_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_acces
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();

SELECT public.ent_rls_poser(ARRAY['ent_inc_parametre', 'ent_inc_referent', 'ent_inc_invite', 'ent_inc_invite_eleve', 'ent_inc_acces']);
