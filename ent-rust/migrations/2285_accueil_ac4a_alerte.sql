-- Socle 14 (accueil, sorties et sûreté), lot AC4a « alerte de mise en sûreté et appel d'urgence » — migration 2285 (plage 2280–2299).
-- Réf. : docs/socles/14_ACCUEIL_SURETE.md §5 (R-AC9 à R-AC13) ; livraison : docs/socles/14_ACCUEIL_SURETE_AC4A_LIVRAISON.md.
--
-- Contenu :
--   1. `ent_accueil_alerte` : une alerte de mise en sûreté (confinement, évacuation, intrusion), réelle ou d'exercice.
--      Une seule alerte ouverte à la fois par établissement (index unique partiel). Elle ne se supprime jamais ; seule la
--      levée (une fois) la modifie ;
--   2. `ent_accueil_alerte_appel` : l'appel d'urgence d'un adulte (effectif de son groupe, manquants, blessés, besoin).
--      Ajout seul : un nouveau signalement du même adulte remplace le précédent à la lecture, sans effacer l'ancien ;
--   3. `ent_accueil_alerte_manquant` : les élèves manquants signalés par un appel (identifiants seulement, aucun nom) ;
--   4. le journal des lectures d'AC0 accepte l'objet « alerte ».
--
-- Aucune colonne JSON (D-036), aucun BYTEA (E5). Additive et rejouable (E8). Relations qualifiées `public.`.

-- ───────────────────────── 1. Alertes ─────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_accueil_alerte (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    type TEXT NOT NULL,
    -- Exercice (vrai) ou événement réel (faux) : la consigne d'un exercice commence par « EXERCICE ».
    exercice BOOLEAN NOT NULL,
    -- Consigne officielle montrée à tous (texte fixe selon le type) ; précision facultative de la direction.
    consigne TEXT NOT NULL,
    precision_texte TEXT,
    declenchee_le TIMESTAMPTZ NOT NULL,
    declenchee_par UUID NOT NULL REFERENCES public.ent_user (id),
    levee_le TIMESTAMPTZ,
    levee_par UUID REFERENCES public.ent_user (id),
    -- Bilan court à la levée (sans nom) : déroulé, difficultés. Sert de compte rendu d'exercice (AC5).
    bilan TEXT,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_accueil_alerte_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_accueil_alerte_type_chk CHECK (type IN ('confinement', 'evacuation', 'intrusion')),
    CONSTRAINT ent_accueil_alerte_consigne_chk CHECK (char_length(btrim(consigne)) BETWEEN 1 AND 400),
    CONSTRAINT ent_accueil_alerte_precision_chk CHECK (
        precision_texte IS NULL OR char_length(btrim(precision_texte)) BETWEEN 1 AND 200),
    CONSTRAINT ent_accueil_alerte_bilan_chk CHECK (bilan IS NULL OR char_length(btrim(bilan)) BETWEEN 1 AND 2000),
    CONSTRAINT ent_accueil_alerte_levee_chk CHECK (
        (levee_le IS NULL) = (levee_par IS NULL) AND (levee_le IS NOT NULL OR bilan IS NULL)
        AND (levee_le IS NULL OR levee_le >= declenchee_le))
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_accueil_alerte_ouverte_uq
    ON public.ent_accueil_alerte (etablissement_id) WHERE levee_le IS NULL;
CREATE INDEX IF NOT EXISTS ent_accueil_alerte_date_idx
    ON public.ent_accueil_alerte (etablissement_id, declenchee_le DESC);

-- ───────────────────────── 2. Appels d'urgence ─────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_accueil_alerte_appel (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    alerte_id UUID NOT NULL,
    user_id UUID NOT NULL REFERENCES public.ent_user (id),
    -- Où se trouve le groupe (« 4e B, salle 12 ») : libre et court, jamais un nom de personne.
    lieu TEXT NOT NULL,
    nb_presents SMALLINT NOT NULL,
    nb_manquants SMALLINT NOT NULL,
    nb_blesses SMALLINT NOT NULL DEFAULT 0,
    besoin TEXT NOT NULL DEFAULT 'rien',
    signale_le TIMESTAMPTZ NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_accueil_alerte_appel_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_accueil_alerte_appel_alerte_fk FOREIGN KEY (etablissement_id, alerte_id)
        REFERENCES public.ent_accueil_alerte (etablissement_id, id),
    CONSTRAINT ent_accueil_alerte_appel_lieu_chk CHECK (char_length(btrim(lieu)) BETWEEN 1 AND 80),
    CONSTRAINT ent_accueil_alerte_appel_nb_chk CHECK (
        nb_presents BETWEEN 0 AND 500 AND nb_manquants BETWEEN 0 AND 500 AND nb_blesses BETWEEN 0 AND 500),
    CONSTRAINT ent_accueil_alerte_appel_besoin_chk CHECK (besoin IN ('rien', 'aide', 'secours'))
);
CREATE INDEX IF NOT EXISTS ent_accueil_alerte_appel_idx
    ON public.ent_accueil_alerte_appel (etablissement_id, alerte_id, user_id, signale_le DESC);

-- ───────────────────────── 3. Élèves manquants d'un appel ─────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_accueil_alerte_manquant (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    appel_id UUID NOT NULL,
    eleve_id UUID NOT NULL REFERENCES public.ent_eleve (id),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_accueil_alerte_manquant_appel_fk FOREIGN KEY (etablissement_id, appel_id)
        REFERENCES public.ent_accueil_alerte_appel (etablissement_id, id),
    CONSTRAINT ent_accueil_alerte_manquant_uq UNIQUE (appel_id, eleve_id)
);

-- ───────────────────────── 4. Journal des lectures : objet « alerte » ─────────────────────────
ALTER TABLE public.ent_accueil_lecture DROP CONSTRAINT IF EXISTS ent_accueil_lecture_objet_check;
ALTER TABLE public.ent_accueil_lecture DROP CONSTRAINT IF EXISTS ent_accueil_lecture_objet_chk;
ALTER TABLE public.ent_accueil_lecture ADD CONSTRAINT ent_accueil_lecture_objet_chk
    CHECK (objet IN ('presents', 'registre', 'alerte'));

-- ───────────────────────── 5. Gardes ─────────────────────────
CREATE OR REPLACE FUNCTION public.ent_accueil_alerte_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_accueil_alerte : une alerte ne se supprime pas (R-AC10)' USING ERRCODE = '42501';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.type, NEW.exercice, NEW.consigne, NEW.precision_texte, NEW.declenchee_le,
        NEW.declenchee_par, NEW.cree_le)
       IS DISTINCT FROM
       (OLD.id, OLD.etablissement_id, OLD.type, OLD.exercice, OLD.consigne, OLD.precision_texte, OLD.declenchee_le,
        OLD.declenchee_par, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_accueil_alerte : seule la levée modifie une alerte (R-AC10)' USING ERRCODE = '42501';
    END IF;
    IF OLD.levee_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_accueil_alerte : l''alerte est déjà levée (R-AC10)' USING ERRCODE = '42501';
    END IF;
    RETURN NEW;
END
$$;

DROP TRIGGER IF EXISTS ent_accueil_alerte_garde ON public.ent_accueil_alerte;
CREATE TRIGGER ent_accueil_alerte_garde BEFORE UPDATE OR DELETE ON public.ent_accueil_alerte
    FOR EACH ROW EXECUTE FUNCTION public.ent_accueil_alerte_garde();

DROP TRIGGER IF EXISTS ent_accueil_alerte_appel_ajout_seul ON public.ent_accueil_alerte_appel;
CREATE TRIGGER ent_accueil_alerte_appel_ajout_seul BEFORE UPDATE OR DELETE ON public.ent_accueil_alerte_appel
    FOR EACH ROW EXECUTE FUNCTION public.ent_accueil_ajout_seul();
DROP TRIGGER IF EXISTS ent_accueil_alerte_manquant_ajout_seul ON public.ent_accueil_alerte_manquant;
CREATE TRIGGER ent_accueil_alerte_manquant_ajout_seul BEFORE UPDATE OR DELETE ON public.ent_accueil_alerte_manquant
    FOR EACH ROW EXECUTE FUNCTION public.ent_accueil_ajout_seul();

DO $$
DECLARE
    t TEXT;
BEGIN
    FOREACH t IN ARRAY ARRAY['ent_accueil_alerte', 'ent_accueil_alerte_appel', 'ent_accueil_alerte_manquant']
    LOOP
        EXECUTE format('DROP TRIGGER IF EXISTS %I ON public.%I', t || '_sans_truncate', t);
        EXECUTE format('CREATE TRIGGER %I BEFORE TRUNCATE ON public.%I FOR EACH STATEMENT '
                       'EXECUTE FUNCTION public.ent_accueil_ajout_seul()', t || '_sans_truncate', t);
    END LOOP;
END
$$;

SELECT public.ent_rls_poser(ARRAY['ent_accueil_alerte', 'ent_accueil_alerte_appel', 'ent_accueil_alerte_manquant']);
