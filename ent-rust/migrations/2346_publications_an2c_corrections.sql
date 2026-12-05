-- 2346 — Socle 17, lot AN2c : corrections après publication (§9.4).
-- Une correction crée une version (ajout seul) avec un motif et un type : « forme » (rien n'est renvoyé) ou « fond »
-- (le correctif est notifié aux seuls lecteurs et notifiés, et la publication redevient « à lire » pour eux).
-- `version_fond` retient la dernière version qui a changé le fond : une lecture plus ancienne ne vaut plus lecture.
-- Règle 38 : en fin de tableau MIGRATIONS.

ALTER TABLE public.ent_pub_publication ADD COLUMN IF NOT EXISTS version_fond INTEGER NOT NULL DEFAULT 1;

ALTER TABLE public.ent_pub_publication DROP CONSTRAINT IF EXISTS ent_pub_publication_version_fond_chk;
ALTER TABLE public.ent_pub_publication ADD CONSTRAINT ent_pub_publication_version_fond_chk
    CHECK (version_fond >= 1 AND version_fond <= version_courante);

ALTER TABLE public.ent_pub_version DROP CONSTRAINT IF EXISTS ent_pub_version_motif_chk;
ALTER TABLE public.ent_pub_version ADD CONSTRAINT ent_pub_version_motif_chk
    CHECK (motif IS NULL OR char_length(motif) <= 300);

ALTER TABLE public.ent_pub_journal DROP CONSTRAINT IF EXISTS ent_pub_journal_acte_chk;
ALTER TABLE public.ent_pub_journal ADD CONSTRAINT ent_pub_journal_acte_chk CHECK (acte IN
    ('creee', 'modifiee', 'apercu', 'soumise', 'validee', 'renvoyee', 'programmee', 'programmation_annulee',
     'reconfirmation', 'epinglee', 'desepinglee', 'publiee', 'corrigee', 'retiree', 'lue'));
