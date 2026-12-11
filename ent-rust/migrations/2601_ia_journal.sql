-- 2601 — Socle 30, lot CH2 : journal de l'assistant (`30_ASSISTANT_IA.md` §26.3, R-CH47) et compteurs de consommation (§26.6).
-- Journal en AJOUT SEUL et SANS CONTENU : qui, quand, quelle tâche, quelles capacités, combien de données, quelle décision.
-- Jamais la question, la réponse ni un nom. Les sensibilités C3 et C4 sont refusées par CHECK (jamais envoyées au modèle).
-- Aucune colonne JSON, tableau ni BYTEA (D-036). Additive, rejouable, RLS. Règle 38 : fin de tableau ; `search_path` fixé.
-- (La plage prévoyait 2604 pour la consommation ; elle est créée ici car le journal l'alimente, 2604 est libérée.)

CREATE TABLE IF NOT EXISTS public.ent_ia_journal (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    acteur_user_id UUID NOT NULL,
    session_id UUID,
    canal TEXT NOT NULL DEFAULT 'web',
    profil TEXT NOT NULL,
    tache_code TEXT NOT NULL,
    version_consignes TEXT,
    classe_traitement TEXT NOT NULL DEFAULT 'local',
    fournisseur_code TEXT,
    modele_code TEXT,
    avec_modele BOOLEAN NOT NULL DEFAULT false,
    jetons_entree INTEGER NOT NULL DEFAULT 0,
    jetons_sortie INTEGER NOT NULL DEFAULT 0,
    cout_millicentimes BIGINT NOT NULL DEFAULT 0,
    duree_ms INTEGER NOT NULL DEFAULT 0,
    brouillon_id UUID,
    decision TEXT NOT NULL,
    conversation_id UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_ia_journal_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_ia_journal_canal_chk CHECK (canal IN ('web', 'mobile')),
    CONSTRAINT ent_ia_journal_profil_chk CHECK (profil IN ('personnel', 'responsable', 'eleve_majeur', 'eleve_mineur')),
    CONSTRAINT ent_ia_journal_classe_chk CHECK (classe_traitement IN ('standard', 'sensible', 'local')),
    CONSTRAINT ent_ia_journal_decision_chk CHECK (decision IN (
        'servie', 'refusee', 'assistant_inactif', 'tache_fermee', 'quota', 'indisponible', 'brouillon_prepare',
        'confirme', 'modifie', 'abandonne', 'expire', 'refuse_reverification')),
    CONSTRAINT ent_ia_journal_modele_chk CHECK (avec_modele OR (fournisseur_code IS NULL AND modele_code IS NULL)),
    CONSTRAINT ent_ia_journal_mesures_chk CHECK (jetons_entree >= 0 AND jetons_sortie >= 0 AND cout_millicentimes >= 0 AND duree_ms >= 0)
);
CREATE INDEX IF NOT EXISTS ent_ia_journal_acteur_idx ON public.ent_ia_journal (etablissement_id, acteur_user_id, cree_le);
CREATE INDEX IF NOT EXISTS ent_ia_journal_tache_idx ON public.ent_ia_journal (etablissement_id, tache_code, cree_le);

CREATE TABLE IF NOT EXISTS public.ent_ia_journal_capacite (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    journal_id UUID NOT NULL,
    rang SMALLINT NOT NULL,
    capacite_code TEXT NOT NULL,
    cible_type TEXT,
    cible_id UUID,
    resultat TEXT NOT NULL,
    volume INTEGER NOT NULL DEFAULT 0,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_ia_journal_capacite_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_ia_journal_capacite_rang_uq UNIQUE (etablissement_id, journal_id, rang),
    CONSTRAINT ent_ia_journal_capacite_resultat_chk CHECK (resultat IN ('servi', 'refuse', 'masque', 'hors_ia')),
    CONSTRAINT ent_ia_journal_capacite_volume_chk CHECK (volume >= 0),
    CONSTRAINT ent_ia_journal_capacite_journal_fk FOREIGN KEY (etablissement_id, journal_id)
        REFERENCES public.ent_ia_journal (etablissement_id, id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS public.ent_ia_journal_donnee (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    journal_id UUID NOT NULL,
    type_entite TEXT NOT NULL,
    nombre INTEGER NOT NULL,
    classe_sensibilite TEXT NOT NULL,
    pseudonymise BOOLEAN NOT NULL DEFAULT true,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_ia_journal_donnee_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_ia_journal_donnee_nombre_chk CHECK (nombre >= 0),
    -- C3 et C4 ne sont jamais envoyées au modèle : le journal ne peut pas en déclarer.
    CONSTRAINT ent_ia_journal_donnee_classe_chk CHECK (classe_sensibilite IN ('C0', 'C1', 'C2')),
    CONSTRAINT ent_ia_journal_donnee_journal_fk FOREIGN KEY (etablissement_id, journal_id)
        REFERENCES public.ent_ia_journal (etablissement_id, id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS public.ent_ia_journal_alerte (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    journal_id UUID NOT NULL,
    alerte TEXT NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_ia_journal_alerte_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_ia_journal_alerte_chk CHECK (alerte IN (
        'injection_suspectee', 'sortie_invalide', 'fuite_bloquee', 'nombre_hors_source', 'quota', 'lien_externe_supprime')),
    CONSTRAINT ent_ia_journal_alerte_journal_fk FOREIGN KEY (etablissement_id, journal_id)
        REFERENCES public.ent_ia_journal (etablissement_id, id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS public.ent_ia_consommation (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    jour DATE NOT NULL,
    user_id UUID NOT NULL,
    tache_code TEXT NOT NULL,
    demandes INTEGER NOT NULL DEFAULT 0,
    demandes_avec_modele INTEGER NOT NULL DEFAULT 0,
    jetons_entree BIGINT NOT NULL DEFAULT 0,
    jetons_sortie BIGINT NOT NULL DEFAULT 0,
    cout_millicentimes BIGINT NOT NULL DEFAULT 0,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_ia_consommation_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_ia_consommation_cle_uq UNIQUE (etablissement_id, jour, user_id, tache_code),
    CONSTRAINT ent_ia_consommation_mesures_chk CHECK (
        demandes >= 0 AND demandes_avec_modele >= 0 AND demandes_avec_modele <= demandes
        AND jetons_entree >= 0 AND jetons_sortie >= 0 AND cout_millicentimes >= 0)
);
CREATE INDEX IF NOT EXISTS ent_ia_consommation_jour_idx ON public.ent_ia_consommation (etablissement_id, jour);

-- Ajout seul : aucune ligne du journal ne se modifie ni ne se supprime par l'application.
-- La purge du détail nominatif à un an (AST-281) passera par une procédure dédiée et auditée (lot ultérieur).
CREATE OR REPLACE FUNCTION public.ent_ia_journal_ajout_seul() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    RAISE EXCEPTION 'journal de l''assistant : ajout seul (% interdit)', TG_OP USING ERRCODE = '42501';
END
$$;

DO $$
DECLARE t TEXT;
BEGIN
    FOREACH t IN ARRAY ARRAY['ent_ia_journal', 'ent_ia_journal_capacite', 'ent_ia_journal_donnee', 'ent_ia_journal_alerte'] LOOP
        EXECUTE format('DROP TRIGGER IF EXISTS %I ON public.%I', t || '_ajout_seul_trg', t);
        EXECUTE format('CREATE TRIGGER %I BEFORE UPDATE OR DELETE ON public.%I FOR EACH ROW EXECUTE FUNCTION public.ent_ia_journal_ajout_seul()',
                       t || '_ajout_seul_trg', t);
    END LOOP;
END
$$;

SELECT ent_rls_poser(ARRAY['ent_ia_journal', 'ent_ia_journal_capacite', 'ent_ia_journal_donnee', 'ent_ia_journal_alerte', 'ent_ia_consommation']);
