-- 2805 — Socle 40, lot R5 (première tranche) : les 14 allergènes déclarés par ligne de menu (entrée, plat, dessert).
--
-- * règlement (UE) 1169/2011 (annexe II) : 14 allergènes, information écrite pour les repas servis en collectivité ;
-- * une déclaration par ligne de menu : allergènes présents, traces possibles ; une ligne sans déclaration se lit
--   « non renseigné » côté lecteur (jamais « sans allergène ») ;
-- * modifier le texte d'une ligne efface sa déclaration (CRS-24 : jamais d'allergènes périmés sous un autre plat) ;
-- * le filtre personnel des familles reste local à l'appareil (R-RS17) : aucune table ne le garde.
-- Additive. Règle 38 : en fin de tableau MIGRATIONS ; RLS par `ent_rls_poser`.

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_catalog.pg_constraint WHERE conname = 'ent_menu_cantine_etab_id_uq') THEN
        ALTER TABLE public.ent_menu_cantine ADD CONSTRAINT ent_menu_cantine_etab_id_uq UNIQUE (etablissement_id, id);
    END IF;
END $$;

CREATE TABLE IF NOT EXISTS public.ent_menu_cantine_allergenes (
    etablissement_id UUID NOT NULL,
    menu_id          UUID NOT NULL,
    ligne            TEXT NOT NULL,
    presents         TEXT[] NOT NULL DEFAULT '{}',
    traces           TEXT[] NOT NULL DEFAULT '{}',
    declare_par      UUID NOT NULL,
    declare_le       TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (etablissement_id, menu_id, ligne),
    CONSTRAINT ent_menu_allergenes_menu_fk FOREIGN KEY (etablissement_id, menu_id)
        REFERENCES public.ent_menu_cantine (etablissement_id, id),
    CONSTRAINT ent_menu_allergenes_ligne_chk CHECK (ligne IN ('entree', 'plat', 'dessert')),
    CONSTRAINT ent_menu_allergenes_presents_chk CHECK (presents <@ ARRAY[
        'gluten', 'crustaces', 'oeufs', 'poissons', 'arachides', 'soja', 'lait', 'fruits_a_coque', 'celeri',
        'moutarde', 'sesame', 'sulfites', 'lupin', 'mollusques']::text[]),
    CONSTRAINT ent_menu_allergenes_traces_chk CHECK (traces <@ ARRAY[
        'gluten', 'crustaces', 'oeufs', 'poissons', 'arachides', 'soja', 'lait', 'fruits_a_coque', 'celeri',
        'moutarde', 'sesame', 'sulfites', 'lupin', 'mollusques']::text[]),
    CONSTRAINT ent_menu_allergenes_disjoint_chk CHECK (NOT (presents && traces))
);

CREATE OR REPLACE FUNCTION public.ent_trg_menu_allergenes_invalider() RETURNS trigger
LANGUAGE plpgsql
SET search_path = public, pg_temp
AS $$
BEGIN
    IF NEW.entree IS DISTINCT FROM OLD.entree THEN
        DELETE FROM ent_menu_cantine_allergenes
         WHERE etablissement_id = OLD.etablissement_id AND menu_id = OLD.id AND ligne = 'entree';
    END IF;
    IF NEW.plat IS DISTINCT FROM OLD.plat THEN
        DELETE FROM ent_menu_cantine_allergenes
         WHERE etablissement_id = OLD.etablissement_id AND menu_id = OLD.id AND ligne = 'plat';
    END IF;
    IF NEW.dessert IS DISTINCT FROM OLD.dessert THEN
        DELETE FROM ent_menu_cantine_allergenes
         WHERE etablissement_id = OLD.etablissement_id AND menu_id = OLD.id AND ligne = 'dessert';
    END IF;
    RETURN NEW;
END
$$;

DROP TRIGGER IF EXISTS ent_menu_cantine_allergenes_invalider ON public.ent_menu_cantine;
CREATE TRIGGER ent_menu_cantine_allergenes_invalider
    AFTER UPDATE OF entree, plat, dessert ON public.ent_menu_cantine
    FOR EACH ROW EXECUTE FUNCTION public.ent_trg_menu_allergenes_invalider();

SELECT ent_rls_poser(ARRAY['ent_menu_cantine_allergenes']);
