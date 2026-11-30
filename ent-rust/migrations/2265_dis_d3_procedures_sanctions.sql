-- 2265 — Socle 13, lot D3 « procédure du chef d'établissement et sanctions » (`13_DISCIPLINE.md` §8.6, §8.7, §16,
-- §19.4, §25, §27.1). Procédure par élève (R-DS1) avec ses incidents (jonction, non bis in idem), destinataires
-- figés à l'émission, pièces émises (contenu figé) et exemplaires remis avec leur preuve et leur date retenue (R-DS10),
-- défense (orale, écrite, consultation, silence, rendez-vous), mesure conservatoire du chef (RG-15), sanction
-- STRUCTURÉE de l'échelle fermée (catégorie, jours <= 8, sursis, alternative, motivation, date d'effacement), demande
-- d'engagement de la vie scolaire et sa réponse (DIS-160, DIS-162).
-- Remplace, pour les nouvelles procédures, les tables S2-4 et P0 (`ent_procedure_disciplinaire`, `ent_sanction`),
-- conservées jusqu'à la reprise (D13) et au retrait (2279). Additive et rejouable (E8) ; à la fin de `migrate.rs`
-- (règle 38) ; aucune colonne JSON ni tableau (D-036) ; clés étrangères composites (E2) ; textes bornés (DV-18) ; aucun
-- DELETE d'un objet à historique (E6) ; RLS par `ent_rls_poser` (580) ; fonctions avec `search_path` fixé.

-- `NOT VALID` (ici et en 2264) : rejouée après des lots plus récents, une migration qui élargit cette liste ne doit
-- pas échouer sur leurs lignes ; les lignes existantes ont été contrôlées par la version qui les a admises.
ALTER TABLE public.ent_dis_journal DROP CONSTRAINT IF EXISTS ent_dis_journal_objet_type_chk;
ALTER TABLE public.ent_dis_journal ADD CONSTRAINT ent_dis_journal_objet_type_chk CHECK (objet_type IN ('profil',
    'categorie', 'observation', 'incident', 'implique', 'suite', 'piece', 'rapport', 'texte_famille', 'punition',
    'procedure', 'sanction', 'punition_type', 'retenue_gabarit', 'retenue_seance', 'retenue_affectation',
    'exclusion_cours', 'confiscation', 'contestation', 'destinataire', 'piece_procedure', 'exemplaire', 'defense',
    'mesure_conservatoire', 'demande_procedure', 'demande_saisine', 'bordereau', 'eleve')) NOT VALID;

-- Texte qui remplace un contenu effacé (R511-13 IV, même texte que D0) : la seule réécriture permise d'un texte figé.
CREATE OR REPLACE FUNCTION public.ent_dis_texte_efface() RETURNS text
LANGUAGE sql IMMUTABLE
SET search_path = pg_catalog, public, pg_temp
AS $$ SELECT 'Contenu effacé (R511-13 IV).'::text $$;

-- Fusion de fiches d'élèves (socle 2, `TABLES_ELEVE`) : vrai si seule la colonne élève (et l'horodatage de
-- modification) a changé entre deux versions d'une ligne.
CREATE OR REPLACE FUNCTION public.ent_dis_seul_eleve_change(a jsonb, b jsonb) RETURNS boolean
LANGUAGE sql IMMUTABLE
SET search_path = pg_catalog, public, pg_temp
AS $$ SELECT (a - 'eleve_id' - 'modifie_le') = (b - 'eleve_id' - 'modifie_le') $$;

-- ── Procédure (DIS-161) ──────────────────────────────────────────────────────────────────────────────────────
-- Une procédure = UN élève (R-DS1). Le cadre, le délai de défense et son calendrier sont FIGÉS à l'engagement depuis
-- le profil (R-DS34 : une modification ne peut qu'allonger). Les dates qui font courir les délais sont calculées par
-- le serveur (R-DS10) : notification effective et décision possible.
CREATE TABLE IF NOT EXISTS public.ent_dis_procedure (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    numero TEXT NOT NULL CHECK (numero ~ '^PROC-[0-9]{4}-[0-9]{4,6}$'),
    eleve_id UUID NOT NULL,
    cadre TEXT NOT NULL CHECK (cadre IN ('eple', 'prive_sous_contrat', 'prive_hors_contrat', 'premier_degre')),
    instance TEXT NOT NULL DEFAULT 'chef' CHECK (instance IN ('chef', 'conseil')),
    etat TEXT NOT NULL DEFAULT 'engagee' CHECK (etat IN ('engagee', 'information_emise', 'conseil_saisi', 'decidee',
        'notifiee', 'classee', 'abandonnee', 'suspendue')),
    -- Faits reprochés : le texte que l'élève et ses représentants liront (contrôle de contenu bloquant, R-DS6).
    faits_reproches TEXT NOT NULL CHECK (char_length(btrim(faits_reproches)) BETWEEN 1 AND 4000),
    engagement_obligatoire TEXT CHECK (engagement_obligatoire IN ('a', 'b', 'c', 'd')),
    saisine_obligatoire TEXT CHECK (saisine_obligatoire IN ('violence_physique_personnel', 'arme')),
    delai_defense_jours SMALLINT NOT NULL CHECK (delai_defense_jours BETWEEN 2 AND 15),
    jours_mode TEXT NOT NULL CHECK (jours_mode IN ('ouvrables', 'ouvres')),
    engagee_par UUID NOT NULL,
    engagee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    information_emise_le TIMESTAMPTZ,
    notification_effective_le TIMESTAMPTZ,
    decision_possible_le DATE,
    etat_motif TEXT CHECK (etat_motif IS NULL OR char_length(btrim(etat_motif)) BETWEEN 1 AND 1000),
    etat_par UUID,
    etat_le TIMESTAMPTZ,
    efface_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_procedure_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_procedure_numero_uq UNIQUE (etablissement_id, numero),
    -- R-DS8 : classer, abandonner, suspendre se motive.
    CONSTRAINT ent_dis_procedure_motif_chk CHECK (etat NOT IN ('classee', 'abandonnee', 'suspendue') OR etat_motif IS NOT NULL),
    CONSTRAINT ent_dis_procedure_notif_chk CHECK (notification_effective_le IS NULL OR information_emise_le IS NOT NULL),
    CONSTRAINT ent_dis_procedure_decision_chk CHECK ((decision_possible_le IS NULL) = (notification_effective_le IS NULL)),
    CONSTRAINT ent_dis_procedure_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_procedure_eleve_idx ON public.ent_dis_procedure (etablissement_id, eleve_id, engagee_le);
CREATE INDEX IF NOT EXISTS ent_dis_procedure_en_cours_idx ON public.ent_dis_procedure (etablissement_id, etat, decision_possible_le)
    WHERE etat IN ('engagee', 'information_emise', 'conseil_saisi', 'decidee', 'suspendue');

CREATE OR REPLACE FUNCTION public.ent_dis_procedure_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_procedure : une procédure s''abandonne, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_procedure : l''élève ne change que par une fusion de fiches' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.numero <> OLD.numero
       OR NEW.cadre <> OLD.cadre OR NEW.jours_mode <> OLD.jours_mode OR NEW.engagee_par <> OLD.engagee_par
       OR NEW.engagee_le <> OLD.engagee_le OR NEW.cree_le <> OLD.cree_le
       OR NEW.engagement_obligatoire IS DISTINCT FROM OLD.engagement_obligatoire
       OR NEW.saisine_obligatoire IS DISTINCT FROM OLD.saisine_obligatoire THEN
        RAISE EXCEPTION 'ent_dis_procedure : identité, cadre et obligations figés à l''engagement' USING ERRCODE = '23514';
    END IF;
    -- R-DS34 : le délai figé ne peut qu'allonger, et seulement avant la notification.
    IF NEW.delai_defense_jours < OLD.delai_defense_jours
       OR (NEW.delai_defense_jours <> OLD.delai_defense_jours AND OLD.notification_effective_le IS NOT NULL) THEN
        RAISE EXCEPTION 'ent_dis_procedure : le délai de défense ne se raccourcit pas' USING ERRCODE = '23514';
    END IF;
    -- Effacement en profondeur (R511-13 IV, DV-04) : seule réécriture des faits après l'information.
    IF NEW.faits_reproches <> OLD.faits_reproches THEN
        IF NEW.faits_reproches = public.ent_dis_texte_efface() AND NEW.efface_le IS NOT NULL THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        IF OLD.information_emise_le IS NOT NULL THEN
            RAISE EXCEPTION 'ent_dis_procedure : les faits notifiés ne se réécrivent pas' USING ERRCODE = '23514';
        END IF;
    END IF;
    IF OLD.etat IN ('notifiee', 'classee', 'abandonnee') AND NEW.etat <> OLD.etat THEN
        RAISE EXCEPTION 'ent_dis_procedure : procédure terminée' USING ERRCODE = '23514';
    END IF;
    IF OLD.information_emise_le IS NOT NULL AND NEW.information_emise_le IS DISTINCT FROM OLD.information_emise_le THEN
        RAISE EXCEPTION 'ent_dis_procedure : date de première information figée' USING ERRCODE = '23514';
    END IF;
    IF OLD.notification_effective_le IS NOT NULL
       AND NEW.notification_effective_le IS DISTINCT FROM OLD.notification_effective_le THEN
        RAISE EXCEPTION 'ent_dis_procedure : calendrier figé à la notification (R-DS34)' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_procedure_garde_trg ON public.ent_dis_procedure;
CREATE TRIGGER ent_dis_procedure_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_procedure
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_procedure_garde();

-- Incidents rattachés (jonction RG-29) ; un fait × élève ne fonde qu'UNE procédure active (non bis in idem, R-DS3).
-- Une procédure abandonnée (erreur, élève parti) libère ses faits : `active` passe à faux.
CREATE TABLE IF NOT EXISTS public.ent_dis_procedure_incident (
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    procedure_id UUID NOT NULL,
    incident_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    active BOOLEAN NOT NULL DEFAULT true,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (etablissement_id, procedure_id, incident_id),
    CONSTRAINT ent_dis_procedure_incident_proc_fk FOREIGN KEY (etablissement_id, procedure_id)
        REFERENCES public.ent_dis_procedure (etablissement_id, id),
    CONSTRAINT ent_dis_procedure_incident_inc_fk FOREIGN KEY (etablissement_id, incident_id)
        REFERENCES public.ent_dis_incident (etablissement_id, id),
    CONSTRAINT ent_dis_procedure_incident_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_procedure_incident_actif_uq ON public.ent_dis_procedure_incident
    (etablissement_id, incident_id, eleve_id) WHERE active;
CREATE OR REPLACE FUNCTION public.ent_dis_procedure_incident_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_procedure_incident : un rattachement ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_procedure_incident : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    IF NEW.procedure_id <> OLD.procedure_id OR NEW.incident_id <> OLD.incident_id
       OR NEW.etablissement_id <> OLD.etablissement_id OR (NEW.active AND NOT OLD.active) THEN
        RAISE EXCEPTION 'ent_dis_procedure_incident : seul le retrait est permis' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_procedure_incident_garde_trg ON public.ent_dis_procedure_incident;
CREATE TRIGGER ent_dis_procedure_incident_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_procedure_incident
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_procedure_incident_garde();

-- ── Destinataires (R-DS12, R-DS29) ───────────────────────────────────────────────────────────────────────────
-- Calculés par le serveur depuis les liens actifs (titulaires de l'autorité parentale d'un mineur, élève) au moment de
-- l'émission, puis FIGÉS (raison codée) ; une personne qui assiste l'élève est décrite sans compte (nom, qualité).
CREATE TABLE IF NOT EXISTS public.ent_dis_procedure_destinataire (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    procedure_id UUID NOT NULL,
    qualite TEXT NOT NULL CHECK (qualite IN ('eleve', 'representant_legal', 'parent_information',
        'personne_assistante', 'demandeur')),
    user_id UUID,
    libelle TEXT CHECK (libelle IS NULL OR char_length(btrim(libelle)) BETWEEN 1 AND 120),
    qualite_libre TEXT CHECK (qualite_libre IS NULL OR char_length(btrim(qualite_libre)) BETWEEN 1 AND 80),
    raison TEXT NOT NULL CHECK (raison ~ '^[a-z_]{3,40}$'),
    ajoute_par UUID,
    retire_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_procedure_destinataire_etab_id_uq UNIQUE (etablissement_id, id),
    -- Un compte, ou un nom sans compte (personne qui assiste) ; l'élève sans compte ENT reste destinataire (remise,
    -- recommandé) : il est désigné par la procédure.
    CONSTRAINT ent_dis_procedure_destinataire_qui_chk CHECK (num_nonnulls(user_id, libelle) = 1
        OR (qualite = 'eleve' AND user_id IS NULL AND libelle IS NULL)),
    CONSTRAINT ent_dis_procedure_destinataire_assist_chk CHECK ((qualite = 'personne_assistante') = (libelle IS NOT NULL)),
    CONSTRAINT ent_dis_procedure_destinataire_proc_fk FOREIGN KEY (etablissement_id, procedure_id)
        REFERENCES public.ent_dis_procedure (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_procedure_destinataire_uq ON public.ent_dis_procedure_destinataire
    (etablissement_id, procedure_id, user_id, qualite) WHERE user_id IS NOT NULL AND retire_le IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_destinataire_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_procedure_destinataire : un destinataire se retire, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.retire_le IS NOT NULL OR NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id
       OR NEW.procedure_id <> OLD.procedure_id OR NEW.qualite <> OLD.qualite
       OR NEW.user_id IS DISTINCT FROM OLD.user_id OR NEW.libelle IS DISTINCT FROM OLD.libelle
       OR NEW.raison <> OLD.raison OR NEW.cree_le <> OLD.cree_le THEN
        RAISE EXCEPTION 'ent_dis_procedure_destinataire : destinataire figé' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_destinataire_garde_trg ON public.ent_dis_procedure_destinataire;
CREATE TRIGGER ent_dis_destinataire_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_procedure_destinataire
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_destinataire_garde();

-- ── Pièces émises (§16) ──────────────────────────────────────────────────────────────────────────────────────
-- Le contenu (rendu par la brique, mentions obligatoires contrôlées) est FIGÉ à l'émission ; seul l'effacement le
-- vide. `document_id` relie la pièce au document scellé du socle 7 quand l'émission y passera (nature `discipline.*`).
CREATE TABLE IF NOT EXISTS public.ent_dis_piece (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    procedure_id UUID NOT NULL,
    nature TEXT NOT NULL CHECK (nature IN ('information_prealable', 'mesure_conservatoire', 'levee_mesure',
        'notification_sanction', 'classement', 'information_parent', 'refus_saisine')),
    contenu TEXT NOT NULL CHECK (char_length(contenu) BETWEEN 1 AND 12000),
    sanction_id UUID,
    mesure_id UUID,
    document_id UUID,
    emise_par UUID NOT NULL,
    emise_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    efface_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_piece_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_piece_proc_fk FOREIGN KEY (etablissement_id, procedure_id)
        REFERENCES public.ent_dis_procedure (etablissement_id, id),
    CONSTRAINT ent_dis_piece_document_fk FOREIGN KEY (etablissement_id, document_id)
        REFERENCES public.ent_doc_document (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_piece_proc_idx ON public.ent_dis_piece (etablissement_id, procedure_id, emise_le);
CREATE OR REPLACE FUNCTION public.ent_dis_piece_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND OLD.efface_le IS NULL AND NEW.efface_le IS NOT NULL
       AND NEW.contenu = public.ent_dis_texte_efface()
       AND (NEW.id, NEW.etablissement_id, NEW.procedure_id, NEW.nature, NEW.emise_par, NEW.emise_le)
           IS NOT DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.procedure_id, OLD.nature, OLD.emise_par, OLD.emise_le) THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'ent_dis_piece : une pièce émise est figée' USING ERRCODE = '23514';
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_piece_garde_trg ON public.ent_dis_piece;
CREATE TRIGGER ent_dis_piece_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_piece
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_piece_garde();
DROP TRIGGER IF EXISTS ent_dis_piece_sans_truncate_trg ON public.ent_dis_piece;
CREATE TRIGGER ent_dis_piece_sans_truncate_trg BEFORE TRUNCATE ON public.ent_dis_piece
    FOR EACH STATEMENT EXECUTE FUNCTION public.ent_dis_ajout_seul();

-- Exemplaires : un par destinataire et par pièce, avec le mode de remise et la preuve (R-DS33 à R-DS35). La date
-- retenue (`date_retenue`) est calculée par le serveur ; une date déclarée sans pièce part de la saisie (R-DS34).
CREATE TABLE IF NOT EXISTS public.ent_dis_piece_emise (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    piece_id UUID NOT NULL,
    procedure_id UUID NOT NULL,
    destinataire_id UUID NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('coffre', 'remise_main_propre', 'recommande', 'courrier_simple', 'courriel')),
    etat TEXT NOT NULL DEFAULT 'emise' CHECK (etat IN ('emise', 'presentee', 'avisee', 'distribuee', 'non_reclamee',
        'retournee', 'refusee')),
    numero_envoi TEXT CHECK (numero_envoi IS NULL OR numero_envoi ~ '^[A-Za-z0-9 -]{4,40}$'),
    presentee_le TIMESTAMPTZ,
    distribuee_le TIMESTAMPTZ,
    ar_document_id UUID,
    date_declaree BOOLEAN NOT NULL DEFAULT false,
    saisie_le TIMESTAMPTZ,
    saisie_par UUID,
    date_retenue TIMESTAMPTZ,
    emise_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_piece_emise_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_piece_emise_uq UNIQUE (etablissement_id, piece_id, destinataire_id),
    CONSTRAINT ent_dis_piece_emise_piece_fk FOREIGN KEY (etablissement_id, piece_id)
        REFERENCES public.ent_dis_piece (etablissement_id, id),
    CONSTRAINT ent_dis_piece_emise_proc_fk FOREIGN KEY (etablissement_id, procedure_id)
        REFERENCES public.ent_dis_procedure (etablissement_id, id),
    CONSTRAINT ent_dis_piece_emise_dest_fk FOREIGN KEY (etablissement_id, destinataire_id)
        REFERENCES public.ent_dis_procedure_destinataire (etablissement_id, id),
    CONSTRAINT ent_dis_piece_emise_ar_fk FOREIGN KEY (etablissement_id, ar_document_id)
        REFERENCES public.ent_doc_document (etablissement_id, id),
    CONSTRAINT ent_dis_piece_emise_distrib_chk CHECK (etat <> 'distribuee' OR distribuee_le IS NOT NULL),
    CONSTRAINT ent_dis_piece_emise_presente_chk CHECK (etat <> 'non_reclamee' OR presentee_le IS NOT NULL),
    CONSTRAINT ent_dis_piece_emise_saisie_chk CHECK ((saisie_le IS NULL) = (saisie_par IS NULL))
);
CREATE INDEX IF NOT EXISTS ent_dis_piece_emise_proc_idx ON public.ent_dis_piece_emise (etablissement_id, procedure_id);
CREATE OR REPLACE FUNCTION public.ent_dis_piece_emise_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_piece_emise : un exemplaire ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.piece_id <> OLD.piece_id
       OR NEW.procedure_id <> OLD.procedure_id OR NEW.destinataire_id <> OLD.destinataire_id
       OR NEW.mode <> OLD.mode OR NEW.emise_le <> OLD.emise_le OR NEW.cree_le <> OLD.cree_le THEN
        RAISE EXCEPTION 'ent_dis_piece_emise : exemplaire figé' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat IN ('distribuee', 'non_reclamee', 'retournee', 'refusee') THEN
        RAISE EXCEPTION 'ent_dis_piece_emise : remise close' USING ERRCODE = '23514';
    END IF;
    IF OLD.date_retenue IS NOT NULL AND NEW.date_retenue IS DISTINCT FROM OLD.date_retenue THEN
        RAISE EXCEPTION 'ent_dis_piece_emise : date retenue figée' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_piece_emise_garde_trg ON public.ent_dis_piece_emise;
CREATE TRIGGER ent_dis_piece_emise_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_piece_emise
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_piece_emise_garde();

-- ── Défense (DIS-165, DIS-166, DIS-175) ──────────────────────────────────────────────────────────────────────
-- Ajout seul. Une date tenue saisie après coup est « déclarée » (R-DS10). Un dépôt de la famille est daté au serveur.
CREATE TABLE IF NOT EXISTS public.ent_dis_defense (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    procedure_id UUID NOT NULL,
    nature TEXT NOT NULL CHECK (nature IN ('orale', 'ecrite', 'consultation_dossier', 'silence', 'rendez_vous_demande')),
    auteur_user_id UUID NOT NULL,
    par_la_famille BOOLEAN NOT NULL DEFAULT false,
    texte TEXT CHECK (texte IS NULL OR char_length(texte) BETWEEN 1 AND 8000),
    presents TEXT CHECK (presents IS NULL OR char_length(btrim(presents)) BETWEEN 1 AND 300),
    copie_remise BOOLEAN,
    document_id UUID,
    tenue_le TIMESTAMPTZ NOT NULL,
    saisie_declaree BOOLEAN NOT NULL DEFAULT false,
    efface_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_defense_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_defense_proc_fk FOREIGN KEY (etablissement_id, procedure_id)
        REFERENCES public.ent_dis_procedure (etablissement_id, id),
    CONSTRAINT ent_dis_defense_document_fk FOREIGN KEY (etablissement_id, document_id)
        REFERENCES public.ent_doc_document (etablissement_id, id),
    CONSTRAINT ent_dis_defense_contenu_chk CHECK (nature NOT IN ('orale', 'ecrite') OR texte IS NOT NULL OR document_id IS NOT NULL),
    CONSTRAINT ent_dis_defense_consultation_chk CHECK ((nature = 'consultation_dossier') = (copie_remise IS NOT NULL))
);
CREATE INDEX IF NOT EXISTS ent_dis_defense_proc_idx ON public.ent_dis_defense (etablissement_id, procedure_id, tenue_le);
CREATE OR REPLACE FUNCTION public.ent_dis_defense_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND OLD.efface_le IS NULL AND NEW.efface_le IS NOT NULL
       AND NEW.texte IS NOT DISTINCT FROM (CASE WHEN OLD.texte IS NULL THEN NULL ELSE public.ent_dis_texte_efface() END)
       AND NEW.presents IS NULL
       AND (NEW.id, NEW.etablissement_id, NEW.procedure_id, NEW.nature, NEW.auteur_user_id, NEW.tenue_le)
           IS NOT DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.procedure_id, OLD.nature, OLD.auteur_user_id, OLD.tenue_le) THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'ent_dis_defense : ajout seul' USING ERRCODE = '23514';
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_defense_garde_trg ON public.ent_dis_defense;
CREATE TRIGGER ent_dis_defense_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_defense
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_defense_garde();

-- ── Mesure conservatoire (DIS-167, RG-15) ────────────────────────────────────────────────────────────────────
-- Seulement dans une procédure engagée ; nécessité motivée (§32.2) ; bornée par le délai de défense ; levée motivée.
-- Elle n'est pas une sanction et ne figure pas au dossier comme telle.
CREATE TABLE IF NOT EXISTS public.ent_dis_mesure_conservatoire (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    procedure_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    fondement TEXT NOT NULL CHECK (fondement IN ('R421-10-1', 'reglement_interieur')),
    debut DATE NOT NULL,
    fin DATE NOT NULL,
    motif TEXT NOT NULL CHECK (char_length(btrim(motif)) BETWEEN 1 AND 1000),
    prononcee_par UUID NOT NULL,
    prononcee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    levee_le TIMESTAMPTZ,
    levee_par UUID,
    levee_motif TEXT CHECK (levee_motif IS NULL OR char_length(btrim(levee_motif)) BETWEEN 1 AND 1000),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_mesure_conservatoire_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_mesure_conservatoire_dates_chk CHECK (fin >= debut),
    CONSTRAINT ent_dis_mesure_conservatoire_levee_chk CHECK ((levee_le IS NULL) = (levee_par IS NULL)
        AND (levee_le IS NULL) = (levee_motif IS NULL)),
    CONSTRAINT ent_dis_mesure_conservatoire_proc_fk FOREIGN KEY (etablissement_id, procedure_id)
        REFERENCES public.ent_dis_procedure (etablissement_id, id),
    CONSTRAINT ent_dis_mesure_conservatoire_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_mesure_conservatoire_active_uq ON public.ent_dis_mesure_conservatoire
    (etablissement_id, procedure_id) WHERE levee_le IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_mesure_conservatoire_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_mesure_conservatoire : une mesure se lève, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_mesure_conservatoire : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    IF OLD.levee_le IS NOT NULL OR NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id
       OR NEW.procedure_id <> OLD.procedure_id OR NEW.fondement <> OLD.fondement OR NEW.debut <> OLD.debut
       OR NEW.fin <> OLD.fin OR NEW.motif <> OLD.motif OR NEW.prononcee_par <> OLD.prononcee_par
       OR NEW.prononcee_le <> OLD.prononcee_le THEN
        RAISE EXCEPTION 'ent_dis_mesure_conservatoire : seule la levée est permise' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_mesure_conservatoire_garde_trg ON public.ent_dis_mesure_conservatoire;
CREATE TRIGGER ent_dis_mesure_conservatoire_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_mesure_conservatoire
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_mesure_conservatoire_garde();

-- ── Sanction structurée (DIS-168, DIS-171, DIS-190) ──────────────────────────────────────────────────────────
-- Jamais sans procédure (DV-01), une seule par procédure (R-DS3) ; échelle fermée (R-DS4) ; motivation obligatoire
-- (R-DS8) ; date d'effacement calculée à la décision (R511-13 IV) ou « terme de la scolarité » (exclusion définitive).
CREATE TABLE IF NOT EXISTS public.ent_dis_sanction (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    numero TEXT NOT NULL CHECK (numero ~ '^SAN-[0-9]{4}-[0-9]{4,6}$'),
    eleve_id UUID NOT NULL,
    procedure_id UUID NOT NULL,
    categorie TEXT NOT NULL CHECK (categorie IN ('avertissement', 'blame', 'responsabilisation', 'exclusion_classe',
        'exclusion_etablissement', 'exclusion_service', 'exclusion_definitive', 'exclusion_definitive_service')),
    service TEXT CHECK (service IN ('demi_pension', 'internat', 'autre')),
    duree_jours SMALLINT CHECK (duree_jours BETWEEN 1 AND 8),
    debut DATE,
    fin DATE,
    heures_responsabilisation SMALLINT CHECK (heures_responsabilisation BETWEEN 1 AND 20),
    sursis TEXT NOT NULL DEFAULT 'aucun' CHECK (sursis IN ('aucun', 'total', 'partiel')),
    sursis_jours SMALLINT CHECK (sursis_jours BETWEEN 1 AND 7),
    revocable_jusqu_au DATE,
    alternative_proposee BOOLEAN NOT NULL DEFAULT false,
    prononcee_par_instance TEXT NOT NULL CHECK (prononcee_par_instance IN ('chef', 'conseil', 'hors_scolia')),
    prononcee_par UUID,
    prononcee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    decision_le DATE NOT NULL,
    motivation TEXT CHECK (motivation IS NULL OR char_length(btrim(motivation)) BETWEEN 20 AND 4000
        OR motivation = 'Contenu effacé (R511-13 IV).'),
    notifiee_le TIMESTAMPTZ,
    recours_jusqu_au DATE,
    etat TEXT NOT NULL DEFAULT 'prononcee' CHECK (etat IN ('prononcee', 'notifiee', 'annulee', 'effacee')),
    efface_regle TEXT NOT NULL CHECK (efface_regle IN ('date', 'fin_scolarite')),
    efface_prevu_le DATE,
    efface_le TIMESTAMPTZ,
    annulee_motif TEXT CHECK (annulee_motif IS NULL OR char_length(btrim(annulee_motif)) BETWEEN 1 AND 1000),
    annulee_par UUID,
    annulee_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_sanction_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_sanction_numero_uq UNIQUE (etablissement_id, numero),
    CONSTRAINT ent_dis_sanction_procedure_uq UNIQUE (etablissement_id, procedure_id),
    CONSTRAINT ent_dis_sanction_sursis_chk CHECK (sursis = 'aucun' OR categorie NOT IN ('avertissement', 'blame')),
    CONSTRAINT ent_dis_sanction_sursis_jours_chk CHECK ((sursis = 'partiel') = (sursis_jours IS NOT NULL)
        AND (sursis_jours IS NULL OR sursis_jours < duree_jours)),
    CONSTRAINT ent_dis_sanction_revocable_chk CHECK ((sursis = 'aucun') = (revocable_jusqu_au IS NULL)),
    CONSTRAINT ent_dis_sanction_duree_chk CHECK ((categorie IN ('exclusion_classe', 'exclusion_etablissement',
        'exclusion_service')) = (duree_jours IS NOT NULL AND debut IS NOT NULL AND fin IS NOT NULL AND fin >= debut)),
    CONSTRAINT ent_dis_sanction_heures_chk CHECK ((categorie = 'responsabilisation') = (heures_responsabilisation IS NOT NULL)),
    CONSTRAINT ent_dis_sanction_service_chk CHECK ((categorie IN ('exclusion_service', 'exclusion_definitive_service'))
        = (service IS NOT NULL)),
    CONSTRAINT ent_dis_sanction_alternative_chk CHECK (NOT alternative_proposee OR categorie IN ('exclusion_classe',
        'exclusion_etablissement', 'exclusion_service')),
    -- Le chef d'établissement seul ne prononce jamais l'exclusion définitive (R511-14, R-DS9).
    CONSTRAINT ent_dis_sanction_competence_chk CHECK (prononcee_par_instance <> 'chef'
        OR categorie NOT IN ('exclusion_definitive', 'exclusion_definitive_service')),
    CONSTRAINT ent_dis_sanction_motivation_chk CHECK (prononcee_par_instance = 'hors_scolia' OR motivation IS NOT NULL),
    CONSTRAINT ent_dis_sanction_efface_chk CHECK ((efface_regle = 'date') = (efface_prevu_le IS NOT NULL)),
    CONSTRAINT ent_dis_sanction_etat_chk CHECK ((etat = 'annulee') = (annulee_le IS NOT NULL)
        AND (annulee_le IS NULL) = (annulee_motif IS NULL) AND (etat = 'effacee') = (efface_le IS NOT NULL)),
    CONSTRAINT ent_dis_sanction_proc_fk FOREIGN KEY (etablissement_id, procedure_id)
        REFERENCES public.ent_dis_procedure (etablissement_id, id),
    CONSTRAINT ent_dis_sanction_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_sanction_eleve_idx ON public.ent_dis_sanction (etablissement_id, eleve_id, decision_le);
CREATE INDEX IF NOT EXISTS ent_dis_sanction_a_effacer_idx ON public.ent_dis_sanction (etablissement_id, efface_prevu_le)
    WHERE etat IN ('prononcee', 'notifiee');
CREATE OR REPLACE FUNCTION public.ent_dis_sanction_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_sanction : une sanction s''annule ou s''efface, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_sanction : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat IN ('annulee', 'effacee') THEN
        RAISE EXCEPTION 'ent_dis_sanction : sanction annulée ou effacée' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.numero, NEW.procedure_id, NEW.categorie, NEW.service, NEW.duree_jours,
        NEW.debut, NEW.fin, NEW.heures_responsabilisation, NEW.sursis, NEW.sursis_jours, NEW.revocable_jusqu_au,
        NEW.alternative_proposee, NEW.prononcee_par_instance, NEW.prononcee_par, NEW.prononcee_le, NEW.decision_le,
        NEW.efface_regle, NEW.efface_prevu_le, NEW.cree_le)
       IS DISTINCT FROM
       (OLD.id, OLD.etablissement_id, OLD.numero, OLD.procedure_id, OLD.categorie, OLD.service, OLD.duree_jours,
        OLD.debut, OLD.fin, OLD.heures_responsabilisation, OLD.sursis, OLD.sursis_jours, OLD.revocable_jusqu_au,
        OLD.alternative_proposee, OLD.prononcee_par_instance, OLD.prononcee_par, OLD.prononcee_le, OLD.decision_le,
        OLD.efface_regle, OLD.efface_prevu_le, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_sanction : décision figée (une erreur s''annule et se redécide)' USING ERRCODE = '23514';
    END IF;
    IF NEW.motivation IS DISTINCT FROM OLD.motivation
       AND NOT (NEW.etat = 'effacee' AND NEW.motivation = public.ent_dis_texte_efface()) THEN
        RAISE EXCEPTION 'ent_dis_sanction : la motivation est figée' USING ERRCODE = '23514';
    END IF;
    IF OLD.notifiee_le IS NOT NULL AND NEW.notifiee_le IS DISTINCT FROM OLD.notifiee_le THEN
        RAISE EXCEPTION 'ent_dis_sanction : date de notification figée' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat = 'notifiee' AND NEW.etat = 'prononcee' THEN
        RAISE EXCEPTION 'ent_dis_sanction : retour en arrière interdit' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_sanction_garde_trg ON public.ent_dis_sanction;
CREATE TRIGGER ent_dis_sanction_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_sanction
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_sanction_garde();

-- ── Demande d'engagement (DIS-160) et renoncement motivé (DIS-162) ─────────────────────────────────────────
-- La vie scolaire PROPOSE, la direction répond : engagement (procédure liée) ou renoncement motivé, impossible quand
-- les faits imposent l'engagement (R-DS11, contrôlé par le service).
CREATE TABLE IF NOT EXISTS public.ent_dis_procedure_demande (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    incident_id UUID,
    motif TEXT NOT NULL CHECK (char_length(btrim(motif)) BETWEEN 1 AND 1000),
    demandee_par UUID NOT NULL,
    demandee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    reponse TEXT CHECK (reponse IN ('engagee', 'renoncee')),
    reponse_motif TEXT CHECK (reponse_motif IS NULL OR char_length(btrim(reponse_motif)) BETWEEN 1 AND 1000),
    repondue_par UUID,
    repondue_le TIMESTAMPTZ,
    procedure_id UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_procedure_demande_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_procedure_demande_reponse_chk CHECK ((reponse IS NULL) = (repondue_le IS NULL)
        AND (reponse IS NULL) = (repondue_par IS NULL)
        AND (reponse IS DISTINCT FROM 'engagee' OR procedure_id IS NOT NULL)
        AND (reponse IS DISTINCT FROM 'renoncee' OR reponse_motif IS NOT NULL)),
    CONSTRAINT ent_dis_procedure_demande_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_procedure_demande_incident_fk FOREIGN KEY (etablissement_id, incident_id)
        REFERENCES public.ent_dis_incident (etablissement_id, id),
    CONSTRAINT ent_dis_procedure_demande_proc_fk FOREIGN KEY (etablissement_id, procedure_id)
        REFERENCES public.ent_dis_procedure (etablissement_id, id)
);
CREATE OR REPLACE FUNCTION public.ent_dis_procedure_demande_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_procedure_demande : une demande ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_procedure_demande : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    IF OLD.reponse IS NOT NULL OR NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id
       OR NEW.incident_id IS DISTINCT FROM OLD.incident_id OR NEW.motif <> OLD.motif
       OR NEW.demandee_par <> OLD.demandee_par OR NEW.demandee_le <> OLD.demandee_le THEN
        RAISE EXCEPTION 'ent_dis_procedure_demande : demande figée, une seule réponse' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_procedure_demande_garde_trg ON public.ent_dis_procedure_demande;
CREATE TRIGGER ent_dis_procedure_demande_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_procedure_demande
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_procedure_demande_garde();

SELECT ent_rls_poser(ARRAY['ent_dis_procedure', 'ent_dis_procedure_incident', 'ent_dis_procedure_destinataire',
                           'ent_dis_piece', 'ent_dis_piece_emise', 'ent_dis_defense', 'ent_dis_mesure_conservatoire',
                           'ent_dis_sanction', 'ent_dis_procedure_demande']);
