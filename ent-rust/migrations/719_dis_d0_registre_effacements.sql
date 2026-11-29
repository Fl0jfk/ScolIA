-- Socle 13, lot D0, second temps (§32.8 : « 2261 reçoit le registre des effacements » ; numéro 719 attribué par le
-- coordinateur). Additive et rejouable ; ajoutée en fin du tableau de `migrate.rs`, juste après 714 (règle 38) ; fonctions avec `search_path` fixé.
--
-- Registre MINIMAL des effacements R511-13 IV : une ligne par sanction effacée, sans texte ni rien qui reconstitue
-- la sanction (ni catégorie, ni date de prononcé : contre-revue M9) ; seulement l'identifiant, l'échéance, le motif
-- et l'instant. Il sert au rejeu après une restauration partielle (une sanction restaurée avec son texte est effacée
-- à nouveau par la tâche) et de preuve d'effacement sans contenu. Ajout seul, sauf la purge des lignes de plus de
-- trois ans (durée de conservation du registre, choix prudent D-069 : au-delà, aucune sauvegarde restaurable ne
-- contient plus la sanction) ; ni mise à jour, ni TRUNCATE.

CREATE TABLE IF NOT EXISTS public.ent_dis_effacement (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL,
    sanction_id UUID NOT NULL,
    echeance DATE NOT NULL,
    motif TEXT NOT NULL,
    efface_par_user_id UUID,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_effacement_motif_chk CHECK (motif IN ('delai_reglementaire', 'rejeu')),
    CONSTRAINT ent_dis_effacement_uq UNIQUE (etablissement_id, sanction_id)
);

CREATE OR REPLACE FUNCTION ent_dis_effacement_ajout_seul() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' AND OLD.created_at < now() - interval '3 years' THEN
        RETURN OLD;
    END IF;
    RAISE EXCEPTION 'registre des effacements : ajout seul' USING ERRCODE = '23514';
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_effacement_ajout_seul_trg ON public.ent_dis_effacement;
CREATE TRIGGER ent_dis_effacement_ajout_seul_trg
    BEFORE UPDATE OR DELETE ON public.ent_dis_effacement
    FOR EACH ROW EXECUTE FUNCTION ent_dis_effacement_ajout_seul();
DROP TRIGGER IF EXISTS ent_dis_effacement_sans_truncate_trg ON public.ent_dis_effacement;
CREATE TRIGGER ent_dis_effacement_sans_truncate_trg
    BEFORE TRUNCATE ON public.ent_dis_effacement
    FOR EACH STATEMENT EXECUTE FUNCTION ent_dis_effacement_ajout_seul();

SELECT ent_rls_poser(ARRAY['ent_dis_effacement']);
