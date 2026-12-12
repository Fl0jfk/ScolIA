-- 6413 — Socle 34 santé, lot S3a « PAI v2 : registre, versions figées, signatures, opposition, ordonnances »
-- (`34_SANTE.md` §10.6, §14.6, §30.10 ; SAN-170 à 193 (partie N-1), SAN-321 en S3b ; R-S10, R-S14, R-S22, R-S49 ;
-- CS-02, CS-03, CS-22, CS-24, CS-25, CS-26, CS-66). Numéro : réserve 6410–6489 du socle 34, au-dessus de 6412 pour
-- que `MIGRATION_TAG` reste le plus haut numéro (6402–6409 de la conception ne sont pas pris : ils seraient sous le tag).
--
-- 1. Registre (`ent_san_pai`) : un PAI **par élève** (CS-25 : sections dans le contenu, plusieurs médecins possibles),
--    état (en préparation, en vigueur, retiré), version en vigueur, dates, origine. Le contenu médical reste au
--    cabinet (N-2) ; en N-1 le registre ne porte que des métadonnées.
-- 2. Versions (`ent_san_pai_version`) : **ajout seul** ; chacune porte ce que l'établissement doit organiser (sorties,
--    ordonnance requise, consignes du catalogue et leurs audiences) et l'**empreinte SHA-256** de son contenu canonique
--    (R-S10). Seules les dates de mise en vigueur, de remplacement ou d'abandon s'écrivent, une fois.
-- 3. Signatures (`ent_san_pai_signature`) : ajout seul, **par partie et par titulaire** (R-S14) ; chacune recopie
--    l'empreinte de la version lue et la base refuse une empreinte différente ou une version close.
-- 4. Oppositions (`ent_san_pai_opposition`, R-S49, CS-03) : titulaire, date, mesures non urgentes contestées ; seule la
--    décision s'écrit ensuite, une fois.
-- 5. Ordonnances (`ent_san_pai_ordonnance`, R-S22, CS-22) : dépôt et échéance ; sans ordonnance valide, le volet soins
--    est suspendu (calculé, jamais stocké).
-- 6. Reprise de l'existant (SAN-193) : chaque `ent_pai` devient un PAI du registre **sous le même identifiant** (les
--    consignes déjà tirées de ce PAI restent rattachées), version 1 figée sur l'instantané de S0 (720), signatures de
--    la version courante recopiées en mode « reprise ». Fonction rejouable `ent_san_pai_reprendre`.
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

-- ─────────────────────────── 1. Registre ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_pai (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    etat TEXT NOT NULL CHECK (etat IN ('en_preparation', 'en_vigueur', 'retire')),
    origine TEXT NOT NULL CHECK (origine IN ('demande_famille', 'proposition', 'autre_etablissement', 'reprise')),
    version_en_vigueur INTEGER CHECK (version_en_vigueur IS NULL OR version_en_vigueur >= 1),
    du DATE,
    au DATE,
    echeance DATE,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    retire_le TIMESTAMPTZ,
    retire_par UUID,
    motif_retrait TEXT CHECK (motif_retrait IS NULL OR motif_retrait IN ('fin_de_besoin', 'depart_eleve',
        'erreur_de_saisie', 'reprise_inactif')),
    CONSTRAINT ent_san_pai_etab_id_uniq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_san_pai_dates_chk CHECK (au IS NULL OR du IS NULL OR au >= du),
    CONSTRAINT ent_san_pai_vigueur_chk CHECK (etat <> 'en_vigueur' OR (version_en_vigueur IS NOT NULL AND du IS NOT NULL)),
    CONSTRAINT ent_san_pai_retrait_chk CHECK ((etat = 'retire') = (retire_le IS NOT NULL)
        AND (retire_le IS NULL) = (retire_par IS NULL) AND (retire_le IS NULL) = (motif_retrait IS NULL)),
    CONSTRAINT ent_san_pai_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT
);
-- Un PAI par élève (CS-25) : un seul non retiré.
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_pai_eleve_uniq
    ON public.ent_san_pai (etablissement_id, eleve_id) WHERE etat <> 'retire';

CREATE OR REPLACE FUNCTION public.ent_san_pai_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_pai : suppression interdite (retrait motivé seulement)' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat = 'retire'
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id OR NEW.origine IS DISTINCT FROM OLD.origine
       OR NEW.cree_par IS DISTINCT FROM OLD.cree_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le
       OR (OLD.du IS NOT NULL AND NEW.du IS DISTINCT FROM OLD.du)
       OR (OLD.etat = 'en_vigueur' AND NEW.etat = 'en_preparation')
       OR (OLD.version_en_vigueur IS NOT NULL
           AND (NEW.version_en_vigueur IS NULL OR NEW.version_en_vigueur < OLD.version_en_vigueur)) THEN
        RAISE EXCEPTION 'ent_san_pai : PAI retiré figé ; identité, origine et versions passées non réécrites'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_pai_garde_trg ON public.ent_san_pai;
CREATE TRIGGER ent_san_pai_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_pai
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_pai_garde();

-- ─────────────────────────── 2. Versions ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_pai_version (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    pai_id UUID NOT NULL,
    version INTEGER NOT NULL CHECK (version >= 1),
    -- Sorties (§10.6, lu par le socle 42) : `a_preciser` n'existe que pour la reprise.
    sorties TEXT NOT NULL CHECK (sorties IN ('avec_nuitee', 'sans_nuitee', 'avec_conditions', 'a_preciser')),
    ordonnance_requise BOOLEAN NOT NULL,
    -- Contenu : instantané scellé de S0 (reprise) ou, plus tard, référence au cabinet (N-2). Jamais de texte ici.
    instantane_id UUID,
    -- Médecin sans compte (CS-26) : la signature est consignée d'après le document signé.
    medecin_externe BOOLEAN NOT NULL DEFAULT false,
    empreinte TEXT NOT NULL CHECK (empreinte ~ '^[0-9a-f]{64}$'),
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    en_vigueur_le TIMESTAMPTZ,
    remplacee_le TIMESTAMPTZ,
    abandonnee_le TIMESTAMPTZ,
    CONSTRAINT ent_san_pai_version_uniq UNIQUE (etablissement_id, pai_id, version),
    CONSTRAINT ent_san_pai_version_etab_id_uniq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_san_pai_version_cloture_chk CHECK ((remplacee_le IS NULL OR en_vigueur_le IS NOT NULL)
        AND NOT (en_vigueur_le IS NOT NULL AND abandonnee_le IS NOT NULL)),
    CONSTRAINT ent_san_pai_version_pai_fk FOREIGN KEY (etablissement_id, pai_id)
        REFERENCES public.ent_san_pai (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_san_pai_version_instantane_fk FOREIGN KEY (instantane_id)
        REFERENCES public.ent_pai_version_instantane (id) ON DELETE RESTRICT
);
-- Une seule version ouverte à la signature à la fois.
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_pai_version_ouverte_uniq
    ON public.ent_san_pai_version (etablissement_id, pai_id)
    WHERE en_vigueur_le IS NULL AND abandonnee_le IS NULL;

CREATE OR REPLACE FUNCTION public.ent_san_pai_version_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_pai_version : version figée (R-S10)' USING ERRCODE = '23514';
    END IF;
    IF NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.pai_id IS DISTINCT FROM OLD.pai_id OR NEW.version IS DISTINCT FROM OLD.version
       OR NEW.sorties IS DISTINCT FROM OLD.sorties OR NEW.ordonnance_requise IS DISTINCT FROM OLD.ordonnance_requise
       OR NEW.instantane_id IS DISTINCT FROM OLD.instantane_id OR NEW.medecin_externe IS DISTINCT FROM OLD.medecin_externe
       OR NEW.empreinte IS DISTINCT FROM OLD.empreinte OR NEW.cree_par IS DISTINCT FROM OLD.cree_par
       OR NEW.cree_le IS DISTINCT FROM OLD.cree_le
       OR (OLD.en_vigueur_le IS NOT NULL AND NEW.en_vigueur_le IS DISTINCT FROM OLD.en_vigueur_le)
       OR (OLD.remplacee_le IS NOT NULL AND NEW.remplacee_le IS DISTINCT FROM OLD.remplacee_le)
       OR (OLD.abandonnee_le IS NOT NULL AND NEW.abandonnee_le IS DISTINCT FROM OLD.abandonnee_le) THEN
        RAISE EXCEPTION 'ent_san_pai_version : version figée, seules ses dates de clôture s''écrivent, une fois (R-S10)'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_pai_version_garde_trg ON public.ent_san_pai_version;
CREATE TRIGGER ent_san_pai_version_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_pai_version
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_pai_version_garde();

-- Consignes que la version fera publier à sa mise en vigueur (codes du catalogue, contrôlés par le service et, à la
-- publication, par `ent_san_consigne`). Ajout seul.
CREATE TABLE IF NOT EXISTS public.ent_san_pai_version_consigne (
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    version_id UUID NOT NULL,
    code TEXT NOT NULL CHECK (code ~ '^[a-z0-9_]{1,60}$'),
    audiences TEXT[] NOT NULL CHECK (cardinality(audiences) >= 1
        AND audiences <@ ARRAY['restauration', 'professeurs', 'sorties', 'internat_nuit']::text[]),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (etablissement_id, version_id, code),
    CONSTRAINT ent_san_pai_version_consigne_fk FOREIGN KEY (etablissement_id, version_id)
        REFERENCES public.ent_san_pai_version (etablissement_id, id) ON DELETE RESTRICT
);
DROP TRIGGER IF EXISTS ent_san_pai_version_consigne_ajout_seul_trg ON public.ent_san_pai_version_consigne;
CREATE TRIGGER ent_san_pai_version_consigne_ajout_seul_trg BEFORE UPDATE OR DELETE
    ON public.ent_san_pai_version_consigne FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

-- ─────────────────────────── 3. Signatures ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_pai_signature (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    version_id UUID NOT NULL,
    partie TEXT NOT NULL CHECK (partie IN ('medecin', 'titulaire', 'eleve', 'chef', 'infirmier', 'collectivite')),
    -- Titulaire de l'autorité parentale (R-S14) : une signature par personne.
    personne_id UUID,
    signataire_user_id UUID,
    signataire_nom TEXT NOT NULL CHECK (length(btrim(signataire_nom)) BETWEEN 1 AND 120
        AND signataire_nom !~ '[\r\n]'),
    -- `compte` : signé dans ScolIA ; `document` : consigné d'après le document signé (CS-26, collectivité) ;
    -- `reprise` : recopié de l'existant (SAN-193).
    mode TEXT NOT NULL CHECK (mode IN ('compte', 'document', 'reprise')),
    date_document DATE,
    empreinte TEXT NOT NULL CHECK (empreinte ~ '^[0-9a-f]{64}$'),
    signe_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_san_pai_signature_titulaire_chk CHECK (partie <> 'titulaire' OR personne_id IS NOT NULL
        OR mode = 'reprise'),
    CONSTRAINT ent_san_pai_signature_document_chk CHECK ((mode = 'document') = (date_document IS NOT NULL)),
    CONSTRAINT ent_san_pai_signature_version_fk FOREIGN KEY (etablissement_id, version_id)
        REFERENCES public.ent_san_pai_version (etablissement_id, id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_pai_signature_unique_uniq
    ON public.ent_san_pai_signature (etablissement_id, version_id, partie) WHERE partie IN ('chef', 'eleve');
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_pai_signature_titulaire_uniq
    ON public.ent_san_pai_signature (etablissement_id, version_id, personne_id) WHERE partie = 'titulaire';
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_pai_signature_nom_uniq
    ON public.ent_san_pai_signature (etablissement_id, version_id, partie, lower(btrim(signataire_nom)))
    WHERE partie IN ('medecin', 'infirmier', 'collectivite');
DROP TRIGGER IF EXISTS ent_san_pai_signature_ajout_seul_trg ON public.ent_san_pai_signature;
CREATE TRIGGER ent_san_pai_signature_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_pai_signature
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

-- Version lue = version signée : l'empreinte recopiée est celle de la version, qui n'est ni remplacée ni abandonnée.
CREATE OR REPLACE FUNCTION public.ent_san_pai_signature_controle() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM public.ent_san_pai_version v
                    WHERE v.etablissement_id = NEW.etablissement_id AND v.id = NEW.version_id
                      AND v.empreinte = NEW.empreinte AND v.remplacee_le IS NULL AND v.abandonnee_le IS NULL) THEN
        RAISE EXCEPTION 'ent_san_pai_signature : empreinte différente de la version, ou version close'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_pai_signature_controle_trg ON public.ent_san_pai_signature;
CREATE TRIGGER ent_san_pai_signature_controle_trg BEFORE INSERT ON public.ent_san_pai_signature
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_pai_signature_controle();

-- ─────────────────────────── 4. Oppositions ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_pai_opposition (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    version_id UUID NOT NULL,
    personne_id UUID NOT NULL,
    recue_le DATE NOT NULL,
    -- Mesures non urgentes contestées (codes de consignes de la version) : suspendues jusqu'à la décision (R-S49).
    consignes_contestees TEXT[] NOT NULL DEFAULT '{}',
    enregistree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    decision TEXT CHECK (decision IS NULL OR decision IN ('mesures_maintenues', 'mesures_abandonnees',
        'opposition_retiree')),
    decide_le TIMESTAMPTZ,
    decide_par UUID,
    CONSTRAINT ent_san_pai_opposition_decision_chk CHECK ((decision IS NULL) = (decide_le IS NULL)
        AND (decide_le IS NULL) = (decide_par IS NULL)),
    CONSTRAINT ent_san_pai_opposition_version_fk FOREIGN KEY (etablissement_id, version_id)
        REFERENCES public.ent_san_pai_version (etablissement_id, id) ON DELETE RESTRICT
);
-- Une opposition ouverte par titulaire et par version.
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_pai_opposition_ouverte_uniq
    ON public.ent_san_pai_opposition (etablissement_id, version_id, personne_id) WHERE decision IS NULL;

CREATE OR REPLACE FUNCTION public.ent_san_pai_opposition_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_pai_opposition : suppression interdite' USING ERRCODE = '23514';
    END IF;
    IF OLD.decision IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.version_id IS DISTINCT FROM OLD.version_id OR NEW.personne_id IS DISTINCT FROM OLD.personne_id
       OR NEW.recue_le IS DISTINCT FROM OLD.recue_le
       OR NEW.consignes_contestees IS DISTINCT FROM OLD.consignes_contestees
       OR NEW.enregistree_par IS DISTINCT FROM OLD.enregistree_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_san_pai_opposition : seule la décision s''écrit, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_pai_opposition_garde_trg ON public.ent_san_pai_opposition;
CREATE TRIGGER ent_san_pai_opposition_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_pai_opposition
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_pai_opposition_garde();

-- ─────────────────────────── 5. Ordonnances ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_pai_ordonnance (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    pai_id UUID NOT NULL,
    recue_le DATE NOT NULL,
    echeance DATE NOT NULL,
    saisie_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_san_pai_ordonnance_dates_chk CHECK (echeance >= recue_le),
    CONSTRAINT ent_san_pai_ordonnance_pai_fk FOREIGN KEY (etablissement_id, pai_id)
        REFERENCES public.ent_san_pai (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_san_pai_ordonnance_idx ON public.ent_san_pai_ordonnance (etablissement_id, pai_id, echeance);
DROP TRIGGER IF EXISTS ent_san_pai_ordonnance_ajout_seul_trg ON public.ent_san_pai_ordonnance;
CREATE TRIGGER ent_san_pai_ordonnance_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_pai_ordonnance
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

-- ─────────────────────────── 6. Reprise de l'existant (SAN-193) ───────────────────────────
-- Contenu canonique d'une version (même forme que `sante_s3::regles::canonique`, test de concordance) :
-- « pai-v2|<pai>|<version>|sorties=<s>|ordonnance=<0|1>|consignes=<code:aud+aud;…>|contenu=<instantané|->|externe=<0|1> ».
CREATE OR REPLACE FUNCTION public.ent_san_pai_reprendre(p_etab UUID) RETURNS INTEGER
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    r RECORD;
    v_id UUID;
    v_inst UUID;
    v_emp TEXT;
    v_vigueur BOOLEAN;
    n INTEGER := 0;
BEGIN
    FOR r IN
        SELECT p.* FROM public.ent_pai p
         WHERE p.etablissement_id = p_etab
           AND NOT EXISTS (SELECT 1 FROM public.ent_san_pai s WHERE s.id = p.id)
           AND NOT EXISTS (SELECT 1 FROM public.ent_san_pai s
                            WHERE s.etablissement_id = p.etablissement_id AND s.eleve_id = p.eleve_id
                              AND s.etat <> 'retire')
         ORDER BY p.id
    LOOP
        SELECT i.id INTO v_inst FROM public.ent_pai_version_instantane i
         WHERE i.etablissement_id = r.etablissement_id AND i.pai_id = r.id AND i.version = r.version;
        v_vigueur := r.actif AND (r.date_fin IS NULL OR r.date_fin >= public.ent_aujourdhui_etab(r.etablissement_id));
        INSERT INTO public.ent_san_pai (id, etablissement_id, eleve_id, etat, origine, version_en_vigueur, du, au,
                                        echeance, cree_par, retire_le, retire_par, motif_retrait)
        VALUES (r.id, r.etablissement_id, r.eleve_id, CASE WHEN v_vigueur THEN 'en_vigueur' ELSE 'retire' END,
                'reprise', CASE WHEN v_vigueur THEN 1 END, r.date_debut,
                CASE WHEN r.date_fin >= r.date_debut THEN r.date_fin END, r.date_revision, r.updated_by_user_id,
                CASE WHEN v_vigueur THEN NULL ELSE now() END, CASE WHEN v_vigueur THEN NULL ELSE r.updated_by_user_id END,
                CASE WHEN v_vigueur THEN NULL ELSE 'reprise_inactif' END);
        v_emp := encode(sha256(convert_to(
            'pai-v2|' || r.id::text || '|1|sorties=a_preciser|ordonnance=0|consignes=|contenu='
            || COALESCE(v_inst::text, '-') || '|externe=0', 'UTF8')), 'hex');
        v_id := gen_random_uuid();
        INSERT INTO public.ent_san_pai_version (id, etablissement_id, pai_id, version, sorties, ordonnance_requise,
                                                instantane_id, empreinte, cree_par, cree_le)
        VALUES (v_id, r.etablissement_id, r.id, 1, 'a_preciser', false, v_inst, v_emp, r.updated_by_user_id,
                r.updated_at);
        INSERT INTO public.ent_san_pai_signature (id, etablissement_id, version_id, partie, personne_id,
                                                  signataire_user_id, signataire_nom, mode, empreinte, signe_le)
        SELECT gen_random_uuid(), s.etablissement_id, v_id,
               CASE s.partie WHEN 'famille' THEN 'titulaire' WHEN 'chef_etablissement' THEN 'chef' ELSE s.partie END,
               CASE WHEN s.partie = 'famille' THEN
                   (SELECT l.personne_id FROM public.ent_eleve_lien_actif l
                     WHERE l.etablissement_id = s.etablissement_id AND l.eleve_id = s.eleve_id
                       AND l.user_id = s.signataire_user_id AND l.autorite_parentale
                     ORDER BY l.personne_id LIMIT 1) END,
               s.signataire_user_id, left(regexp_replace(btrim(s.signataire_nom), '[\r\n]+', ' ', 'g'), 120),
               'reprise', v_emp, s.signe_at
          FROM public.ent_pai_signature s
         WHERE s.etablissement_id = r.etablissement_id AND s.pai_id = r.id AND s.version = r.version
         ORDER BY s.signe_at
        ON CONFLICT DO NOTHING;
        -- En vigueur seulement après les signatures recopiées (le contrôle d'empreinte refuse une version close).
        IF v_vigueur THEN
            UPDATE public.ent_san_pai_version SET en_vigueur_le = r.updated_at
             WHERE etablissement_id = r.etablissement_id AND id = v_id;
        ELSE
            UPDATE public.ent_san_pai_version SET abandonnee_le = now()
             WHERE etablissement_id = r.etablissement_id AND id = v_id;
        END IF;
        n := n + 1;
    END LOOP;
    RETURN n;
END;
$$;

SELECT public.ent_san_pai_reprendre(e.etablissement_id)
  FROM (SELECT DISTINCT etablissement_id FROM public.ent_pai) e;

-- ─────────────────────────── RLS ───────────────────────────
SELECT public.ent_rls_poser(ARRAY['ent_san_pai', 'ent_san_pai_version', 'ent_san_pai_version_consigne',
    'ent_san_pai_signature', 'ent_san_pai_opposition', 'ent_san_pai_ordonnance']);
