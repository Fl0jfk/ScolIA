-- 2860 — Socle 47, lot P1 : réglages des indicateurs, valeurs figées (ajout seul), journal de lecture.
--
-- Un indicateur est un agrégat (R-PI1) : aucune colonne ne désigne une personne. Une valeur masquée (petit effectif)
-- ne conserve PAS le nombre (R-PI2) ; une valeur ne se modifie ni ne se supprime, une correction est une nouvelle
-- version (R-PI7). Règle 38 : fin de tableau MIGRATIONS ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_pilotage_indicateur (
    etablissement_id  UUID NOT NULL,
    code              TEXT NOT NULL,
    actif             BOOLEAN NOT NULL DEFAULT true,
    seuil             INTEGER,
    modifie_le        TIMESTAMPTZ NOT NULL DEFAULT now(),
    cree_le           TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (etablissement_id, code),
    CONSTRAINT ent_pilotage_indicateur_seuil_chk CHECK (seuil IS NULL OR seuil >= 5)
);

CREATE TABLE IF NOT EXISTS public.ent_pilotage_valeur (
    id                UUID PRIMARY KEY,
    etablissement_id  UUID NOT NULL,
    indicateur        TEXT NOT NULL,
    perimetre_type    TEXT NOT NULL,
    perimetre_id      UUID,
    periode_debut     DATE NOT NULL,
    periode_fin       DATE NOT NULL,
    version           INTEGER NOT NULL DEFAULT 1,
    valeur            NUMERIC,
    effectif          INTEGER NOT NULL,
    masquee           BOOLEAN NOT NULL,
    raison_masque     TEXT,
    calcule_le        TIMESTAMPTZ NOT NULL DEFAULT now(),
    cree_le           TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_pilotage_valeur_perimetre_chk CHECK (perimetre_type IN ('etablissement', 'niveau', 'classe', 'groupe')),
    CONSTRAINT ent_pilotage_valeur_perimetre_id_chk CHECK ((perimetre_type = 'etablissement') = (perimetre_id IS NULL)),
    CONSTRAINT ent_pilotage_valeur_periode_chk CHECK (periode_fin >= periode_debut),
    CONSTRAINT ent_pilotage_valeur_effectif_chk CHECK (effectif >= 0 AND version >= 1),
    -- Le masquage est fait à l'écriture : une valeur masquée ne garde aucun nombre.
    CONSTRAINT ent_pilotage_valeur_masque_chk CHECK ((masquee AND valeur IS NULL AND raison_masque IS NOT NULL)
                                                      OR (NOT masquee AND valeur IS NOT NULL AND raison_masque IS NULL))
);

CREATE UNIQUE INDEX IF NOT EXISTS ent_pilotage_valeur_version_uq
    ON public.ent_pilotage_valeur (etablissement_id, indicateur, perimetre_type,
                                   COALESCE(perimetre_id, '00000000-0000-0000-0000-000000000000'::uuid),
                                   periode_debut, periode_fin, version);

CREATE TABLE IF NOT EXISTS public.ent_pilotage_journal (
    id                UUID PRIMARY KEY,
    etablissement_id  UUID NOT NULL,
    acteur_user_id    UUID NOT NULL,
    indicateur        TEXT NOT NULL,
    perimetre_type    TEXT NOT NULL,
    cree_le           TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE OR REPLACE FUNCTION public.ent_pilotage_ajout_seul() RETURNS trigger
LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION '% est en ajout seul (% interdit) : corriger par une nouvelle version', TG_TABLE_NAME, TG_OP
        USING ERRCODE = '42501';
END
$$;

DROP TRIGGER IF EXISTS ent_pilotage_valeur_ajout_seul ON public.ent_pilotage_valeur;
CREATE TRIGGER ent_pilotage_valeur_ajout_seul
    BEFORE UPDATE OR DELETE ON public.ent_pilotage_valeur
    FOR EACH ROW EXECUTE FUNCTION public.ent_pilotage_ajout_seul();
DROP TRIGGER IF EXISTS ent_pilotage_journal_ajout_seul ON public.ent_pilotage_journal;
CREATE TRIGGER ent_pilotage_journal_ajout_seul
    BEFORE UPDATE OR DELETE ON public.ent_pilotage_journal
    FOR EACH ROW EXECUTE FUNCTION public.ent_pilotage_ajout_seul();

SELECT ent_rls_poser(ARRAY['ent_pilotage_indicateur', 'ent_pilotage_valeur', 'ent_pilotage_journal']);
