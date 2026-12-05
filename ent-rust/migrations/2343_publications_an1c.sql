-- 2343 — Socle 17, lot AN1c : élèves choisis (critère « élève », ANN-126) et période d'affichage (ANN-140).
-- Le critère « élève » vise un élève précis (200 au plus, borné par le domaine) ; la publication peut porter une
-- date de fin d'affichage, après quoi elle quitte le fil sans être retirée.
-- Règle 38 : en fin de tableau MIGRATIONS ; aucune fonction nouvelle.

ALTER TABLE public.ent_pub_audience_critere ADD COLUMN IF NOT EXISTS eleve_id UUID;

ALTER TABLE public.ent_pub_audience_critere DROP CONSTRAINT IF EXISTS ent_pub_critere_type_chk;
ALTER TABLE public.ent_pub_audience_critere ADD CONSTRAINT ent_pub_critere_type_chk
    CHECK (type IN ('etablissement', 'niveau', 'classe', 'groupe', 'eleve'));

ALTER TABLE public.ent_pub_audience_critere DROP CONSTRAINT IF EXISTS ent_pub_critere_colonne_chk;
ALTER TABLE public.ent_pub_audience_critere ADD CONSTRAINT ent_pub_critere_colonne_chk CHECK (
    (type = 'etablissement' AND niveau_id IS NULL AND classe_id IS NULL AND groupe_id IS NULL AND eleve_id IS NULL)
    OR (type = 'niveau' AND niveau_id IS NOT NULL AND classe_id IS NULL AND groupe_id IS NULL AND eleve_id IS NULL)
    OR (type = 'classe' AND classe_id IS NOT NULL AND niveau_id IS NULL AND groupe_id IS NULL AND eleve_id IS NULL)
    OR (type = 'groupe' AND groupe_id IS NOT NULL AND niveau_id IS NULL AND classe_id IS NULL AND eleve_id IS NULL)
    OR (type = 'eleve' AND eleve_id IS NOT NULL AND niveau_id IS NULL AND classe_id IS NULL AND groupe_id IS NULL));

ALTER TABLE public.ent_pub_audience_critere DROP CONSTRAINT IF EXISTS ent_pub_critere_eleve_fk;
ALTER TABLE public.ent_pub_audience_critere ADD CONSTRAINT ent_pub_critere_eleve_fk
    FOREIGN KEY (etablissement_id, eleve_id) REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT;

ALTER TABLE public.ent_pub_publication ADD COLUMN IF NOT EXISTS affiche_jusqu_au DATE;
