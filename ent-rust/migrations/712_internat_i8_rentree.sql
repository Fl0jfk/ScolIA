-- Socle 41 (internat), palier I8 « Rentrée et installation » — migration 712 (numéros 711–712 confiés au palier).
-- Réf. : docs/socles/41_INTERNAT.md §8.3 (répartition de rentrée), §19.2 (INT-108), §19.11 (INT-225, INT-226, INT-229),
-- §24 ; CIT-43 ; livraison : docs/socles/41_INTERNAT_I8_LIVRAISON.md.
--
-- Contenu :
--   1. `ent_internat_voeu_cohabitation` : vœux de cohabitation d'un interne pour une année (« avec qui aimerais-tu
--      partager ta chambre ? »), LUS DU SEUL RESPONSABLE de l'internat ; retrait daté (jamais supprimé) ;
--   2. `ent_internat_separation_rentree` : séparations demandées pour la répartition d'une année (code, jamais de motif) ;
--      retrait daté ;
--   3. `ent_internat_cloture_annee` : clôture d'une année de l'internat (une par année), en ajout seul : date de fin
--      posée sur les affectations ouvertes, compteurs, auteur.
--
-- La répartition proposée n'a PAS de table : c'est un calcul déterministe, refait à chaque lecture ; seule l'acceptation
-- (chambre par chambre) écrit, par les affectations existantes (motif `rentree`). Aucune fonction nouvelle. Aucune
-- colonne JSON (D-036). Additive et rejouable (E8).

SET search_path = pg_catalog, public, pg_temp;

-- ───────────────────────── 1. Vœux de cohabitation (INT-225) ─────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_internat_voeu_cohabitation (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    annee_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    avec_eleve_id UUID NOT NULL,
    -- Rang du vœu (1 = préféré), trois au plus.
    rang SMALLINT NOT NULL,
    saisi_par UUID NOT NULL REFERENCES public.ent_user (id),
    retire_le TIMESTAMPTZ,
    retire_par UUID REFERENCES public.ent_user (id),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_internat_voeu_cohabitation_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_internat_voeu_cohabitation_annee_cfk FOREIGN KEY (etablissement_id, annee_id)
        REFERENCES public.ent_annee_scolaire (etablissement_id, id),
    CONSTRAINT ent_internat_voeu_cohabitation_eleve_cfk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_internat_voeu_cohabitation_avec_cfk FOREIGN KEY (etablissement_id, avec_eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_internat_voeu_cohabitation_soi_chk CHECK (avec_eleve_id <> eleve_id),
    CONSTRAINT ent_internat_voeu_cohabitation_rang_chk CHECK (rang BETWEEN 1 AND 3),
    CONSTRAINT ent_internat_voeu_cohabitation_retrait_chk CHECK ((retire_le IS NULL) = (retire_par IS NULL))
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_internat_voeu_cohabitation_actif_uq
    ON public.ent_internat_voeu_cohabitation (etablissement_id, annee_id, eleve_id, avec_eleve_id)
    WHERE retire_le IS NULL;
CREATE UNIQUE INDEX IF NOT EXISTS ent_internat_voeu_cohabitation_rang_uq
    ON public.ent_internat_voeu_cohabitation (etablissement_id, annee_id, eleve_id, rang)
    WHERE retire_le IS NULL;

DROP TRIGGER IF EXISTS ent_internat_voeu_cohabitation_sans_suppression ON public.ent_internat_voeu_cohabitation;
CREATE TRIGGER ent_internat_voeu_cohabitation_sans_suppression
    BEFORE DELETE ON public.ent_internat_voeu_cohabitation
    FOR EACH ROW EXECUTE FUNCTION public.ent_internat_sans_suppression();

-- ───────────────────────── 2. Séparations demandées (§8.3) ─────────────────────────
-- Paire normalisée (eleve_a_id < eleve_b_id) : une seule ligne active par paire et par année.
CREATE TABLE IF NOT EXISTS public.ent_internat_separation_rentree (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    annee_id UUID NOT NULL,
    eleve_a_id UUID NOT NULL,
    eleve_b_id UUID NOT NULL,
    saisi_par UUID NOT NULL REFERENCES public.ent_user (id),
    retire_le TIMESTAMPTZ,
    retire_par UUID REFERENCES public.ent_user (id),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_internat_separation_rentree_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_internat_separation_rentree_annee_cfk FOREIGN KEY (etablissement_id, annee_id)
        REFERENCES public.ent_annee_scolaire (etablissement_id, id),
    CONSTRAINT ent_internat_separation_rentree_a_cfk FOREIGN KEY (etablissement_id, eleve_a_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_internat_separation_rentree_b_cfk FOREIGN KEY (etablissement_id, eleve_b_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_internat_separation_rentree_ordre_chk CHECK (eleve_a_id < eleve_b_id),
    CONSTRAINT ent_internat_separation_rentree_retrait_chk CHECK ((retire_le IS NULL) = (retire_par IS NULL))
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_internat_separation_rentree_actif_uq
    ON public.ent_internat_separation_rentree (etablissement_id, annee_id, eleve_a_id, eleve_b_id)
    WHERE retire_le IS NULL;

DROP TRIGGER IF EXISTS ent_internat_separation_rentree_sans_suppression ON public.ent_internat_separation_rentree;
CREATE TRIGGER ent_internat_separation_rentree_sans_suppression
    BEFORE DELETE ON public.ent_internat_separation_rentree
    FOR EACH ROW EXECUTE FUNCTION public.ent_internat_sans_suppression();

-- ───────────────────────── 3. Clôture d'année (INT-229) ─────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_internat_cloture_annee (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    annee_id UUID NOT NULL,
    -- Date de fin posée sur les affectations encore ouvertes (dernier jour de l'année scolaire).
    fin DATE NOT NULL,
    affectations_closes INTEGER NOT NULL,
    sejours_resynchronises INTEGER NOT NULL,
    close_par UUID NOT NULL REFERENCES public.ent_user (id),
    close_le TIMESTAMPTZ NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_internat_cloture_annee_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_internat_cloture_annee_uq UNIQUE (etablissement_id, annee_id),
    CONSTRAINT ent_internat_cloture_annee_annee_cfk FOREIGN KEY (etablissement_id, annee_id)
        REFERENCES public.ent_annee_scolaire (etablissement_id, id),
    CONSTRAINT ent_internat_cloture_annee_compteurs_chk CHECK (affectations_closes >= 0 AND sejours_resynchronises >= 0)
);

DROP TRIGGER IF EXISTS ent_internat_cloture_annee_ajout_seul ON public.ent_internat_cloture_annee;
CREATE TRIGGER ent_internat_cloture_annee_ajout_seul BEFORE UPDATE OR DELETE ON public.ent_internat_cloture_annee
    FOR EACH ROW EXECUTE FUNCTION public.ent_internat_i2_ajout_seul();

-- ───────────────────────── 4. TRUNCATE interdit, RLS ─────────────────────────
DO $$
DECLARE
    t TEXT;
BEGIN
    FOREACH t IN ARRAY ARRAY['ent_internat_voeu_cohabitation', 'ent_internat_separation_rentree',
                             'ent_internat_cloture_annee']
    LOOP
        EXECUTE format('DROP TRIGGER IF EXISTS %I ON public.%I', t || '_sans_truncate', t);
        EXECUTE format('CREATE TRIGGER %I BEFORE TRUNCATE ON public.%I FOR EACH STATEMENT '
                       'EXECUTE FUNCTION public.ent_internat_sans_truncate()', t || '_sans_truncate', t);
    END LOOP;
END
$$;

SELECT public.ent_rls_poser(ARRAY['ent_internat_voeu_cohabitation', 'ent_internat_separation_rentree',
                                  'ent_internat_cloture_annee']);
