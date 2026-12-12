-- Socle 20, lot C10 — migration 713 : exercices à correction automatique (banque du professeur, versions figées, passation
-- par l'élève, correction déterministe côté serveur, correction d'un corrigé faux, statistiques).
-- Réf. : 20_CAHIER_DE_TEXTES.md §15, §18.8 (CC-64 à CC-67), §24.1 (ent_cdt_exercice*), R-C20, R-C31, R-C43, CC-85.
-- Numéro attribué par le coordinateur (713-714) : la plage 2400–2419 du socle 20 est pleine. Placée en FIN du tableau de
-- `migrate.rs` (règle 38). Additive et rejouable. Aucune colonne JSON, tableau ni BYTEA (D-036).
-- Toute fonction créée ici porte `SET search_path = pg_catalog, public, pg_temp` et qualifie ses relations `public.`.
--
-- Modèle de menace :
--  * les réponses attendues, la propriété `correct` des choix, les appariements et les explications ne quittent JAMAIS le
--    serveur avant l'heure de correction (R-C31) : la base les garde, le service ne les sert qu'au moment permis ;
--  * aucune note n'est produite ici (R-C20) : un score est une PROPOSITION ; le verser au socle 21 est un geste du professeur ;
--  * un exercice joint à un travail publié (ou programmé) est FIGÉ : sa structure (questions, énoncés, points, choix) ne se
--    modifie plus en base ; seul son corrigé peut être rectifié, avec un journal (CC-64) ;
--  * une tentative terminée ne se réécrit plus (ses réponses sont gelées) ; seuls les points recalculés après une correction
--    du corrigé changent, tracés ; rien ne se supprime ;
--  * l'année close gèle les liens travail-exercice et les tentatives (comme les tables mères du cahier, R-C28).

CREATE TABLE IF NOT EXISTS ent_cdt_exercice (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    auteur_user_id UUID NOT NULL REFERENCES ent_user (id),
    auteur_agent_id UUID,
    titre TEXT NOT NULL CHECK (length(btrim(titre)) BETWEEN 1 AND 200),
    consigne TEXT NOT NULL DEFAULT '' CHECK (length(consigne) <= 5000),
    matiere_id UUID,
    partage TEXT NOT NULL DEFAULT 'prive' CHECK (partage IN ('prive', 'discipline')),
    tentatives_max SMALLINT NOT NULL DEFAULT 1 CHECK (tentatives_max BETWEEN 1 AND 10),
    melange BOOLEAN NOT NULL DEFAULT false,
    correction TEXT NOT NULL DEFAULT 'remise' CHECK (correction IN ('question', 'remise', 'echeance', 'jamais')),
    duree_limite_min SMALLINT CHECK (duree_limite_min IS NULL OR duree_limite_min BETWEEN 1 AND 240),
    -- Versions : la première version est sa propre racine ; une version suivante pointe sa précédente.
    racine_id UUID NOT NULL,
    parent_id UUID,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    -- Copie d'un exercice partagé par un collègue (banque de la discipline) : l'auteur d'origine reste affiché.
    copie_de_id UUID,
    fige_le TIMESTAMPTZ,
    -- Incrémenté à chaque correction du corrigé (CC-64) ; une tentative retient le numéro qui l'a notée.
    version_corrige INTEGER NOT NULL DEFAULT 1 CHECK (version_corrige >= 1),
    archivee_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_cdt_exercice_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_cdt_exercice_version_uq UNIQUE (etablissement_id, racine_id, version),
    CONSTRAINT ent_cdt_exercice_racine_chk CHECK ((version = 1) = (parent_id IS NULL)),
    CONSTRAINT ent_cdt_exercice_racine_fk FOREIGN KEY (etablissement_id, racine_id)
        REFERENCES ent_cdt_exercice (etablissement_id, id) ON DELETE RESTRICT DEFERRABLE INITIALLY DEFERRED,
    CONSTRAINT ent_cdt_exercice_parent_fk FOREIGN KEY (etablissement_id, parent_id)
        REFERENCES ent_cdt_exercice (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_cdt_exercice_copie_fk FOREIGN KEY (etablissement_id, copie_de_id)
        REFERENCES ent_cdt_exercice (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_cdt_exercice_matiere_fk FOREIGN KEY (matiere_id, etablissement_id)
        REFERENCES ent_matiere (id, etablissement_id) ON DELETE RESTRICT,
    CONSTRAINT ent_cdt_exercice_agent_fk FOREIGN KEY (etablissement_id, auteur_agent_id)
        REFERENCES ent_agent (etablissement_id, id) ON DELETE RESTRICT,
    -- Une banque partagée à la discipline exige une discipline.
    CONSTRAINT ent_cdt_exercice_partage_chk CHECK (partage = 'prive' OR matiere_id IS NOT NULL)
);
CREATE INDEX IF NOT EXISTS ent_cdt_exercice_auteur_idx ON ent_cdt_exercice (etablissement_id, auteur_user_id) WHERE archivee_le IS NULL;
CREATE INDEX IF NOT EXISTS ent_cdt_exercice_discipline_idx ON ent_cdt_exercice (etablissement_id, matiere_id)
    WHERE partage = 'discipline' AND archivee_le IS NULL;

CREATE TABLE IF NOT EXISTS ent_cdt_question (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    exercice_id UUID NOT NULL,
    ordre SMALLINT NOT NULL CHECK (ordre BETWEEN 1 AND 100),
    type TEXT NOT NULL CHECK (type IN ('choix_unique', 'choix_multiple', 'vrai_faux', 'courte', 'numerique',
                                       'association', 'ordre', 'trous')),
    enonce TEXT NOT NULL CHECK (length(btrim(enonce)) BETWEEN 1 AND 4000),
    points NUMERIC(5, 2) NOT NULL DEFAULT 1 CHECK (points > 0 AND points <= 100),
    explication TEXT CHECK (explication IS NULL OR length(explication) <= 4000),
    -- CDT-267 : question facultative pour une variante allégée (aucun effet sur la passation dans ce lot).
    facultative BOOLEAN NOT NULL DEFAULT false,
    -- Numérique : écart toléré (absolu) ; réponse courte et trous : casse et accents significatifs ou non.
    tolerance NUMERIC(14, 4) CHECK (tolerance IS NULL OR tolerance >= 0),
    casse BOOLEAN NOT NULL DEFAULT false,
    accents BOOLEAN NOT NULL DEFAULT false,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_cdt_question_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_cdt_question_ordre_uq UNIQUE (exercice_id, ordre) DEFERRABLE INITIALLY DEFERRED,
    CONSTRAINT ent_cdt_question_exercice_fk FOREIGN KEY (etablissement_id, exercice_id)
        REFERENCES ent_cdt_exercice (etablissement_id, id) ON DELETE RESTRICT
);

-- Choix (choix unique ou multiple, vrai/faux), éléments à apparier (association : `libelle` ↔ `apparie`), éléments à
-- ordonner (ordre : l'ordre attendu est `ordre`).
CREATE TABLE IF NOT EXISTS ent_cdt_choix (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    question_id UUID NOT NULL,
    ordre SMALLINT NOT NULL CHECK (ordre BETWEEN 1 AND 30),
    libelle TEXT NOT NULL CHECK (length(btrim(libelle)) BETWEEN 1 AND 500),
    correct BOOLEAN NOT NULL DEFAULT false,
    apparie TEXT CHECK (apparie IS NULL OR length(btrim(apparie)) BETWEEN 1 AND 500),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_cdt_choix_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_cdt_choix_ordre_uq UNIQUE (question_id, ordre) DEFERRABLE INITIALLY DEFERRED,
    CONSTRAINT ent_cdt_choix_question_fk FOREIGN KEY (etablissement_id, question_id)
        REFERENCES ent_cdt_question (etablissement_id, id) ON DELETE RESTRICT
);

-- Réponses acceptées (réponse courte, numérique, trous : `trou` est le numéro du trou, 1 sinon).
CREATE TABLE IF NOT EXISTS ent_cdt_reponse_attendue (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    question_id UUID NOT NULL,
    trou SMALLINT NOT NULL DEFAULT 1 CHECK (trou BETWEEN 1 AND 30),
    valeur TEXT NOT NULL CHECK (length(btrim(valeur)) BETWEEN 1 AND 500),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_cdt_reponse_attendue_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_cdt_reponse_attendue_question_fk FOREIGN KEY (etablissement_id, question_id)
        REFERENCES ent_cdt_question (etablissement_id, id) ON DELETE RESTRICT
);

-- Exercice joint à un travail (CDT-138) : la version jointe est figée dès que le travail est programmé ou publié.
CREATE TABLE IF NOT EXISTS ent_cdt_travail_exercice (
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    travail_id UUID NOT NULL,
    exercice_id UUID NOT NULL,
    ordre SMALLINT NOT NULL CHECK (ordre BETWEEN 1 AND 20),
    par_user_id UUID NOT NULL REFERENCES ent_user (id),
    ajoute_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (travail_id, exercice_id),
    CONSTRAINT ent_cdt_travail_exercice_etab_uq UNIQUE (etablissement_id, travail_id, exercice_id),
    CONSTRAINT ent_cdt_travail_exercice_travail_fk FOREIGN KEY (etablissement_id, travail_id)
        REFERENCES ent_cdt_travail (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_cdt_travail_exercice_exercice_fk FOREIGN KEY (etablissement_id, exercice_id)
        REFERENCES ent_cdt_exercice (etablissement_id, id) ON DELETE RESTRICT
);

-- Passation (CDT-173). Une seule tentative ouverte par élève, travail et exercice (CC-67) : le jeton d'appareil désigne le
-- poste qui la tient ; la reprise sur un second appareil lui transfère le jeton.
CREATE TABLE IF NOT EXISTS ent_cdt_tentative (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    exercice_id UUID NOT NULL,
    travail_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    numero SMALLINT NOT NULL CHECK (numero BETWEEN 1 AND 10),
    commencee_le TIMESTAMPTZ NOT NULL,
    -- Temps limité : durée accordée à l'élève (majoration comprise, CC-65, motif jamais stocké ici) et fin prévue, reculée
    -- par le crédit de coupure (CC-66, plafonné).
    duree_accordee_min SMALLINT CHECK (duree_accordee_min IS NULL OR duree_accordee_min BETWEEN 1 AND 720),
    fin_prevue_le TIMESTAMPTZ,
    credit_coupure_s INTEGER NOT NULL DEFAULT 0 CHECK (credit_coupure_s BETWEEN 0 AND 3600),
    dernier_signe_le TIMESTAMPTZ NOT NULL,
    appareil UUID NOT NULL,
    reprises SMALLINT NOT NULL DEFAULT 0 CHECK (reprises >= 0),
    terminee_le TIMESTAMPTZ,
    terminee_par TEXT CHECK (terminee_par IS NULL OR terminee_par IN ('eleve', 'temps', 'echeance')),
    score_propose NUMERIC(7, 2),
    bareme NUMERIC(7, 2),
    version_corrige INTEGER,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_cdt_tentative_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_cdt_tentative_numero_uq UNIQUE (travail_id, exercice_id, eleve_id, numero),
    CONSTRAINT ent_cdt_tentative_fin_chk CHECK ((terminee_le IS NULL) = (terminee_par IS NULL)),
    CONSTRAINT ent_cdt_tentative_score_chk CHECK (terminee_le IS NOT NULL OR score_propose IS NULL),
    CONSTRAINT ent_cdt_tentative_lien_fk FOREIGN KEY (etablissement_id, travail_id, exercice_id)
        REFERENCES ent_cdt_travail_exercice (etablissement_id, travail_id, exercice_id) ON DELETE RESTRICT,
    CONSTRAINT ent_cdt_tentative_eleve_fk FOREIGN KEY (eleve_id, etablissement_id)
        REFERENCES ent_eleve (id, etablissement_id) ON DELETE RESTRICT
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_cdt_tentative_ouverte_uq
    ON ent_cdt_tentative (travail_id, exercice_id, eleve_id) WHERE terminee_le IS NULL;
CREATE INDEX IF NOT EXISTS ent_cdt_tentative_eleve_idx ON ent_cdt_tentative (etablissement_id, eleve_id);

-- Réponse d'une tentative à une question (enregistrée au fil de l'eau, CC-66) ; ses éléments portent la saisie.
CREATE TABLE IF NOT EXISTS ent_cdt_tentative_reponse (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    tentative_id UUID NOT NULL,
    question_id UUID NOT NULL,
    repondue_le TIMESTAMPTZ NOT NULL,
    correcte BOOLEAN,
    points NUMERIC(5, 2),
    CONSTRAINT ent_cdt_tentative_reponse_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_cdt_tentative_reponse_uq UNIQUE (tentative_id, question_id),
    CONSTRAINT ent_cdt_tentative_reponse_tentative_fk FOREIGN KEY (etablissement_id, tentative_id)
        REFERENCES ent_cdt_tentative (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_cdt_tentative_reponse_question_fk FOREIGN KEY (etablissement_id, question_id)
        REFERENCES ent_cdt_question (etablissement_id, id) ON DELETE RESTRICT
);

-- Élément d'une réponse : choix coché (choix), position d'un élément (ordre : `rang`), trou (`rang` = numéro, `valeur`),
-- appariement (choix de gauche + `valeur` choisie), réponse courte ou numérique (`valeur`).
CREATE TABLE IF NOT EXISTS ent_cdt_tentative_element (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    reponse_id UUID NOT NULL,
    rang SMALLINT NOT NULL DEFAULT 1 CHECK (rang BETWEEN 1 AND 30),
    choix_id UUID,
    valeur TEXT CHECK (valeur IS NULL OR length(valeur) <= 500),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_cdt_tentative_element_chk CHECK (choix_id IS NOT NULL OR valeur IS NOT NULL),
    CONSTRAINT ent_cdt_tentative_element_reponse_fk FOREIGN KEY (etablissement_id, reponse_id)
        REFERENCES ent_cdt_tentative_reponse (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_cdt_tentative_element_choix_fk FOREIGN KEY (etablissement_id, choix_id)
        REFERENCES ent_cdt_choix (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_cdt_tentative_element_reponse_idx ON ent_cdt_tentative_element (etablissement_id, reponse_id);

-- Journal des corrections du corrigé (CC-64), en ajout seul.
CREATE TABLE IF NOT EXISTS ent_cdt_exercice_correction (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    exercice_id UUID NOT NULL,
    version_corrige INTEGER NOT NULL CHECK (version_corrige >= 2),
    motif TEXT NOT NULL CHECK (length(btrim(motif)) BETWEEN 3 AND 500),
    par_user_id UUID NOT NULL REFERENCES ent_user (id),
    tentatives_recalculees INTEGER NOT NULL DEFAULT 0 CHECK (tentatives_recalculees >= 0),
    le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_cdt_exercice_correction_uq UNIQUE (exercice_id, version_corrige),
    CONSTRAINT ent_cdt_exercice_correction_fk FOREIGN KEY (etablissement_id, exercice_id)
        REFERENCES ent_cdt_exercice (etablissement_id, id) ON DELETE RESTRICT
);

-- ── Gardes ───────────────────────────────────────────────────────────────────────────────────────────────────────────

-- Un exercice figé garde sa structure : questions et choix ne s'ajoutent, ne se retirent ni ne se réécrivent plus (seuls le
-- corrigé — `correct`, `apparie`, explication, tolérance, casse, accents — et les réponses acceptées peuvent être rectifiés,
-- par le service qui journalise la correction, CC-64).
CREATE OR REPLACE FUNCTION public.ent_cdt_c10_structure_figee() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp AS $$
DECLARE
    v_ex UUID;
    v_fige BOOLEAN;
    r RECORD;
BEGIN
    r := CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    IF TG_TABLE_NAME = 'ent_cdt_question' THEN
        v_ex := r.exercice_id;
        IF TG_OP = 'UPDATE' AND NEW.type IS NOT DISTINCT FROM OLD.type AND NEW.enonce IS NOT DISTINCT FROM OLD.enonce
           AND NEW.points IS NOT DISTINCT FROM OLD.points AND NEW.ordre IS NOT DISTINCT FROM OLD.ordre
           AND NEW.facultative IS NOT DISTINCT FROM OLD.facultative AND NEW.exercice_id = OLD.exercice_id THEN
            RETURN NEW;
        END IF;
    ELSE
        v_ex := (SELECT q.exercice_id FROM public.ent_cdt_question q
                  WHERE q.etablissement_id = r.etablissement_id AND q.id = r.question_id);
        IF TG_OP = 'UPDATE' AND NEW.libelle IS NOT DISTINCT FROM OLD.libelle AND NEW.ordre IS NOT DISTINCT FROM OLD.ordre
           AND NEW.question_id = OLD.question_id THEN
            RETURN NEW;
        END IF;
    END IF;
    SELECT e.fige_le IS NOT NULL INTO v_fige FROM public.ent_cdt_exercice e
     WHERE e.etablissement_id = r.etablissement_id AND e.id = v_ex;
    IF COALESCE(v_fige, true) THEN
        RAISE EXCEPTION 'exercice figé : il est joint à un travail publié, modifiez-le par une nouvelle version'
            USING ERRCODE = '23514';
    END IF;
    IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END
$$;

-- Un exercice figé ne se « défige » pas ; ses réglages de passation ne changent plus (la version suivante les porte).
CREATE OR REPLACE FUNCTION public.ent_cdt_c10_exercice_fige() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp AS $$
BEGIN
    IF OLD.fige_le IS NOT NULL THEN
        IF NEW.fige_le IS DISTINCT FROM OLD.fige_le OR NEW.titre IS DISTINCT FROM OLD.titre
           OR NEW.consigne IS DISTINCT FROM OLD.consigne OR NEW.tentatives_max IS DISTINCT FROM OLD.tentatives_max
           OR NEW.melange IS DISTINCT FROM OLD.melange OR NEW.correction IS DISTINCT FROM OLD.correction
           OR NEW.duree_limite_min IS DISTINCT FROM OLD.duree_limite_min OR NEW.racine_id IS DISTINCT FROM OLD.racine_id
           OR NEW.version IS DISTINCT FROM OLD.version OR NEW.parent_id IS DISTINCT FROM OLD.parent_id
           OR NEW.auteur_user_id IS DISTINCT FROM OLD.auteur_user_id THEN
            RAISE EXCEPTION 'exercice figé : il est joint à un travail publié, modifiez-le par une nouvelle version'
                USING ERRCODE = '23514';
        END IF;
    END IF;
    IF NEW.version_corrige < OLD.version_corrige THEN
        RAISE EXCEPTION 'exercice figé : le numéro de corrigé ne recule jamais' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;

-- Figer à la programmation ou à la publication du travail, et à la jonction à un travail déjà programmé ou publié.
CREATE OR REPLACE FUNCTION public.ent_cdt_c10_figer_travail() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp AS $$
BEGIN
    IF TG_TABLE_NAME = 'ent_cdt_travail' THEN
        IF NEW.etat IN ('programme', 'publie') THEN
            UPDATE public.ent_cdt_exercice e SET fige_le = now()
              FROM public.ent_cdt_travail_exercice te
             WHERE te.etablissement_id = NEW.etablissement_id AND te.travail_id = NEW.id
               AND e.etablissement_id = te.etablissement_id AND e.id = te.exercice_id AND e.fige_le IS NULL;
        END IF;
    ELSIF EXISTS (SELECT 1 FROM public.ent_cdt_travail t WHERE t.etablissement_id = NEW.etablissement_id
                     AND t.id = NEW.travail_id AND t.etat IN ('programme', 'publie')) THEN
        UPDATE public.ent_cdt_exercice e SET fige_le = now()
         WHERE e.etablissement_id = NEW.etablissement_id AND e.id = NEW.exercice_id AND e.fige_le IS NULL;
    END IF;
    RETURN NEW;
END
$$;

-- Une tentative terminée ne change plus : ni réponse, ni élément ; seuls ses points et son score recalculés après une
-- correction du corrigé (tracée) bougent. Rien ne se supprime.
CREATE OR REPLACE FUNCTION public.ent_cdt_c10_tentative_gelee() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp AS $$
DECLARE
    v_terminee BOOLEAN;
    v_etab UUID;
    v_reponse UUID;
BEGIN
    IF TG_TABLE_NAME = 'ent_cdt_tentative' THEN
        IF TG_OP = 'DELETE' THEN
            RAISE EXCEPTION 'exercice : une tentative ne se supprime jamais' USING ERRCODE = '23514';
        END IF;
        IF OLD.terminee_le IS NOT NULL AND (NEW.terminee_le IS DISTINCT FROM OLD.terminee_le
            OR NEW.terminee_par IS DISTINCT FROM OLD.terminee_par OR NEW.eleve_id IS DISTINCT FROM OLD.eleve_id
            OR NEW.exercice_id IS DISTINCT FROM OLD.exercice_id OR NEW.travail_id IS DISTINCT FROM OLD.travail_id
            OR NEW.commencee_le IS DISTINCT FROM OLD.commencee_le OR NEW.numero IS DISTINCT FROM OLD.numero) THEN
            RAISE EXCEPTION 'exercice : une tentative terminée ne se rouvre ni ne se réécrit' USING ERRCODE = '23514';
        END IF;
        RETURN NEW;
    END IF;
    IF TG_TABLE_NAME = 'ent_cdt_tentative_reponse' THEN
        IF TG_OP = 'DELETE' THEN
            RAISE EXCEPTION 'exercice : une réponse ne se supprime jamais' USING ERRCODE = '23514';
        END IF;
        SELECT t.terminee_le IS NOT NULL INTO v_terminee FROM public.ent_cdt_tentative t
         WHERE t.etablissement_id = NEW.etablissement_id AND t.id = NEW.tentative_id;
        IF COALESCE(v_terminee, true) AND (TG_OP = 'INSERT' OR NEW.repondue_le IS DISTINCT FROM OLD.repondue_le
            OR NEW.question_id IS DISTINCT FROM OLD.question_id OR NEW.tentative_id IS DISTINCT FROM OLD.tentative_id) THEN
            RAISE EXCEPTION 'exercice : la tentative est terminée, ses réponses sont gelées' USING ERRCODE = '23514';
        END IF;
        RETURN NEW;
    END IF;
    -- ent_cdt_tentative_element
    v_etab := CASE WHEN TG_OP = 'DELETE' THEN OLD.etablissement_id ELSE NEW.etablissement_id END;
    v_reponse := CASE WHEN TG_OP = 'DELETE' THEN OLD.reponse_id ELSE NEW.reponse_id END;
    SELECT t.terminee_le IS NOT NULL INTO v_terminee
      FROM public.ent_cdt_tentative_reponse r
      JOIN public.ent_cdt_tentative t ON t.etablissement_id = r.etablissement_id AND t.id = r.tentative_id
     WHERE r.etablissement_id = v_etab AND r.id = v_reponse;
    IF COALESCE(v_terminee, true) THEN
        RAISE EXCEPTION 'exercice : la tentative est terminée, ses réponses sont gelées' USING ERRCODE = '23514';
    END IF;
    IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END
$$;

-- Gel d'année (R-C28) : liens travail-exercice et tentatives suivent l'année du travail ; fail-closed.
CREATE OR REPLACE FUNCTION public.ent_cdt_c10_annee_gardee() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp AS $$
DECLARE
    v_etab UUID;
    v_annee UUID;
    r RECORD;
BEGIN
    r := CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    v_etab := r.etablissement_id;
    IF TG_TABLE_NAME IN ('ent_cdt_travail_exercice', 'ent_cdt_tentative') THEN
        v_annee := public.ent_cdt_annee_de_travail(v_etab, r.travail_id);
    ELSE -- ent_cdt_tentative_reponse
        v_annee := (SELECT public.ent_cdt_annee_de_travail(t.etablissement_id, t.travail_id)
                      FROM public.ent_cdt_tentative t WHERE t.etablissement_id = v_etab AND t.id = r.tentative_id);
    END IF;
    IF v_annee IS NULL THEN
        RAISE EXCEPTION 'cahier de textes : année introuvable ou invisible, écriture refusée (R-C28)' USING ERRCODE = '23514';
    END IF;
    PERFORM 1 FROM public.ent_annee_scolaire a WHERE a.etablissement_id = v_etab AND a.id = v_annee FOR SHARE;
    IF public.ent_cdt_annee_gelee(v_etab, v_annee) THEN
        RAISE EXCEPTION 'cahier de textes : l''année est figée (clôturée), aucune écriture sans réouverture tracée (R-C28)'
            USING ERRCODE = '23514';
    END IF;
    IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END
$$;

DO $$
DECLARE
    t TEXT;
BEGIN
    FOREACH t IN ARRAY ARRAY['ent_cdt_question', 'ent_cdt_choix']
    LOOP
        EXECUTE format('DROP TRIGGER IF EXISTS %I ON public.%I', t || '_structure_figee', t);
        EXECUTE format('CREATE TRIGGER %I BEFORE INSERT OR UPDATE OR DELETE ON public.%I FOR EACH ROW '
                       'EXECUTE FUNCTION public.ent_cdt_c10_structure_figee()', t || '_structure_figee', t);
    END LOOP;
    DROP TRIGGER IF EXISTS ent_cdt_exercice_fige ON public.ent_cdt_exercice;
    CREATE TRIGGER ent_cdt_exercice_fige BEFORE UPDATE ON public.ent_cdt_exercice
        FOR EACH ROW EXECUTE FUNCTION public.ent_cdt_c10_exercice_fige();
    DROP TRIGGER IF EXISTS ent_cdt_exercice_jamais_supprime ON public.ent_cdt_exercice;
    CREATE TRIGGER ent_cdt_exercice_jamais_supprime BEFORE DELETE ON public.ent_cdt_exercice
        FOR EACH ROW EXECUTE FUNCTION public.ent_cdt_jamais_supprime();
    DROP TRIGGER IF EXISTS ent_cdt_travail_c10_figer ON public.ent_cdt_travail;
    CREATE TRIGGER ent_cdt_travail_c10_figer AFTER INSERT OR UPDATE OF etat ON public.ent_cdt_travail
        FOR EACH ROW EXECUTE FUNCTION public.ent_cdt_c10_figer_travail();
    DROP TRIGGER IF EXISTS ent_cdt_travail_exercice_figer ON public.ent_cdt_travail_exercice;
    CREATE TRIGGER ent_cdt_travail_exercice_figer AFTER INSERT ON public.ent_cdt_travail_exercice
        FOR EACH ROW EXECUTE FUNCTION public.ent_cdt_c10_figer_travail();
    FOREACH t IN ARRAY ARRAY['ent_cdt_tentative', 'ent_cdt_tentative_reponse', 'ent_cdt_tentative_element']
    LOOP
        EXECUTE format('DROP TRIGGER IF EXISTS %I ON public.%I', t || '_gelee', t);
        EXECUTE format('CREATE TRIGGER %I BEFORE INSERT OR UPDATE OR DELETE ON public.%I FOR EACH ROW '
                       'EXECUTE FUNCTION public.ent_cdt_c10_tentative_gelee()', t || '_gelee', t);
    END LOOP;
    FOREACH t IN ARRAY ARRAY['ent_cdt_travail_exercice', 'ent_cdt_tentative', 'ent_cdt_tentative_reponse']
    LOOP
        EXECUTE format('DROP TRIGGER IF EXISTS %I ON public.%I', t || '_annee_figee', t);
        EXECUTE format('CREATE TRIGGER %I BEFORE INSERT OR UPDATE OR DELETE ON public.%I FOR EACH ROW '
                       'EXECUTE FUNCTION public.ent_cdt_c10_annee_gardee()', t || '_annee_figee', t);
    END LOOP;
    DROP TRIGGER IF EXISTS ent_cdt_exercice_correction_ajout_seul ON public.ent_cdt_exercice_correction;
    CREATE TRIGGER ent_cdt_exercice_correction_ajout_seul BEFORE UPDATE OR DELETE ON public.ent_cdt_exercice_correction
        FOR EACH ROW EXECUTE FUNCTION public.ent_cdt_ajout_seul();
    FOREACH t IN ARRAY ARRAY['ent_cdt_exercice', 'ent_cdt_question', 'ent_cdt_choix', 'ent_cdt_reponse_attendue',
                             'ent_cdt_travail_exercice', 'ent_cdt_tentative', 'ent_cdt_tentative_reponse',
                             'ent_cdt_tentative_element', 'ent_cdt_exercice_correction']
    LOOP
        EXECUTE format('DROP TRIGGER IF EXISTS %I ON public.%I', t || '_sans_truncate', t);
        EXECUTE format('CREATE TRIGGER %I BEFORE TRUNCATE ON public.%I FOR EACH STATEMENT '
                       'EXECUTE FUNCTION public.ent_cdt_sans_truncate()', t || '_sans_truncate', t);
    END LOOP;
END
$$;

SELECT ent_rls_poser(ARRAY['ent_cdt_exercice', 'ent_cdt_question', 'ent_cdt_choix', 'ent_cdt_reponse_attendue',
                           'ent_cdt_travail_exercice', 'ent_cdt_tentative', 'ent_cdt_tentative_reponse',
                           'ent_cdt_tentative_element', 'ent_cdt_exercice_correction']);
