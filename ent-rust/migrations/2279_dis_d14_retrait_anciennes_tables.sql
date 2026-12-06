-- Socle 13, lot D14 : retrait des anciennes tables de la discipline (`13_DISCIPLINE.md` §26 n° 4, §27.2 : 2279).
-- Seule migration destructrice du socle. Décision de Florian (2026-11-30) : il n'y a pas de production ni de donnée
-- réelle à garder, donc ni archive ni reprise ; on retire l'ancienne génération plutôt que de la laisser en doublon.
-- Ajoutée en fin du tableau de `migrate.rs` (règle 38, après 2273) ; `MIGRATION_TAG` inchangé (3808).
--
-- Rejouable : chaque ordre est `IF EXISTS`. Au rejeu complet (tests), 019, 054, 061, 069, 081, 133, 134 et 714
-- recréent les anciennes tables, 2273 la correspondance de reprise, puis cette migration les retire de nouveau ; la
-- colonne `repris_de` de 2270 est reposée par une garde de rejeu (`migrate.rs`, `GARDES_DE_REJEU`) avant 2270.
-- Pas de `CASCADE` : une dépendance inattendue fait échouer la migration au lieu d'emporter un objet en silence.
-- Aucune fonction créée ici sans `SET search_path = pg_catalog, public, pg_temp`, relations qualifiées `public.`.

-- 1. Lien des signaux d'assiduité vers l'ancienne commission « vie scolaire » (061) : la colonne part avec la table.
ALTER TABLE public.ent_absence_signal DROP COLUMN IF EXISTS commission_dossier_id;

-- 2. Ancienne commission « vie scolaire » (054) et son gel (714).
DROP TABLE IF EXISTS public.ent_vs_commission_dossier;
DROP TABLE IF EXISTS public.ent_vs_commission;
DROP FUNCTION IF EXISTS public.ent_vs_commission_dossier_gel_d0();

-- 3. Punitions et procédures de la génération S2-4 (133, 134, 714).
DROP TABLE IF EXISTS public.ent_procedure_disciplinaire;
DROP TABLE IF EXISTS public.ent_punition;
DROP TABLE IF EXISTS public.ent_punition_type;
DROP TABLE IF EXISTS public.ent_regle_effacement;

-- 4. Incidents et sanctions de la génération P0 (019).
DROP TABLE IF EXISTS public.ent_sanction;
DROP TABLE IF EXISTS public.ent_sanction_motif;
DROP TABLE IF EXISTS public.ent_sanction_type;
DROP TABLE IF EXISTS public.ent_incident;
DROP TABLE IF EXISTS public.ent_incident_type;

-- 5. Alertes CPE (069) et éditions de vie scolaire (081) : remplacées par la vigilance (lot D10) et les natures de
--    documents du socle 7.
DROP TABLE IF EXISTS public.ent_alerte_cpe;
DROP TABLE IF EXISTS public.ent_edition_vs;

-- 6. Correspondance de reprise (2273) : sans anciennes tables, plus rien à reprendre.
DROP TABLE IF EXISTS public.ent_dis_reprise_correspondance;
DROP FUNCTION IF EXISTS public.ent_dis_reprise_correspondance_garde();

-- 7. Cas de commission éducative requalifiés depuis l'ancienne commission (2270) : la colonne `repris_de` n'a plus
--    d'objet. La garde de saisine est reposée sans elle, puis l'index et la colonne sont retirés.
CREATE OR REPLACE FUNCTION public.ent_dis_commission_cas_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_commission_cas : un cas se retire, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat IN ('examine', 'refuse', 'retire') AND NEW.eleve_id IS NOT DISTINCT FROM OLD.eleve_id THEN
        RAISE EXCEPTION 'ent_dis_commission_cas : cas tranché, figé' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.motif, NEW.expose, NEW.propose_par, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.motif, OLD.expose, OLD.propose_par, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_commission_cas : saisine figée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP INDEX IF EXISTS public.ent_dis_commission_cas_repris_uq;
ALTER TABLE public.ent_dis_commission_cas DROP COLUMN IF EXISTS repris_de;
