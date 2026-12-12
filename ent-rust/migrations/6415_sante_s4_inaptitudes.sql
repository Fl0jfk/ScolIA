-- 6415 — Socle 34 santé, lot S4 « Inaptitudes à l'EPS » (`34_SANTE.md` §10.8, §14.10 ; SAN-237, SAN-240 à SAN-246 ;
-- R-S21 ; CS-30 à CS-32 ; R312-2, R312-3, D312-4 du code de l'éducation). Réserve 6410–6489 du socle 34, au-dessus de
-- 6414.
--
-- `ent_san_inaptitude` : incapacités fonctionnelles à l'EPS d'après un certificat (modèle de 1989), **sans diagnostic**.
--   - Jamais rétroactive (D312-4) : `du >= remise_le` pour un certificat ; validité ≤ fin d'année scolaire (service).
--   - Au-delà de 3 mois, avis du médecin scolaire (R312-3) : `avis_demande_le` posé à l'écriture, `avis_donne_*` une fois.
--   - Aucune suppression ni réécriture : seule la levée (une fois, datée) et l'avis du médecin (une fois) s'écrivent ;
--     une modification lève l'ancienne et en enregistre une nouvelle (`remplace_id`).
--   - Reprise des dispenses « médicales » actives de Vie scolaire (`ent_dispense_vs`) sous forme d'inaptitude totale
--     « reprise », à régulariser par un certificat : fonction rejouable `ent_san_inaptitude_reprendre`.
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

CREATE TABLE IF NOT EXISTS public.ent_san_inaptitude (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    matiere TEXT NOT NULL CHECK (matiere IN ('eps')),
    nature TEXT NOT NULL CHECK (nature IN ('totale', 'partielle')),
    -- Codes d'une liste fermée de fonctions (service) : jamais un diagnostic.
    incapacites TEXT[] NOT NULL DEFAULT '{}',
    du DATE NOT NULL,
    au DATE NOT NULL,
    remise_le DATE NOT NULL,
    origine TEXT NOT NULL CHECK (origine IN ('certificat', 'reprise')),
    dispense_id UUID,
    remplace_id UUID,
    saisie_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    avis_demande_le TIMESTAMPTZ,
    avis_donne_le TIMESTAMPTZ,
    avis_donne_par UUID,
    levee_le DATE,
    levee_par UUID,
    CONSTRAINT ent_san_inaptitude_etab_id_uniq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_san_inaptitude_dates_chk CHECK (au >= du),
    -- Liste fermée d'incapacités fonctionnelles (R-S4) : la base refuse tout autre code, jamais un diagnostic.
    CONSTRAINT ent_san_inaptitude_incapacites_chk CHECK (incapacites <@ ARRAY['course', 'saut', 'lancer',
        'port_de_charge', 'effort_prolonge', 'effort_intense', 'contact', 'natation', 'sport_collectif', 'gymnastique',
        'station_debout_prolongee', 'exposition_chaleur_froid']::text[]),
    CONSTRAINT ent_san_inaptitude_retro_chk CHECK (origine = 'reprise' OR du >= remise_le),
    CONSTRAINT ent_san_inaptitude_partielle_chk CHECK ((nature = 'partielle') = (cardinality(incapacites) > 0)),
    CONSTRAINT ent_san_inaptitude_avis_chk CHECK ((avis_donne_le IS NULL) = (avis_donne_par IS NULL)
        AND (avis_donne_le IS NULL OR avis_demande_le IS NOT NULL)),
    CONSTRAINT ent_san_inaptitude_levee_chk CHECK ((levee_le IS NULL) = (levee_par IS NULL)),
    CONSTRAINT ent_san_inaptitude_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_san_inaptitude_remplace_fk FOREIGN KEY (etablissement_id, remplace_id)
        REFERENCES public.ent_san_inaptitude (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_san_inaptitude_eleve_idx
    ON public.ent_san_inaptitude (etablissement_id, eleve_id, du);
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_inaptitude_dispense_uniq
    ON public.ent_san_inaptitude (etablissement_id, dispense_id) WHERE dispense_id IS NOT NULL;

CREATE OR REPLACE FUNCTION public.ent_san_inaptitude_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_inaptitude : suppression interdite (levée datée seulement)' USING ERRCODE = '23514';
    END IF;
    IF NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id OR NEW.matiere IS DISTINCT FROM OLD.matiere
       OR NEW.nature IS DISTINCT FROM OLD.nature OR NEW.incapacites IS DISTINCT FROM OLD.incapacites
       OR NEW.du IS DISTINCT FROM OLD.du OR NEW.au IS DISTINCT FROM OLD.au
       OR NEW.remise_le IS DISTINCT FROM OLD.remise_le OR NEW.origine IS DISTINCT FROM OLD.origine
       OR NEW.dispense_id IS DISTINCT FROM OLD.dispense_id OR NEW.remplace_id IS DISTINCT FROM OLD.remplace_id
       OR NEW.saisie_par IS DISTINCT FROM OLD.saisie_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le
       OR NEW.avis_demande_le IS DISTINCT FROM OLD.avis_demande_le
       OR (OLD.avis_donne_le IS NOT NULL AND (NEW.avis_donne_le IS DISTINCT FROM OLD.avis_donne_le
                                              OR NEW.avis_donne_par IS DISTINCT FROM OLD.avis_donne_par))
       OR (OLD.levee_le IS NOT NULL AND (NEW.levee_le IS DISTINCT FROM OLD.levee_le
                                         OR NEW.levee_par IS DISTINCT FROM OLD.levee_par)) THEN
        RAISE EXCEPTION 'ent_san_inaptitude : seuls la levée et l''avis du médecin s''écrivent, une fois'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_inaptitude_garde_trg ON public.ent_san_inaptitude;
CREATE TRIGGER ent_san_inaptitude_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_inaptitude
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_inaptitude_garde();

-- Reprise des dispenses « médicales » actives (SAN-193 pour les inaptitudes) : inaptitude totale « reprise » jusqu'à la
-- fin de la dispense, sans incapacités ni motif (le commentaire en clair n'est pas repris). Rejouable.
CREATE OR REPLACE FUNCTION public.ent_san_inaptitude_reprendre(p_etab UUID) RETURNS INTEGER
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    n INTEGER;
    v_jour DATE := public.ent_aujourdhui_etab(p_etab);
BEGIN
    -- Une dispense close (ou échue) lève l'inaptitude reprise : Vie scolaire reste la source tant qu'elle n'est pas
    -- régularisée par un certificat.
    UPDATE public.ent_san_inaptitude i SET levee_le = v_jour, levee_par = i.saisie_par
     WHERE i.etablissement_id = p_etab AND i.origine = 'reprise' AND i.levee_le IS NULL
       AND NOT EXISTS (SELECT 1 FROM public.ent_dispense_vs d
                        WHERE d.etablissement_id = i.etablissement_id AND d.id = i.dispense_id
                          AND d.statut = 'active' AND d.fin >= v_jour);
    -- Reprise : jamais par-dessus une inaptitude non levée de l'élève (certificat ou reprise) ; au-delà de trois mois,
    -- l'avis du médecin scolaire est demandé comme pour un certificat (R312-3). `ON CONFLICT` : deux lectures
    -- simultanées ne se heurtent pas.
    INSERT INTO public.ent_san_inaptitude (id, etablissement_id, eleve_id, matiere, nature, incapacites, du, au,
                                           remise_le, origine, dispense_id, saisie_par, avis_demande_le)
    SELECT d.id, d.etablissement_id, d.eleve_id, 'eps', 'totale', '{}', d.debut, d.fin, d.debut, 'reprise', d.id,
           d.created_by_user_id, CASE WHEN d.fin > d.debut + INTERVAL '3 months' THEN now() END
      FROM public.ent_dispense_vs d
     WHERE d.etablissement_id = p_etab AND d.motif = 'medical' AND d.statut = 'active' AND d.fin >= v_jour
       AND NOT EXISTS (SELECT 1 FROM public.ent_san_inaptitude i
                        WHERE i.etablissement_id = d.etablissement_id AND i.dispense_id = d.id)
       AND NOT EXISTS (SELECT 1 FROM public.ent_san_inaptitude i
                        WHERE i.etablissement_id = d.etablissement_id AND i.eleve_id = d.eleve_id AND i.matiere = 'eps'
                          AND i.du <= d.fin AND i.au >= d.debut AND (i.levee_le IS NULL OR i.levee_le > d.debut))
       AND EXISTS (SELECT 1 FROM public.ent_eleve e WHERE e.etablissement_id = d.etablissement_id AND e.id = d.eleve_id)
    ON CONFLICT DO NOTHING;
    GET DIAGNOSTICS n = ROW_COUNT;
    RETURN n;
END;
$$;

SELECT public.ent_san_inaptitude_reprendre(e.etablissement_id)
  FROM (SELECT DISTINCT etablissement_id FROM public.ent_dispense_vs WHERE motif = 'medical') e;

SELECT public.ent_rls_poser(ARRAY['ent_san_inaptitude']);
