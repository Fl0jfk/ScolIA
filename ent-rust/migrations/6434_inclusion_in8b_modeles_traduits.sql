-- 6433 — Socle 35 inclusion, IN8b suite (INC-237) : modèles de documents traduits et validés.
--
-- Un modèle est un texte **générique** (aucune donnée d'élève) pour un document du catalogue fermé et une langue ; il est
-- validé par la personne qui le crée (référent ou direction) ; ajout seul : une correction crée la version suivante, le
-- texte validé n'est jamais modifié. Aucune traduction automatique (R-INC24). Additive et rejouable ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_inc_modele_traduit (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    code TEXT NOT NULL CHECK (code IN ('convocation_reunion', 'invitation_ess', 'information_dispositif', 'accord_famille', 'compte_rendu_reunion')),
    langue TEXT NOT NULL CHECK (langue ~ '^[a-z]{2,3}$'),
    version INTEGER NOT NULL CHECK (version >= 1),
    texte TEXT NOT NULL CHECK (char_length(texte) BETWEEN 1 AND 8000),
    valide_par UUID NOT NULL,
    valide_le TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    CONSTRAINT ent_inc_modele_traduit_uq UNIQUE (etablissement_id, code, langue, version)
);
DROP TRIGGER IF EXISTS ent_inc_modele_traduit_ajout_seul_trg ON public.ent_inc_modele_traduit;
CREATE TRIGGER ent_inc_modele_traduit_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_inc_modele_traduit
    FOR EACH ROW EXECUTE FUNCTION public.ent_inc_ajout_seul();

SELECT public.ent_rls_poser(ARRAY['ent_inc_modele_traduit']);
