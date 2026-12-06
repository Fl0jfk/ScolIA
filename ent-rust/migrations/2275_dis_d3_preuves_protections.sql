-- 2275 — Socle 13, lot D3, compléments de la passe personas (`13_DISCIPLINE.md` §32.4, §32.5, §32.7, §32.8) : preuve
-- de notification complète (R-DS33 à R-DS35 : authentification forte, refus de signer avec un témoin, bordereau des
-- recommandés), notification protégée (R-DS40), interprète (R-DS42), élève avec PPS et droit de se taire expliqué
-- oralement (R-DS43), choix de l'élève majeur d'informer ses parents (R-DS44), version occultée d'une pièce (R-DS37),
-- demande écrite de saisine du conseil et sa réponse motivée (D511-30, DIS-321).
-- Additive et rejouable (E8) ; à la fin de `migrate.rs` (règle 38) ; aucune colonne JSON ni tableau (D-036) ; clés
-- étrangères composites (E2) ; textes bornés ; RLS par `ent_rls_poser` (580) ; fonctions avec `search_path` fixé.

-- ── Bordereau des recommandés (secrétariat, §12.2) ─────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_dis_bordereau (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    depose_le DATE NOT NULL,
    bureau TEXT CHECK (bureau IS NULL OR char_length(btrim(bureau)) BETWEEN 1 AND 80),
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_bordereau_etab_id_uq UNIQUE (etablissement_id, id)
);
DROP TRIGGER IF EXISTS ent_dis_bordereau_ajout_seul_trg ON public.ent_dis_bordereau;
CREATE TRIGGER ent_dis_bordereau_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_dis_bordereau
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_ajout_seul();

-- ── Exemplaires : preuve complète (R-DS33, R-DS35) ──────────────────────────────────────────────────────────
ALTER TABLE public.ent_dis_piece_emise ADD COLUMN IF NOT EXISTS bordereau_id UUID;
ALTER TABLE public.ent_dis_piece_emise ADD COLUMN IF NOT EXISTS authentification_forte BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE public.ent_dis_piece_emise ADD COLUMN IF NOT EXISTS refus_temoin_user_id UUID;
ALTER TABLE public.ent_dis_piece_emise ADD COLUMN IF NOT EXISTS avisee_le TIMESTAMPTZ;
-- R-DS40 : exemplaire d'une notification protégée (sans dates d'exécution ni lieu d'accueil).
ALTER TABLE public.ent_dis_piece_emise ADD COLUMN IF NOT EXISTS protegee BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE public.ent_dis_piece_emise DROP CONSTRAINT IF EXISTS ent_dis_piece_emise_bordereau_fk;
ALTER TABLE public.ent_dis_piece_emise ADD CONSTRAINT ent_dis_piece_emise_bordereau_fk
    FOREIGN KEY (etablissement_id, bordereau_id) REFERENCES public.ent_dis_bordereau (etablissement_id, id);
ALTER TABLE public.ent_dis_piece_emise DROP CONSTRAINT IF EXISTS ent_dis_piece_emise_bordereau_chk;
ALTER TABLE public.ent_dis_piece_emise ADD CONSTRAINT ent_dis_piece_emise_bordereau_chk
    CHECK (bordereau_id IS NULL OR mode = 'recommande');
-- Un refus de signer est constaté par un témoin nommé (DIS-301).
ALTER TABLE public.ent_dis_piece_emise DROP CONSTRAINT IF EXISTS ent_dis_piece_emise_refus_chk;
ALTER TABLE public.ent_dis_piece_emise ADD CONSTRAINT ent_dis_piece_emise_refus_chk
    CHECK ((etat = 'refusee') = (refus_temoin_user_id IS NOT NULL));
-- Le coffre ne vaut notification qu'ouvert après authentification forte : sans elle, l'exemplaire reste « émis ».
ALTER TABLE public.ent_dis_piece_emise DROP CONSTRAINT IF EXISTS ent_dis_piece_emise_coffre_chk;
ALTER TABLE public.ent_dis_piece_emise ADD CONSTRAINT ent_dis_piece_emise_coffre_chk
    CHECK (mode <> 'coffre' OR etat <> 'distribuee' OR authentification_forte);
CREATE INDEX IF NOT EXISTS ent_dis_piece_emise_a_deposer_idx ON public.ent_dis_piece_emise (etablissement_id, emise_le)
    WHERE mode = 'recommande' AND bordereau_id IS NULL AND etat = 'emise';

-- Garde des exemplaires recréée : le bordereau se pose une fois ; la protection est figée.
CREATE OR REPLACE FUNCTION public.ent_dis_piece_emise_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_piece_emise : un exemplaire ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.piece_id <> OLD.piece_id
       OR NEW.procedure_id <> OLD.procedure_id OR NEW.destinataire_id <> OLD.destinataire_id
       OR NEW.mode <> OLD.mode OR NEW.emise_le <> OLD.emise_le OR NEW.cree_le <> OLD.cree_le
       OR NEW.protegee <> OLD.protegee
       OR (OLD.bordereau_id IS NOT NULL AND NEW.bordereau_id IS DISTINCT FROM OLD.bordereau_id) THEN
        RAISE EXCEPTION 'ent_dis_piece_emise : exemplaire figé' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat IN ('distribuee', 'non_reclamee', 'retournee', 'refusee') THEN
        RAISE EXCEPTION 'ent_dis_piece_emise : remise close' USING ERRCODE = '23514';
    END IF;
    IF OLD.date_retenue IS NOT NULL AND NEW.date_retenue IS DISTINCT FROM OLD.date_retenue THEN
        RAISE EXCEPTION 'ent_dis_piece_emise : date retenue figée' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;

-- ── Défense : interprète (R-DS42) ───────────────────────────────────────────────────────────────────────────
ALTER TABLE public.ent_dis_defense ADD COLUMN IF NOT EXISTS interprete_libelle TEXT;
ALTER TABLE public.ent_dis_defense ADD COLUMN IF NOT EXISTS interprete_langue TEXT;
ALTER TABLE public.ent_dis_defense DROP CONSTRAINT IF EXISTS ent_dis_defense_interprete_chk;
ALTER TABLE public.ent_dis_defense ADD CONSTRAINT ent_dis_defense_interprete_chk CHECK (
    (interprete_libelle IS NULL) = (interprete_langue IS NULL)
    AND (interprete_libelle IS NULL OR char_length(btrim(interprete_libelle)) BETWEEN 1 AND 80)
    AND (interprete_langue IS NULL OR char_length(btrim(interprete_langue)) BETWEEN 1 AND 40));

-- ── Procédure : PPS (R-DS43), droit de se taire expliqué oralement (DIS-310) ────────────────────────────────
ALTER TABLE public.ent_dis_procedure ADD COLUMN IF NOT EXISTS referent_pps_informe_le TIMESTAMPTZ;
ALTER TABLE public.ent_dis_procedure ADD COLUMN IF NOT EXISTS referent_pps_informe_par UUID;
ALTER TABLE public.ent_dis_procedure ADD COLUMN IF NOT EXISTS silence_explique_le TIMESTAMPTZ;
ALTER TABLE public.ent_dis_procedure ADD COLUMN IF NOT EXISTS silence_explique_par UUID;
ALTER TABLE public.ent_dis_procedure DROP CONSTRAINT IF EXISTS ent_dis_procedure_pps_chk;
ALTER TABLE public.ent_dis_procedure ADD CONSTRAINT ent_dis_procedure_pps_chk CHECK (
    (referent_pps_informe_le IS NULL) = (referent_pps_informe_par IS NULL)
    AND (silence_explique_le IS NULL) = (silence_explique_par IS NULL));

-- ── Version occultée d'une pièce de l'incident (R-DS37, DIS-307) ────────────────────────────────────────────
-- Les pièces d'incident sont en ajout seul (2263) : la version occultée est une ligne à part, une par pièce. Seule
-- elle sort du cercle restreint (famille, personne qui assiste).
CREATE TABLE IF NOT EXISTS public.ent_dis_piece_occultee (
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    incident_piece_id UUID NOT NULL,
    document_id UUID NOT NULL,
    occultee_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (etablissement_id, incident_piece_id),
    CONSTRAINT ent_dis_piece_occultee_piece_fk FOREIGN KEY (etablissement_id, incident_piece_id)
        REFERENCES public.ent_dis_incident_piece (etablissement_id, id),
    CONSTRAINT ent_dis_piece_occultee_document_fk FOREIGN KEY (etablissement_id, document_id)
        REFERENCES public.ent_doc_document (etablissement_id, id)
);
DROP TRIGGER IF EXISTS ent_dis_piece_occultee_ajout_seul_trg ON public.ent_dis_piece_occultee;
CREATE TRIGGER ent_dis_piece_occultee_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_dis_piece_occultee
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_ajout_seul();

-- ── Élève majeur : informer ses parents (R-DS44, DIS-311) ───────────────────────────────────────────────────
-- Ajout seul : le dernier choix fait foi ; révocable par un nouveau choix.
CREATE TABLE IF NOT EXISTS public.ent_dis_choix_parents_majeur (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    informer BOOLEAN NOT NULL,
    choisi_par UUID NOT NULL,
    choisi_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_choix_parents_majeur_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_choix_parents_majeur_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_choix_parents_majeur_idx ON public.ent_dis_choix_parents_majeur (etablissement_id, eleve_id, choisi_le);
CREATE OR REPLACE FUNCTION public.ent_dis_choix_parents_majeur_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND NEW.eleve_id <> OLD.eleve_id
       AND public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
        NEW.modifie_le := now();
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'ent_dis_choix_parents_majeur : ajout seul' USING ERRCODE = '23514';
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_choix_parents_majeur_garde_trg ON public.ent_dis_choix_parents_majeur;
CREATE TRIGGER ent_dis_choix_parents_majeur_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_choix_parents_majeur
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_choix_parents_majeur_garde();

-- ── Demande écrite de saisine du conseil (D511-30, RG-16, DIS-321) ──────────────────────────────────────────
-- Un membre de la communauté éducative demande par écrit la saisine ; un refus est une décision motivée, notifiée au
-- demandeur (pièce `refus_saisine`) et reprise au bilan annuel (RG-27). La saisine elle-même relève du lot D5.
CREATE TABLE IF NOT EXISTS public.ent_dis_demande_saisine (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    demandeur_user_id UUID NOT NULL,
    objet TEXT NOT NULL CHECK (char_length(btrim(objet)) BETWEEN 1 AND 2000),
    demandee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    reponse_due_le DATE NOT NULL,
    reponse TEXT CHECK (reponse IN ('saisine', 'refus_motive')),
    motivation TEXT CHECK (motivation IS NULL OR char_length(btrim(motivation)) BETWEEN 20 AND 4000),
    repondue_par UUID,
    repondue_le TIMESTAMPTZ,
    procedure_id UUID,
    piece_id UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_demande_saisine_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_demande_saisine_reponse_chk CHECK ((reponse IS NULL) = (repondue_le IS NULL)
        AND (reponse IS NULL) = (repondue_par IS NULL)
        AND (reponse IS DISTINCT FROM 'refus_motive' OR (motivation IS NOT NULL AND piece_id IS NOT NULL))
        AND (reponse IS DISTINCT FROM 'saisine' OR procedure_id IS NOT NULL)),
    CONSTRAINT ent_dis_demande_saisine_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_demande_saisine_proc_fk FOREIGN KEY (etablissement_id, procedure_id)
        REFERENCES public.ent_dis_procedure (etablissement_id, id),
    CONSTRAINT ent_dis_demande_saisine_piece_fk FOREIGN KEY (etablissement_id, piece_id)
        REFERENCES public.ent_dis_piece (etablissement_id, id)
);
CREATE OR REPLACE FUNCTION public.ent_dis_demande_saisine_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_demande_saisine : une demande ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_demande_saisine : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    IF OLD.reponse IS NOT NULL OR NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id
       OR NEW.demandeur_user_id <> OLD.demandeur_user_id OR NEW.objet <> OLD.objet
       OR NEW.demandee_le <> OLD.demandee_le OR NEW.reponse_due_le <> OLD.reponse_due_le THEN
        RAISE EXCEPTION 'ent_dis_demande_saisine : demande figée, une seule réponse' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_demande_saisine_garde_trg ON public.ent_dis_demande_saisine;
CREATE TRIGGER ent_dis_demande_saisine_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_demande_saisine
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_demande_saisine_garde();

SELECT ent_rls_poser(ARRAY['ent_dis_bordereau', 'ent_dis_piece_occultee', 'ent_dis_choix_parents_majeur',
                           'ent_dis_demande_saisine']);
