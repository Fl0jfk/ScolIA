-- 2440 — Socle 22, lot C0 « correctifs urgents » (CD1) : journal des écrasements de positionnements.
-- Conception : docs/socles/22_COMPETENCES.md §2.2 (CD1), §22 (M1), §23.2.
--
-- Avant ce lot, ré-évaluer une compétence écrasait le niveau, le commentaire, l'auteur et la date d'origine
-- (UPSERT de `ent_competence_evaluation`) : aucune preuve possible en cas de contestation. Ce journal conserve
-- l'ANCIENNE valeur de chaque ligne au moment où elle est remplacée, par déclencheur (aucun appelant ne peut l'oublier).
-- Ajout seul : ni modification ni suppression. Additive et rejouable ; RLS posée.

CREATE TABLE IF NOT EXISTS ent_competence_evaluation_journal (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    evaluation_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    item_id UUID NOT NULL,
    periode_id UUID NOT NULL,
    -- Ancienne valeur (celle qui vient d'être remplacée) : niveau, commentaire, auteur et date de saisie d'origine.
    niveau TEXT NOT NULL,
    commentaire TEXT,
    auteur_user_id UUID NOT NULL,
    saisi_le TIMESTAMPTZ NOT NULL,
    -- Remplacement : qui a remplacé, quand.
    remplace_par_user_id UUID,
    remplace_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_competence_evaluation_journal_etab_id_uq UNIQUE (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_competence_evaluation_journal_eleve_idx
    ON ent_competence_evaluation_journal (etablissement_id, eleve_id, periode_id, remplace_le);
CREATE INDEX IF NOT EXISTS ent_competence_evaluation_journal_eval_idx
    ON ent_competence_evaluation_journal (etablissement_id, evaluation_id, remplace_le);

-- Ajout seul.
CREATE OR REPLACE FUNCTION ent_competence_evaluation_journal_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    RAISE EXCEPTION 'ent_competence_evaluation_journal : journal en ajout seul (modification et suppression interdites)'
        USING ERRCODE = '42501';
END;
$$;
DROP TRIGGER IF EXISTS ent_competence_evaluation_journal_garde ON ent_competence_evaluation_journal;
CREATE TRIGGER ent_competence_evaluation_journal_garde
    BEFORE UPDATE OR DELETE ON ent_competence_evaluation_journal
    FOR EACH ROW EXECUTE FUNCTION ent_competence_evaluation_journal_garde();

-- Copie de l'ancienne valeur quand une évaluation est modifiée (niveau, commentaire ou auteur). Une réécriture
-- identique (même niveau, même commentaire, même auteur) ne laisse pas de trace : rien n'a changé.
CREATE OR REPLACE FUNCTION ent_competence_evaluation_copier_ancien() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF NEW.niveau IS DISTINCT FROM OLD.niveau
       OR NEW.commentaire IS DISTINCT FROM OLD.commentaire
       OR NEW.auteur_user_id IS DISTINCT FROM OLD.auteur_user_id THEN
        INSERT INTO ent_competence_evaluation_journal (
            etablissement_id, evaluation_id, eleve_id, item_id, periode_id,
            niveau, commentaire, auteur_user_id, saisi_le, remplace_par_user_id
        ) VALUES (
            OLD.etablissement_id, OLD.id, OLD.eleve_id, OLD.item_id, OLD.periode_id,
            OLD.niveau, OLD.commentaire, OLD.auteur_user_id, OLD.maj_at, NEW.auteur_user_id
        );
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_competence_evaluation_copier_ancien ON ent_competence_evaluation;
CREATE TRIGGER ent_competence_evaluation_copier_ancien
    BEFORE UPDATE ON ent_competence_evaluation
    FOR EACH ROW EXECUTE FUNCTION ent_competence_evaluation_copier_ancien();

SELECT ent_rls_poser(ARRAY['ent_competence_evaluation_journal']);
