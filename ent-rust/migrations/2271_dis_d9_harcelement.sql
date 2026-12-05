-- 2271 — Socle 13, lot D9 « harcèlement » (`13_DISCIPLINE.md` §14, §17.4, §19.9, §25, §32 ; DIS-250 à DIS-258,
-- DIS-294, DIS-305, DIS-306, DIS-308, DIS-314, DIS-315 ; R-DS23, R-DS36 à R-DS39 ; RG-38). Recueil des signalements
-- (R470-1, internat et voyages avec nuitées compris), situations (personnes, référents, étapes du protocole, faits
-- établis), mesures de protection de l'élève cible, éloignements entre deux élèves (dont messagerie), liens vers les
-- suites disciplinaires, transmissions tracées. Les colonnes de « D9-minimal » (2277 au §32.8) sont prises ici : 2277
-- reste libre.
-- Additive et rejouable (E8) ; à la fin de `migrate.rs` (règle 38) ; aucune colonne JSON ni tableau (D-036) ; clés
-- étrangères composites (E2) ; textes bornés ; aucun DELETE (E6) ; RLS par `ent_rls_poser` ; fonctions avec
-- `search_path` fixé ; listes élargies `NOT VALID`.

-- ── Listes élargies ─────────────────────────────────────────────────────────────────────────────────────────
-- Séries des signalements (SIG-…) et des situations (SIT-…) au compteur éducatif de 2270.
ALTER TABLE public.ent_dis_compteur_educatif DROP CONSTRAINT IF EXISTS ent_dis_compteur_educatif_serie_check;
ALTER TABLE public.ent_dis_compteur_educatif ADD CONSTRAINT ent_dis_compteur_educatif_serie_check
    CHECK (serie IN ('SUI', 'CE', 'SIG', 'SIT')) NOT VALID;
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
    'commission_cas',
    'signalement', 'situation', 'situation_personne', 'situation_referent', 'situation_etape', 'situation_mesure',
    'eloignement', 'situation_lien', 'transmission')) NOT VALID;

-- ── Recueil des signalements (DIS-250, DIS-294, DIS-314 ; R470-1) ──────────────────────────────────────────
-- Le compte qui signale est gardé (débit, journal) ; « anonyme » le cache aux référents ; il ne sort jamais.
CREATE TABLE IF NOT EXISTS public.ent_dis_signalement (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    numero TEXT NOT NULL CHECK (char_length(numero) BETWEEN 1 AND 32),
    source TEXT NOT NULL CHECK (source IN ('eleve', 'famille', 'personnel', 'temoin', 'messagerie', 'questionnaire',
        'telephone_3018', 'autre')),
    nature TEXT NOT NULL CHECK (nature IN ('harcelement', 'cyberharcelement', 'violence_sexiste_sexuelle', 'menace',
        'intimidation', 'sexisme', 'autre')),
    cadre TEXT NOT NULL CHECK (cadre IN ('etablissement', 'internat', 'voyage_nuitee', 'en_ligne', 'trajet', 'autre')),
    recit TEXT NOT NULL CHECK (char_length(btrim(recit)) BETWEEN 1 AND 4000),
    -- Élève concerné, s'il est connu du signalant (sinon la situation le désignera).
    eleve_id UUID,
    anonyme BOOLEAN NOT NULL DEFAULT false,
    signale_par UUID NOT NULL REFERENCES public.ent_user (id),
    recu_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    etat TEXT NOT NULL DEFAULT 'recu' CHECK (etat IN ('recu', 'rattache', 'non_fonde')),
    situation_id UUID,
    traite_le TIMESTAMPTZ,
    traite_par UUID,
    traite_motif TEXT CHECK (traite_motif IS NULL OR char_length(btrim(traite_motif)) BETWEEN 1 AND 1000),
    CONSTRAINT ent_dis_signalement_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_signalement_numero_uq UNIQUE (etablissement_id, numero),
    CONSTRAINT ent_dis_signalement_traite_chk CHECK ((etat = 'recu') = (traite_le IS NULL)
        AND (traite_le IS NULL) = (traite_par IS NULL) AND ((etat = 'rattache') = (situation_id IS NOT NULL))
        AND (etat <> 'non_fonde' OR traite_motif IS NOT NULL)),
    CONSTRAINT ent_dis_signalement_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_signalement_file_idx ON public.ent_dis_signalement (etablissement_id, recu_le)
    WHERE etat = 'recu';
CREATE INDEX IF NOT EXISTS ent_dis_signalement_debit_idx ON public.ent_dis_signalement (etablissement_id, signale_par, recu_le);
CREATE OR REPLACE FUNCTION public.ent_dis_signalement_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_signalement : un signalement se traite, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    -- Le récit et son auteur sont figés ; la fusion d'élèves réattribue `eleve_id` ; le traitement se pose une fois.
    IF (NEW.id, NEW.etablissement_id, NEW.numero, NEW.source, NEW.nature, NEW.cadre, NEW.recit, NEW.anonyme,
        NEW.signale_par, NEW.recu_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.numero, OLD.source, OLD.nature, OLD.cadre, OLD.recit,
        OLD.anonyme, OLD.signale_par, OLD.recu_le) THEN
        RAISE EXCEPTION 'ent_dis_signalement : récit figé' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat <> 'recu' AND (NEW.etat, NEW.situation_id, NEW.traite_le, NEW.traite_par, NEW.traite_motif)
        IS DISTINCT FROM (OLD.etat, OLD.situation_id, OLD.traite_le, OLD.traite_par, OLD.traite_motif) THEN
        RAISE EXCEPTION 'ent_dis_signalement : déjà traité' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_signalement_garde_trg ON public.ent_dis_signalement;
CREATE TRIGGER ent_dis_signalement_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_signalement
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_signalement_garde();

-- ── Situations (DIS-251 à DIS-258, DIS-306) ─────────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_dis_situation (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    numero TEXT NOT NULL CHECK (char_length(numero) BETWEEN 1 AND 32),
    signalement_id UUID,
    source TEXT NOT NULL CHECK (source IN ('eleve', 'famille', 'personnel', 'temoin', 'messagerie', 'questionnaire',
        'telephone_3018', 'autre')),
    nature TEXT NOT NULL CHECK (nature IN ('harcelement', 'cyberharcelement', 'violence_sexiste_sexuelle', 'menace',
        'intimidation', 'sexisme', 'autre')),
    protocole TEXT NOT NULL DEFAULT 'phare' CHECK (protocole IN ('phare', 'etablissement')),
    -- Catégorie sensible (CD-58) : référents désignés et direction seulement, même pour qui gère les situations.
    sensible BOOLEAN NOT NULL DEFAULT false,
    etat TEXT NOT NULL DEFAULT 'signalee' CHECK (etat IN ('signalee', 'evaluation', 'prise_en_charge', 'suivi', 'close')),
    faits_etablis_le DATE,
    faits_etablis_par UUID,
    -- CD-54 : la famille de l'élève cible n'est pas informée, sur décision motivée de la direction.
    famille_non_informee_motif TEXT
        CHECK (famille_non_informee_motif IS NULL OR char_length(btrim(famille_non_informee_motif)) BETWEEN 1 AND 1000),
    famille_non_informee_par UUID,
    issue TEXT CHECK (issue IS NULL OR issue IN ('resolue', 'transmise', 'non_confirmee')),
    close_le TIMESTAMPTZ,
    close_par UUID,
    bilan TEXT CHECK (bilan IS NULL OR char_length(btrim(bilan)) BETWEEN 1 AND 4000),
    point_suivi_le DATE,
    point_suivi_fait_le DATE,
    ouverte_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_situation_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_situation_numero_uq UNIQUE (etablissement_id, numero),
    CONSTRAINT ent_dis_situation_signalement_uq UNIQUE (etablissement_id, signalement_id),
    CONSTRAINT ent_dis_situation_faits_chk CHECK ((faits_etablis_le IS NULL) = (faits_etablis_par IS NULL)),
    CONSTRAINT ent_dis_situation_famille_chk CHECK ((famille_non_informee_motif IS NULL) = (famille_non_informee_par IS NULL)),
    CONSTRAINT ent_dis_situation_close_chk CHECK ((etat = 'close') = (close_le IS NOT NULL)
        AND (close_le IS NULL) = (close_par IS NULL) AND (close_le IS NULL) = (issue IS NULL)
        AND (close_le IS NULL) = (bilan IS NULL) AND (point_suivi_le IS NULL OR close_le IS NOT NULL)
        AND (point_suivi_fait_le IS NULL OR point_suivi_le IS NOT NULL)),
    CONSTRAINT ent_dis_situation_signalement_fk FOREIGN KEY (etablissement_id, signalement_id)
        REFERENCES public.ent_dis_signalement (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_situation_etat_idx ON public.ent_dis_situation (etablissement_id, etat, cree_le);
CREATE OR REPLACE FUNCTION public.ent_dis_situation_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_situation : une situation se clôt, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.numero, NEW.signalement_id, NEW.source, NEW.ouverte_par, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.numero, OLD.signalement_id, OLD.source, OLD.ouverte_par,
        OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_situation : identité figée' USING ERRCODE = '23514';
    END IF;
    IF OLD.faits_etablis_le IS NOT NULL AND (NEW.faits_etablis_le, NEW.faits_etablis_par)
        IS DISTINCT FROM (OLD.faits_etablis_le, OLD.faits_etablis_par) THEN
        RAISE EXCEPTION 'ent_dis_situation : faits établis, figés' USING ERRCODE = '23514';
    END IF;
    -- Close : seul le point de suivi se tient, une fois.
    IF OLD.etat = 'close' AND (
        (NEW.etat, NEW.nature, NEW.protocole, NEW.sensible, NEW.issue, NEW.close_le, NEW.close_par, NEW.bilan,
         NEW.point_suivi_le, NEW.famille_non_informee_motif, NEW.faits_etablis_le)
        IS DISTINCT FROM (OLD.etat, OLD.nature, OLD.protocole, OLD.sensible, OLD.issue, OLD.close_le, OLD.close_par,
         OLD.bilan, OLD.point_suivi_le, OLD.famille_non_informee_motif, OLD.faits_etablis_le)
        OR OLD.point_suivi_fait_le IS NOT NULL) THEN
        RAISE EXCEPTION 'ent_dis_situation : situation close, figée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_situation_garde_trg ON public.ent_dis_situation;
CREATE TRIGGER ent_dis_situation_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_situation
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_situation_garde();

-- Personnes de la situation : un rôle par élève à la fois, qui se clôt (CD-57 : deux rôles possibles).
CREATE TABLE IF NOT EXISTS public.ent_dis_situation_personne (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    situation_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('cible', 'auteur_presume', 'temoin')),
    debut TIMESTAMPTZ NOT NULL DEFAULT now(),
    fin TIMESTAMPTZ,
    ajoute_par UUID NOT NULL,
    retire_par UUID,
    CONSTRAINT ent_dis_situation_personne_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_situation_personne_fin_chk CHECK ((fin IS NULL) = (retire_par IS NULL)
        AND (fin IS NULL OR fin >= debut)),
    CONSTRAINT ent_dis_situation_personne_situation_fk FOREIGN KEY (etablissement_id, situation_id)
        REFERENCES public.ent_dis_situation (etablissement_id, id),
    CONSTRAINT ent_dis_situation_personne_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_situation_personne_actif_uq ON public.ent_dis_situation_personne
    (etablissement_id, situation_id, eleve_id, role) WHERE fin IS NULL;
CREATE INDEX IF NOT EXISTS ent_dis_situation_personne_eleve_idx ON public.ent_dis_situation_personne
    (etablissement_id, eleve_id, role);
CREATE OR REPLACE FUNCTION public.ent_dis_situation_personne_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_situation_personne : un rôle se clôt, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    -- La fusion d'élèves réattribue `eleve_id` ; sinon seule la fin se pose, une fois.
    IF (NEW.id, NEW.etablissement_id, NEW.situation_id, NEW.role, NEW.debut, NEW.ajoute_par)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.situation_id, OLD.role, OLD.debut, OLD.ajoute_par)
       OR (OLD.fin IS NOT NULL AND (NEW.fin, NEW.retire_par) IS DISTINCT FROM (OLD.fin, OLD.retire_par)) THEN
        RAISE EXCEPTION 'ent_dis_situation_personne : seule la fin se pose, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_situation_personne_garde_trg ON public.ent_dis_situation_personne;
CREATE TRIGGER ent_dis_situation_personne_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_situation_personne
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_situation_personne_garde();

-- Référents d'une situation (équipe pHARe ou désignée ; R-DS28 : jamais de situation orpheline, garde côté service).
CREATE TABLE IF NOT EXISTS public.ent_dis_situation_referent (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    situation_id UUID NOT NULL,
    user_id UUID NOT NULL REFERENCES public.ent_user (id),
    debut TIMESTAMPTZ NOT NULL DEFAULT now(),
    fin TIMESTAMPTZ,
    ajoute_par UUID NOT NULL,
    retire_par UUID,
    CONSTRAINT ent_dis_situation_referent_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_situation_referent_fin_chk CHECK ((fin IS NULL) = (retire_par IS NULL)
        AND (fin IS NULL OR fin >= debut)),
    CONSTRAINT ent_dis_situation_referent_situation_fk FOREIGN KEY (etablissement_id, situation_id)
        REFERENCES public.ent_dis_situation (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_situation_referent_actif_uq ON public.ent_dis_situation_referent
    (etablissement_id, situation_id, user_id) WHERE fin IS NULL;
CREATE INDEX IF NOT EXISTS ent_dis_situation_referent_user_idx ON public.ent_dis_situation_referent
    (etablissement_id, user_id) WHERE fin IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_situation_referent_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_situation_referent : un référent se retire, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.fin IS NOT NULL OR (NEW.id, NEW.etablissement_id, NEW.situation_id, NEW.user_id, NEW.debut, NEW.ajoute_par)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.situation_id, OLD.user_id, OLD.debut, OLD.ajoute_par) THEN
        RAISE EXCEPTION 'ent_dis_situation_referent : seule la fin se pose, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_situation_referent_garde_trg ON public.ent_dis_situation_referent;
CREATE TRIGGER ent_dis_situation_referent_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_situation_referent
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_situation_referent_garde();

-- Étapes du protocole (DIS-253) : prévues, faites une fois, avec une note.
CREATE TABLE IF NOT EXISTS public.ent_dis_situation_etape (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    situation_id UUID NOT NULL,
    etape TEXT NOT NULL CHECK (etape IN ('accueil_cible', 'evaluation', 'entretien_auteur', 'information_famille_cible',
        'information_famille_auteur', 'mesure_protection', 'point_suivi', 'transmission', 'cloture')),
    prevue_le DATE,
    faite_le DATE,
    auteur_user_id UUID,
    note TEXT CHECK (note IS NULL OR char_length(btrim(note)) BETWEEN 1 AND 2000),
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_situation_etape_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_situation_etape_faite_chk CHECK ((faite_le IS NULL) = (auteur_user_id IS NULL)
        AND (prevue_le IS NOT NULL OR faite_le IS NOT NULL)),
    CONSTRAINT ent_dis_situation_etape_situation_fk FOREIGN KEY (etablissement_id, situation_id)
        REFERENCES public.ent_dis_situation (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_situation_etape_due_idx ON public.ent_dis_situation_etape
    (etablissement_id, prevue_le) WHERE faite_le IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_situation_etape_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_situation_etape : une étape ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.situation_id, NEW.etape, NEW.cree_par, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.situation_id, OLD.etape, OLD.cree_par, OLD.cree_le)
       OR OLD.faite_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_situation_etape : étape faite, figée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_situation_etape_garde_trg ON public.ent_dis_situation_etape;
CREATE TRIGGER ent_dis_situation_etape_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_situation_etape
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_situation_etape_garde();

-- Mesures de protection de l'élève cible (DIS-308 ; R-DS38 : l'accord est exigé pour une mesure qui le contraint).
CREATE TABLE IF NOT EXISTS public.ent_dis_situation_mesure (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    situation_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    type TEXT NOT NULL CHECK (type IN ('adulte_referent', 'lieu_refuge', 'amenagement_horaires', 'autre')),
    precision_texte TEXT CHECK (precision_texte IS NULL OR char_length(btrim(precision_texte)) BETWEEN 1 AND 1000),
    responsable_user_id UUID NOT NULL REFERENCES public.ent_user (id),
    accord_recueilli_le DATE,
    debut DATE NOT NULL,
    fin DATE,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_situation_mesure_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_situation_mesure_dates_chk CHECK (fin IS NULL OR fin >= debut),
    CONSTRAINT ent_dis_situation_mesure_accord_chk CHECK (type <> 'amenagement_horaires' OR accord_recueilli_le IS NOT NULL),
    CONSTRAINT ent_dis_situation_mesure_situation_fk FOREIGN KEY (etablissement_id, situation_id)
        REFERENCES public.ent_dis_situation (etablissement_id, id),
    CONSTRAINT ent_dis_situation_mesure_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE OR REPLACE FUNCTION public.ent_dis_situation_mesure_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_situation_mesure : une mesure prend fin, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    -- La fusion d'élèves réattribue `eleve_id` ; sinon seule la fin se pose, une fois.
    IF (NEW.id, NEW.etablissement_id, NEW.situation_id, NEW.type, NEW.precision_texte, NEW.responsable_user_id,
        NEW.accord_recueilli_le, NEW.debut, NEW.cree_par, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.situation_id, OLD.type, OLD.precision_texte,
        OLD.responsable_user_id, OLD.accord_recueilli_le, OLD.debut, OLD.cree_par, OLD.cree_le)
       OR (OLD.fin IS NOT NULL AND NEW.fin IS DISTINCT FROM OLD.fin) THEN
        RAISE EXCEPTION 'ent_dis_situation_mesure : seule la fin se pose, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_situation_mesure_garde_trg ON public.ent_dis_situation_mesure;
CREATE TRIGGER ent_dis_situation_mesure_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_situation_mesure
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_situation_mesure_garde();

-- ── Éloignements (DIS-254, DIS-305 ; R-DS39) ────────────────────────────────────────────────────────────────
-- Paire ordonnée, sans motif : les socles 5, 10, 16, 41, 42 lisent la portée, jamais la situation.
CREATE TABLE IF NOT EXISTS public.ent_dis_eloignement (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_a_id UUID NOT NULL,
    eleve_b_id UUID NOT NULL,
    portee TEXT NOT NULL CHECK (portee IN ('classe', 'groupe', 'cantine', 'sortie', 'chambre', 'transport', 'messagerie',
        'espaces_partages', 'tout')),
    origine_type TEXT NOT NULL CHECK (origine_type IN ('situation', 'incident', 'procedure', 'suivi')),
    origine_id UUID NOT NULL,
    debut DATE NOT NULL,
    fin DATE,
    pose_par UUID NOT NULL,
    leve_le TIMESTAMPTZ,
    leve_par UUID,
    levee_motif TEXT CHECK (levee_motif IS NULL OR char_length(btrim(levee_motif)) BETWEEN 1 AND 1000),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_eloignement_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_eloignement_paire_chk CHECK (eleve_a_id < eleve_b_id),
    CONSTRAINT ent_dis_eloignement_dates_chk CHECK (fin IS NULL OR fin >= debut),
    CONSTRAINT ent_dis_eloignement_levee_chk CHECK ((leve_le IS NULL) = (leve_par IS NULL)
        AND (leve_le IS NULL) = (levee_motif IS NULL)),
    CONSTRAINT ent_dis_eloignement_a_fk FOREIGN KEY (etablissement_id, eleve_a_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_eloignement_b_fk FOREIGN KEY (etablissement_id, eleve_b_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_eloignement_actif_uq ON public.ent_dis_eloignement
    (etablissement_id, eleve_a_id, eleve_b_id, portee) WHERE leve_le IS NULL;
CREATE INDEX IF NOT EXISTS ent_dis_eloignement_b_idx ON public.ent_dis_eloignement (etablissement_id, eleve_b_id)
    WHERE leve_le IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_eloignement_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_eloignement : un éloignement se lève, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.eleve_a_id, NEW.eleve_b_id, NEW.portee, NEW.origine_type, NEW.origine_id,
        NEW.debut, NEW.pose_par, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.eleve_a_id, OLD.eleve_b_id, OLD.portee, OLD.origine_type,
        OLD.origine_id, OLD.debut, OLD.pose_par, OLD.cree_le)
       OR OLD.leve_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_eloignement : seule la levée se pose, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_eloignement_garde_trg ON public.ent_dis_eloignement;
CREATE TRIGGER ent_dis_eloignement_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_eloignement
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_eloignement_garde();

-- Port de la messagerie (R-DS39) : un éloignement numérique est-il en cours entre deux élèves à cette date ?
CREATE OR REPLACE FUNCTION public.ent_dis_eloignement_numerique(p_etab UUID, p_x UUID, p_y UUID, p_jour DATE)
RETURNS BOOLEAN
LANGUAGE sql STABLE
SET search_path = pg_catalog, public, pg_temp
AS $$
    SELECT EXISTS (
        SELECT 1 FROM public.ent_dis_eloignement e
         WHERE e.etablissement_id = p_etab
           AND e.eleve_a_id = LEAST(p_x, p_y) AND e.eleve_b_id = GREATEST(p_x, p_y)
           AND e.portee IN ('messagerie', 'espaces_partages', 'tout')
           AND e.leve_le IS NULL AND e.debut <= p_jour AND (e.fin IS NULL OR e.fin >= p_jour))
$$;

-- ── Liens vers les suites disciplinaires (DIS-257 ; R-DS36) et transmissions (DIS-256) ─────────────────────
CREATE TABLE IF NOT EXISTS public.ent_dis_situation_lien (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    situation_id UUID NOT NULL,
    nature TEXT NOT NULL CHECK (nature IN ('incident', 'procedure')),
    objet_id UUID NOT NULL,
    -- Auteur que la suite concerne.
    eleve_id UUID NOT NULL,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_situation_lien_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_situation_lien_uq UNIQUE (etablissement_id, situation_id, nature, objet_id, eleve_id),
    CONSTRAINT ent_dis_situation_lien_situation_fk FOREIGN KEY (etablissement_id, situation_id)
        REFERENCES public.ent_dis_situation (etablissement_id, id),
    CONSTRAINT ent_dis_situation_lien_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE OR REPLACE FUNCTION public.ent_dis_situation_lien_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_situation_lien : ajout seul' USING ERRCODE = '23514';
    END IF;
    -- La fusion d'élèves réattribue `eleve_id` ; rien d'autre ne bouge.
    IF (NEW.id, NEW.etablissement_id, NEW.situation_id, NEW.nature, NEW.objet_id, NEW.cree_par, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.situation_id, OLD.nature, OLD.objet_id, OLD.cree_par,
        OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_situation_lien : ajout seul' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_situation_lien_garde_trg ON public.ent_dis_situation_lien;
CREATE TRIGGER ent_dis_situation_lien_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_situation_lien
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_situation_lien_garde();

-- Transmission tracée, jamais envoyée par ScolIA (information préoccupante au socle 36, avis au procureur).
CREATE TABLE IF NOT EXISTS public.ent_dis_situation_transmission (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    situation_id UUID NOT NULL,
    destinataire TEXT NOT NULL CHECK (destinataire IN ('information_preoccupante', 'procureur')),
    transmise_le DATE NOT NULL,
    reference TEXT CHECK (reference IS NULL OR char_length(btrim(reference)) BETWEEN 1 AND 120),
    note TEXT CHECK (note IS NULL OR char_length(btrim(note)) BETWEEN 1 AND 2000),
    par_user_id UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_situation_transmission_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_situation_transmission_situation_fk FOREIGN KEY (etablissement_id, situation_id)
        REFERENCES public.ent_dis_situation (etablissement_id, id)
);
DROP TRIGGER IF EXISTS ent_dis_situation_transmission_ajout_seul_trg ON public.ent_dis_situation_transmission;
CREATE TRIGGER ent_dis_situation_transmission_ajout_seul_trg BEFORE UPDATE OR DELETE
    ON public.ent_dis_situation_transmission FOR EACH ROW EXECUTE FUNCTION public.ent_dis_ajout_seul();

SELECT ent_rls_poser(ARRAY['ent_dis_signalement', 'ent_dis_situation', 'ent_dis_situation_personne',
                           'ent_dis_situation_referent', 'ent_dis_situation_etape', 'ent_dis_situation_mesure',
                           'ent_dis_eloignement', 'ent_dis_situation_lien', 'ent_dis_situation_transmission']);
