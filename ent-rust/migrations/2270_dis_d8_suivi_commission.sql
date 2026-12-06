-- 2270 — Socle 13, lot D8 « suivi éducatif et commission éducative » (`13_DISCIPLINE.md` §10, §11, §13.1, §19.8
-- DIS-230 à DIS-237, §25, §27.1 ; DV-10 complet). Catalogue des mesures éducatives, suivis éducatifs (équipe,
-- entrées par visibilité, engagements signés), mesures éducatives et leur suivi, commission éducative (membres,
-- séances, cas avec horaires distincts, propositions ; requalification des dossiers de l'ancienne commission sans
-- reprendre ni sanction ni points). La commission ne prononce aucune sanction (R-DS17).
-- Additive et rejouable (E8) ; à la fin de `migrate.rs` (règle 38) ; aucune colonne JSON ni tableau (D-036) ; clés
-- étrangères composites (E2) ; textes bornés ; aucun DELETE (E6) ; RLS par `ent_rls_poser` ; fonctions avec
-- `search_path` fixé ; listes élargies `NOT VALID`.

-- ── Listes élargies ─────────────────────────────────────────────────────────────────────────────────────────
-- Numéros lisibles des suivis (SUI-…) et des cas de commission (CE-…) : compteur à part, car 2264 repose au rejeu
-- une liste de séries validée (sans `NOT VALID`) sur `ent_dis_compteur` ; l'élargir ici casserait ce rejeu.
CREATE TABLE IF NOT EXISTS public.ent_dis_compteur_educatif (
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    annee SMALLINT NOT NULL CHECK (annee BETWEEN 2000 AND 2200),
    serie TEXT NOT NULL CHECK (serie IN ('SUI', 'CE')),
    dernier INT NOT NULL DEFAULT 0 CHECK (dernier >= 0),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (etablissement_id, annee, serie)
);
ALTER TABLE public.ent_dis_journal DROP CONSTRAINT IF EXISTS ent_dis_journal_objet_type_chk;
ALTER TABLE public.ent_dis_journal ADD CONSTRAINT ent_dis_journal_objet_type_chk CHECK (objet_type IN ('profil',
    'categorie', 'observation', 'incident', 'implique', 'suite', 'piece', 'rapport', 'texte_famille', 'punition',
    'procedure', 'sanction', 'punition_type', 'retenue_gabarit', 'retenue_seance', 'retenue_affectation',
    'exclusion_cours', 'confiscation', 'contestation', 'destinataire', 'piece_procedure', 'exemplaire', 'defense',
    'mesure_conservatoire', 'demande_procedure', 'demande_saisine', 'bordereau', 'eleve',
    'structure', 'responsabilisation', 'alternative', 'revocation', 'etat_attendu', 'suspension_acces',
    'accueil_exclusion', 'remise_eleve',
    'gel', 'demande_effacement', 'fin_scolarite', 'archive', 'contestation_faits', 'purge',
    'instance_membre', 'seance', 'siege', 'audition', 'vote', 'recours',
    'mesure_type', 'suivi', 'suivi_membre', 'suivi_entree', 'mesure', 'commission_membre', 'commission_seance',
    'commission_cas')) NOT VALID;

-- ── Catalogue des mesures éducatives (DIS-103) ──────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_dis_mesure_type (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    nature TEXT NOT NULL CHECK (nature IN ('prevention', 'accompagnement', 'reparation')),
    libelle TEXT NOT NULL CHECK (char_length(btrim(libelle)) BETWEEN 1 AND 120),
    actif BOOLEAN NOT NULL DEFAULT true,
    ordre SMALLINT NOT NULL DEFAULT 0 CHECK (ordre BETWEEN 0 AND 999),
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_mesure_type_etab_id_uq UNIQUE (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_mesure_type_libelle_uq ON public.ent_dis_mesure_type
    (etablissement_id, lower(btrim(libelle)));
CREATE OR REPLACE FUNCTION public.ent_dis_mesure_type_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_mesure_type : un type se désactive, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.nature, NEW.cree_par, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.nature, OLD.cree_par, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_mesure_type : nature figée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_mesure_type_garde_trg ON public.ent_dis_mesure_type;
CREATE TRIGGER ent_dis_mesure_type_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_mesure_type
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_mesure_type_garde();

-- ── Suivi éducatif (DIS-230 à DIS-234) ──────────────────────────────────────────────────────────────────────
-- Un suivi ouvert au plus par élève ; il se clôt avec son bilan et ne change plus.
CREATE TABLE IF NOT EXISTS public.ent_dis_suivi (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    numero TEXT NOT NULL CHECK (char_length(numero) BETWEEN 1 AND 32),
    eleve_id UUID NOT NULL,
    motif TEXT NOT NULL CHECK (motif IN ('comportement', 'decrochage', 'relations', 'travail', 'reintegration', 'autre')),
    objectifs TEXT NOT NULL CHECK (char_length(btrim(objectifs)) BETWEEN 1 AND 2000),
    referent_user_id UUID NOT NULL REFERENCES public.ent_user (id),
    bilan_prevu_le DATE NOT NULL,
    etat TEXT NOT NULL DEFAULT 'ouvert' CHECK (etat IN ('ouvert', 'clos')),
    clos_le TIMESTAMPTZ,
    clos_par UUID,
    bilan TEXT CHECK (bilan IS NULL OR char_length(btrim(bilan)) BETWEEN 1 AND 4000),
    ouvert_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_suivi_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_suivi_numero_uq UNIQUE (etablissement_id, numero),
    CONSTRAINT ent_dis_suivi_clos_chk CHECK ((etat = 'clos') = (clos_le IS NOT NULL)
        AND (clos_le IS NULL) = (clos_par IS NULL) AND (clos_le IS NULL) = (bilan IS NULL)),
    CONSTRAINT ent_dis_suivi_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_suivi_ouvert_uq ON public.ent_dis_suivi (etablissement_id, eleve_id)
    WHERE etat = 'ouvert';
CREATE INDEX IF NOT EXISTS ent_dis_suivi_bilan_idx ON public.ent_dis_suivi (etablissement_id, bilan_prevu_le)
    WHERE etat = 'ouvert';
CREATE OR REPLACE FUNCTION public.ent_dis_suivi_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_suivi : un suivi se clôt, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat = 'clos' AND NEW.eleve_id IS NOT DISTINCT FROM OLD.eleve_id THEN
        RAISE EXCEPTION 'ent_dis_suivi : suivi clos, figé' USING ERRCODE = '23514';
    END IF;
    -- La fusion d'élèves (domain-eleve) réattribue `eleve_id` ; rien d'autre ne bouge hors de l'ouverture.
    IF (NEW.id, NEW.etablissement_id, NEW.numero, NEW.ouvert_par, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.numero, OLD.ouvert_par, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_suivi : identité figée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_suivi_garde_trg ON public.ent_dis_suivi;
CREATE TRIGGER ent_dis_suivi_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_suivi
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_suivi_garde();

-- Équipe du suivi : des personnels, sur une période ; une fin se pose une fois.
CREATE TABLE IF NOT EXISTS public.ent_dis_suivi_membre (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    suivi_id UUID NOT NULL,
    user_id UUID NOT NULL REFERENCES public.ent_user (id),
    debut TIMESTAMPTZ NOT NULL DEFAULT now(),
    fin TIMESTAMPTZ,
    ajoute_par UUID NOT NULL,
    retire_par UUID,
    CONSTRAINT ent_dis_suivi_membre_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_suivi_membre_fin_chk CHECK ((fin IS NULL) = (retire_par IS NULL) AND (fin IS NULL OR fin >= debut)),
    CONSTRAINT ent_dis_suivi_membre_suivi_fk FOREIGN KEY (etablissement_id, suivi_id)
        REFERENCES public.ent_dis_suivi (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_suivi_membre_actif_uq ON public.ent_dis_suivi_membre
    (etablissement_id, suivi_id, user_id) WHERE fin IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_suivi_membre_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_suivi_membre : un membre se retire, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.fin IS NOT NULL OR (NEW.id, NEW.etablissement_id, NEW.suivi_id, NEW.user_id, NEW.debut, NEW.ajoute_par)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.suivi_id, OLD.user_id, OLD.debut, OLD.ajoute_par) THEN
        RAISE EXCEPTION 'ent_dis_suivi_membre : seule la fin se pose, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_suivi_membre_garde_trg ON public.ent_dis_suivi_membre;
CREATE TRIGGER ent_dis_suivi_membre_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_suivi_membre
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_suivi_membre_garde();

-- Entrées : ajout seul ; une entrée se retire (motif), un engagement reçoit ses signatures, une fois chacune.
CREATE TABLE IF NOT EXISTS public.ent_dis_suivi_entree (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    suivi_id UUID NOT NULL,
    nature TEXT NOT NULL CHECK (nature IN ('entretien', 'observation', 'point', 'engagement', 'bilan')),
    tenue_le DATE NOT NULL,
    auteur_user_id UUID NOT NULL REFERENCES public.ent_user (id),
    visibilite TEXT NOT NULL CHECK (visibilite IN ('cpe', 'equipe', 'famille')),
    texte TEXT NOT NULL CHECK (char_length(btrim(texte)) BETWEEN 1 AND 4000),
    presents TEXT CHECK (presents IS NULL OR char_length(btrim(presents)) BETWEEN 1 AND 300),
    signe_eleve_le DATE,
    signe_representant_le DATE,
    retire_le TIMESTAMPTZ,
    retrait_motif TEXT CHECK (retrait_motif IS NULL OR char_length(btrim(retrait_motif)) BETWEEN 1 AND 1000),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_suivi_entree_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_suivi_entree_retrait_chk CHECK ((retire_le IS NULL) = (retrait_motif IS NULL)),
    CONSTRAINT ent_dis_suivi_entree_signature_chk CHECK (nature = 'engagement'
        OR (signe_eleve_le IS NULL AND signe_representant_le IS NULL)),
    -- Un engagement se signe avec la famille : il lui est lisible.
    CONSTRAINT ent_dis_suivi_entree_engagement_chk CHECK (nature <> 'engagement' OR visibilite = 'famille'),
    CONSTRAINT ent_dis_suivi_entree_suivi_fk FOREIGN KEY (etablissement_id, suivi_id)
        REFERENCES public.ent_dis_suivi (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_suivi_entree_suivi_idx ON public.ent_dis_suivi_entree
    (etablissement_id, suivi_id, tenue_le);
CREATE OR REPLACE FUNCTION public.ent_dis_suivi_entree_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_suivi_entree : une entrée se retire, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.retire_le IS NOT NULL
        OR (OLD.signe_eleve_le IS NOT NULL AND NEW.signe_eleve_le IS DISTINCT FROM OLD.signe_eleve_le)
        OR (OLD.signe_representant_le IS NOT NULL
            AND NEW.signe_representant_le IS DISTINCT FROM OLD.signe_representant_le)
        OR (NEW.id, NEW.etablissement_id, NEW.suivi_id, NEW.nature, NEW.tenue_le, NEW.auteur_user_id, NEW.visibilite,
            NEW.texte, NEW.presents, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.suivi_id, OLD.nature, OLD.tenue_le, OLD.auteur_user_id,
            OLD.visibilite, OLD.texte, OLD.presents, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_suivi_entree : entrée figée (retrait et signatures seulement)' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_suivi_entree_garde_trg ON public.ent_dis_suivi_entree;
CREATE TRIGGER ent_dis_suivi_entree_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_suivi_entree
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_suivi_entree_garde();
DROP TRIGGER IF EXISTS ent_dis_suivi_entree_sans_truncate_trg ON public.ent_dis_suivi_entree;
CREATE TRIGGER ent_dis_suivi_entree_sans_truncate_trg BEFORE TRUNCATE ON public.ent_dis_suivi_entree
    FOR EACH STATEMENT EXECUTE FUNCTION public.ent_dis_ajout_seul();

-- ── Commission éducative (§11, DIS-105, DIS-235 à DIS-237) ──────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_dis_commission_membre (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    user_id UUID NOT NULL REFERENCES public.ent_user (id),
    qualite TEXT NOT NULL CHECK (qualite IN ('president', 'cpe', 'professeur', 'parent', 'autre')),
    debut DATE NOT NULL,
    fin DATE,
    fin_motif TEXT CHECK (fin_motif IS NULL OR char_length(btrim(fin_motif)) BETWEEN 1 AND 300),
    ajoute_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_commission_membre_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_commission_membre_fin_chk CHECK ((fin IS NULL) = (fin_motif IS NULL) AND (fin IS NULL OR fin >= debut))
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_commission_membre_ouvert_uq ON public.ent_dis_commission_membre
    (etablissement_id, user_id, qualite) WHERE fin IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_commission_membre_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_commission_membre : un mandat se termine, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.fin IS NOT NULL OR (NEW.id, NEW.etablissement_id, NEW.user_id, NEW.qualite, NEW.debut, NEW.ajoute_par,
        NEW.cree_le) IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.user_id, OLD.qualite, OLD.debut,
        OLD.ajoute_par, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_commission_membre : seule la fin se pose, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_commission_membre_garde_trg ON public.ent_dis_commission_membre;
CREATE TRIGGER ent_dis_commission_membre_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_commission_membre
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_commission_membre_garde();

CREATE TABLE IF NOT EXISTS public.ent_dis_commission_seance (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    numero TEXT NOT NULL CHECK (char_length(numero) BETWEEN 1 AND 32),
    debut TIMESTAMPTZ NOT NULL,
    lieu TEXT NOT NULL CHECK (char_length(btrim(lieu)) BETWEEN 1 AND 200),
    president_user_id UUID NOT NULL REFERENCES public.ent_user (id),
    etat TEXT NOT NULL DEFAULT 'planifiee' CHECK (etat IN ('planifiee', 'tenue', 'annulee')),
    etat_le TIMESTAMPTZ,
    etat_motif TEXT CHECK (etat_motif IS NULL OR char_length(btrim(etat_motif)) BETWEEN 1 AND 1000),
    -- Séance reconstituée depuis l'ancienne commission « vie scolaire » (DV-10), tenue d'emblée.
    reprise BOOLEAN NOT NULL DEFAULT false,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_commission_seance_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_commission_seance_numero_uq UNIQUE (etablissement_id, numero),
    CONSTRAINT ent_dis_commission_seance_etat_chk CHECK ((etat = 'planifiee') = (etat_le IS NULL)
        AND (etat <> 'annulee' OR etat_motif IS NOT NULL))
);
CREATE OR REPLACE FUNCTION public.ent_dis_commission_seance_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_commission_seance : une séance s''annule, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat <> 'planifiee' OR (NEW.id, NEW.etablissement_id, NEW.numero, NEW.reprise, NEW.cree_par, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.numero, OLD.reprise, OLD.cree_par, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_commission_seance : séance tenue ou annulée, figée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_commission_seance_garde_trg ON public.ent_dis_commission_seance;
CREATE TRIGGER ent_dis_commission_seance_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_commission_seance
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_commission_seance_garde();

-- Cas d'un élève : proposé, saisi par la direction, inscrit à une séance à son horaire, examiné (présents,
-- propositions, compte rendu) ; jamais une sanction.
CREATE TABLE IF NOT EXISTS public.ent_dis_commission_cas (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    motif TEXT NOT NULL CHECK (motif IN ('comportement', 'integration', 'absenteisme', 'prealable_procedure',
        'suivi_mesures', 'autre')),
    expose TEXT NOT NULL CHECK (char_length(btrim(expose)) BETWEEN 1 AND 2000),
    propose_par UUID NOT NULL,
    etat TEXT NOT NULL DEFAULT 'propose' CHECK (etat IN ('propose', 'saisi', 'inscrit', 'examine', 'refuse', 'retire')),
    saisi_par UUID,
    saisi_le TIMESTAMPTZ,
    seance_id UUID,
    horaire TIMESTAMPTZ,
    invitation_le TIMESTAMPTZ,
    presents TEXT CHECK (presents IS NULL OR char_length(btrim(presents)) BETWEEN 1 AND 300),
    propositions TEXT CHECK (propositions IS NULL OR char_length(btrim(propositions)) BETWEEN 1 AND 2000),
    compte_rendu TEXT CHECK (compte_rendu IS NULL OR char_length(btrim(compte_rendu)) BETWEEN 1 AND 4000),
    examine_le TIMESTAMPTZ,
    etat_motif TEXT CHECK (etat_motif IS NULL OR char_length(btrim(etat_motif)) BETWEEN 1 AND 1000),
    -- Dossier de l'ancienne commission (`ent_vs_commission_dossier.id`) requalifié en cas : une fois.
    repris_de UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_commission_cas_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_commission_cas_seance_chk CHECK ((etat IN ('inscrit', 'examine')) = (seance_id IS NOT NULL)
        AND (seance_id IS NULL) = (horaire IS NULL)),
    CONSTRAINT ent_dis_commission_cas_examen_chk CHECK ((etat = 'examine') = (examine_le IS NOT NULL)
        AND (etat <> 'examine' OR compte_rendu IS NOT NULL)),
    CONSTRAINT ent_dis_commission_cas_saisi_chk CHECK ((saisi_le IS NULL) = (saisi_par IS NULL)
        AND (etat NOT IN ('saisi', 'inscrit', 'examine') OR saisi_le IS NOT NULL)),
    CONSTRAINT ent_dis_commission_cas_motif_chk CHECK (etat NOT IN ('refuse', 'retire') OR etat_motif IS NOT NULL),
    CONSTRAINT ent_dis_commission_cas_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_commission_cas_seance_fk FOREIGN KEY (etablissement_id, seance_id)
        REFERENCES public.ent_dis_commission_seance (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_commission_cas_horaire_uq ON public.ent_dis_commission_cas
    (etablissement_id, seance_id, horaire) WHERE seance_id IS NOT NULL;
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_commission_cas_repris_uq ON public.ent_dis_commission_cas
    (etablissement_id, repris_de) WHERE repris_de IS NOT NULL;
CREATE INDEX IF NOT EXISTS ent_dis_commission_cas_eleve_idx ON public.ent_dis_commission_cas (etablissement_id, eleve_id);
CREATE OR REPLACE FUNCTION public.ent_dis_commission_cas_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_commission_cas : un cas se retire, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat IN ('examine', 'refuse', 'retire') AND NEW.eleve_id IS NOT DISTINCT FROM OLD.eleve_id THEN
        RAISE EXCEPTION 'ent_dis_commission_cas : cas tranché, figé' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.motif, NEW.expose, NEW.propose_par, NEW.repris_de, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.motif, OLD.expose, OLD.propose_par, OLD.repris_de,
            OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_commission_cas : saisine figée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_commission_cas_garde_trg ON public.ent_dis_commission_cas;
CREATE TRIGGER ent_dis_commission_cas_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_commission_cas
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_commission_cas_garde();

-- ── Mesures éducatives (§10, DIS-237) ───────────────────────────────────────────────────────────────────────
-- Une mesure a une origine (incident, procédure, cas de commission, suivi) du même élève, un responsable, des
-- dates et un bilan ; réalisée ou abandonnée, elle ne change plus. Jamais une pénalité financière (R-DS16).
CREATE TABLE IF NOT EXISTS public.ent_dis_mesure (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    type_id UUID NOT NULL,
    origine_type TEXT NOT NULL CHECK (origine_type IN ('incident', 'procedure', 'commission', 'suivi')),
    origine_id UUID NOT NULL,
    precision_texte TEXT CHECK (precision_texte IS NULL OR char_length(btrim(precision_texte)) BETWEEN 1 AND 1000),
    responsable_user_id UUID NOT NULL REFERENCES public.ent_user (id),
    debut DATE NOT NULL,
    echeance_bilan DATE NOT NULL,
    etat TEXT NOT NULL DEFAULT 'prevue' CHECK (etat IN ('prevue', 'en_cours', 'realisee', 'abandonnee')),
    fin DATE,
    bilan TEXT CHECK (bilan IS NULL OR char_length(btrim(bilan)) BETWEEN 1 AND 2000),
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_mesure_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_mesure_dates_chk CHECK (echeance_bilan >= debut AND (fin IS NULL OR fin >= debut)),
    CONSTRAINT ent_dis_mesure_fin_chk CHECK ((etat IN ('realisee', 'abandonnee')) = (fin IS NOT NULL)
        AND (fin IS NULL) = (bilan IS NULL)),
    CONSTRAINT ent_dis_mesure_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_mesure_type_fk FOREIGN KEY (etablissement_id, type_id)
        REFERENCES public.ent_dis_mesure_type (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_mesure_eleve_idx ON public.ent_dis_mesure (etablissement_id, eleve_id, debut);
CREATE INDEX IF NOT EXISTS ent_dis_mesure_echeance_idx ON public.ent_dis_mesure (etablissement_id, echeance_bilan)
    WHERE etat IN ('prevue', 'en_cours');
CREATE INDEX IF NOT EXISTS ent_dis_mesure_origine_idx ON public.ent_dis_mesure (etablissement_id, origine_type, origine_id);
CREATE OR REPLACE FUNCTION public.ent_dis_mesure_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_mesure : une mesure s''abandonne, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat IN ('realisee', 'abandonnee') AND NEW.eleve_id IS NOT DISTINCT FROM OLD.eleve_id THEN
        RAISE EXCEPTION 'ent_dis_mesure : mesure terminée, figée' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.type_id, NEW.origine_type, NEW.origine_id, NEW.cree_par, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.type_id, OLD.origine_type, OLD.origine_id, OLD.cree_par,
            OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_mesure : origine figée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_mesure_garde_trg ON public.ent_dis_mesure;
CREATE TRIGGER ent_dis_mesure_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_mesure
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_mesure_garde();

SELECT ent_rls_poser(ARRAY['ent_dis_compteur_educatif', 'ent_dis_mesure_type', 'ent_dis_suivi', 'ent_dis_suivi_membre', 'ent_dis_suivi_entree',
                           'ent_dis_commission_membre', 'ent_dis_commission_seance', 'ent_dis_commission_cas',
                           'ent_dis_mesure']);
