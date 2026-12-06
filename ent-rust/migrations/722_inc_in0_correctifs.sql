-- Socle 35 (besoins éducatifs particuliers, inclusion), lot IN0 « correctifs urgents » : MIG-2 du plan (§21), sur
-- les tables historiques 016 et 212. Plage réservée 722–723 (la plage 2700–2719 de la conception n'est pas utilisée :
-- numéros attribués par le coordinateur, vérifiés libres sur toutes les branches distantes le 2026-11-28).
--
-- * DINC-08 : clés étrangères composées (`etablissement_id`, `eleve_id`) vers `ent_eleve` sur `ent_amenagement`,
--   `ent_aesh_affectation`, `ent_equipe_reunion` (E2 : aucune ligne rattachée à l'élève d'un autre établissement) ;
--   le lien vers le dispositif devient composé (`etablissement_id`, `dispositif_id`) et **RESTRICT** : un dispositif
--   ne disparaît plus en laissant ses aménagements, son AESH ou ses réunions sans cadre (l'ancien `ON DELETE SET NULL`
--   effaçait la trace). Les clés sont posées NOT VALID puis validées si aucune ligne existante ne les contredit ;
--   sinon elles restent NOT VALID (appliquées aux nouvelles écritures) et sont signalées au démarrage
--   (`CONTRAINTES_A_VALIDER`).
-- * DINC-05 : `pai` (document médical du socle 34) et `gevasco` (document d'évaluation envoyé à la MDPH) ne sont plus
--   des « dispositifs » : gel par déclencheur, aucune nouvelle ligne ni aucun passage d'une ligne vers ces types. Les
--   lignes existantes restent (reprise en IN2, MIG-3).
--
-- Additive et rejouable ; aucune migration versée n'est modifiée (règle 25) ; en fin de tableau (règle 38). La fonction
-- porte `SET search_path = pg_catalog, public, pg_temp` et qualifie ses relations.

-- Cible des clés composées vers le dispositif.
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint WHERE conname = 'ent_eleve_dispositif_etab_id_uniq') THEN
        ALTER TABLE public.ent_eleve_dispositif
            ADD CONSTRAINT ent_eleve_dispositif_etab_id_uniq UNIQUE (etablissement_id, id);
    END IF;
END $$;

-- Clés composées vers l'élève et vers le dispositif, posées NOT VALID.
DO $$
DECLARE
    t TEXT;
BEGIN
    FOREACH t IN ARRAY ARRAY['ent_amenagement', 'ent_aesh_affectation', 'ent_equipe_reunion'] LOOP
        IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
                        WHERE conname = t || '_eleve_etab_fkey' AND conrelid = pg_catalog.to_regclass('public.' || t)) THEN
            EXECUTE pg_catalog.format(
                'ALTER TABLE public.%I ADD CONSTRAINT %I FOREIGN KEY (etablissement_id, eleve_id)
                 REFERENCES public.ent_eleve (etablissement_id, id) NOT VALID', t, t || '_eleve_etab_fkey');
        END IF;
        -- L'ancienne clé simple `ON DELETE SET NULL` vers le dispositif est remplacée par une clé composée RESTRICT.
        EXECUTE pg_catalog.format('ALTER TABLE public.%I DROP CONSTRAINT IF EXISTS %I', t, t || '_dispositif_id_fkey');
        IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint
                        WHERE conname = t || '_dispositif_etab_fkey' AND conrelid = pg_catalog.to_regclass('public.' || t)) THEN
            EXECUTE pg_catalog.format(
                'ALTER TABLE public.%I ADD CONSTRAINT %I FOREIGN KEY (etablissement_id, dispositif_id)
                 REFERENCES public.ent_eleve_dispositif (etablissement_id, id) ON DELETE RESTRICT NOT VALID',
                t, t || '_dispositif_etab_fkey');
        END IF;
    END LOOP;
END $$;

-- Validation tentée contrainte par contrainte : une ligne existante hors règle laisse la contrainte NOT VALID (signalée
-- au démarrage), sans faire échouer la migration.
DO $$
DECLARE
    c RECORD;
BEGIN
    FOR c IN
        SELECT r.conrelid::regclass::text AS tbl, r.conname::text AS nom
          FROM pg_catalog.pg_constraint r
         WHERE NOT r.convalidated
           AND r.conname IN ('ent_amenagement_eleve_etab_fkey', 'ent_aesh_affectation_eleve_etab_fkey',
                             'ent_equipe_reunion_eleve_etab_fkey', 'ent_amenagement_dispositif_etab_fkey',
                             'ent_aesh_affectation_dispositif_etab_fkey', 'ent_equipe_reunion_dispositif_etab_fkey')
    LOOP
        BEGIN
            EXECUTE pg_catalog.format('ALTER TABLE %s VALIDATE CONSTRAINT %I', c.tbl, c.nom);
        EXCEPTION WHEN foreign_key_violation THEN
            RAISE WARNING 'IN0 : contrainte % non validée (lignes existantes hors règle)', c.nom;
        END;
    END LOOP;
END $$;

-- DINC-05 : gel des types `pai` et `gevasco`.
CREATE OR REPLACE FUNCTION public.ent_trg_inc_dispositif_kind_gele() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF NEW.kind IN ('pai', 'gevasco')
       AND (TG_OP = 'INSERT' OR OLD.kind IS DISTINCT FROM NEW.kind) THEN
        RAISE EXCEPTION 'type de dispositif gelé : % (socle 35, IN0)', NEW.kind
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END
$$;

DROP TRIGGER IF EXISTS ent_inc_dispositif_kind_gele ON public.ent_eleve_dispositif;
CREATE TRIGGER ent_inc_dispositif_kind_gele BEFORE INSERT OR UPDATE OF kind ON public.ent_eleve_dispositif
    FOR EACH ROW EXECUTE FUNCTION public.ent_trg_inc_dispositif_kind_gele();
