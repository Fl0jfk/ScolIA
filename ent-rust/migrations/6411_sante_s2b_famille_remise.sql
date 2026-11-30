-- 6411 — Socle 34 santé, lot S2b « famille appelée, remise contrôlée » (`34_SANTE.md` §10.3, §14.3 ; SAN-140 à 147 ;
-- R-S12, R-S13, R-S16, R-S18 ; CS-01, CS-04, CS-35). Plage 6410–6412 du lot S2 (S2a 6410, S2b 6411, S2c 6412).
--
-- 1. Journal des appels à la famille (`ent_san_appel_famille`, ajout seul) : qui a été appelé, quand, quel résultat
--    (joint, messagerie, sans réponse, numéro erroné) ; « merci de rappeler l'infirmerie » (avis U3 neutre) y est aussi
--    tracé, sans personne. Aucun motif, aucun texte libre.
-- 2. Remises (`ent_san_remise`, ajout seul, une par mouvement) : à une personne autorisée aujourd'hui (pièce
--    d'identité contrôlée, signature sur tablette ou « remis à »), élève majeur parti seul (décision de l'infirmière),
--    ou remise à l'internat. La règle de remise n'est pas réécrite ici : le service passe par la fonction unique
--    `ent_internat_remise` (interdictions toujours prioritaires, chaîne de fusions comprise).
-- 3. Présentations refusées (`ent_san_presentation_refusee`, ajout seul) : une personne visée par une interdiction, ou
--    non autorisée, se présente ; consigne « appeler la direction » ; trace sans motif.
-- 4. Défense en base : un mouvement ne prend une issue de remise (domicile, transport par la famille, internat) que si
--    sa remise est écrite (déclencheur `ent_san_mouvement_remise_garde`).
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

-- ─────────────────────────── 1. Appels à la famille ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_appel_famille (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    mouvement_id UUID NOT NULL,
    personne_id UUID,
    resultat TEXT NOT NULL CHECK (resultat IN ('joint', 'messagerie', 'sans_reponse', 'numero_errone',
        'rappel_demande')),
    appele_le TIMESTAMPTZ NOT NULL,
    saisi_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    saisi_par UUID NOT NULL,
    -- Élève majeur : la famille n'est appelée qu'avec son accord (R-S13), consigné ici.
    accord_majeur BOOLEAN NOT NULL DEFAULT false,
    CONSTRAINT ent_san_appel_famille_personne_chk CHECK ((resultat = 'rappel_demande') = (personne_id IS NULL)),
    CONSTRAINT ent_san_appel_famille_mouvement_fk FOREIGN KEY (etablissement_id, mouvement_id)
        REFERENCES public.ent_san_mouvement (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_san_appel_famille_personne_fk FOREIGN KEY (etablissement_id, personne_id)
        REFERENCES public.ent_personne (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_san_appel_famille_mouvement_idx
    ON public.ent_san_appel_famille (etablissement_id, mouvement_id, appele_le);
-- « Merci de rappeler » : une fois par passage, aussi en base.
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_appel_famille_rappel_uniq
    ON public.ent_san_appel_famille (etablissement_id, mouvement_id) WHERE resultat = 'rappel_demande';
DROP TRIGGER IF EXISTS ent_san_appel_famille_ajout_seul_trg ON public.ent_san_appel_famille;
CREATE TRIGGER ent_san_appel_famille_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_appel_famille
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

-- ─────────────────────────── 2. Remises ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_remise (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    mouvement_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('famille', 'transport_famille', 'majeur_seul', 'internat')),
    personne_id UUID,
    piece_controlee BOOLEAN NOT NULL DEFAULT false,
    preuve TEXT CHECK (preuve IS NULL OR preuve IN ('signature_tablette', 'remis_a')),
    -- Élève majeur : sa famille n'est prévenue qu'avec son accord (R-S13).
    accord_majeur BOOLEAN NOT NULL DEFAULT false,
    remis_le TIMESTAMPTZ NOT NULL,
    saisi_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    remis_par UUID NOT NULL,
    -- Situation « sortie anticipée » publiée à l'appel (absence des séances restantes, socle 12).
    situation_id UUID,
    CONSTRAINT ent_san_remise_mouvement_uniq UNIQUE (etablissement_id, mouvement_id),
    CONSTRAINT ent_san_remise_personne_chk CHECK (
        (mode IN ('famille', 'transport_famille')) = (personne_id IS NOT NULL)
        AND (mode NOT IN ('famille', 'transport_famille') OR (piece_controlee AND preuve IS NOT NULL))
        AND (mode IN ('famille', 'transport_famille') OR (preuve IS NULL AND NOT piece_controlee))),
    CONSTRAINT ent_san_remise_mouvement_fk FOREIGN KEY (etablissement_id, mouvement_id)
        REFERENCES public.ent_san_mouvement (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_san_remise_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_san_remise_personne_fk FOREIGN KEY (etablissement_id, personne_id)
        REFERENCES public.ent_personne (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_san_remise_eleve_idx ON public.ent_san_remise (etablissement_id, eleve_id, remis_le);
DROP TRIGGER IF EXISTS ent_san_remise_ajout_seul_trg ON public.ent_san_remise;
CREATE TRIGGER ent_san_remise_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_remise
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

-- ─────────────────────────── 3. Présentations refusées ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_presentation_refusee (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    mouvement_id UUID NOT NULL,
    -- NULL : personne inconnue de l'établissement (aucun nom saisi : pas de texte libre).
    personne_id UUID,
    cause TEXT NOT NULL CHECK (cause IN ('interdite', 'non_autorisee', 'inconnue', 'piece_absente')),
    le TIMESTAMPTZ NOT NULL DEFAULT now(),
    par UUID NOT NULL,
    CONSTRAINT ent_san_presentation_refusee_mouvement_fk FOREIGN KEY (etablissement_id, mouvement_id)
        REFERENCES public.ent_san_mouvement (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_san_presentation_refusee_personne_fk FOREIGN KEY (etablissement_id, personne_id)
        REFERENCES public.ent_personne (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_san_presentation_refusee_mouvement_idx
    ON public.ent_san_presentation_refusee (etablissement_id, mouvement_id, le);
DROP TRIGGER IF EXISTS ent_san_presentation_refusee_ajout_seul_trg ON public.ent_san_presentation_refusee;
CREATE TRIGGER ent_san_presentation_refusee_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_presentation_refusee
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

-- ─────────────────────────── 4. Issue de remise seulement avec sa remise ───────────────────────────
CREATE OR REPLACE FUNCTION public.ent_san_mouvement_remise_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF OLD.issue IS NULL AND NEW.issue IN ('domicile', 'transport_famille', 'internat') AND NOT EXISTS (
           SELECT 1 FROM public.ent_san_remise r
            WHERE r.etablissement_id = NEW.etablissement_id AND r.mouvement_id = NEW.id
              AND (CASE r.mode WHEN 'internat' THEN 'internat' WHEN 'transport_famille' THEN 'transport_famille'
                               ELSE 'domicile' END) = NEW.issue) THEN
        RAISE EXCEPTION 'ent_san_mouvement : une issue de remise exige la remise écrite (contrôle des interdictions)'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_mouvement_remise_garde_trg ON public.ent_san_mouvement;
CREATE TRIGGER ent_san_mouvement_remise_garde_trg BEFORE UPDATE ON public.ent_san_mouvement
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_mouvement_remise_garde();

SELECT public.ent_rls_poser(ARRAY['ent_san_appel_famille', 'ent_san_remise', 'ent_san_presentation_refusee']);
