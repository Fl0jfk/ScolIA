-- Socle 11, lot MB4 (plage 2220–2239) : appareil mobile et session liée à l'appareil.
-- Réf. : docs/socles/11_MB4_LIVRAISON.md ; docs/socles/11_MOBILE.md §9.4 et §26.1 (2221) ; R-MO3, R-MO5, R-MO48.
-- Additive, rejouable (E8), aucune colonne JSON ni binaire (D-036) : la clé publique est un texte (point P-256 non
-- compressé, base64url). RLS par `ent_rls_poser`. Aucune suppression physique d'un appareil qui a servi.
--
-- Une ligne = un appareil (une installation d'appli) inscrit par une personne dans un établissement. La clé privée
-- ne quitte jamais l'appareil ; le serveur ne garde que la clé publique et son empreinte.

CREATE TABLE IF NOT EXISTS ent_mob_appareil (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    compte_id UUID NOT NULL REFERENCES ent_user (id),
    -- Session courante liée à l'appareil (une seule à la fois ; la précédente est fermée à la reconnexion).
    session_id UUID NULL,
    plateforme TEXT NOT NULL CHECK (plateforme IN ('ios', 'android')),
    -- « iPhone de Claire » : saisi ou générique, jamais l'identifiant constructeur.
    libelle TEXT NOT NULL CHECK (length(libelle) BETWEEN 1 AND 60),
    modele_generique TEXT NULL CHECK (length(modele_generique) <= 40),
    version_systeme TEXT NOT NULL CHECK (length(version_systeme) BETWEEN 1 AND 40),
    version_appli TEXT NOT NULL CHECK (length(version_appli) BETWEEN 1 AND 40),
    cle_publique TEXT NOT NULL CHECK (length(cle_publique) = 87),
    cle_algo TEXT NOT NULL DEFAULT 'p256' CHECK (cle_algo IN ('p256')),
    cle_empreinte TEXT NOT NULL CHECK (cle_empreinte ~ '^[0-9a-f]{64}$'),
    -- Déclarations de l'appli (indications, jamais une preuve seule : l'attestation est un signal, Q-MO4).
    cle_materielle BOOLEAN NOT NULL,
    -- La clé exige la présence du titulaire à chaque signature (userPresence / setUserAuthenticationParameters).
    cle_presence BOOLEAN NOT NULL,
    attestation TEXT NOT NULL DEFAULT 'aucune'
        CHECK (attestation IN ('aucune', 'app_attest', 'play_integrity', 'echec')),
    attestation_le TIMESTAMPTZ NULL,
    verrou_configure BOOLEAN NOT NULL,
    signal_modifie BOOLEAN NOT NULL DEFAULT false,
    inscrit_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    dernier_contact_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    etat TEXT NOT NULL DEFAULT 'actif' CHECK (etat IN ('actif', 'expire', 'revoque', 'perdu')),
    etat_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoque_motif TEXT NULL CHECK (revoque_motif IN (
        'deconnexion', 'revocation_personne', 'revocation_direction', 'perte', 'purge_lien',
        'fin_fonction', 'sans_contact', 'securite', 'etablissement_retire')),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_mob_appareil_cle_unique UNIQUE (etablissement_id, cle_empreinte),
    CONSTRAINT ent_mob_appareil_id_etab UNIQUE (etablissement_id, id),
    -- Un appareil actif n'a pas de motif de révocation ; un appareil révoqué ou perdu en a un.
    CONSTRAINT ent_mob_appareil_motif_chk CHECK (
        (etat IN ('actif', 'expire') AND revoque_motif IS NULL)
        OR (etat IN ('revoque', 'perdu') AND revoque_motif IS NOT NULL)),
    CONSTRAINT ent_mob_appareil_attestation_chk CHECK (attestation = 'aucune' OR attestation_le IS NOT NULL)
);

CREATE INDEX IF NOT EXISTS ent_mob_appareil_compte_idx
    ON ent_mob_appareil (etablissement_id, compte_id) WHERE etat = 'actif';

-- La clé et le titulaire d'un appareil ne changent jamais ; un appareil révoqué, perdu ou expiré ne redevient jamais
-- actif (un téléphone retrouvé s'inscrit avec une nouvelle clé : R-MO8).
CREATE OR REPLACE FUNCTION ent_trg_mob_appareil_immuable() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    IF NEW.cle_publique IS DISTINCT FROM OLD.cle_publique
       OR NEW.cle_empreinte IS DISTINCT FROM OLD.cle_empreinte
       OR NEW.cle_algo IS DISTINCT FROM OLD.cle_algo
       OR NEW.compte_id IS DISTINCT FROM OLD.compte_id
       OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.plateforme IS DISTINCT FROM OLD.plateforme
       OR NEW.inscrit_le IS DISTINCT FROM OLD.inscrit_le THEN
        RAISE EXCEPTION 'appareil mobile : clé, titulaire et plateforme sont immuables'
            USING ERRCODE = 'check_violation';
    END IF;
    IF OLD.etat <> 'actif' AND NEW.etat IS DISTINCT FROM OLD.etat THEN
        RAISE EXCEPTION 'appareil mobile : un appareil non actif ne redevient pas actif'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END $$;

DROP TRIGGER IF EXISTS ent_mob_appareil_immuable ON ent_mob_appareil;
CREATE TRIGGER ent_mob_appareil_immuable
    BEFORE UPDATE ON ent_mob_appareil
    FOR EACH ROW EXECUTE FUNCTION ent_trg_mob_appareil_immuable();

-- Pas de suppression physique : un appareil qui a signé reste une trace d'audit.
CREATE OR REPLACE FUNCTION ent_trg_mob_appareil_sans_suppression() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'appareil mobile : suppression interdite (révoquer à la place)'
        USING ERRCODE = 'check_violation';
END $$;

DROP TRIGGER IF EXISTS ent_mob_appareil_sans_suppression ON ent_mob_appareil;
CREATE TRIGGER ent_mob_appareil_sans_suppression
    BEFORE DELETE ON ent_mob_appareil
    FOR EACH ROW EXECUTE FUNCTION ent_trg_mob_appareil_sans_suppression();

SELECT ent_rls_poser(ARRAY['ent_mob_appareil']);

-- La session porte l'appareil qui la lie (preuve de possession à chaque écriture) et l'instant de sa dernière
-- requête signée (un jeton copié sans la clé ne lit que 15 minutes après celle-ci : R-MO5).
ALTER TABLE ent_session ADD COLUMN IF NOT EXISTS appareil_id UUID NULL;
ALTER TABLE ent_session ADD COLUMN IF NOT EXISTS derniere_signature_le TIMESTAMPTZ NULL;
-- Heure signée (ms) de la dernière requête qui a ouvert la fenêtre : une signature rejouée n'en ouvre pas une autre.
ALTER TABLE ent_session ADD COLUMN IF NOT EXISTS derniere_signature_t_ms BIGINT NULL;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
                    WHERE conname = 'ent_session_appareil_id_fkey'
                      AND conrelid = 'public.ent_session'::regclass) THEN
        ALTER TABLE public.ent_session ADD CONSTRAINT ent_session_appareil_id_fkey
            FOREIGN KEY (appareil_id) REFERENCES public.ent_mob_appareil (id) ON DELETE SET NULL;
    END IF;
END $$;

CREATE INDEX IF NOT EXISTS ent_session_appareil_idx ON ent_session (appareil_id) WHERE appareil_id IS NOT NULL;
