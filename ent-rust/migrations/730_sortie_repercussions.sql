-- 730 — Socle 42, lot V7a : répercussions du cœur sur les séjours (conception 42 §6.4, R-SV3, R-SV35).
-- Chaque effet d'un événement du cœur sur un séjour est journalisé avec sa SOURCE (type et identifiant de l'événement).
-- Deux modes : « auto » (appliqué et tracé) et « tâche » (proposé à l'organisateur, qui décide). Aucune répercussion
-- n'envoie quoi que ce soit aux familles ni aux prestataires (R-SV3). Additive ; une seule table, RLS posée.

CREATE TABLE IF NOT EXISTS ent_sortie_repercussion (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    sortie_id UUID NOT NULL,
    participant_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    -- Source : l'événement du cœur (type codé et identifiant), jamais son contenu.
    evenement_id UUID NOT NULL,
    evenement_type TEXT NOT NULL CHECK (evenement_type IN ('eleve.sortie', 'eleve.decede', 'scolarite.classe_changed')),
    effet TEXT NOT NULL CHECK (effet IN ('participant_retire', 'garder_ou_retirer')),
    mode TEXT NOT NULL CHECK (mode IN ('auto', 'tache')),
    etat TEXT NOT NULL CHECK (etat IN ('appliquee', 'a_traiter', 'traitee', 'ecartee')),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    traitee_le TIMESTAMPTZ,
    traitee_par_user_id UUID,
    decision TEXT CHECK (decision IS NULL OR decision IN ('garder', 'retirer')),
    CONSTRAINT ent_sortie_repercussion_mode_chk CHECK (
        (mode = 'auto' AND etat = 'appliquee' AND traitee_le IS NULL)
        OR (mode = 'tache' AND etat = 'a_traiter' AND traitee_le IS NULL AND decision IS NULL)
        OR (mode = 'tache' AND etat IN ('traitee', 'ecartee') AND traitee_le IS NOT NULL AND traitee_par_user_id IS NOT NULL)),
    CONSTRAINT ent_sortie_repercussion_decision_chk CHECK ((etat = 'traitee') = (decision IS NOT NULL)),
    CONSTRAINT ent_sortie_repercussion_etab_id_uq UNIQUE (etablissement_id, id),
    -- Idempotence : un événement rejoué ne produit pas deux fois le même effet sur un participant.
    CONSTRAINT ent_sortie_repercussion_evt_uq UNIQUE (etablissement_id, evenement_id, participant_id, effet),
    CONSTRAINT ent_sortie_repercussion_participant_fk FOREIGN KEY (etablissement_id, participant_id)
        REFERENCES ent_sortie_participant (etablissement_id, id),
    CONSTRAINT ent_sortie_repercussion_sortie_fk FOREIGN KEY (etablissement_id, sortie_id)
        REFERENCES ent_sortie (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_sortie_repercussion_sortie_idx
    ON ent_sortie_repercussion (etablissement_id, sortie_id, cree_le);
CREATE INDEX IF NOT EXISTS ent_sortie_repercussion_a_traiter_idx
    ON ent_sortie_repercussion (etablissement_id, sortie_id) WHERE etat = 'a_traiter';

-- Ajout seul, sauf la décision d'une tâche (de « a_traiter » vers « traitee » ou « ecartee », une seule fois) ; jamais de
-- suppression.
CREATE OR REPLACE FUNCTION ent_sortie_repercussion_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'UPDATE'
       AND OLD.etat = 'a_traiter' AND NEW.etat IN ('traitee', 'ecartee')
       AND NEW.id = OLD.id AND NEW.etablissement_id = OLD.etablissement_id AND NEW.sortie_id = OLD.sortie_id
       AND NEW.participant_id = OLD.participant_id AND NEW.eleve_id = OLD.eleve_id
       AND NEW.evenement_id = OLD.evenement_id AND NEW.evenement_type = OLD.evenement_type
       AND NEW.effet = OLD.effet AND NEW.mode = OLD.mode AND NEW.cree_le = OLD.cree_le THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'ent_sortie_repercussion : journal en ajout seul (seule la décision d''une tâche se pose, une fois)'
        USING ERRCODE = '42501';
END;
$$;

DROP TRIGGER IF EXISTS ent_sortie_repercussion_garde ON ent_sortie_repercussion;
CREATE TRIGGER ent_sortie_repercussion_garde
    BEFORE UPDATE OR DELETE ON ent_sortie_repercussion
    FOR EACH ROW EXECUTE FUNCTION ent_sortie_repercussion_garde();

SELECT ent_rls_poser(ARRAY['ent_sortie_repercussion']);
