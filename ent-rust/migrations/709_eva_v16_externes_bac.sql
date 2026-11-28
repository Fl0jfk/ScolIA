-- Socle 21, lot V16 « enseignements externes et contrôle du baccalauréat » (plage d'extension 700–719 ; EVA-240 à 242,
-- EVA-280, R-V38, R-V45, R-29, CE-67, CE-68, CE-91).
--
--   * `eva_relance_externe` : relance de l'organisme qui évalue un enseignement suivi hors de l'établissement (CNED,
--     autre lycée, conservatoire…) avant l'arrêt des notes de la classe de l'élève (EVA-242, J-15). ScolIA n'écrit
--     jamais à l'organisme (rien ne passe automatiquement entre deux établissements, D-013, CE-68) : la relance est la
--     TRACE d'un geste du secrétariat ou de la direction (canal, message préparé ou relu, auteur, jour). Ajout seul ;
--     une relance par enseignement, période et jour ;
--   * `eva_enseignement_externe_journal` : journal en ajout seul des évolutions d'un enseignement externe permises par
--     la garde de 477 (clôture `au`, libellé de l'organisme, référent), avec l'auteur et le motif : la déclaration de
--     V5 changeait sans attribution.
-- Le contrôle du baccalauréat (EVA-280) est une LECTURE (moteur de V1, dispenses de V4, convocations de remplacement de
-- V4) : il n'écrit rien. Additive et rejouable ; aucune migration versée n'est modifiée (règle 25) ; posée en FIN de
-- tableau (règle 38) ; chaque fonction porte `SET search_path = pg_catalog, public, pg_temp` et ne lit que des
-- relations `public.`.

-- ── Relances des organismes externes ─────────────────────────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS public.eva_relance_externe (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    enseignement_externe_id UUID NOT NULL,
    periode_id UUID NOT NULL,
    -- Classe de rattachement de l'élève pour la période (celle dont la date d'arrêt fait l'échéance).
    classe_id UUID NOT NULL,
    -- Jour de l'établissement du geste (unicité « une relance par jour ») et date d'arrêt visée.
    jour DATE NOT NULL,
    echeance DATE NOT NULL,
    canal TEXT NOT NULL CHECK (canal IN ('courriel', 'telephone', 'courrier', 'autre')),
    message TEXT NOT NULL CHECK (char_length(btrim(message)) BETWEEN 3 AND 2000),
    par UUID NOT NULL,
    le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT eva_relance_externe_ens_fk FOREIGN KEY (enseignement_externe_id, etablissement_id)
        REFERENCES public.eva_enseignement_externe (id, etablissement_id),
    CONSTRAINT eva_relance_externe_periode_fk FOREIGN KEY (periode_id, etablissement_id)
        REFERENCES public.ent_periode (id, etablissement_id),
    CONSTRAINT eva_relance_externe_classe_fk FOREIGN KEY (classe_id, etablissement_id)
        REFERENCES public.ent_classe (id, etablissement_id),
    CONSTRAINT eva_relance_externe_jour_uq UNIQUE (etablissement_id, enseignement_externe_id, periode_id, jour)
);
CREATE INDEX IF NOT EXISTS eva_relance_externe_idx
    ON public.eva_relance_externe (etablissement_id, periode_id, enseignement_externe_id, le);
DROP TRIGGER IF EXISTS eva_relance_externe_ajout_seul ON public.eva_relance_externe;
CREATE TRIGGER eva_relance_externe_ajout_seul BEFORE UPDATE OR DELETE ON public.eva_relance_externe
    FOR EACH ROW EXECUTE FUNCTION ent_trg_eva_ajout_seul();
DROP TRIGGER IF EXISTS eva_relance_externe_vidage ON public.eva_relance_externe;
CREATE TRIGGER eva_relance_externe_vidage BEFORE TRUNCATE ON public.eva_relance_externe
    FOR EACH STATEMENT EXECUTE FUNCTION ent_trg_eva_ajout_seul();

-- ── Journal des évolutions d'un enseignement externe ─────────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS public.eva_enseignement_externe_journal (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    enseignement_externe_id UUID NOT NULL,
    au_avant DATE,
    au_apres DATE,
    organisme_libelle_avant TEXT,
    organisme_libelle_apres TEXT,
    referent_avant TEXT,
    referent_apres TEXT,
    motif TEXT NOT NULL CHECK (char_length(btrim(motif)) BETWEEN 3 AND 500),
    par UUID NOT NULL,
    le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT eva_ens_externe_journal_ens_fk FOREIGN KEY (enseignement_externe_id, etablissement_id)
        REFERENCES public.eva_enseignement_externe (id, etablissement_id)
);
CREATE INDEX IF NOT EXISTS eva_ens_externe_journal_idx
    ON public.eva_enseignement_externe_journal (etablissement_id, enseignement_externe_id, le);
DROP TRIGGER IF EXISTS eva_ens_externe_journal_ajout_seul ON public.eva_enseignement_externe_journal;
CREATE TRIGGER eva_ens_externe_journal_ajout_seul BEFORE UPDATE OR DELETE ON public.eva_enseignement_externe_journal
    FOR EACH ROW EXECUTE FUNCTION ent_trg_eva_ajout_seul();
DROP TRIGGER IF EXISTS eva_ens_externe_journal_vidage ON public.eva_enseignement_externe_journal;
CREATE TRIGGER eva_ens_externe_journal_vidage BEFORE TRUNCATE ON public.eva_enseignement_externe_journal
    FOR EACH STATEMENT EXECUTE FUNCTION ent_trg_eva_ajout_seul();

-- ── Élèves d'une classe pour une période (V16) ──────────────────────────────────────────────────────────────────────
-- Ceux dont la DERNIÈRE affectation de classe qui recoupe la période est cette classe : un élève parti en cours de
-- période reste dans la classe qu'il a quittée en dernier (même règle que le moteur pour les coefficients).
CREATE OR REPLACE FUNCTION eva_v16_eleves_classe_periode(p_etab uuid, p_periode uuid, p_classe uuid)
RETURNS TABLE (eleve_id uuid)
LANGUAGE sql STABLE
SET search_path = pg_catalog, public, pg_temp AS $$
    SELECT q.eleve_id FROM (
        SELECT DISTINCT ON (a.eleve_id) a.eleve_id, a.classe_id
          FROM public.ent_affectation a
          JOIN public.ent_periode p ON p.id = p_periode AND p.etablissement_id = a.etablissement_id
         WHERE a.etablissement_id = p_etab AND a.classe_id IS NOT NULL AND a.annee_id = p.annee_id
           AND a.date_debut <= p.date_fin AND (a.date_fin IS NULL OR a.date_fin >= p.date_debut)
           AND a.eleve_id IN (SELECT a2.eleve_id FROM public.ent_affectation a2
                               WHERE a2.etablissement_id = p_etab AND a2.classe_id = p_classe)
         ORDER BY a.eleve_id, a.date_debut DESC, a.id
    ) q
     WHERE q.classe_id = p_classe
$$;

SELECT ent_rls_poser(ARRAY['eva_relance_externe', 'eva_enseignement_externe_journal']);
