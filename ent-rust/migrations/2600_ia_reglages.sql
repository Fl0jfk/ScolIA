-- 2600 — Socle 30, lot CH1 : réglages de l'assistant par établissement (`30_ASSISTANT_IA.md` §26.1, §17, R-CH1 à R-CH4).
-- L'assistant est **inactif par défaut** : une ligne absente vaut « coupé ». Rien ne s'efface quand on le coupe
-- (coupe-circuit instantané) ; activer exige l'attestation de l'AIPD (CHECK en base, pas seulement dans le code).
-- Aucune clé de fournisseur ici (secrets d'exploitation), aucune colonne JSON, aucun tableau, aucun BYTEA (D-036).
-- Additive, rejouable, RLS. Règle 38 : en fin de tableau MIGRATIONS ; aucune fonction créée.

CREATE TABLE IF NOT EXISTS public.ent_ia_reglage (
    etablissement_id UUID PRIMARY KEY CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    actif BOOLEAN NOT NULL DEFAULT false,
    conservation_jours SMALLINT NOT NULL DEFAULT 30,
    mention_retirable BOOLEAN NOT NULL DEFAULT true,
    formation_obligatoire BOOLEAN NOT NULL DEFAULT true,
    plafond_mensuel_centimes INTEGER NOT NULL DEFAULT 5000,
    quota_personnel_jour INTEGER NOT NULL DEFAULT 60,
    quota_famille_jour INTEGER NOT NULL DEFAULT 20,
    quota_eleve_jour INTEGER NOT NULL DEFAULT 15,
    aipd_attestee_le DATE,
    aipd_attestee_par UUID,
    aipd_revue_avant DATE,
    lecture_juridique_public_le DATE,
    coupe_le TIMESTAMPTZ,
    coupe_par UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_par UUID,
    CONSTRAINT ent_ia_reglage_conservation_chk CHECK (conservation_jours BETWEEN 0 AND 30),
    CONSTRAINT ent_ia_reglage_plafond_chk CHECK (plafond_mensuel_centimes >= 0),
    CONSTRAINT ent_ia_reglage_quotas_chk CHECK (quota_personnel_jour >= 0 AND quota_famille_jour >= 0 AND quota_eleve_jour >= 0),
    -- Pas d'activation sans AIPD attestée, ni sans la personne qui l'atteste.
    CONSTRAINT ent_ia_reglage_aipd_chk CHECK (NOT actif OR (aipd_attestee_le IS NOT NULL AND aipd_attestee_par IS NOT NULL)),
    CONSTRAINT ent_ia_reglage_aipd_pair_chk CHECK ((aipd_attestee_le IS NULL) = (aipd_attestee_par IS NULL)),
    CONSTRAINT ent_ia_reglage_coupe_chk CHECK ((coupe_le IS NULL) = (coupe_par IS NULL))
);

CREATE TABLE IF NOT EXISTS public.ent_ia_fournisseur_autorise (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    classe TEXT NOT NULL,
    fournisseur_code TEXT NOT NULL,
    modele_code TEXT NOT NULL,
    actif_du DATE NOT NULL,
    actif_au DATE,
    reference_contrat TEXT,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_ia_fournisseur_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_ia_fournisseur_classe_chk CHECK (classe IN ('standard', 'sensible', 'local')),
    CONSTRAINT ent_ia_fournisseur_periode_chk CHECK (actif_au IS NULL OR actif_au >= actif_du),
    CONSTRAINT ent_ia_fournisseur_code_chk CHECK (length(btrim(fournisseur_code)) > 0 AND length(btrim(modele_code)) > 0)
);
CREATE INDEX IF NOT EXISTS ent_ia_fournisseur_classe_idx
    ON public.ent_ia_fournisseur_autorise (etablissement_id, classe, actif_du);

CREATE TABLE IF NOT EXISTS public.ent_ia_tache_ouverte (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    tache_code TEXT NOT NULL,
    profil TEXT NOT NULL,
    ouverte BOOLEAN NOT NULL DEFAULT true,
    niveau_minimal TEXT,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_par UUID,
    CONSTRAINT ent_ia_tache_ouverte_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_ia_tache_ouverte_cle_uq UNIQUE (etablissement_id, tache_code, profil),
    CONSTRAINT ent_ia_tache_ouverte_profil_chk CHECK (profil IN ('personnel', 'responsable', 'eleve_majeur', 'eleve_mineur')),
    CONSTRAINT ent_ia_tache_ouverte_niveau_chk CHECK (niveau_minimal IS NULL OR niveau_minimal IN ('N1', 'N2', 'N3')),
    CONSTRAINT ent_ia_tache_ouverte_code_chk CHECK (length(btrim(tache_code)) > 0)
);

CREATE TABLE IF NOT EXISTS public.ent_ia_ouverture (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    public_vise TEXT NOT NULL,
    ouverte_le DATE NOT NULL,
    ouverte_par UUID NOT NULL,
    notice_version_id UUID,
    info_instance_le DATE,
    suspendue_le TIMESTAMPTZ,
    motif_suspension TEXT,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_ia_ouverture_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_ia_ouverture_public_uq UNIQUE (etablissement_id, public_vise),
    CONSTRAINT ent_ia_ouverture_public_chk CHECK (public_vise IN ('responsables', 'eleves_majeurs', 'eleves_mineurs')),
    CONSTRAINT ent_ia_ouverture_motif_chk CHECK (motif_suspension IS NULL OR motif_suspension IN
        ('incident', 'decision_etablissement', 'retrait_contrat', 'aipd_perimee', 'demande_dpo')),
    CONSTRAINT ent_ia_ouverture_suspension_chk CHECK ((suspendue_le IS NULL) = (motif_suspension IS NULL))
);

CREATE TABLE IF NOT EXISTS public.ent_ia_langue (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    code_langue TEXT NOT NULL,
    ordre SMALLINT NOT NULL DEFAULT 0,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_ia_langue_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_ia_langue_cle_uq UNIQUE (etablissement_id, code_langue),
    CONSTRAINT ent_ia_langue_code_chk CHECK (code_langue ~ '^[a-z]{2,3}(-[A-Za-z0-9]{2,8})*$')
);

SELECT ent_rls_poser(ARRAY['ent_ia_reglage', 'ent_ia_fournisseur_autorise', 'ent_ia_tache_ouverte', 'ent_ia_ouverture', 'ent_ia_langue']);
