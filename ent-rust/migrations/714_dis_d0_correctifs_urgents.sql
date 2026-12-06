-- Socle 13, lot D0 « correctifs urgents » (docs/socles/13_DISCIPLINE.md §27.1 et §32.8 ; DV-01 à DV-12, DV-14).
-- Numéro attribué par le coordinateur (714) à la place de la plage 2260–2261 prévue par la conception. Additive et
-- rejouable ; aucune migration versée n'est modifiée (règle 25) ; ajoutée en fin du tableau de `migrate.rs`, après 495 (règle 38) ; chaque fonction porte
-- `SET search_path = pg_catalog, public, pg_temp` et qualifie ses relations `public.`.
--
-- (1) Catégorie obligatoire d'un type de sanction (R511-13 I, échelle fermée) : les types sans catégorie passent en
--     `autre`, une catégorie bloquée (aucune nouvelle sanction, jamais effacée automatiquement) qui forme la file de
--     requalification de la direction.
-- (2) Procédure : `informe_le` (information de l'élève, point de départ du délai de défense, R421-10-1),
--     `representant_informe_le` (même information remise au représentant légal d'un élève mineur, R421-10-1),
--     `convocation_mode` et `convocation_remise_le` (D511-31 : pli recommandé ou remise en main propre), délai de
--     convocation du conseil d'au moins 5 jours (CHECK, valeurs antérieures relevées à 5).
-- (3) Incident : `fait_constate` (signalement d'un professeur hors de ses cours). Sanction : `duree_jours` (une exclusion temporaire se compte en jours, 8 au plus, R511-13 I) ; une procédure ne
--     porte qu'une sanction.
-- (4) SMS de sanction (DV-07) : le corps des SMS déjà mis en file est purgé (nom, prénom, type de sanction en clair).
-- (5) Commission de vie scolaire (DV-10, R511-19-1) : elle ne décide plus d'avertissement ni d'exclusion, et ne retire
--     plus de points ; la base refuse toute nouvelle écriture de ce type (les décisions passées restent, masquées aux
--     familles par le service).

-- (1) ---------------------------------------------------------------------------------------------------------------
UPDATE public.ent_sanction_type SET categorie = 'autre' WHERE categorie IS NULL;
ALTER TABLE public.ent_sanction_type ALTER COLUMN categorie SET DEFAULT 'autre';
ALTER TABLE public.ent_sanction_type ALTER COLUMN categorie SET NOT NULL;

-- (2) ---------------------------------------------------------------------------------------------------------------
ALTER TABLE public.ent_procedure_disciplinaire ADD COLUMN IF NOT EXISTS informe_le DATE;
ALTER TABLE public.ent_procedure_disciplinaire ADD COLUMN IF NOT EXISTS convocation_mode TEXT;
ALTER TABLE public.ent_procedure_disciplinaire ADD COLUMN IF NOT EXISTS convocation_remise_le DATE;
ALTER TABLE public.ent_procedure_disciplinaire ADD COLUMN IF NOT EXISTS representant_informe_le DATE;
ALTER TABLE public.ent_procedure_disciplinaire DROP CONSTRAINT IF EXISTS ent_procedure_convocation_mode_chk;
ALTER TABLE public.ent_procedure_disciplinaire ADD CONSTRAINT ent_procedure_convocation_mode_chk
    CHECK (convocation_mode IS NULL OR convocation_mode IN ('recommande', 'main_propre'));
UPDATE public.ent_procedure_disciplinaire SET delai_convocation_jours = 5 WHERE delai_convocation_jours < 5;
ALTER TABLE public.ent_procedure_disciplinaire DROP CONSTRAINT IF EXISTS ent_procedure_delai_convocation_chk;
ALTER TABLE public.ent_procedure_disciplinaire ADD CONSTRAINT ent_procedure_delai_convocation_chk
    CHECK (delai_convocation_jours BETWEEN 5 AND 60);
-- Une convocation au conseil porte son mode et sa remise.
ALTER TABLE public.ent_procedure_disciplinaire DROP CONSTRAINT IF EXISTS ent_procedure_convoquee_remise_chk;
ALTER TABLE public.ent_procedure_disciplinaire ADD CONSTRAINT ent_procedure_convoquee_remise_chk
    CHECK (statut <> 'convoquee' OR (convocation_mode IS NOT NULL AND convocation_remise_le IS NOT NULL)) NOT VALID;

-- (3) ---------------------------------------------------------------------------------------------------------------
ALTER TABLE public.ent_sanction ADD COLUMN IF NOT EXISTS duree_jours INTEGER;
ALTER TABLE public.ent_sanction DROP CONSTRAINT IF EXISTS ent_sanction_duree_jours_chk;
ALTER TABLE public.ent_sanction ADD CONSTRAINT ent_sanction_duree_jours_chk
    CHECK (duree_jours IS NULL OR duree_jours BETWEEN 1 AND 8);
-- Avant l'index unique (contre-revue M7) : une sanction déjà rattachée à plusieurs procédures (possible avant D0) ne
-- reste rattachée qu'à la plus ancienne ; les autres perdent le lien (la sanction et les procédures restent).
UPDATE public.ent_procedure_disciplinaire p
   SET sanction_id = NULL
  FROM (SELECT id,
               row_number() OVER (PARTITION BY etablissement_id, sanction_id ORDER BY created_at, id) AS rang
          FROM public.ent_procedure_disciplinaire
         WHERE sanction_id IS NOT NULL) d
 WHERE p.id = d.id AND d.rang > 1;
CREATE UNIQUE INDEX IF NOT EXISTS ent_procedure_sanction_uq
    ON public.ent_procedure_disciplinaire (etablissement_id, sanction_id) WHERE sanction_id IS NOT NULL;

-- Incident signalé par un professeur hors de ses cours (« fait constaté », DV-12, R-DS20) : la vie scolaire le reprend.
ALTER TABLE public.ent_incident ADD COLUMN IF NOT EXISTS fait_constate BOOLEAN NOT NULL DEFAULT false;

-- (4) ---------------------------------------------------------------------------------------------------------------
UPDATE public.ent_sms_outbox
   SET body = 'Contenu purgé (socle 13, D0).'
 WHERE kind = 'sanction' AND body <> 'Contenu purgé (socle 13, D0).';

-- (5) ---------------------------------------------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION ent_vs_commission_dossier_gel_d0() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF NEW.decision IN ('avertissement', 'exclusion_temporaire')
       AND (TG_OP = 'INSERT' OR OLD.decision IS DISTINCT FROM NEW.decision) THEN
        RAISE EXCEPTION 'la commission de vie scolaire ne prononce aucune sanction (R511-19-1)'
            USING ERRCODE = '23514';
    END IF;
    IF NEW.points_retires > 0
       AND (TG_OP = 'INSERT' OR NEW.points_retires > OLD.points_retires) THEN
        RAISE EXCEPTION 'le retrait de points de la commission est gelé (socle 13, D0)'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_vs_commission_dossier_gel_d0_trg ON public.ent_vs_commission_dossier;
CREATE TRIGGER ent_vs_commission_dossier_gel_d0_trg
    BEFORE INSERT OR UPDATE ON public.ent_vs_commission_dossier
    FOR EACH ROW EXECUTE FUNCTION ent_vs_commission_dossier_gel_d0();
