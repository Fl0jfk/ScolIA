-- 2345 — Socle 17, lot AN2b : programmation, épingle, expiration (§9.3).
-- Une publication programmée retient l'empreinte et le nombre de destinataires confirmés : à l'heure dite l'audience est
-- recalculée, et si elle a varié de plus de 5 % la publication attend une reconfirmation (retour en brouillon).
-- Règle 38 : en fin de tableau MIGRATIONS.

ALTER TABLE public.ent_pub_publication ADD COLUMN IF NOT EXISTS programmee_empreinte TEXT;
ALTER TABLE public.ent_pub_publication ADD COLUMN IF NOT EXISTS programmee_nb INTEGER;

ALTER TABLE public.ent_pub_publication DROP CONSTRAINT IF EXISTS ent_pub_publication_programmee_chk;
ALTER TABLE public.ent_pub_publication ADD CONSTRAINT ent_pub_publication_programmee_chk
    CHECK (statut <> 'programmee' OR (programmee_le IS NOT NULL AND programmee_empreinte ~ '^[0-9a-f]{64}$'
                                      AND COALESCE(programmee_nb, 0) >= 1));

ALTER TABLE public.ent_pub_journal DROP CONSTRAINT IF EXISTS ent_pub_journal_acte_chk;
ALTER TABLE public.ent_pub_journal ADD CONSTRAINT ent_pub_journal_acte_chk CHECK (acte IN
    ('creee', 'modifiee', 'apercu', 'soumise', 'validee', 'renvoyee', 'programmee', 'programmation_annulee',
     'reconfirmation', 'epinglee', 'desepinglee', 'publiee', 'retiree', 'lue'));
