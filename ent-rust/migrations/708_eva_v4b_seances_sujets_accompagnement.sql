-- Socle 21, lot V4b « séances de rattrapage, sujets adaptés, partage avec l'AESH » (complément de V4, plage d'extension
-- 700–719 ; EVA-259 à 261, EVA-266 à 268, CE-81, CE-84, CE-85).
--
--   * `eva_rattrapage_seance` : séance collective de rattrapage, toutes matières (date, horaires, lieu, surveillant),
--     organisée par la vie scolaire ou la direction ; annulée avec un motif, jamais supprimée ;
--   * `eva_rattrapage_inscription` : une convocation de V4 (`eva_rattrapage`, en cours) inscrite à une séance ; le
--     surveillant y pose UNE FOIS son constat (« composé », « absent ») ; une inscription constatée ne se retire plus ;
--     une convocation n'a qu'une inscription active ;
--   * `eva_sujet` (+ `eva_sujet_eleve`) : sujet déposé par le professeur (commun, adapté pour des élèves désignés, de
--     rattrapage) ; l'objet est hors base (`storage_key`) ; retrait logique seulement ;
--   * `eva_sujet_partage` : sujet partagé avec l'AESH d'un élève (EVA-267) ; l'accès cesse avec l'accompagnement (lu à
--     chaque lecture dans `ent_aesh_affectation`) ou au retrait du partage.
-- Aucune note ni statut de résultat n'est écrit ici : la note reste écrite par l'écriture commune (V4). Additive et
-- rejouable ; aucune migration versée n'est modifiée (règle 25) ; posée en FIN de tableau (règle 38) ; chaque fonction
-- porte `SET search_path = pg_catalog, public, pg_temp` et ne lit que des relations `public.`.

-- ── Séances de rattrapage ────────────────────────────────────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS public.eva_rattrapage_seance (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    jour DATE NOT NULL,
    debut TIME NOT NULL,
    fin TIME NOT NULL,
    lieu TEXT CHECK (lieu IS NULL OR char_length(btrim(lieu)) BETWEEN 1 AND 80),
    surveillant_user_id UUID,
    etat TEXT NOT NULL DEFAULT 'prevue' CHECK (etat IN ('prevue', 'annulee')),
    motif_annulation TEXT CHECK (motif_annulation IS NULL OR char_length(btrim(motif_annulation)) BETWEEN 3 AND 500),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    organisee_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_par UUID NOT NULL,
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT eva_rattrapage_seance_horaires_chk CHECK (fin > debut),
    CONSTRAINT eva_rattrapage_seance_annulation_chk CHECK ((etat = 'annulee') = (motif_annulation IS NOT NULL)),
    CONSTRAINT eva_rattrapage_seance_id_etab_uq UNIQUE (id, etablissement_id)
);
CREATE INDEX IF NOT EXISTS eva_rattrapage_seance_jour_idx ON public.eva_rattrapage_seance (etablissement_id, jour);

-- Une séance ne change que par son annulation (une fois, avec un motif) ; jamais supprimée.
CREATE OR REPLACE FUNCTION ent_trg_eva_rattrapage_seance() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'eva_rattrapage_seance : suppression physique interdite, annuler la séance' USING ERRCODE = '23514';
    END IF;
    IF TG_OP = 'INSERT' THEN
        IF NEW.etat <> 'prevue' THEN
            RAISE EXCEPTION 'eva_rattrapage_seance : une séance naît « prévue »' USING ERRCODE = '23514';
        END IF;
        NEW.version := 1;
        RETURN NEW;
    END IF;
    IF OLD.etat = 'annulee' THEN
        RAISE EXCEPTION 'eva_rattrapage_seance : une séance annulée ne change plus' USING ERRCODE = '23514';
    END IF;
    IF NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.jour IS DISTINCT FROM OLD.jour OR NEW.debut IS DISTINCT FROM OLD.debut OR NEW.fin IS DISTINCT FROM OLD.fin
       OR NEW.lieu IS DISTINCT FROM OLD.lieu OR NEW.surveillant_user_id IS DISTINCT FROM OLD.surveillant_user_id
       OR NEW.organisee_par IS DISTINCT FROM OLD.organisee_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'eva_rattrapage_seance : seule l''annulation modifie une séance (en créer une autre)'
            USING ERRCODE = '23514';
    END IF;
    IF NEW.etat IS NOT DISTINCT FROM OLD.etat THEN
        RETURN OLD;
    END IF;
    NEW.version := OLD.version + 1;
    NEW.modifie_le := now();
    RETURN NEW;
END
$$;
DROP TRIGGER IF EXISTS eva_rattrapage_seance_garde ON public.eva_rattrapage_seance;
CREATE TRIGGER eva_rattrapage_seance_garde BEFORE INSERT OR UPDATE OR DELETE ON public.eva_rattrapage_seance
    FOR EACH ROW EXECUTE FUNCTION ent_trg_eva_rattrapage_seance();
DROP TRIGGER IF EXISTS eva_rattrapage_seance_vidage ON public.eva_rattrapage_seance;
CREATE TRIGGER eva_rattrapage_seance_vidage BEFORE TRUNCATE ON public.eva_rattrapage_seance
    FOR EACH STATEMENT EXECUTE FUNCTION ent_trg_eva_ajout_seul();

CREATE TABLE IF NOT EXISTS public.eva_rattrapage_inscription (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    seance_id UUID NOT NULL,
    rattrapage_id UUID NOT NULL,
    constat TEXT CHECK (constat IS NULL OR constat IN ('compose', 'absent')),
    constate_par UUID,
    constate_le TIMESTAMPTZ,
    inscrite_par UUID NOT NULL,
    inscrite_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    retiree_le TIMESTAMPTZ,
    retiree_par UUID,
    CONSTRAINT eva_rattrapage_inscr_constat_chk
        CHECK ((constat IS NULL) = (constate_par IS NULL) AND (constat IS NULL) = (constate_le IS NULL)),
    CONSTRAINT eva_rattrapage_inscr_retrait_chk CHECK ((retiree_le IS NULL) = (retiree_par IS NULL)),
    -- Un constat est un fait : une inscription constatée ne se retire pas, une inscription retirée ne se constate pas.
    CONSTRAINT eva_rattrapage_inscr_constat_retrait_chk CHECK (constat IS NULL OR retiree_le IS NULL),
    CONSTRAINT eva_rattrapage_inscr_seance_fk FOREIGN KEY (seance_id, etablissement_id)
        REFERENCES public.eva_rattrapage_seance (id, etablissement_id),
    CONSTRAINT eva_rattrapage_inscr_rattrapage_fk FOREIGN KEY (rattrapage_id, etablissement_id)
        REFERENCES public.eva_rattrapage (id, etablissement_id)
);
-- Une convocation n'a qu'une inscription active.
CREATE UNIQUE INDEX IF NOT EXISTS eva_rattrapage_inscr_active_uq
    ON public.eva_rattrapage_inscription (etablissement_id, rattrapage_id) WHERE retiree_le IS NULL;
CREATE INDEX IF NOT EXISTS eva_rattrapage_inscr_seance_idx
    ON public.eva_rattrapage_inscription (etablissement_id, seance_id);

CREATE OR REPLACE FUNCTION ent_trg_eva_rattrapage_inscription() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'eva_rattrapage_inscription : suppression physique interdite, retirer l''inscription'
            USING ERRCODE = '23514';
    END IF;
    IF TG_OP = 'INSERT' THEN
        IF NEW.constat IS NOT NULL OR NEW.retiree_le IS NOT NULL THEN
            RAISE EXCEPTION 'eva_rattrapage_inscription : une inscription naît active et sans constat' USING ERRCODE = '23514';
        END IF;
        RETURN NEW;
    END IF;
    IF NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.seance_id IS DISTINCT FROM OLD.seance_id OR NEW.rattrapage_id IS DISTINCT FROM OLD.rattrapage_id
       OR NEW.inscrite_par IS DISTINCT FROM OLD.inscrite_par OR NEW.inscrite_le IS DISTINCT FROM OLD.inscrite_le THEN
        RAISE EXCEPTION 'eva_rattrapage_inscription : séance, convocation et origine ne changent pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.retiree_le IS NOT NULL THEN
        RAISE EXCEPTION 'eva_rattrapage_inscription : inscription retirée' USING ERRCODE = '23514';
    END IF;
    IF OLD.constat IS NOT NULL THEN
        RAISE EXCEPTION 'eva_rattrapage_inscription : le constat du surveillant ne change plus' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;
DROP TRIGGER IF EXISTS eva_rattrapage_inscription_garde ON public.eva_rattrapage_inscription;
CREATE TRIGGER eva_rattrapage_inscription_garde BEFORE INSERT OR UPDATE OR DELETE ON public.eva_rattrapage_inscription
    FOR EACH ROW EXECUTE FUNCTION ent_trg_eva_rattrapage_inscription();
DROP TRIGGER IF EXISTS eva_rattrapage_inscription_vidage ON public.eva_rattrapage_inscription;
CREATE TRIGGER eva_rattrapage_inscription_vidage BEFORE TRUNCATE ON public.eva_rattrapage_inscription
    FOR EACH STATEMENT EXECUTE FUNCTION ent_trg_eva_ajout_seul();

-- ── Sujets ───────────────────────────────────────────────────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS public.eva_sujet (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    evaluation_id UUID NOT NULL,
    genre TEXT NOT NULL CHECK (genre IN ('commun', 'adapte', 'rattrapage')),
    nom TEXT NOT NULL CHECK (char_length(btrim(nom)) BETWEEN 1 AND 255),
    mime_type TEXT NOT NULL,
    taille_octets BIGINT NOT NULL CHECK (taille_octets > 0),
    storage_key TEXT NOT NULL,
    depose_par UUID NOT NULL,
    depose_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    retire_le TIMESTAMPTZ,
    retire_par UUID,
    CONSTRAINT eva_sujet_retrait_chk CHECK ((retire_le IS NULL) = (retire_par IS NULL)),
    CONSTRAINT eva_sujet_id_etab_uq UNIQUE (id, etablissement_id),
    CONSTRAINT eva_sujet_eval_fk FOREIGN KEY (evaluation_id, etablissement_id)
        REFERENCES public.eva_evaluation (id, etablissement_id)
);
CREATE INDEX IF NOT EXISTS eva_sujet_eval_idx ON public.eva_sujet (etablissement_id, evaluation_id);

-- Élèves destinataires d'un sujet adapté (ajout seul : un sujet mal destiné se retire et se redépose).
CREATE TABLE IF NOT EXISTS public.eva_sujet_eleve (
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    sujet_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (sujet_id, eleve_id),
    CONSTRAINT eva_sujet_eleve_sujet_fk FOREIGN KEY (sujet_id, etablissement_id)
        REFERENCES public.eva_sujet (id, etablissement_id),
    CONSTRAINT eva_sujet_eleve_eleve_fk FOREIGN KEY (eleve_id, etablissement_id)
        REFERENCES public.ent_eleve (id, etablissement_id)
);
CREATE INDEX IF NOT EXISTS eva_sujet_eleve_eleve_idx ON public.eva_sujet_eleve (etablissement_id, eleve_id);

-- Un sujet ne change que par son retrait (une fois) ; jamais supprimé.
CREATE OR REPLACE FUNCTION ent_trg_eva_sujet() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'eva_sujet : suppression physique interdite, retirer le sujet' USING ERRCODE = '23514';
    END IF;
    IF TG_OP = 'INSERT' THEN
        IF NEW.retire_le IS NOT NULL THEN
            RAISE EXCEPTION 'eva_sujet : un sujet naît non retiré' USING ERRCODE = '23514';
        END IF;
        RETURN NEW;
    END IF;
    IF OLD.retire_le IS NOT NULL THEN
        RAISE EXCEPTION 'eva_sujet : sujet déjà retiré' USING ERRCODE = '23514';
    END IF;
    IF NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.evaluation_id IS DISTINCT FROM OLD.evaluation_id OR NEW.genre IS DISTINCT FROM OLD.genre
       OR NEW.nom IS DISTINCT FROM OLD.nom OR NEW.mime_type IS DISTINCT FROM OLD.mime_type
       OR NEW.taille_octets IS DISTINCT FROM OLD.taille_octets OR NEW.storage_key IS DISTINCT FROM OLD.storage_key
       OR NEW.depose_par IS DISTINCT FROM OLD.depose_par OR NEW.depose_le IS DISTINCT FROM OLD.depose_le THEN
        RAISE EXCEPTION 'eva_sujet : seul le retrait modifie un sujet' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;
DROP TRIGGER IF EXISTS eva_sujet_garde ON public.eva_sujet;
CREATE TRIGGER eva_sujet_garde BEFORE INSERT OR UPDATE OR DELETE ON public.eva_sujet
    FOR EACH ROW EXECUTE FUNCTION ent_trg_eva_sujet();
DROP TRIGGER IF EXISTS eva_sujet_vidage ON public.eva_sujet;
CREATE TRIGGER eva_sujet_vidage BEFORE TRUNCATE ON public.eva_sujet
    FOR EACH STATEMENT EXECUTE FUNCTION ent_trg_eva_ajout_seul();

DROP TRIGGER IF EXISTS eva_sujet_eleve_ajout_seul ON public.eva_sujet_eleve;
CREATE TRIGGER eva_sujet_eleve_ajout_seul BEFORE UPDATE OR DELETE ON public.eva_sujet_eleve
    FOR EACH ROW EXECUTE FUNCTION ent_trg_eva_ajout_seul();
DROP TRIGGER IF EXISTS eva_sujet_eleve_vidage ON public.eva_sujet_eleve;
CREATE TRIGGER eva_sujet_eleve_vidage BEFORE TRUNCATE ON public.eva_sujet_eleve
    FOR EACH STATEMENT EXECUTE FUNCTION ent_trg_eva_ajout_seul();

-- ── Partage d'un sujet avec l'AESH d'un élève (EVA-267) ─────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS public.eva_sujet_partage (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    sujet_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    aesh_user_id UUID NOT NULL,
    partage_par UUID NOT NULL,
    partage_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    retire_le TIMESTAMPTZ,
    retire_par UUID,
    CONSTRAINT eva_sujet_partage_retrait_chk CHECK ((retire_le IS NULL) = (retire_par IS NULL)),
    CONSTRAINT eva_sujet_partage_sujet_fk FOREIGN KEY (sujet_id, etablissement_id)
        REFERENCES public.eva_sujet (id, etablissement_id),
    CONSTRAINT eva_sujet_partage_eleve_fk FOREIGN KEY (eleve_id, etablissement_id)
        REFERENCES public.ent_eleve (id, etablissement_id)
);
CREATE UNIQUE INDEX IF NOT EXISTS eva_sujet_partage_actif_uq
    ON public.eva_sujet_partage (etablissement_id, sujet_id, eleve_id, aesh_user_id) WHERE retire_le IS NULL;
CREATE INDEX IF NOT EXISTS eva_sujet_partage_aesh_idx ON public.eva_sujet_partage (etablissement_id, aesh_user_id);

CREATE OR REPLACE FUNCTION ent_trg_eva_sujet_partage() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'eva_sujet_partage : suppression physique interdite, retirer le partage' USING ERRCODE = '23514';
    END IF;
    IF TG_OP = 'INSERT' THEN
        IF NEW.retire_le IS NOT NULL THEN
            RAISE EXCEPTION 'eva_sujet_partage : un partage naît actif' USING ERRCODE = '23514';
        END IF;
        RETURN NEW;
    END IF;
    IF OLD.retire_le IS NOT NULL THEN
        RAISE EXCEPTION 'eva_sujet_partage : partage déjà retiré' USING ERRCODE = '23514';
    END IF;
    IF NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.sujet_id IS DISTINCT FROM OLD.sujet_id OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id
       OR NEW.aesh_user_id IS DISTINCT FROM OLD.aesh_user_id OR NEW.partage_par IS DISTINCT FROM OLD.partage_par
       OR NEW.partage_le IS DISTINCT FROM OLD.partage_le THEN
        RAISE EXCEPTION 'eva_sujet_partage : seul le retrait modifie un partage' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;
DROP TRIGGER IF EXISTS eva_sujet_partage_garde ON public.eva_sujet_partage;
CREATE TRIGGER eva_sujet_partage_garde BEFORE INSERT OR UPDATE OR DELETE ON public.eva_sujet_partage
    FOR EACH ROW EXECUTE FUNCTION ent_trg_eva_sujet_partage();
DROP TRIGGER IF EXISTS eva_sujet_partage_vidage ON public.eva_sujet_partage;
CREATE TRIGGER eva_sujet_partage_vidage BEFORE TRUNCATE ON public.eva_sujet_partage
    FOR EACH STATEMENT EXECUTE FUNCTION ent_trg_eva_ajout_seul();

SELECT ent_rls_poser(ARRAY['eva_rattrapage_seance', 'eva_rattrapage_inscription', 'eva_sujet', 'eva_sujet_eleve',
                           'eva_sujet_partage']);
