-- Socle 21, lot V15 « secrétariat des bulletins », gardes (718, plage d'extension 701–719 du socle 21).
--
-- 1. Journaux en ajout seul (UPDATE, DELETE et TRUNCATE refusés) : contrôles et leurs lignes, destinataires figés, lots et enveloppes, duplicata, recherches
--    dans les archives, registres et leurs pièces, dossiers de transfert. Ni modification ni suppression (preuve de ce
--    qui a été envoyé, à qui, et de qui a consulté les archives).
-- 2. Programmation : seules les transitions « programmee → executee | annulee | echouee » ; rien d'autre ne change
--    (date de mise en ligne, classe, période, contrôle et auteur figés : pour changer l'heure, on annule et on reprogramme).
--
-- Additive et rejouable ; posée en fin de tableau, après 717 (règle 38) ; chaque fonction porte son `search_path`.

CREATE OR REPLACE FUNCTION ent_trg_eva_v15_ajout_seul() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    RAISE EXCEPTION '% : journal en ajout seul (V15)', TG_TABLE_NAME USING ERRCODE = '23514';
END
$$;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['eva_v15_controle', 'eva_v15_controle_ligne', 'eva_v15_destinataire', 'eva_v15_lot',
                             'eva_v15_lot_piece', 'eva_v15_duplicata', 'eva_v15_archive_recherche', 'eva_v15_registre',
                             'eva_v15_registre_piece', 'eva_v15_transfert'] LOOP
        EXECUTE format('DROP TRIGGER IF EXISTS eva_v15_ajout_seul ON %I', t);
        EXECUTE format('CREATE TRIGGER eva_v15_ajout_seul BEFORE UPDATE OR DELETE ON %I '
                       'FOR EACH ROW EXECUTE FUNCTION ent_trg_eva_v15_ajout_seul()', t);
        EXECUTE format('DROP TRIGGER IF EXISTS eva_v15_vidage ON %I', t);
        EXECUTE format('CREATE TRIGGER eva_v15_vidage BEFORE TRUNCATE ON %I '
                       'FOR EACH STATEMENT EXECUTE FUNCTION ent_trg_eva_v15_ajout_seul()', t);
    END LOOP;
END
$$;

CREATE OR REPLACE FUNCTION ent_trg_eva_v15_programmation_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'programmation de publication : suppression interdite' USING ERRCODE = '23514';
    END IF;
    IF OLD.statut <> 'programmee' THEN
        RAISE EXCEPTION 'programmation de publication close : aucune modification' USING ERRCODE = '23514';
    END IF;
    IF NEW.statut NOT IN ('executee', 'annulee', 'echouee') THEN
        RAISE EXCEPTION 'transition de programmation interdite' USING ERRCODE = '23514';
    END IF;
    IF NEW.id IS DISTINCT FROM OLD.id
       OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.classe_id IS DISTINCT FROM OLD.classe_id
       OR NEW.periode_id IS DISTINCT FROM OLD.periode_id
       OR NEW.controle_id IS DISTINCT FROM OLD.controle_id
       OR NEW.publier_a IS DISTINCT FROM OLD.publier_a
       OR NEW.remise_main_propre_le IS DISTINCT FROM OLD.remise_main_propre_le
       OR NEW.programme_par IS DISTINCT FROM OLD.programme_par
       OR NEW.programme_le IS DISTINCT FROM OLD.programme_le THEN
        RAISE EXCEPTION 'programmation de publication : champs figés' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;

DROP TRIGGER IF EXISTS eva_v15_programmation_garde ON eva_v15_programmation;
CREATE TRIGGER eva_v15_programmation_garde BEFORE UPDATE OR DELETE ON eva_v15_programmation
    FOR EACH ROW EXECUTE FUNCTION ent_trg_eva_v15_programmation_garde();
DROP TRIGGER IF EXISTS eva_v15_vidage ON eva_v15_programmation;
CREATE TRIGGER eva_v15_vidage BEFORE TRUNCATE ON eva_v15_programmation
    FOR EACH STATEMENT EXECUTE FUNCTION ent_trg_eva_v15_ajout_seul();
