-- Socle 41 (internat), palier I5 « Sécurité de nuit » — migration 710 (plage 710–719 confiée au palier par le
-- coordinateur ; la plage 2830–2839 du socle 41 est en partie consommée par les suites d'I4).
-- Réf. : docs/socles/41_INTERNAT.md §5.5, §12.1, §19.8 (INT-196 à INT-199), §20 (R-IT27, R-IT28), §24 ;
-- livraison : docs/socles/41_INTERNAT_I5_LIVRAISON.md.
--
-- Contenu :
--   1. `ent_internat_exercice` : exercices d'évacuation ou de confinement (et alertes réelles) tracés par bâtiment
--      d'hébergement, en AJOUT SEUL ; une erreur se corrige par une ligne qui en remplace une autre (motif obligatoire) ;
--   2. `ent_internat_exercice_rappel` : rappels « exercice à faire » déjà émis (une fois par bâtiment, année et motif).
--
-- Les présents de nuit, la liste imprimée et la fiche de nuit sont CALCULÉS (aucune table) ; leurs lectures se
-- journalisent dans `ent_internat_lecture_sensible` sous les objets existants `presents`, `fiche_nuit` et `registre`
-- (la contrainte de 2824 / 2826 n'est pas élargie : elle est recréée par 2826 à chaque rejeu).
-- Aucune fonction nouvelle (les déclencheurs réutilisent `ent_internat_i2_ajout_seul` et `ent_internat_sans_truncate`
-- de 2824). Aucune colonne JSON (D-036), aucun BYTEA (E5), aucune donnée de santé (R-IT6). Additive et rejouable (E8).

-- Pas de `SET search_path` de session ici : il resterait posé sur la connexion du pool et ferait créer les tables des
-- migrations suivantes dans `pg_catalog`. Les relations sont qualifiées `public.`.

-- ───────────────────────── 1. Exercices de nuit (INT-197, R-IT28) ─────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_internat_exercice (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    batiment_id UUID NOT NULL,
    type TEXT NOT NULL,
    -- Instant du déclenchement (heure du geste, jamais dans le futur : contrôlé par le service).
    a TIMESTAMPTZ NOT NULL,
    -- Calculé par le service depuis l'heure murale de l'établissement (de 21 h à 7 h).
    de_nuit BOOLEAN NOT NULL,
    duree_secondes INTEGER NOT NULL,
    -- Effectif attendu du bâtiment à l'instant de l'exercice, et présents comptés au point de rassemblement.
    attendus INTEGER,
    presents_comptes INTEGER,
    -- Appel « rassemblement » de la nuit (I2) dont les présents ont été comptés, s'il y en a un.
    appel_id UUID,
    observations TEXT,
    saisi_par UUID NOT NULL REFERENCES public.ent_user (id),
    -- Correction : la nouvelle ligne remplace l'ancienne (qui reste lisible) ; motif obligatoire.
    remplace_id UUID,
    motif_correction TEXT,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_internat_exercice_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_internat_exercice_batiment_cfk FOREIGN KEY (etablissement_id, batiment_id)
        REFERENCES public.ent_batiment (etablissement_id, id),
    CONSTRAINT ent_internat_exercice_appel_cfk FOREIGN KEY (etablissement_id, appel_id)
        REFERENCES public.ent_internat_appel (etablissement_id, id),
    CONSTRAINT ent_internat_exercice_remplace_cfk FOREIGN KEY (etablissement_id, remplace_id)
        REFERENCES public.ent_internat_exercice (etablissement_id, id),
    CONSTRAINT ent_internat_exercice_type_chk CHECK (type IN ('evacuation', 'confinement', 'alerte_reelle')),
    CONSTRAINT ent_internat_exercice_duree_chk CHECK (duree_secondes BETWEEN 1 AND 14400),
    CONSTRAINT ent_internat_exercice_effectifs_chk CHECK (
        (attendus IS NULL OR attendus >= 0) AND (presents_comptes IS NULL OR presents_comptes >= 0)),
    CONSTRAINT ent_internat_exercice_observations_chk CHECK (
        observations IS NULL OR char_length(observations) <= 2000),
    CONSTRAINT ent_internat_exercice_correction_chk CHECK (
        (remplace_id IS NULL AND motif_correction IS NULL)
        OR (remplace_id IS NOT NULL AND motif_correction IS NOT NULL
            AND char_length(btrim(motif_correction)) BETWEEN 1 AND 300)),
    CONSTRAINT ent_internat_exercice_pas_soi_chk CHECK (remplace_id IS NULL OR remplace_id <> id)
);
-- Une ligne n'est remplacée qu'une fois (la correction d'une correction remplace la dernière ligne).
CREATE UNIQUE INDEX IF NOT EXISTS ent_internat_exercice_remplace_uq
    ON public.ent_internat_exercice (etablissement_id, remplace_id) WHERE remplace_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS ent_internat_exercice_batiment_idx
    ON public.ent_internat_exercice (etablissement_id, batiment_id, a DESC);

DROP TRIGGER IF EXISTS ent_internat_exercice_ajout_seul ON public.ent_internat_exercice;
CREATE TRIGGER ent_internat_exercice_ajout_seul BEFORE UPDATE OR DELETE ON public.ent_internat_exercice
    FOR EACH ROW EXECUTE FUNCTION public.ent_internat_i2_ajout_seul();

-- ───────────────────────── 2. Rappels émis (INT-198) ─────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_internat_exercice_rappel (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    batiment_id UUID NOT NULL,
    annee_id UUID NOT NULL REFERENCES public.ent_annee_scolaire (id),
    motif TEXT NOT NULL,
    echeance DATE NOT NULL,
    emis_le TIMESTAMPTZ NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_internat_exercice_rappel_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_internat_exercice_rappel_batiment_cfk FOREIGN KEY (etablissement_id, batiment_id)
        REFERENCES public.ent_batiment (etablissement_id, id),
    CONSTRAINT ent_internat_exercice_rappel_motif_chk CHECK (motif IN ('premier_mois', 'deux_de_nuit')),
    CONSTRAINT ent_internat_exercice_rappel_uq UNIQUE (etablissement_id, batiment_id, annee_id, motif)
);

DROP TRIGGER IF EXISTS ent_internat_exercice_rappel_ajout_seul ON public.ent_internat_exercice_rappel;
CREATE TRIGGER ent_internat_exercice_rappel_ajout_seul BEFORE UPDATE OR DELETE ON public.ent_internat_exercice_rappel
    FOR EACH ROW EXECUTE FUNCTION public.ent_internat_i2_ajout_seul();

-- ───────────────────────── 3. TRUNCATE interdit, RLS ─────────────────────────
DO $$
DECLARE
    t TEXT;
BEGIN
    FOREACH t IN ARRAY ARRAY['ent_internat_exercice', 'ent_internat_exercice_rappel']
    LOOP
        EXECUTE format('DROP TRIGGER IF EXISTS %I ON public.%I', t || '_sans_truncate', t);
        EXECUTE format('CREATE TRIGGER %I BEFORE TRUNCATE ON public.%I FOR EACH STATEMENT '
                       'EXECUTE FUNCTION public.ent_internat_sans_truncate()', t || '_sans_truncate', t);
    END LOOP;
END
$$;

SELECT public.ent_rls_poser(ARRAY['ent_internat_exercice', 'ent_internat_exercice_rappel']);
