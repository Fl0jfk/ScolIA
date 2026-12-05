-- 2344 — Socle 17, lot AN2a : validation à quatre yeux (R-PB10, §9.2).
-- Une publication soumise est validée ou renvoyée par une AUTRE personne (garde en base : le valideur n'est jamais
-- l'auteur). La validation retient l'empreinte de diffusion que le valideur a vue : si le texte ou l'audience bouge
-- ensuite, la publication est refusée jusqu'à une nouvelle validation.
-- Règle 38 : en fin de tableau MIGRATIONS.

ALTER TABLE public.ent_pub_publication ADD COLUMN IF NOT EXISTS soumise_le TIMESTAMPTZ;
ALTER TABLE public.ent_pub_publication ADD COLUMN IF NOT EXISTS validee_par_user_id UUID REFERENCES public.ent_user (id) ON DELETE RESTRICT;
ALTER TABLE public.ent_pub_publication ADD COLUMN IF NOT EXISTS validee_le TIMESTAMPTZ;
ALTER TABLE public.ent_pub_publication ADD COLUMN IF NOT EXISTS validee_empreinte TEXT;
ALTER TABLE public.ent_pub_publication ADD COLUMN IF NOT EXISTS renvoi_commentaire TEXT;

ALTER TABLE public.ent_pub_publication DROP CONSTRAINT IF EXISTS ent_pub_publication_quatre_yeux_chk;
ALTER TABLE public.ent_pub_publication ADD CONSTRAINT ent_pub_publication_quatre_yeux_chk
    CHECK (validee_par_user_id IS DISTINCT FROM auteur_user_id);

ALTER TABLE public.ent_pub_publication DROP CONSTRAINT IF EXISTS ent_pub_publication_validee_chk;
ALTER TABLE public.ent_pub_publication ADD CONSTRAINT ent_pub_publication_validee_chk
    CHECK (statut <> 'validee' OR (validee_par_user_id IS NOT NULL AND validee_le IS NOT NULL
                                   AND validee_empreinte ~ '^[0-9a-f]{64}$'));

ALTER TABLE public.ent_pub_publication DROP CONSTRAINT IF EXISTS ent_pub_publication_renvoi_chk;
ALTER TABLE public.ent_pub_publication ADD CONSTRAINT ent_pub_publication_renvoi_chk
    CHECK (renvoi_commentaire IS NULL OR char_length(renvoi_commentaire) <= 300);

ALTER TABLE public.ent_pub_journal DROP CONSTRAINT IF EXISTS ent_pub_journal_acte_chk;
ALTER TABLE public.ent_pub_journal ADD CONSTRAINT ent_pub_journal_acte_chk CHECK (acte IN
    ('creee', 'modifiee', 'apercu', 'soumise', 'validee', 'renvoyee', 'publiee', 'retiree', 'lue'));
