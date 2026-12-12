-- 6412 — Socle 34 santé, lot S2c « consignes, fiche d'urgence, protocoles, trousses » (`34_SANTE.md` §9.3, §10.5,
-- §14.7, §30.9 ; SAN-200 à 217 ; R-S3, R-S4, R-S19, R-S39 ; CS-34, CS-37, CS-56). Plage 6410–6412 du lot S2.
--
-- 1. Consignes v2 (`ent_san_consigne`, `ent_san_consigne_audience`) : une **instruction à l'adulte** tirée d'un
--    catalogue fermé (aucun nom de maladie, R-S4), datée, pour des audiences fermées (restauration, professeurs,
--    sorties, internat de nuit), jamais « tout l'établissement » ; source PAI ou manuelle (motif codé, 3 mois au plus,
--    S-184) ; retrait daté ; aucune autre réécriture (déclencheur).
-- 2. Trousses (`ent_san_trousse`, `ent_san_trousse_evenement`) : élève, collective de premiers secours ou PPMS ; lieu,
--    conservation, péremption, état ; chaque changement est journalisé (ajout seul). Inventaire de la trousse
--    collective (`ent_san_trousse_inventaire`, `ent_san_trousse_manque`) : éléments manquants codés.
-- 3. Protocoles génériques (`ent_san_protocole`, `ent_san_protocole_version`) : versions en ajout seul, empreinte
--    SHA-256, validation du médecin écrite une seule fois ; aucun nom d'élève (contrôlé par le service).
-- 4. Journal des accès : catégories `consignes`, `consignes_export`, `trousses`.
-- Aucun texte libre médical : codes, lieux courts et contenus de protocoles génériques seulement.
-- Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par `ent_rls_poser`.

-- ─────────────────────────── 1. Consignes v2 ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_consigne (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    -- Catalogue fermé (`sante_s2c::CATALOGUE`, test de concordance) : une instruction, jamais un diagnostic.
    code TEXT NOT NULL CHECK (code IN (
        'repas_sans_arachide', 'repas_sans_fruits_a_coque', 'repas_sans_lait', 'repas_sans_oeuf', 'repas_sans_gluten',
        'repas_sans_poisson', 'repas_panier', 'pai_alimentaire', 'pas_de_nourriture_partagee',
        'passage_prioritaire_cantine', 'repas_a_heure_fixe', 'collation_autorisee_en_classe', 'trousse_urgence',
        'sortie_avec_trousse', 'nuitee_avec_trousse', 'appeler_15_d_abord', 'prevenir_infirmerie',
        'prevenir_infirmerie_malaise', 'ne_pas_laisser_seul_en_crise', 'ne_pas_courir', 'pas_effort_intense',
        'pas_d_activite_en_hauteur', 'pas_de_piscine', 'surveillance_rapprochee_piscine', 'acces_eau_libre',
        'acces_toilettes_libre', 'pauses_autorisees', 'eviter_chaleur', 'exposition_soleil_limitee', 'eviter_latex',
        'eviter_lumieres_clignotantes', 'place_proche_sortie', 'ascenseur', 'accompagnement_escaliers',
        'telephone_suivi_medical_autorise', 'traitement_a_heure_fixe_en_sortie', 'sortie_libre_lieu_refuge')),
    source TEXT NOT NULL CHECK (source IN ('pai', 'certificat', 'manuelle')),
    -- Référence opaque (PAI, certificat) : lue du seul cercle de soins.
    source_ref UUID,
    motif_manuelle TEXT CHECK (motif_manuelle IS NULL OR motif_manuelle IN ('pai_en_preparation', 'certificat_attendu',
        'arrivee_recente', 'mesure_temporaire')),
    du DATE NOT NULL,
    au DATE,
    publie_par UUID NOT NULL,
    publie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    retire_le TIMESTAMPTZ,
    retire_par UUID,
    CONSTRAINT ent_san_consigne_etab_id_uniq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_san_consigne_dates_chk CHECK (au IS NULL OR au >= du),
    -- Manuelle : motif codé et fin obligatoire à 3 mois au plus (S-184, R-S19).
    CONSTRAINT ent_san_consigne_manuelle_chk CHECK ((source = 'manuelle') = (motif_manuelle IS NOT NULL)
        AND (source <> 'manuelle' OR (au IS NOT NULL AND au <= (du + interval '3 months')::date))),
    CONSTRAINT ent_san_consigne_source_ref_chk CHECK (source = 'manuelle' OR source_ref IS NOT NULL),
    CONSTRAINT ent_san_consigne_retrait_chk CHECK ((retire_le IS NULL) = (retire_par IS NULL)),
    CONSTRAINT ent_san_consigne_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT
);
-- Une consigne en vigueur par code et par élève : pour changer ses dates, on la retire et on en publie une autre.
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_consigne_active_uniq
    ON public.ent_san_consigne (etablissement_id, eleve_id, code) WHERE retire_le IS NULL;
CREATE INDEX IF NOT EXISTS ent_san_consigne_jour_idx ON public.ent_san_consigne (etablissement_id, du, au)
    WHERE retire_le IS NULL;

CREATE TABLE IF NOT EXISTS public.ent_san_consigne_audience (
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    consigne_id UUID NOT NULL,
    audience TEXT NOT NULL CHECK (audience IN ('restauration', 'professeurs', 'sorties', 'internat_nuit')),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (etablissement_id, consigne_id, audience),
    CONSTRAINT ent_san_consigne_audience_fk FOREIGN KEY (etablissement_id, consigne_id)
        REFERENCES public.ent_san_consigne (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_san_consigne_audience_idx
    ON public.ent_san_consigne_audience (etablissement_id, audience, consigne_id);
DROP TRIGGER IF EXISTS ent_san_consigne_audience_ajout_seul_trg ON public.ent_san_consigne_audience;
CREATE TRIGGER ent_san_consigne_audience_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_consigne_audience
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

-- Une consigne ne se réécrit pas : seul le retrait (une fois) est permis ; aucune suppression.
CREATE OR REPLACE FUNCTION public.ent_san_consigne_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_consigne : suppression interdite (retrait daté seulement)' USING ERRCODE = '23514';
    END IF;
    IF OLD.retire_le IS NOT NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id OR NEW.code IS DISTINCT FROM OLD.code
       OR NEW.source IS DISTINCT FROM OLD.source OR NEW.source_ref IS DISTINCT FROM OLD.source_ref
       OR NEW.motif_manuelle IS DISTINCT FROM OLD.motif_manuelle OR NEW.du IS DISTINCT FROM OLD.du
       OR NEW.au IS DISTINCT FROM OLD.au OR NEW.publie_par IS DISTINCT FROM OLD.publie_par
       OR NEW.publie_le IS DISTINCT FROM OLD.publie_le THEN
        RAISE EXCEPTION 'ent_san_consigne : seul le retrait est permis, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_consigne_garde_trg ON public.ent_san_consigne;
CREATE TRIGGER ent_san_consigne_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_consigne
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_consigne_garde();

-- ─────────────────────────── 2. Trousses ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_trousse (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    nature TEXT NOT NULL CHECK (nature IN ('eleve', 'collective', 'ppms')),
    eleve_id UUID,
    -- Lieu court, sans retour à la ligne (le service refuse tout mot médical, R-S4).
    lieu TEXT NOT NULL CHECK (length(btrim(lieu)) BETWEEN 1 AND 120 AND lieu !~ '[\r\n]'),
    portee_par_eleve BOOLEAN NOT NULL DEFAULT false,
    conservation TEXT NOT NULL DEFAULT 'ambiante' CHECK (conservation IN ('ambiante', 'froid')),
    peremption DATE,
    etat TEXT NOT NULL DEFAULT 'presente' CHECK (etat IN ('presente', 'sortie', 'manquante', 'retiree')),
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    maj_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_san_trousse_etab_id_uniq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_san_trousse_eleve_chk CHECK ((nature = 'eleve') = (eleve_id IS NOT NULL)),
    CONSTRAINT ent_san_trousse_portee_chk CHECK (nature = 'eleve' OR NOT portee_par_eleve),
    CONSTRAINT ent_san_trousse_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_san_trousse_eleve_idx ON public.ent_san_trousse (etablissement_id, eleve_id)
    WHERE etat <> 'retiree';
CREATE INDEX IF NOT EXISTS ent_san_trousse_peremption_idx ON public.ent_san_trousse (etablissement_id, peremption)
    WHERE etat <> 'retiree';
-- Une trousse retirée ne revient pas (on en enregistre une nouvelle).
CREATE OR REPLACE FUNCTION public.ent_san_trousse_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_trousse : suppression interdite (état « retirée »)' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat = 'retiree' OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.nature IS DISTINCT FROM OLD.nature OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id
       OR NEW.cree_par IS DISTINCT FROM OLD.cree_par OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'ent_san_trousse : trousse retirée ou identité figée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_trousse_garde_trg ON public.ent_san_trousse;
CREATE TRIGGER ent_san_trousse_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_trousse
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_trousse_garde();

CREATE TABLE IF NOT EXISTS public.ent_san_trousse_evenement (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    trousse_id UUID NOT NULL,
    nature TEXT NOT NULL CHECK (nature IN ('enregistree', 'lieu', 'peremption', 'etat', 'inventaire')),
    etat TEXT CHECK (etat IS NULL OR etat IN ('presente', 'sortie', 'manquante', 'retiree')),
    lieu TEXT CHECK (lieu IS NULL OR (length(btrim(lieu)) BETWEEN 1 AND 120 AND lieu !~ '[\r\n]')),
    peremption DATE,
    par UUID NOT NULL,
    le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_san_trousse_evenement_trousse_fk FOREIGN KEY (etablissement_id, trousse_id)
        REFERENCES public.ent_san_trousse (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_san_trousse_evenement_idx
    ON public.ent_san_trousse_evenement (etablissement_id, trousse_id, le);
DROP TRIGGER IF EXISTS ent_san_trousse_evenement_ajout_seul_trg ON public.ent_san_trousse_evenement;
CREATE TRIGGER ent_san_trousse_evenement_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_trousse_evenement
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

CREATE TABLE IF NOT EXISTS public.ent_san_trousse_inventaire (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    trousse_id UUID NOT NULL,
    conforme BOOLEAN NOT NULL,
    fait_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    par UUID NOT NULL,
    CONSTRAINT ent_san_trousse_inventaire_etab_id_uniq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_san_trousse_inventaire_trousse_fk FOREIGN KEY (etablissement_id, trousse_id)
        REFERENCES public.ent_san_trousse (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_san_trousse_inventaire_idx
    ON public.ent_san_trousse_inventaire (etablissement_id, trousse_id, fait_le);
DROP TRIGGER IF EXISTS ent_san_trousse_inventaire_ajout_seul_trg ON public.ent_san_trousse_inventaire;
CREATE TRIGGER ent_san_trousse_inventaire_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_trousse_inventaire
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

-- Éléments manquants (trousse de premiers secours, protocole national de 2000) : codes, jamais un médicament.
CREATE TABLE IF NOT EXISTS public.ent_san_trousse_manque (
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    inventaire_id UUID NOT NULL,
    element TEXT NOT NULL CHECK (element IN ('compresses', 'pansements', 'bandes', 'sparadrap', 'gants', 'ciseaux',
        'pince_a_echardes', 'couverture_survie', 'antiseptique', 'poche_froid', 'thermometre', 'savon',
        'fiche_conduite')),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (etablissement_id, inventaire_id, element),
    CONSTRAINT ent_san_trousse_manque_inventaire_fk FOREIGN KEY (etablissement_id, inventaire_id)
        REFERENCES public.ent_san_trousse_inventaire (etablissement_id, id) ON DELETE RESTRICT
);
DROP TRIGGER IF EXISTS ent_san_trousse_manque_ajout_seul_trg ON public.ent_san_trousse_manque;
CREATE TRIGGER ent_san_trousse_manque_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_trousse_manque
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

-- ─────────────────────────── 3. Protocoles génériques ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_protocole (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    -- Thèmes génériques, aucun nom de maladie (R-S4).
    theme TEXT NOT NULL CHECK (theme IN ('malaise', 'plaie', 'chute', 'gene_respiratoire', 'reaction_alimentaire_grave',
        'perte_de_connaissance', 'brulure', 'saignement_de_nez', 'autre')),
    titre TEXT NOT NULL CHECK (length(btrim(titre)) BETWEEN 3 AND 120 AND titre !~ '[\r\n]'),
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    archive_le TIMESTAMPTZ,
    archive_par UUID,
    CONSTRAINT ent_san_protocole_etab_id_uniq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_san_protocole_archive_chk CHECK ((archive_le IS NULL) = (archive_par IS NULL))
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_protocole_titre_uniq
    ON public.ent_san_protocole (etablissement_id, lower(btrim(titre))) WHERE archive_le IS NULL;

CREATE TABLE IF NOT EXISTS public.ent_san_protocole_version (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    protocole_id UUID NOT NULL,
    version INTEGER NOT NULL CHECK (version >= 1),
    contenu TEXT NOT NULL CHECK (length(btrim(contenu)) BETWEEN 10 AND 8000),
    empreinte TEXT NOT NULL CHECK (empreinte ~ '^[0-9a-f]{64}$'),
    ecrit_par UUID NOT NULL,
    ecrit_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Validation du médecin (R4311-7), écrite une seule fois.
    valide_par UUID,
    valide_le TIMESTAMPTZ,
    CONSTRAINT ent_san_protocole_version_uniq UNIQUE (etablissement_id, protocole_id, version),
    CONSTRAINT ent_san_protocole_version_validation_chk CHECK ((valide_par IS NULL) = (valide_le IS NULL)),
    CONSTRAINT ent_san_protocole_version_protocole_fk FOREIGN KEY (etablissement_id, protocole_id)
        REFERENCES public.ent_san_protocole (etablissement_id, id) ON DELETE RESTRICT
);
CREATE OR REPLACE FUNCTION public.ent_san_protocole_version_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_protocole_version : suppression interdite' USING ERRCODE = '23514';
    END IF;
    IF OLD.valide_le IS NOT NULL OR NEW.valide_le IS NULL
       OR NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.protocole_id IS DISTINCT FROM OLD.protocole_id OR NEW.version IS DISTINCT FROM OLD.version
       OR NEW.contenu IS DISTINCT FROM OLD.contenu OR NEW.empreinte IS DISTINCT FROM OLD.empreinte
       OR NEW.ecrit_par IS DISTINCT FROM OLD.ecrit_par OR NEW.ecrit_le IS DISTINCT FROM OLD.ecrit_le THEN
        RAISE EXCEPTION 'ent_san_protocole_version : version figée (seule la validation, une fois)'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_protocole_version_garde_trg ON public.ent_san_protocole_version;
CREATE TRIGGER ent_san_protocole_version_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_protocole_version
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_protocole_version_garde();

-- ─────────────────────────── 4. Journal des accès : catégories du lot ───────────────────────────
ALTER TABLE public.ent_san_acces DROP CONSTRAINT IF EXISTS ent_san_acces_categorie_check;
ALTER TABLE public.ent_san_acces ADD CONSTRAINT ent_san_acces_categorie_check CHECK (categorie IN ('fiche', 'fiche_pdf',
    'pai', 'pai_piece', 'pai_organisation', 'pai_a_reviser', 'passages', 'fiche_urgence', 'fiche_urgence_complete',
    'journal', 'configuration', 'dossier_dpo', 'registre', 'registre_export', 'mouvements', 'consignes',
    'consignes_export', 'trousses')) NOT VALID;

SELECT public.ent_rls_poser(ARRAY['ent_san_consigne', 'ent_san_consigne_audience', 'ent_san_trousse',
    'ent_san_trousse_evenement', 'ent_san_trousse_inventaire', 'ent_san_trousse_manque', 'ent_san_protocole',
    'ent_san_protocole_version']);
