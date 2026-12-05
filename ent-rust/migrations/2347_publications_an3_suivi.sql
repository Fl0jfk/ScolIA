-- 2347 — Socle 17, lot AN3 : suivi de lecture, relances, prise de connaissance (§11).
-- Les relances sont tracées une par une (au plus 2 par publication, S17-06). La prise de connaissance est un geste
-- explicite demandé par l'auteur : l'échéance n'a de sens que si elle est demandée.
-- Règle 38 : en fin de tableau MIGRATIONS.

CREATE TABLE IF NOT EXISTS public.ent_pub_relance (
    id               UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL,
    publication_id   UUID NOT NULL,
    numero           SMALLINT NOT NULL,
    nb_destinataires INTEGER NOT NULL,
    cree_par_user_id UUID NOT NULL REFERENCES public.ent_user (id) ON DELETE RESTRICT,
    cree_le          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_pub_relance_numero_chk CHECK (numero BETWEEN 1 AND 2),
    CONSTRAINT ent_pub_relance_nb_chk CHECK (nb_destinataires >= 1),
    CONSTRAINT ent_pub_relance_pub_numero_uq UNIQUE (etablissement_id, publication_id, numero),
    CONSTRAINT ent_pub_relance_publication_fk FOREIGN KEY (etablissement_id, publication_id)
        REFERENCES public.ent_pub_publication (etablissement_id, id) ON DELETE RESTRICT
);

ALTER TABLE public.ent_pub_publication DROP CONSTRAINT IF EXISTS ent_pub_publication_pc_chk;
ALTER TABLE public.ent_pub_publication ADD CONSTRAINT ent_pub_publication_pc_chk
    CHECK (prise_connaissance_requise OR prise_connaissance_echeance IS NULL);

ALTER TABLE public.ent_pub_journal DROP CONSTRAINT IF EXISTS ent_pub_journal_acte_chk;
ALTER TABLE public.ent_pub_journal ADD CONSTRAINT ent_pub_journal_acte_chk CHECK (acte IN
    ('creee', 'modifiee', 'apercu', 'soumise', 'validee', 'renvoyee', 'programmee', 'programmation_annulee',
     'reconfirmation', 'epinglee', 'desepinglee', 'publiee', 'corrigee', 'relancee', 'retiree', 'lue'));

SELECT ent_rls_poser(ARRAY['ent_pub_relance']);
