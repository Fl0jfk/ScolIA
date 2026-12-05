-- 721 — Socle 34 santé, lot S1 « droits, cercles, niveaux, journal » (`34_SANTE.md` §6, §15 R-S2, R-S8, R-S13,
-- R-S29, R-S31, §16.1, §17, §22, §23 MIG-6, §30.10 ligne S1). Plage d'extension 720–721 du socle 34 (720 : S0).
--
-- 1. Niveaux d'activation N-0 / N-1 / N-2 (`ent_san_niveau`) : remplacent le booléen de `ent_module_etablissement`
--    (216), gardé mais plus lu. Un niveau autre que N-0 exige une **attestation favorable du DPO** en vigueur pour ce
--    niveau (`ent_san_attestation`) ; N-2 est refusé tant que le cabinet hébergé HDS n'existe pas (R-S2, lot S5).
--    Chaque geste est écrit dans `ent_san_niveau_journal` (ajout seul) dans la transaction du changement.
--    MIG-6 : un établissement dont le module était actif passe en N-0 **avec une demande de N-1 en attente
--    d'attestation** ; aucun ne passe en N-2 par migration.
-- 2. Cercle de soins (`ent_san_cercle_membre`) : infirmier, médecin, remplaçant (daté), référent PAI ; jamais
--    ajouté par soi-même ; retrait une fois.
-- 3. Journal des accès santé (`ent_san_acces`, R-S8) : qui, casquette, catégorie, élève, contexte, motif d'urgence ;
--    ajout seul, aucun contenu ; seul l'accusé du cercle sur un accès d'urgence se pose, une fois.
-- 4. Majorité (R-S13) : l'élève majeur rouvre l'accès d'un titulaire (`ent_san_acces_majeur`), révocable ;
--    `ent_san_famille_autorisee` (720) en tient compte.
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

-- ─────────────────────────── 1. Attestations du DPO ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_attestation (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    niveau TEXT NOT NULL CHECK (niveau IN ('n1', 'n2')),
    avis TEXT NOT NULL CHECK (avis IN ('favorable', 'defavorable')),
    -- Référence de l'avis écrit (numéro, courrier) : une ligne, sans contenu médical.
    reference TEXT NOT NULL CHECK (length(btrim(reference)) BETWEEN 3 AND 120 AND reference !~ '[\r\n]'),
    avis_le DATE NOT NULL,
    document_id UUID,
    atteste_par UUID NOT NULL,
    atteste_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoquee_le TIMESTAMPTZ,
    revoquee_par UUID,
    motif_revocation TEXT CHECK (motif_revocation IS NULL
        OR (length(btrim(motif_revocation)) BETWEEN 5 AND 300 AND motif_revocation !~ '[\r\n]')),
    CONSTRAINT ent_san_attestation_etab_id_uniq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_san_attestation_revocation_chk CHECK ((revoquee_le IS NULL) = (revoquee_par IS NULL)
        AND (revoquee_le IS NULL) = (motif_revocation IS NULL))
);
CREATE INDEX IF NOT EXISTS ent_san_attestation_etab_idx ON public.ent_san_attestation (etablissement_id, niveau, atteste_le);

CREATE OR REPLACE FUNCTION public.ent_san_attestation_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_attestation : une attestation ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    -- Seule la révocation se pose, une fois ; rien d'autre ne change.
    IF OLD.revoquee_le IS NOT NULL OR NEW.revoquee_le IS NULL
       OR (NEW.id, NEW.etablissement_id, NEW.niveau, NEW.avis, NEW.reference, NEW.avis_le, NEW.document_id,
           NEW.atteste_par, NEW.atteste_le)
          IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.niveau, OLD.avis, OLD.reference, OLD.avis_le,
                            OLD.document_id, OLD.atteste_par, OLD.atteste_le) THEN
        RAISE EXCEPTION 'ent_san_attestation : seule la révocation se pose, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_attestation_garde_trg ON public.ent_san_attestation;
CREATE TRIGGER ent_san_attestation_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_attestation
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_attestation_garde();

-- ─────────────────────────── 2. Niveau de l'établissement ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_niveau (
    etablissement_id UUID PRIMARY KEY CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    niveau TEXT NOT NULL DEFAULT 'n0' CHECK (niveau IN ('n0', 'n1', 'n2')),
    depuis TIMESTAMPTZ NOT NULL DEFAULT now(),
    attestation_id UUID,
    -- Demande en attente (SAN-101) : niveau demandé, quand, par qui.
    demande TEXT CHECK (demande IS NULL OR demande IN ('n1', 'n2')),
    demande_le TIMESTAMPTZ,
    demande_par UUID,
    modifie_par UUID,
    CONSTRAINT ent_san_niveau_attestation_chk CHECK ((niveau = 'n0') = (attestation_id IS NULL)),
    CONSTRAINT ent_san_niveau_demande_chk CHECK ((demande IS NULL) = (demande_le IS NULL)),
    CONSTRAINT ent_san_niveau_attestation_fk FOREIGN KEY (etablissement_id, attestation_id)
        REFERENCES public.ent_san_attestation (etablissement_id, id) ON DELETE RESTRICT
);

CREATE OR REPLACE FUNCTION public.ent_san_niveau_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    a RECORD;
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_niveau : le niveau ne se supprime pas (revenir en N-0)' USING ERRCODE = '23514';
    END IF;
    IF NEW.niveau = 'n2' THEN
        -- R-S2 : aucune donnée de soins hors HDS ; le cabinet (lot S5) n'existe pas encore.
        RAISE EXCEPTION 'ent_san_niveau : N-2 exige le cabinet hébergé HDS' USING ERRCODE = '23514';
    END IF;
    IF NEW.niveau <> 'n0' AND (TG_OP = 'INSERT' OR NEW.niveau IS DISTINCT FROM OLD.niveau
                               OR NEW.attestation_id IS DISTINCT FROM OLD.attestation_id) THEN
        SELECT niveau, avis, revoquee_le INTO a FROM public.ent_san_attestation
         WHERE etablissement_id = NEW.etablissement_id AND id = NEW.attestation_id;
        IF NOT FOUND OR a.niveau <> NEW.niveau OR a.avis <> 'favorable' OR a.revoquee_le IS NOT NULL THEN
            RAISE EXCEPTION 'ent_san_niveau : un niveau actif exige une attestation favorable du DPO en vigueur'
                USING ERRCODE = '23514';
        END IF;
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_niveau_garde_trg ON public.ent_san_niveau;
CREATE TRIGGER ent_san_niveau_garde_trg BEFORE INSERT OR UPDATE OR DELETE ON public.ent_san_niveau
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_niveau_garde();

-- Une attestation révoquée ne laisse jamais un niveau actif : la révocation fait revenir l'établissement en N-0
-- (dans la même transaction, journal compris, par le service ; ce déclencheur est la défense en base).
CREATE OR REPLACE FUNCTION public.ent_san_attestation_revocation() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF NEW.revoquee_le IS NOT NULL AND EXISTS (SELECT 1 FROM public.ent_san_niveau n
            WHERE n.etablissement_id = NEW.etablissement_id AND n.attestation_id = NEW.id) THEN
        RAISE EXCEPTION 'ent_san_attestation : revenir en N-0 avant de révoquer l''attestation en vigueur'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_attestation_revocation_trg ON public.ent_san_attestation;
CREATE TRIGGER ent_san_attestation_revocation_trg BEFORE UPDATE ON public.ent_san_attestation
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_attestation_revocation();

CREATE TABLE IF NOT EXISTS public.ent_san_niveau_journal (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    action TEXT NOT NULL CHECK (action IN ('reprise_module', 'demande', 'demande_retiree', 'attestation',
        'revocation', 'activation', 'desactivation', 'cercle_ajout', 'cercle_retrait', 'semis')),
    niveau_avant TEXT CHECK (niveau_avant IS NULL OR niveau_avant IN ('n0', 'n1', 'n2')),
    niveau_apres TEXT CHECK (niveau_apres IS NULL OR niveau_apres IN ('n0', 'n1', 'n2')),
    attestation_id UUID,
    motif TEXT CHECK (motif IS NULL OR (length(btrim(motif)) BETWEEN 3 AND 300 AND motif !~ '[\r\n]')),
    acteur UUID,
    le TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS ent_san_niveau_journal_etab_idx ON public.ent_san_niveau_journal (etablissement_id, le);
DROP TRIGGER IF EXISTS ent_san_niveau_journal_ajout_seul_trg ON public.ent_san_niveau_journal;
CREATE OR REPLACE FUNCTION public.ent_san_ajout_seul() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    RAISE EXCEPTION '% : ajout seul', TG_TABLE_NAME USING ERRCODE = '23514';
END;
$$;
CREATE TRIGGER ent_san_niveau_journal_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_niveau_journal
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

-- MIG-6 : module actif → N-0 avec une demande de N-1 en attente d'attestation (jamais N-2).
INSERT INTO public.ent_san_niveau (etablissement_id, niveau, demande, demande_le)
SELECT m.etablissement_id, 'n0', 'n1', now()
  FROM public.ent_module_etablissement m
 WHERE m.module = 'sante' AND m.actif
   AND NOT EXISTS (SELECT 1 FROM public.ent_san_niveau n WHERE n.etablissement_id = m.etablissement_id);
INSERT INTO public.ent_san_niveau_journal (id, etablissement_id, action, niveau_avant, niveau_apres, motif)
SELECT gen_random_uuid(), m.etablissement_id, 'reprise_module', 'n0', 'n0',
       'Module santé actif avant les niveaux : N-1 demandé, en attente de l''avis du DPO'
  FROM public.ent_module_etablissement m
 WHERE m.module = 'sante' AND m.actif
   AND NOT EXISTS (SELECT 1 FROM public.ent_san_niveau_journal j
                    WHERE j.etablissement_id = m.etablissement_id AND j.action = 'reprise_module');
UPDATE public.ent_module_etablissement SET actif = false WHERE module = 'sante' AND actif;

-- ─────────────────────────── 3. Cercle de soins ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_cercle_membre (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    user_id UUID NOT NULL,
    fonction TEXT NOT NULL CHECK (fonction IN ('infirmier', 'medecin', 'remplacant', 'referent_pai')),
    du DATE NOT NULL,
    au DATE,
    ajoute_par UUID NOT NULL,
    ajoute_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    retire_le TIMESTAMPTZ,
    retire_par UUID,
    motif_retrait TEXT CHECK (motif_retrait IS NULL
        OR (length(btrim(motif_retrait)) BETWEEN 5 AND 300 AND motif_retrait !~ '[\r\n]')),
    CONSTRAINT ent_san_cercle_membre_dates_chk CHECK (au IS NULL OR au >= du),
    -- Une remplaçante a toujours une fin (SAN-108).
    CONSTRAINT ent_san_cercle_membre_remplacant_chk CHECK (fonction <> 'remplacant' OR au IS NOT NULL),
    -- Personne ne s'inscrit soi-même dans le cercle (SAN-107).
    CONSTRAINT ent_san_cercle_membre_soi_chk CHECK (ajoute_par <> user_id),
    CONSTRAINT ent_san_cercle_membre_retrait_chk CHECK ((retire_le IS NULL) = (retire_par IS NULL)
        AND (retire_le IS NULL) = (motif_retrait IS NULL))
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_cercle_membre_actif_uniq ON public.ent_san_cercle_membre
    (etablissement_id, user_id, fonction) WHERE retire_le IS NULL;
CREATE INDEX IF NOT EXISTS ent_san_cercle_membre_etab_idx ON public.ent_san_cercle_membre (etablissement_id, user_id);

CREATE OR REPLACE FUNCTION public.ent_san_cercle_membre_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_cercle_membre : un membre ne se supprime pas (retrait daté)' USING ERRCODE = '23514';
    END IF;
    IF OLD.retire_le IS NOT NULL OR NEW.retire_le IS NULL
       OR (NEW.id, NEW.etablissement_id, NEW.user_id, NEW.fonction, NEW.du, NEW.au, NEW.ajoute_par, NEW.ajoute_le)
          IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.user_id, OLD.fonction, OLD.du, OLD.au, OLD.ajoute_par,
                            OLD.ajoute_le) THEN
        RAISE EXCEPTION 'ent_san_cercle_membre : seul le retrait se pose, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_cercle_membre_garde_trg ON public.ent_san_cercle_membre;
CREATE TRIGGER ent_san_cercle_membre_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_cercle_membre
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_cercle_membre_garde();

-- ─────────────────────────── 4. Journal des accès santé ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_acces (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    lecteur_id UUID NOT NULL,
    casquette TEXT NOT NULL CHECK (length(casquette) BETWEEN 1 AND 40),
    categorie TEXT NOT NULL CHECK (categorie IN ('fiche', 'fiche_pdf', 'pai', 'pai_piece', 'pai_organisation',
        'pai_a_reviser', 'passages', 'fiche_urgence', 'fiche_urgence_complete', 'journal', 'configuration', 'dossier_dpo')),
    eleve_id UUID,
    contexte TEXT NOT NULL CHECK (contexte IN ('ecran', 'urgence', 'export')),
    motif_urgence TEXT CHECK (motif_urgence IS NULL OR motif_urgence IN ('malaise', 'blessure', 'crise',
        'evacuation', 'recherche_famille', 'autre_urgence')),
    -- Plus d'accès d'urgence que le seuil (S-461) dans les dernières 24 heures pour ce lecteur : signalé, jamais refusé.
    seuil_depasse BOOLEAN NOT NULL DEFAULT false,
    vu_le TIMESTAMPTZ,
    vu_par UUID,
    le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_san_acces_urgence_chk CHECK ((contexte = 'urgence') = (motif_urgence IS NOT NULL)),
    CONSTRAINT ent_san_acces_vu_chk CHECK ((vu_le IS NULL) = (vu_par IS NULL) AND (vu_le IS NULL OR contexte = 'urgence'))
);
CREATE INDEX IF NOT EXISTS ent_san_acces_etab_idx ON public.ent_san_acces (etablissement_id, le);
CREATE INDEX IF NOT EXISTS ent_san_acces_eleve_idx ON public.ent_san_acces (etablissement_id, eleve_id, le);
CREATE INDEX IF NOT EXISTS ent_san_acces_urgence_idx ON public.ent_san_acces (etablissement_id, lecteur_id, le)
    WHERE contexte = 'urgence';

CREATE OR REPLACE FUNCTION public.ent_san_acces_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_acces : ajout seul' USING ERRCODE = '23514';
    END IF;
    -- Seul l'accusé du cercle sur un accès d'urgence se pose, une fois.
    IF OLD.vu_le IS NOT NULL OR NEW.vu_le IS NULL
       OR (NEW.id, NEW.etablissement_id, NEW.lecteur_id, NEW.casquette, NEW.categorie, NEW.eleve_id, NEW.contexte,
           NEW.motif_urgence, NEW.seuil_depasse, NEW.le)
          IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.lecteur_id, OLD.casquette, OLD.categorie, OLD.eleve_id,
                            OLD.contexte, OLD.motif_urgence, OLD.seuil_depasse, OLD.le) THEN
        RAISE EXCEPTION 'ent_san_acces : ajout seul (seul l''accusé d''un accès d''urgence se pose)'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_acces_garde_trg ON public.ent_san_acces;
CREATE TRIGGER ent_san_acces_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_acces
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_acces_garde();

-- ─────────────────────────── 5. Majorité : accès rouverts par l'élève ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_acces_majeur (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    -- Compte du titulaire à qui l'élève rouvre l'accès.
    user_id UUID NOT NULL,
    ouvert_par UUID NOT NULL,
    ouvert_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoque_le TIMESTAMPTZ,
    revoque_par UUID,
    CONSTRAINT ent_san_acces_majeur_revocation_chk CHECK ((revoque_le IS NULL) = (revoque_par IS NULL))
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_acces_majeur_actif_uniq ON public.ent_san_acces_majeur
    (etablissement_id, eleve_id, user_id) WHERE revoque_le IS NULL;

CREATE OR REPLACE FUNCTION public.ent_san_acces_majeur_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_acces_majeur : un accès ne se supprime pas (révocation datée)' USING ERRCODE = '23514';
    END IF;
    IF OLD.revoque_le IS NOT NULL OR NEW.revoque_le IS NULL
       OR (NEW.id, NEW.etablissement_id, NEW.eleve_id, NEW.user_id, NEW.ouvert_par, NEW.ouvert_le)
          IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.eleve_id, OLD.user_id, OLD.ouvert_par, OLD.ouvert_le) THEN
        RAISE EXCEPTION 'ent_san_acces_majeur : seule la révocation se pose, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_acces_majeur_garde_trg ON public.ent_san_acces_majeur;
CREATE TRIGGER ent_san_acces_majeur_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_acces_majeur
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_acces_majeur_garde();

-- Règle d'accès d'une famille (720) : mineur non émancipé et lien avec autorité parentale, comme avant ; élève majeur
-- (ou émancipé) : seulement si l'élève a rouvert l'accès de ce compte, sur un lien actif. Interdiction en cours :
-- jamais, dans les deux cas.
CREATE OR REPLACE FUNCTION public.ent_san_famille_autorisee(p_etab UUID, p_compte UUID, p_eleve UUID)
RETURNS BOOLEAN
LANGUAGE sql STABLE
SET search_path = pg_catalog, public, pg_temp
AS $$
    SELECT EXISTS (
           SELECT 1 FROM public.ent_eleve_lien_actif l
            WHERE l.etablissement_id = p_etab AND l.user_id = p_compte AND l.eleve_id = p_eleve
              AND (CASE WHEN public.ent_internat_eleve_majeur(p_etab, p_eleve, public.ent_aujourdhui_etab(p_etab))
                        THEN EXISTS (SELECT 1 FROM public.ent_san_acces_majeur m
                                      WHERE m.etablissement_id = p_etab AND m.eleve_id = p_eleve
                                        AND m.user_id = p_compte AND m.revoque_le IS NULL)
                        ELSE l.autorite_parentale END)
              AND NOT EXISTS (
                  SELECT 1 FROM public.ent_eleve_interdiction i
                   WHERE i.etablissement_id = l.etablissement_id AND i.eleve_id = l.eleve_id
                     AND i.levee_le IS NULL
                     AND (i.au IS NULL OR i.au >= public.ent_aujourdhui_etab(p_etab))
                     AND i.personne_id IN (SELECT public.ent_internat_personne_chaine(p_etab, l.personne_id))))
$$;

SELECT public.ent_rls_poser(ARRAY['ent_san_attestation', 'ent_san_niveau', 'ent_san_niveau_journal',
    'ent_san_cercle_membre', 'ent_san_acces', 'ent_san_acces_majeur']);
