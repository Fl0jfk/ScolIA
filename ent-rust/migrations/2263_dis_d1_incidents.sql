-- 2263 — Socle 13, lot D1 « brique et incidents », seconde partie (`13_DISCIPLINE.md` §25, §27.1).
-- L'incident est un fait unique avec des PERSONNES et leurs RÔLES (DV-06, DV-24) ; chaque élève a SA suite (R-DS1) ;
-- deux textes : faits internes et texte rédigé pour la famille (R-DS5) ; pièces (socle 7), rapports demandés.
-- Remplace, pour les nouveaux faits, l'incident à un seul élève de 019 (`ent_incident`, conservé jusqu'à la reprise
-- D13 et au retrait 2279). Additive et rejouable (E8), à la fin de `migrate.rs` (règle 38), sans JSON (D-036),
-- clés composites (E2, DV-17), textes bornés (DV-18), historique sans écrasement (DV-16) : les rôles se closent, les
-- suites et les textes famille sont en ajout seul, l'incident ne change que d'état.

CREATE TABLE IF NOT EXISTS public.ent_dis_incident (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    numero TEXT NOT NULL CHECK (numero ~ '^INC-[0-9]{4}-[0-9]{4,6}$'),
    survenu_le TIMESTAMPTZ NOT NULL,
    precision TEXT NOT NULL DEFAULT 'minute' CHECK (precision IN ('minute', 'heure', 'demi_journee', 'jour')),
    lieu_type TEXT NOT NULL CHECK (lieu_type IN ('salle', 'cour', 'couloir', 'cantine', 'internat', 'sortie',
        'transport', 'abords', 'en_ligne', 'stage', 'autre')),
    lieu_texte TEXT CHECK (lieu_texte IS NULL OR char_length(lieu_texte) <= 120),
    seance_ref UUID,
    -- Texte INTERNE : jamais servi aux familles ni à l'élève (R-DS5). Résultat du contrôle de contenu (R-DS6) :
    -- un avertissement n'empêche pas l'enregistrement d'un texte interne.
    faits_internes TEXT NOT NULL CHECK (char_length(btrim(faits_internes)) BETWEEN 1 AND 8000),
    controle_interne TEXT NOT NULL DEFAULT 'ok' CHECK (controle_interne IN ('ok', 'averti')),
    mesures_immediates TEXT CHECK (mesures_immediates IS NULL OR char_length(mesures_immediates) <= 2000),
    gravite TEXT NOT NULL DEFAULT 'ordinaire' CHECK (gravite IN ('ordinaire', 'importante', 'immediate')),
    declare_par_user_id UUID NOT NULL,
    -- R-DS20 : un professeur déclare aussi un fait qu'il a constaté hors de ses cours ; il n'en lit que l'état.
    fait_constate BOOLEAN NOT NULL DEFAULT false,
    etat TEXT NOT NULL DEFAULT 'declare'
        CHECK (etat IN ('declare', 'pris_en_charge', 'clos', 'classe_sans_suite', 'fusionne')),
    pris_en_charge_par UUID,
    pris_en_charge_le TIMESTAMPTZ,
    termine_par UUID,
    termine_le TIMESTAMPTZ,
    classement_motif TEXT CHECK (classement_motif IS NULL OR char_length(btrim(classement_motif)) BETWEEN 1 AND 1000),
    fusionne_dans UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_incident_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_incident_numero_uq UNIQUE (etablissement_id, numero),
    CONSTRAINT ent_dis_incident_prise_chk CHECK ((pris_en_charge_le IS NULL) = (pris_en_charge_par IS NULL)),
    CONSTRAINT ent_dis_incident_fin_chk CHECK (
        (etat IN ('clos', 'classe_sans_suite', 'fusionne')) = (termine_le IS NOT NULL AND termine_par IS NOT NULL)),
    CONSTRAINT ent_dis_incident_classement_chk CHECK ((etat = 'classe_sans_suite') = (classement_motif IS NOT NULL)),
    CONSTRAINT ent_dis_incident_fusion_chk CHECK ((etat = 'fusionne') = (fusionne_dans IS NOT NULL)),
    CONSTRAINT ent_dis_incident_fusion_soi_chk CHECK (fusionne_dans IS DISTINCT FROM id),
    CONSTRAINT ent_dis_incident_fusion_fk FOREIGN KEY (etablissement_id, fusionne_dans)
        REFERENCES public.ent_dis_incident (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_incident_file_idx ON public.ent_dis_incident (etablissement_id, etat, survenu_le)
    WHERE etat IN ('declare', 'pris_en_charge');
CREATE INDEX IF NOT EXISTS ent_dis_incident_declarant_idx ON public.ent_dis_incident (etablissement_id, declare_par_user_id, cree_le);

-- L'incident ne se supprime jamais ; une fois terminé (clos, classé, fusionné), il ne bouge plus ; le déclarant,
-- la date de déclaration et le numéro sont fixes ; les faits internes ne se réécrivent pas (un complément passe par
-- un rapport ou une pièce, DV-16).
CREATE OR REPLACE FUNCTION public.ent_dis_incident_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_incident : un incident ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat IN ('clos', 'classe_sans_suite', 'fusionne') THEN
        RAISE EXCEPTION 'ent_dis_incident : incident terminé' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.numero <> OLD.numero
       OR NEW.declare_par_user_id <> OLD.declare_par_user_id OR NEW.cree_le <> OLD.cree_le
       OR NEW.faits_internes <> OLD.faits_internes OR NEW.survenu_le <> OLD.survenu_le THEN
        RAISE EXCEPTION 'ent_dis_incident : numéro, déclarant, date et faits sont fixes' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_incident_garde_trg ON public.ent_dis_incident;
CREATE TRIGGER ent_dis_incident_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_incident
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_incident_garde();

CREATE TABLE IF NOT EXISTS public.ent_dis_incident_categorie (
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    incident_id UUID NOT NULL,
    categorie_id UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (etablissement_id, incident_id, categorie_id),
    CONSTRAINT ent_dis_incident_categorie_incident_fk FOREIGN KEY (etablissement_id, incident_id)
        REFERENCES public.ent_dis_incident (etablissement_id, id),
    CONSTRAINT ent_dis_incident_categorie_categorie_fk FOREIGN KEY (etablissement_id, categorie_id)
        REFERENCES public.ent_dis_categorie_fait (etablissement_id, id)
);
DROP TRIGGER IF EXISTS ent_dis_incident_categorie_ajout_seul_trg ON public.ent_dis_incident_categorie;
CREATE TRIGGER ent_dis_incident_categorie_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_dis_incident_categorie
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_ajout_seul();

-- Personnes rattachées et leur rôle (DIS-122, DIS-124). Exactement une identité : élève, personne du cœur (adulte de
-- l'établissement) ou personne extérieure décrite sans compte. Un rôle se CLÔT (fin_le), il ne s'efface pas.
CREATE TABLE IF NOT EXISTS public.ent_dis_implique (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    incident_id UUID NOT NULL,
    eleve_id UUID,
    personne_id UUID,
    personne_externe_libelle TEXT CHECK (personne_externe_libelle IS NULL
        OR char_length(btrim(personne_externe_libelle)) BETWEEN 1 AND 80),
    role TEXT NOT NULL CHECK (role IN ('auteur_presume', 'victime', 'temoin', 'signalant', 'implique')),
    temoin_anonyme_familles BOOLEAN NOT NULL DEFAULT false,
    anonymat_motif TEXT CHECK (anonymat_motif IS NULL OR char_length(btrim(anonymat_motif)) BETWEEN 1 AND 300),
    -- Prise en charge par élève (DIS-128).
    pris_en_charge_par UUID,
    pris_en_charge_le TIMESTAMPTZ,
    ajoute_par UUID NOT NULL,
    debut_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    fin_le TIMESTAMPTZ,
    fin_par UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_implique_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_implique_identite_chk CHECK (num_nonnulls(eleve_id, personne_id, personne_externe_libelle) = 1),
    CONSTRAINT ent_dis_implique_anonymat_chk CHECK (NOT temoin_anonyme_familles OR (role = 'temoin' AND anonymat_motif IS NOT NULL)),
    CONSTRAINT ent_dis_implique_fin_chk CHECK ((fin_le IS NULL) = (fin_par IS NULL)),
    CONSTRAINT ent_dis_implique_prise_chk CHECK ((pris_en_charge_le IS NULL) = (pris_en_charge_par IS NULL)),
    CONSTRAINT ent_dis_implique_incident_fk FOREIGN KEY (etablissement_id, incident_id)
        REFERENCES public.ent_dis_incident (etablissement_id, id),
    CONSTRAINT ent_dis_implique_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_implique_personne_fk FOREIGN KEY (etablissement_id, personne_id)
        REFERENCES public.ent_personne (etablissement_id, id)
);
-- Un seul rôle ACTIF par personne et par incident.
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_implique_eleve_actif_uq ON public.ent_dis_implique (etablissement_id, incident_id, eleve_id)
    WHERE fin_le IS NULL AND eleve_id IS NOT NULL;
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_implique_personne_actif_uq ON public.ent_dis_implique (etablissement_id, incident_id, personne_id)
    WHERE fin_le IS NULL AND personne_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS ent_dis_implique_eleve_idx ON public.ent_dis_implique (etablissement_id, eleve_id) WHERE eleve_id IS NOT NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_implique_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_implique : un rôle se clôt, il ne s''efface pas' USING ERRCODE = '23514';
    END IF;
    -- Fusion de fiches d'élèves (socle 2, `TABLES_ELEVE`) : seul l'élève change, même sur un rôle clos.
    IF NEW.eleve_id IS DISTINCT FROM OLD.eleve_id THEN
        IF (NEW.id, NEW.etablissement_id, NEW.incident_id, NEW.role, NEW.fin_le, NEW.pris_en_charge_le)
           IS NOT DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.incident_id, OLD.role, OLD.fin_le, OLD.pris_en_charge_le)
           AND OLD.eleve_id IS NOT NULL AND NEW.eleve_id IS NOT NULL THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_implique : l''élève ne change que par une fusion de fiches' USING ERRCODE = '23514';
    END IF;
    IF OLD.fin_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_implique : rôle clos' USING ERRCODE = '23514';
    END IF;
    -- Seuls la prise en charge, l'anonymat du témoin et la clôture du rôle évoluent.
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.incident_id <> OLD.incident_id
       OR NEW.role <> OLD.role OR NEW.personne_id IS DISTINCT FROM OLD.personne_id
       OR NEW.personne_externe_libelle IS DISTINCT FROM OLD.personne_externe_libelle
       OR NEW.ajoute_par <> OLD.ajoute_par OR NEW.debut_le <> OLD.debut_le THEN
        RAISE EXCEPTION 'ent_dis_implique : identité et rôle sont fixes (changer de rôle = clore et ajouter)' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_implique_garde_trg ON public.ent_dis_implique;
CREATE TRIGGER ent_dis_implique_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_implique
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_implique_garde();

-- Suites décidées pour un élève (DIS-129). Ajout seul : la suite courante est la plus récente ; une nouvelle décision
-- ne réécrit pas l'ancienne. Motif obligatoire pour « aucune suite » (R-DS8).
CREATE TABLE IF NOT EXISTS public.ent_dis_suite (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    implique_id UUID NOT NULL,
    nature TEXT NOT NULL CHECK (nature IN ('aucune', 'observation', 'entretien', 'mesure', 'punition', 'commission',
        'demande_procedure', 'procedure', 'protection', 'transmission')),
    objet_id UUID,
    decidee_par UUID NOT NULL,
    decidee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    motif TEXT CHECK (motif IS NULL OR char_length(btrim(motif)) BETWEEN 1 AND 1000),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_suite_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_suite_motif_chk CHECK (nature <> 'aucune' OR motif IS NOT NULL),
    CONSTRAINT ent_dis_suite_implique_fk FOREIGN KEY (etablissement_id, implique_id)
        REFERENCES public.ent_dis_implique (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_suite_implique_idx ON public.ent_dis_suite (etablissement_id, implique_id, decidee_le);
DROP TRIGGER IF EXISTS ent_dis_suite_ajout_seul_trg ON public.ent_dis_suite;
CREATE TRIGGER ent_dis_suite_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_dis_suite
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_ajout_seul();

-- Pièces (DIS-125) : documents du socle 7 ; une capture d'écran est gelée au dépôt. Ajout seul.
CREATE TABLE IF NOT EXISTS public.ent_dis_incident_piece (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    incident_id UUID NOT NULL,
    document_id UUID NOT NULL,
    nature TEXT NOT NULL CHECK (nature IN ('rapport', 'temoignage', 'capture', 'photo', 'autre')),
    gele BOOLEAN NOT NULL DEFAULT false,
    ajoute_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_incident_piece_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_incident_piece_doc_uq UNIQUE (etablissement_id, incident_id, document_id),
    CONSTRAINT ent_dis_incident_piece_capture_chk CHECK (nature <> 'capture' OR gele),
    CONSTRAINT ent_dis_incident_piece_incident_fk FOREIGN KEY (etablissement_id, incident_id)
        REFERENCES public.ent_dis_incident (etablissement_id, id),
    CONSTRAINT ent_dis_incident_piece_document_fk FOREIGN KEY (etablissement_id, document_id)
        REFERENCES public.ent_doc_document (etablissement_id, id)
);
DROP TRIGGER IF EXISTS ent_dis_incident_piece_ajout_seul_trg ON public.ent_dis_incident_piece;
CREATE TRIGGER ent_dis_incident_piece_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_dis_incident_piece
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_ajout_seul();

-- Rapports circonstanciés demandés à un adulte (DIS-126) : échéance, puis rendu une fois (texte interne borné).
CREATE TABLE IF NOT EXISTS public.ent_dis_rapport_demande (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    incident_id UUID NOT NULL,
    agent_user_id UUID NOT NULL,
    demande_par UUID NOT NULL,
    echeance DATE NOT NULL,
    texte TEXT CHECK (texte IS NULL OR char_length(btrim(texte)) BETWEEN 1 AND 8000),
    rendu_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_rapport_demande_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_rapport_demande_rendu_chk CHECK ((rendu_le IS NULL) = (texte IS NULL)),
    CONSTRAINT ent_dis_rapport_demande_incident_fk FOREIGN KEY (etablissement_id, incident_id)
        REFERENCES public.ent_dis_incident (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_rapport_demande_ouvert_uq ON public.ent_dis_rapport_demande (etablissement_id, incident_id, agent_user_id)
    WHERE rendu_le IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_rapport_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.rendu_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_rapport_demande : un rapport rendu ne change plus' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.incident_id <> OLD.incident_id
       OR NEW.agent_user_id <> OLD.agent_user_id OR NEW.demande_par <> OLD.demande_par THEN
        RAISE EXCEPTION 'ent_dis_rapport_demande : demande fixe' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_rapport_garde_trg ON public.ent_dis_rapport_demande;
CREATE TRIGGER ent_dis_rapport_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_rapport_demande
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_rapport_garde();

-- Textes rédigés pour les familles (R-DS5, DIS-137) : pour tout l'incident (aucun élève nommé) ou pour un élève
-- impliqué ; contrôle de contenu bloquant passé (R-DS6) ; versions en ajout seul, la plus récente fait foi.
CREATE TABLE IF NOT EXISTS public.ent_dis_texte_famille (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    incident_id UUID NOT NULL,
    implique_id UUID,
    version SMALLINT NOT NULL CHECK (version BETWEEN 1 AND 999),
    texte TEXT NOT NULL CHECK (char_length(btrim(texte)) BETWEEN 1 AND 4000),
    redige_par UUID NOT NULL,
    valide_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    controle_contenu TEXT NOT NULL DEFAULT 'ok' CHECK (controle_contenu = 'ok'),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_texte_famille_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_texte_famille_incident_fk FOREIGN KEY (etablissement_id, incident_id)
        REFERENCES public.ent_dis_incident (etablissement_id, id),
    CONSTRAINT ent_dis_texte_famille_implique_fk FOREIGN KEY (etablissement_id, implique_id)
        REFERENCES public.ent_dis_implique (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_texte_famille_version_uq ON public.ent_dis_texte_famille
    (etablissement_id, incident_id, coalesce(implique_id, '00000000-0000-0000-0000-000000000000'::uuid), version);
DROP TRIGGER IF EXISTS ent_dis_texte_famille_ajout_seul_trg ON public.ent_dis_texte_famille;
CREATE TRIGGER ent_dis_texte_famille_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_dis_texte_famille
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_ajout_seul();

SELECT ent_rls_poser(ARRAY['ent_dis_incident', 'ent_dis_incident_categorie', 'ent_dis_implique', 'ent_dis_suite',
                           'ent_dis_incident_piece', 'ent_dis_rapport_demande', 'ent_dis_texte_famille']);
