-- Socle 17, lot AN4a : campagnes à réponse attendue (§12). Une publication porte une ou plusieurs attentes ; la réponse
-- et son contenu restent au socle 18 (formulaires) : le 17 ne lit que « répondu / pas répondu ».
-- Règle 38 : en fin de tableau MIGRATIONS.

CREATE TABLE IF NOT EXISTS public.ent_pub_attente (
    id               UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL,
    publication_id   UUID NOT NULL,
    type_attente     TEXT NOT NULL CHECK (type_attente IN ('formulaire')),
    formulaire_id    UUID NOT NULL,
    libelle          TEXT NOT NULL CHECK (char_length(btrim(libelle)) BETWEEN 1 AND 200),
    echeance         TIMESTAMPTZ NOT NULL,
    prolongations    SMALLINT NOT NULL DEFAULT 0 CHECK (prolongations BETWEEN 0 AND 5),
    cloturee_le      TIMESTAMPTZ,
    cree_par_user_id UUID NOT NULL REFERENCES public.ent_user (id) ON DELETE RESTRICT,
    cree_le          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_pub_attente_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_pub_attente_formulaire_uq UNIQUE (etablissement_id, publication_id, formulaire_id),
    CONSTRAINT ent_pub_attente_publication_fk FOREIGN KEY (etablissement_id, publication_id)
        REFERENCES public.ent_pub_publication (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_pub_attente_formulaire_fk FOREIGN KEY (etablissement_id, formulaire_id)
        REFERENCES public.ent_frm_formulaire (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_pub_attente_ouvertes_idx ON public.ent_pub_attente (echeance) WHERE cloturee_le IS NULL;

-- Relances automatiques : un jalon (J-7, J-3, J-1) par attente, jamais deux fois.
CREATE TABLE IF NOT EXISTS public.ent_pub_attente_relance (
    id               UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL,
    attente_id       UUID NOT NULL,
    jalon            SMALLINT NOT NULL CHECK (jalon IN (1, 3, 7)),
    nb_destinataires INTEGER NOT NULL CHECK (nb_destinataires >= 0),
    cree_le          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_pub_attente_relance_uq UNIQUE (etablissement_id, attente_id, jalon),
    CONSTRAINT ent_pub_attente_relance_attente_fk FOREIGN KEY (etablissement_id, attente_id)
        REFERENCES public.ent_pub_attente (etablissement_id, id) ON DELETE RESTRICT
);

ALTER TABLE public.ent_pub_journal DROP CONSTRAINT IF EXISTS ent_pub_journal_acte_chk;
ALTER TABLE public.ent_pub_journal ADD CONSTRAINT ent_pub_journal_acte_chk CHECK (acte IN
    ('creee', 'modifiee', 'apercu', 'soumise', 'validee', 'renvoyee', 'programmee', 'programmation_annulee',
     'reconfirmation', 'epinglee', 'desepinglee', 'publiee', 'corrigee', 'relancee', 'retiree', 'lue',
     'attente_ajoutee', 'attente_prolongee', 'attente_cloturee', 'suivi_exporte'));

SELECT ent_rls_poser(ARRAY['ent_pub_attente', 'ent_pub_attente_relance']);
