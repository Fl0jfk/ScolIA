-- 715 — Socle 27, palier G9 : questionnaire pré-rempli, AIPD assistée, revue annuelle, rapport annuel.
-- Réf. : 27_RGPD_ARCHIVES.md §8.9, §14.7 (RGP-200, RGP-205 à RGP-209), §14.1 (RGP-116, RGP-117), §14.9 (RGP-237,
-- RGP-239), §17.1. Numéro attribué par le coordinateur (la conception réservait 2552) ; additive et rejouable,
-- sans JSON, sans tableau, sans BYTEA (D-036, E1–E14). Règle 38 : en FIN du tableau de `migrate.rs` ; chaque
-- fonction créée ici porte `SET search_path = pg_catalog, public, pg_temp` et qualifie ses relations `public.`.
--
-- * `rgp_questionnaire_reponse` : une ligne par question **déclarée** par l'établissement (ce que ScolIA sait
--   déjà n'y est jamais écrit : il est recalculé). Une seule colonne typée remplie selon la question.
-- * `rgp_aipd` : versions de l'AIPD. Au plus un brouillon par établissement ; une version validée, remplacée ou
--   à revoir est figée (critères compris). L'empreinte SHA-256 des critères sert à détecter le changement
--   (RGP-209) sans copier de donnée.
-- * `rgp_aipd_critere` : les critères de la liste CNIL / lignes directrices du CEPD, déduits des faits ou déclarés.
-- * `rgp_aipd_traitement` : fiches du registre couvertes par l'AIPD (RGP-117).
-- * `rgp_revue_annuelle` + `rgp_revue_annuelle_point` : la revue annuelle (RGP-237), une par année scolaire.
-- Écart à la conception : `rgp_aipd.document_id` (instantané PDF du socle 7) est reporté, comme en G2.

CREATE TABLE IF NOT EXISTS rgp_questionnaire_reponse (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    question_code TEXT NOT NULL CHECK (question_code ~ '^[a-z][a-z0-9_]{1,59}$'),
    valeur_code TEXT CHECK (valeur_code IS NULL OR valeur_code ~ '^[a-z][a-z0-9_]{0,39}$'),
    valeur_texte TEXT CHECK (valeur_texte IS NULL OR length(btrim(valeur_texte)) BETWEEN 1 AND 2000),
    valeur_nombre INTEGER CHECK (valeur_nombre IS NULL OR valeur_nombre BETWEEN 0 AND 1000000),
    repondu_par_compte_id UUID NOT NULL REFERENCES ent_user (id),
    repondu_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT rgp_questionnaire_reponse_uq UNIQUE (etablissement_id, question_code),
    -- Exactement une valeur typée (§17.1).
    CONSTRAINT rgp_questionnaire_reponse_une_valeur CHECK (
        (valeur_code IS NOT NULL)::int + (valeur_texte IS NOT NULL)::int + (valeur_nombre IS NOT NULL)::int = 1)
);

CREATE TABLE IF NOT EXISTS rgp_aipd (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    version INTEGER NOT NULL CHECK (version >= 1),
    etat TEXT NOT NULL DEFAULT 'brouillon' CHECK (etat IN ('brouillon', 'validee', 'a_revoir', 'remplacee')),
    empreinte_criteres TEXT NOT NULL CHECK (empreinte_criteres ~ '^[0-9a-f]{64}$'),
    -- Mesures complémentaires propres à l'établissement (les mesures de la plateforme sont générées).
    mesures_locales TEXT CHECK (mesures_locales IS NULL OR length(btrim(mesures_locales)) BETWEEN 1 AND 4000),
    redige_par_compte_id UUID NOT NULL REFERENCES ent_user (id),
    valide_par_compte_id UUID REFERENCES ent_user (id),
    valide_le TIMESTAMPTZ,
    -- Motif de la mise « à revoir » (code neutre : `criteres_changes`, `module_active`, ...).
    a_revoir_motif TEXT CHECK (a_revoir_motif IS NULL OR a_revoir_motif ~ '^[a-z][a-z0-9_]{1,59}$'),
    a_revoir_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT rgp_aipd_version_uq UNIQUE (etablissement_id, version),
    CONSTRAINT rgp_aipd_id_etab_uq UNIQUE (etablissement_id, id),
    CONSTRAINT rgp_aipd_validation_coherente CHECK (
        (etat = 'brouillon') = (valide_le IS NULL) AND (valide_le IS NULL) = (valide_par_compte_id IS NULL)),
    CONSTRAINT rgp_aipd_revoir_coherent CHECK (
        (a_revoir_le IS NULL) = (a_revoir_motif IS NULL) AND (etat <> 'a_revoir' OR a_revoir_le IS NOT NULL))
);
-- Au plus un brouillon, et au plus une version « en vigueur » (validée ou à revoir) par établissement.
CREATE UNIQUE INDEX IF NOT EXISTS rgp_aipd_un_brouillon_uq
    ON rgp_aipd (etablissement_id) WHERE etat = 'brouillon';
CREATE UNIQUE INDEX IF NOT EXISTS rgp_aipd_une_en_vigueur_uq
    ON rgp_aipd (etablissement_id) WHERE etat IN ('validee', 'a_revoir');

CREATE TABLE IF NOT EXISTS rgp_aipd_critere (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    aipd_id UUID NOT NULL,
    critere_code TEXT NOT NULL CHECK (critere_code ~ '^[a-z][a-z0-9_]{1,59}$'),
    rempli BOOLEAN NOT NULL,
    source TEXT NOT NULL CHECK (source IN ('deduit', 'declare', 'a_declarer')),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT rgp_aipd_critere_uq UNIQUE (aipd_id, critere_code),
    CONSTRAINT rgp_aipd_critere_fk FOREIGN KEY (etablissement_id, aipd_id)
        REFERENCES rgp_aipd (etablissement_id, id)
);

CREATE TABLE IF NOT EXISTS rgp_aipd_traitement (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    aipd_id UUID NOT NULL,
    traitement_id UUID NOT NULL,
    lie_par_compte_id UUID NOT NULL REFERENCES ent_user (id),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT rgp_aipd_traitement_uq UNIQUE (aipd_id, traitement_id),
    CONSTRAINT rgp_aipd_traitement_aipd_fk FOREIGN KEY (etablissement_id, aipd_id)
        REFERENCES rgp_aipd (etablissement_id, id),
    CONSTRAINT rgp_aipd_traitement_fiche_fk FOREIGN KEY (etablissement_id, traitement_id)
        REFERENCES rgp_traitement (etablissement_id, id)
);

-- Une AIPD qui n'est plus un brouillon est figée : seuls l'état (validée → à revoir → remplacée, jamais en arrière),
-- le motif de revue et `modifie_le` bougent ; ses critères, son rédacteur et ses fiches liées ne changent plus. Aucune
-- version ne se supprime.
CREATE OR REPLACE FUNCTION rgp_aipd_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'rgp_aipd : suppression interdite' USING ERRCODE = '42501';
    END IF;
    IF NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.version IS DISTINCT FROM OLD.version
       OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'rgp_aipd : établissement, version et date de création sont figés' USING ERRCODE = '42501';
    END IF;
    IF OLD.etat <> 'brouillon' AND (
           NEW.empreinte_criteres IS DISTINCT FROM OLD.empreinte_criteres
        OR NEW.mesures_locales IS DISTINCT FROM OLD.mesures_locales
        OR NEW.redige_par_compte_id IS DISTINCT FROM OLD.redige_par_compte_id
        OR NEW.valide_le IS DISTINCT FROM OLD.valide_le
        OR NEW.valide_par_compte_id IS DISTINCT FROM OLD.valide_par_compte_id
        OR NEW.etat = 'brouillon'
        -- Contre-revue G9, M3 : une version « à revoir » ne redevient jamais « validée » sans nouvelle validation
        -- (qui crée une nouvelle version) ; l'ordre est validée → à revoir → remplacée.
        OR (OLD.etat = 'a_revoir' AND NEW.etat = 'validee')
        OR (OLD.etat = 'remplacee' AND NEW.etat <> 'remplacee')) THEN
        RAISE EXCEPTION 'rgp_aipd : une version validée est figée' USING ERRCODE = '42501';
    END IF;
    RETURN NEW;
END
$$;
DROP TRIGGER IF EXISTS rgp_aipd_garde_trg ON rgp_aipd;
CREATE TRIGGER rgp_aipd_garde_trg
    BEFORE UPDATE OR DELETE ON rgp_aipd
    FOR EACH ROW EXECUTE FUNCTION rgp_aipd_garde();

-- Critères et fiches liées : modifiables seulement tant que leur AIPD est un brouillon.
CREATE OR REPLACE FUNCTION rgp_aipd_enfant_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp AS $$
DECLARE
    v_etat TEXT;
    v_aipd UUID;
BEGIN
    IF TG_OP = 'INSERT' THEN
        v_aipd := NEW.aipd_id;
    ELSE
        v_aipd := OLD.aipd_id;
    END IF;
    SELECT a.etat INTO v_etat FROM public.rgp_aipd a WHERE a.id = v_aipd;
    IF v_etat IS DISTINCT FROM 'brouillon' THEN
        RAISE EXCEPTION '% : l''AIPD n''est plus un brouillon', TG_TABLE_NAME USING ERRCODE = '42501';
    END IF;
    IF TG_OP = 'DELETE' THEN
        RETURN OLD;
    END IF;
    IF TG_OP = 'UPDATE' AND NEW.aipd_id IS DISTINCT FROM OLD.aipd_id THEN
        RAISE EXCEPTION '% : rattachement figé', TG_TABLE_NAME USING ERRCODE = '42501';
    END IF;
    RETURN NEW;
END
$$;
DROP TRIGGER IF EXISTS rgp_aipd_critere_garde_trg ON rgp_aipd_critere;
CREATE TRIGGER rgp_aipd_critere_garde_trg
    BEFORE INSERT OR UPDATE OR DELETE ON rgp_aipd_critere
    FOR EACH ROW EXECUTE FUNCTION rgp_aipd_enfant_garde();
DROP TRIGGER IF EXISTS rgp_aipd_traitement_garde_trg ON rgp_aipd_traitement;
CREATE TRIGGER rgp_aipd_traitement_garde_trg
    BEFORE INSERT OR UPDATE OR DELETE ON rgp_aipd_traitement
    FOR EACH ROW EXECUTE FUNCTION rgp_aipd_enfant_garde();

-- Revue annuelle (RGP-237) : une par année scolaire (année de la rentrée), figée une fois enregistrée.
CREATE TABLE IF NOT EXISTS rgp_revue_annuelle (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    annee_scolaire INTEGER NOT NULL CHECK (annee_scolaire BETWEEN 2000 AND 2999),
    observations TEXT CHECK (observations IS NULL OR length(btrim(observations)) BETWEEN 1 AND 4000),
    faite_par_compte_id UUID NOT NULL REFERENCES ent_user (id),
    faite_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT rgp_revue_annuelle_uq UNIQUE (etablissement_id, annee_scolaire),
    CONSTRAINT rgp_revue_annuelle_id_etab_uq UNIQUE (etablissement_id, id)
);

CREATE TABLE IF NOT EXISTS rgp_revue_annuelle_point (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    revue_id UUID NOT NULL,
    point_code TEXT NOT NULL CHECK (point_code IN ('habilitations', 'regles_conservation', 'soustraitants', 'aipd')),
    constat TEXT NOT NULL CHECK (constat IN ('revu_sans_suite', 'suite_a_donner')),
    commentaire TEXT CHECK (commentaire IS NULL OR length(btrim(commentaire)) BETWEEN 3 AND 2000),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT rgp_revue_annuelle_point_uq UNIQUE (revue_id, point_code),
    CONSTRAINT rgp_revue_annuelle_point_fk FOREIGN KEY (etablissement_id, revue_id)
        REFERENCES rgp_revue_annuelle (etablissement_id, id),
    -- Une suite à donner se dit : le commentaire est exigé.
    CONSTRAINT rgp_revue_annuelle_point_suite CHECK (constat <> 'suite_a_donner' OR commentaire IS NOT NULL)
);

-- La revue enregistrée est un constat daté : ni modifiée, ni supprimée.
CREATE OR REPLACE FUNCTION rgp_revue_annuelle_figee() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION '% : la revue annuelle enregistrée est figée (% interdit)', TG_TABLE_NAME, TG_OP
        USING ERRCODE = '42501';
END
$$;
DROP TRIGGER IF EXISTS rgp_revue_annuelle_figee_trg ON rgp_revue_annuelle;
CREATE TRIGGER rgp_revue_annuelle_figee_trg
    BEFORE UPDATE OR DELETE ON rgp_revue_annuelle
    FOR EACH ROW EXECUTE FUNCTION rgp_revue_annuelle_figee();
DROP TRIGGER IF EXISTS rgp_revue_annuelle_point_figee_trg ON rgp_revue_annuelle_point;
CREATE TRIGGER rgp_revue_annuelle_point_figee_trg
    BEFORE UPDATE OR DELETE ON rgp_revue_annuelle_point
    FOR EACH ROW EXECUTE FUNCTION rgp_revue_annuelle_figee();

SELECT ent_rls_poser(ARRAY[
    'rgp_questionnaire_reponse',
    'rgp_aipd',
    'rgp_aipd_critere',
    'rgp_aipd_traitement',
    'rgp_revue_annuelle',
    'rgp_revue_annuelle_point']);
