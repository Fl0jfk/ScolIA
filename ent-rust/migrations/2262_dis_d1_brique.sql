-- 2262 — Socle 13, lot D1 « brique et incidents », première partie (`13_DISCIPLINE.md` §25, §27.1, §32.8).
-- Profil de procédure de l'établissement, catégories de faits, compteurs de numéros, journal du socle (commandes et
-- accès, ajout seul), observations. Additive et rejouable (E8) ; placée **à la fin** du tableau de `migrate.rs`
-- (règle 38) ; aucune colonne JSON ni tableau (D-036) ; clés étrangères composites (établissement, id) (E2) ; textes
-- libres bornés (DV-18) ; RLS par `ent_rls_poser` (580) ; fonctions avec `search_path` fixé, relations qualifiées.

-- Fonction commune de la brique : refuse toute mise à jour ou suppression d'une table en ajout seul.
CREATE OR REPLACE FUNCTION public.ent_dis_ajout_seul() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    RAISE EXCEPTION '% : ajout seul', TG_TABLE_NAME USING ERRCODE = '23514';
END;
$$;

-- Profil de procédure (DIS-100). Une ligne par établissement ; les délais sont des PLANCHERS (R-DS32) : un profil
-- privé part des garanties du public et ne descend jamais en dessous sans décision tracée (lot D6).
CREATE TABLE IF NOT EXISTS public.ent_dis_profil (
    etablissement_id UUID PRIMARY KEY CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    cadre TEXT NOT NULL DEFAULT 'eple'
        CHECK (cadre IN ('eple', 'prive_sous_contrat', 'prive_hors_contrat', 'premier_degre')),
    delai_defense_jours SMALLINT NOT NULL DEFAULT 2 CHECK (delai_defense_jours BETWEEN 2 AND 15),
    jours_mode TEXT NOT NULL DEFAULT 'ouvrables' CHECK (jours_mode IN ('ouvrables', 'ouvres')),
    delai_convocation_jours SMALLINT NOT NULL DEFAULT 5 CHECK (delai_convocation_jours BETWEEN 5 AND 60),
    conseil_consultatif BOOLEAN NOT NULL DEFAULT false,
    recours_interne BOOLEAN NOT NULL DEFAULT false,
    exclusion_cours_alerte_minutes SMALLINT NOT NULL DEFAULT 10 CHECK (exclusion_cours_alerte_minutes BETWEEN 5 AND 30),
    modifie_par UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Un établissement public est toujours au profil EPLE ; seul l'EPLE a un conseil décisionnel imposé.
    CONSTRAINT ent_dis_profil_conseil_chk CHECK (cadre <> 'eple' OR NOT conseil_consultatif)
);

-- Catégories de faits (DIS-101) : code ScolIA fixe (les drapeaux légaux en sont DÉDUITS dans le code, R-DS11),
-- libellé et ordre de l'établissement ; plusieurs libellés par code (sous-catégories). Jamais supprimées : désactivées.
CREATE TABLE IF NOT EXISTS public.ent_dis_categorie_fait (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    code_scolia TEXT NOT NULL CHECK (code_scolia IN ('comportement', 'violence_verbale_personnel',
        'violence_verbale_eleve', 'violence_physique_personnel', 'violence_physique_eleve', 'acte_grave',
        'principes_republique', 'harcelement', 'arme', 'atteinte_biens', 'vol', 'telephone', 'fraude', 'substances',
        'intrusion', 'autre')),
    libelle TEXT NOT NULL CHECK (char_length(btrim(libelle)) BETWEEN 1 AND 80),
    actif BOOLEAN NOT NULL DEFAULT true,
    ordre SMALLINT NOT NULL DEFAULT 0 CHECK (ordre BETWEEN 0 AND 999),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_categorie_fait_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_categorie_fait_libelle_uq UNIQUE (etablissement_id, libelle)
);
CREATE OR REPLACE FUNCTION public.ent_dis_categorie_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_categorie_fait : une catégorie se désactive, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.code_scolia <> OLD.code_scolia OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.id <> OLD.id THEN
        RAISE EXCEPTION 'ent_dis_categorie_fait : le code ScolIA est fixe' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_categorie_garde_trg ON public.ent_dis_categorie_fait;
CREATE TRIGGER ent_dis_categorie_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_categorie_fait
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_categorie_garde();

-- Compteurs de numéros lisibles par établissement, année scolaire et série (E3) : INC-2026-0001.
CREATE TABLE IF NOT EXISTS public.ent_dis_compteur (
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    annee SMALLINT NOT NULL CHECK (annee BETWEEN 2000 AND 2200),
    serie TEXT NOT NULL CHECK (serie IN ('INC', 'PROC', 'SAN', 'CD')),
    dernier INT NOT NULL DEFAULT 0 CHECK (dernier >= 0),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (etablissement_id, annee, serie)
);

-- Journal du socle (R-DS30) : toute commande et toute lecture du détail d'un incident (journal des accès dès D1,
-- §32.8). Aucun nom ni texte libre (E14) : objet, action codée, acteur, origine, motif codé. Ajout seul.
CREATE TABLE IF NOT EXISTS public.ent_dis_journal (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    objet_type TEXT NOT NULL CHECK (objet_type IN ('profil', 'categorie', 'observation', 'incident', 'implique',
        'suite', 'piece', 'rapport', 'texte_famille', 'punition', 'procedure', 'sanction')),
    objet_id UUID NOT NULL,
    action TEXT NOT NULL CHECK (action ~ '^[a-z_]{3,40}$'),
    acteur_user_id UUID,
    origine TEXT NOT NULL DEFAULT 'ecran' CHECK (origine IN ('ecran', 'mobile', 'ia', 'systeme')),
    ia_brouillon_id UUID,
    motif_code TEXT CHECK (motif_code IS NULL OR motif_code ~ '^[a-z_]{3,40}$'),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_journal_ia_chk CHECK ((origine = 'ia') = (ia_brouillon_id IS NOT NULL))
);
CREATE INDEX IF NOT EXISTS ent_dis_journal_objet_idx ON public.ent_dis_journal (etablissement_id, objet_type, objet_id, cree_le);
DROP TRIGGER IF EXISTS ent_dis_journal_ajout_seul_trg ON public.ent_dis_journal;
CREATE TRIGGER ent_dis_journal_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_dis_journal
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_ajout_seul();
DROP TRIGGER IF EXISTS ent_dis_journal_sans_truncate_trg ON public.ent_dis_journal;
CREATE TRIGGER ent_dis_journal_sans_truncate_trg BEFORE TRUNCATE ON public.ent_dis_journal
    FOR EACH STATEMENT EXECUTE FUNCTION public.ent_dis_ajout_seul();

-- Observations (DIS-120, DIS-121) : une par élève, courte, sans valeur de punition ; visible de la famille au choix
-- de l'auteur (défaut NON pour une négative, S-1308). Retirée, jamais supprimée.
CREATE TABLE IF NOT EXISTS public.ent_dis_observation (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    auteur_user_id UUID NOT NULL,
    seance_ref UUID,
    sens TEXT NOT NULL CHECK (sens IN ('positive', 'negative')),
    categorie_id UUID,
    texte TEXT NOT NULL CHECK (char_length(btrim(texte)) BETWEEN 1 AND 300),
    visible_famille BOOLEAN NOT NULL DEFAULT false,
    etat TEXT NOT NULL DEFAULT 'active' CHECK (etat IN ('active', 'retiree')),
    retiree_par UUID,
    retiree_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_observation_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_observation_retrait_chk CHECK ((etat = 'retiree') = (retiree_le IS NOT NULL AND retiree_par IS NOT NULL)),
    CONSTRAINT ent_dis_observation_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_observation_categorie_fk FOREIGN KEY (etablissement_id, categorie_id)
        REFERENCES public.ent_dis_categorie_fait (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_observation_eleve_idx ON public.ent_dis_observation (etablissement_id, eleve_id, cree_le);
CREATE OR REPLACE FUNCTION public.ent_dis_observation_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_observation : une observation se retire, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    -- Fusion de fiches d'élèves (socle 2, `TABLES_ELEVE`) : seul l'élève change, même sur une observation retirée.
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF (NEW.id, NEW.etablissement_id, NEW.auteur_user_id, NEW.sens, NEW.texte, NEW.etat, NEW.visible_famille, NEW.cree_le)
           IS NOT DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.auteur_user_id, OLD.sens, OLD.texte, OLD.etat, OLD.visible_famille, OLD.cree_le) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_observation : l''élève ne change que par une fusion de fiches' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat = 'retiree' THEN
        RAISE EXCEPTION 'ent_dis_observation : une observation retirée ne se modifie plus' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id
       OR NEW.auteur_user_id <> OLD.auteur_user_id OR NEW.cree_le <> OLD.cree_le OR NEW.sens <> OLD.sens THEN
        RAISE EXCEPTION 'ent_dis_observation : auteur, sens et date sont fixes' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_observation_garde_trg ON public.ent_dis_observation;
CREATE TRIGGER ent_dis_observation_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_observation
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_observation_garde();

SELECT ent_rls_poser(ARRAY['ent_dis_profil', 'ent_dis_categorie_fait', 'ent_dis_compteur', 'ent_dis_journal',
                           'ent_dis_observation']);
