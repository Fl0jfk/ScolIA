-- 2264 — Socle 13, lot D2 « punitions et retenues » (`13_DISCIPLINE.md` §8.3 à §8.5, §19.3, §25, §32.3, §32.5).
-- Catalogue des punitions par NATURE fixée par ScolIA (interdits codés, R-DS2) ; punition INDIVIDUELLE (R-DS1) avec un
-- motif rédigé pour la famille (NOT NULL, §32.3) et un motif interne facultatif ; séances de retenue (gabarits,
-- salle réservée au socle 10, surveillant, capacité) et affectations avec appel de retenue ; exclusion ponctuelle de
-- cours reliée à l'appel du socle 12 (suivi d'arrivée, rapport) ; confiscations tracées (L511-5, §32.3 point 8) ;
-- contestation d'une punition par la famille (DIS-292).
-- Remplace, pour les nouvelles punitions, les tables S2-4 (`ent_punition_type`, `ent_punition`, migration 133),
-- conservées jusqu'à la reprise (D13) et au retrait (2279). Additive et rejouable (E8) ; à la fin de `migrate.rs`
-- (règle 38) ; aucune colonne JSON ni tableau (D-036) ; clés étrangères composites (E2) ; textes bornés (DV-18) ;
-- aucun DELETE d'un objet à historique : états datés (E6) ; RLS par `ent_rls_poser` (580).

-- Numéros lisibles des punitions (PUN-2026-0001) et nouveaux objets du journal du socle (2262).
ALTER TABLE public.ent_dis_compteur DROP CONSTRAINT IF EXISTS ent_dis_compteur_serie_check;
ALTER TABLE public.ent_dis_compteur DROP CONSTRAINT IF EXISTS ent_dis_compteur_serie_chk;
ALTER TABLE public.ent_dis_compteur ADD CONSTRAINT ent_dis_compteur_serie_chk
    CHECK (serie IN ('INC', 'PROC', 'SAN', 'CD', 'PUN'));
ALTER TABLE public.ent_dis_journal DROP CONSTRAINT IF EXISTS ent_dis_journal_objet_type_check;
ALTER TABLE public.ent_dis_journal DROP CONSTRAINT IF EXISTS ent_dis_journal_objet_type_chk;
ALTER TABLE public.ent_dis_journal ADD CONSTRAINT ent_dis_journal_objet_type_chk CHECK (objet_type IN ('profil',
    'categorie', 'observation', 'incident', 'implique', 'suite', 'piece', 'rapport', 'texte_famille', 'punition',
    'procedure', 'sanction', 'punition_type', 'retenue_gabarit', 'retenue_seance', 'retenue_affectation',
    'exclusion_cours', 'confiscation', 'contestation')) NOT VALID;

-- ── Catalogue (DIS-102, S-1303) ──────────────────────────────────────────────────────────────────────────────
-- Libellés de l'établissement (règlement intérieur), nature fixée par ScolIA. Les interdits (R-DS2 : « zéro »,
-- « lignes », punition collective, pénalité financière) sont refusés par le service ET par la base.
CREATE TABLE IF NOT EXISTS public.ent_dis_punition_type (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    nature TEXT NOT NULL CHECK (nature IN ('inscription_carnet', 'excuse', 'devoir_supplementaire', 'retenue',
        'exclusion_cours', 'travail_reparation', 'autre')),
    libelle TEXT NOT NULL CHECK (char_length(btrim(libelle)) BETWEEN 1 AND 80),
    -- Durée proposée d'une retenue (minutes) ; aucune autre nature n'a de durée (DV-19 : une retenue n'est pas une
    -- sanction en minutes).
    duree_defaut_minutes SMALLINT,
    actif BOOLEAN NOT NULL DEFAULT true,
    ordre SMALLINT NOT NULL DEFAULT 0 CHECK (ordre BETWEEN 0 AND 999),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_punition_type_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_punition_type_libelle_uq UNIQUE (etablissement_id, libelle),
    CONSTRAINT ent_dis_punition_type_duree_chk CHECK (duree_defaut_minutes IS NULL
        OR (nature = 'retenue' AND duree_defaut_minutes BETWEEN 15 AND 480)),
    CONSTRAINT ent_dis_punition_type_interdits_chk CHECK (
        libelle !~* '(z[eé]ro|\mlignes?\M|collecti|amende|p[eé]nalit[eé])')
);
CREATE OR REPLACE FUNCTION public.ent_dis_punition_type_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_punition_type : un type se désactive, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.nature <> OLD.nature OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.id <> OLD.id THEN
        RAISE EXCEPTION 'ent_dis_punition_type : la nature est fixe' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_punition_type_garde_trg ON public.ent_dis_punition_type;
CREATE TRIGGER ent_dis_punition_type_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_punition_type
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_punition_type_garde();

-- ── Punitions (DIS-140 à DIS-147) ────────────────────────────────────────────────────────────────────────────
-- Une punition = UN élève (R-DS1). `motif_famille` est l'information écrite due à la famille (RG-34, §32.3) : il a
-- passé le contrôle de contenu bloquant (R-DS6). `motif_interne` n'est jamais servi à la famille ni à l'élève (R-DS5).
CREATE TABLE IF NOT EXISTS public.ent_dis_punition (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    numero TEXT NOT NULL CHECK (numero ~ '^PUN-[0-9]{4}-[0-9]{4,6}$'),
    eleve_id UUID NOT NULL,
    type_id UUID NOT NULL,
    nature TEXT NOT NULL CHECK (nature IN ('inscription_carnet', 'excuse', 'devoir_supplementaire', 'retenue',
        'exclusion_cours', 'travail_reparation', 'autre')),
    incident_id UUID,
    motif_famille TEXT NOT NULL CHECK (char_length(btrim(motif_famille)) BETWEEN 1 AND 500),
    motif_interne TEXT CHECK (motif_interne IS NULL OR char_length(btrim(motif_interne)) BETWEEN 1 AND 1000),
    controle_interne TEXT NOT NULL DEFAULT 'ok' CHECK (controle_interne IN ('ok', 'averti')),
    travail TEXT CHECK (travail IS NULL OR char_length(btrim(travail)) BETWEEN 1 AND 1000),
    echeance DATE,
    duree_minutes SMALLINT,
    donnee_par UUID NOT NULL,
    donnee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- R-DS20 : un professeur punit hors de ses cours un fait qu'il a constaté lui-même (S-1309) ; tracé.
    fait_constate BOOLEAN NOT NULL DEFAULT false,
    etat TEXT NOT NULL DEFAULT 'donnee'
        CHECK (etat IN ('donnee', 'planifiee', 'effectuee', 'non_effectuee', 'annulee', 'levee')),
    etat_motif TEXT CHECK (etat_motif IS NULL OR char_length(btrim(etat_motif)) BETWEEN 1 AND 500),
    etat_par UUID,
    etat_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_punition_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_punition_numero_uq UNIQUE (etablissement_id, numero),
    CONSTRAINT ent_dis_punition_duree_chk CHECK (duree_minutes IS NULL
        OR (nature = 'retenue' AND duree_minutes BETWEEN 15 AND 480)),
    -- R-DS8 : annuler ou lever se motive.
    CONSTRAINT ent_dis_punition_motif_etat_chk CHECK (etat NOT IN ('annulee', 'levee') OR etat_motif IS NOT NULL),
    CONSTRAINT ent_dis_punition_etat_trace_chk CHECK ((etat_le IS NULL) = (etat_par IS NULL)),
    CONSTRAINT ent_dis_punition_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_punition_type_fk FOREIGN KEY (etablissement_id, type_id)
        REFERENCES public.ent_dis_punition_type (etablissement_id, id),
    CONSTRAINT ent_dis_punition_incident_fk FOREIGN KEY (etablissement_id, incident_id)
        REFERENCES public.ent_dis_incident (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_punition_eleve_idx ON public.ent_dis_punition (etablissement_id, eleve_id, donnee_le);
CREATE INDEX IF NOT EXISTS ent_dis_punition_donneur_idx ON public.ent_dis_punition (etablissement_id, donnee_par, donnee_le);
CREATE INDEX IF NOT EXISTS ent_dis_punition_a_planifier_idx ON public.ent_dis_punition (etablissement_id, nature, etat)
    WHERE etat IN ('donnee', 'non_effectuee');

-- Une punition ne se supprime jamais ; numéro, élève, type, donneur et motif famille sont fixes (une erreur s'annule
-- et se redonne : l'avis est corrigé, VD-11) ; une punition effectuée, annulée ou levée ne bouge plus.
CREATE OR REPLACE FUNCTION public.ent_dis_punition_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_punition : une punition s''annule, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    -- Fusion de fiches d'élèves (socle 2, `TABLES_ELEVE`) : seul l'élève change, même sur une punition terminée.
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF (NEW.id, NEW.etablissement_id, NEW.numero, NEW.type_id, NEW.etat, NEW.motif_famille, NEW.donnee_par)
           IS NOT DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.numero, OLD.type_id, OLD.etat, OLD.motif_famille,
                                 OLD.donnee_par) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_punition : l''élève ne change que par une fusion de fiches' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat IN ('effectuee', 'annulee', 'levee') THEN
        RAISE EXCEPTION 'ent_dis_punition : punition terminée' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.numero <> OLD.numero
       OR NEW.type_id <> OLD.type_id OR NEW.nature <> OLD.nature OR NEW.donnee_par <> OLD.donnee_par
       OR NEW.donnee_le <> OLD.donnee_le OR NEW.motif_famille <> OLD.motif_famille
       OR NEW.motif_interne IS DISTINCT FROM OLD.motif_interne OR NEW.cree_le <> OLD.cree_le
       OR NEW.fait_constate <> OLD.fait_constate OR NEW.incident_id IS DISTINCT FROM OLD.incident_id THEN
        RAISE EXCEPTION 'ent_dis_punition : numéro, élève, type, donneur et motifs sont fixes' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_punition_garde_trg ON public.ent_dis_punition;
CREATE TRIGGER ent_dis_punition_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_punition
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_punition_garde();

-- ── Retenues : gabarits (DIS-106), séances (DIS-143), affectations et appel (DIS-142, DIS-144) ─────────────────
CREATE TABLE IF NOT EXISTS public.ent_dis_retenue_gabarit (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    libelle TEXT NOT NULL CHECK (char_length(btrim(libelle)) BETWEEN 1 AND 80),
    -- ISO : 1 = lundi … 6 = samedi.
    jour_semaine SMALLINT NOT NULL CHECK (jour_semaine BETWEEN 1 AND 6),
    heure_debut TIME NOT NULL,
    heure_fin TIME NOT NULL,
    salle_id UUID,
    lieu_texte TEXT CHECK (lieu_texte IS NULL OR char_length(btrim(lieu_texte)) BETWEEN 1 AND 120),
    surveillant_user_id UUID,
    capacite SMALLINT NOT NULL DEFAULT 20 CHECK (capacite BETWEEN 1 AND 200),
    actif BOOLEAN NOT NULL DEFAULT true,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_retenue_gabarit_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_retenue_gabarit_heures_chk CHECK (heure_fin > heure_debut
        AND heure_fin - heure_debut <= interval '8 hours'),
    CONSTRAINT ent_dis_retenue_gabarit_lieu_chk CHECK (salle_id IS NOT NULL OR lieu_texte IS NOT NULL),
    CONSTRAINT ent_dis_retenue_gabarit_salle_fk FOREIGN KEY (etablissement_id, salle_id)
        REFERENCES public.ent_salle (etablissement_id, id)
);
CREATE OR REPLACE FUNCTION public.ent_dis_retenue_gabarit_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_retenue_gabarit : un gabarit se désactive, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.cree_par <> OLD.cree_par THEN
        RAISE EXCEPTION 'ent_dis_retenue_gabarit : identité fixe' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_retenue_gabarit_garde_trg ON public.ent_dis_retenue_gabarit;
CREATE TRIGGER ent_dis_retenue_gabarit_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_retenue_gabarit
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_retenue_gabarit_garde();

-- Séance datée. La salle est réservée au socle 10 (`ent_agenda_reservation`, sans double réservation) dans la
-- transaction de création ; l'annulation libère la réservation.
CREATE TABLE IF NOT EXISTS public.ent_dis_retenue_seance (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    gabarit_id UUID,
    debut TIMESTAMPTZ NOT NULL,
    fin TIMESTAMPTZ NOT NULL,
    salle_id UUID,
    lieu_texte TEXT CHECK (lieu_texte IS NULL OR char_length(btrim(lieu_texte)) BETWEEN 1 AND 120),
    reservation_id UUID,
    surveillant_user_id UUID,
    capacite SMALLINT NOT NULL CHECK (capacite BETWEEN 1 AND 200),
    etat TEXT NOT NULL DEFAULT 'planifiee' CHECK (etat IN ('planifiee', 'tenue', 'annulee')),
    etat_motif TEXT CHECK (etat_motif IS NULL OR char_length(btrim(etat_motif)) BETWEEN 1 AND 300),
    etat_par UUID,
    etat_le TIMESTAMPTZ,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_retenue_seance_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_retenue_seance_plage_chk CHECK (fin > debut AND fin <= debut + interval '8 hours'),
    CONSTRAINT ent_dis_retenue_seance_lieu_chk CHECK (salle_id IS NOT NULL OR lieu_texte IS NOT NULL),
    CONSTRAINT ent_dis_retenue_seance_etat_chk CHECK ((etat = 'planifiee') = (etat_le IS NULL AND etat_par IS NULL)),
    CONSTRAINT ent_dis_retenue_seance_annulee_chk CHECK (etat <> 'annulee' OR etat_motif IS NOT NULL),
    CONSTRAINT ent_dis_retenue_seance_gabarit_fk FOREIGN KEY (etablissement_id, gabarit_id)
        REFERENCES public.ent_dis_retenue_gabarit (etablissement_id, id),
    CONSTRAINT ent_dis_retenue_seance_salle_fk FOREIGN KEY (etablissement_id, salle_id)
        REFERENCES public.ent_salle (etablissement_id, id),
    CONSTRAINT ent_dis_retenue_seance_reservation_fk FOREIGN KEY (etablissement_id, reservation_id)
        REFERENCES public.ent_agenda_reservation (etablissement_id, id)
);
-- Une génération depuis un gabarit est idempotente (une séance par gabarit et par début).
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_retenue_seance_gabarit_uq ON public.ent_dis_retenue_seance
    (etablissement_id, gabarit_id, debut) WHERE gabarit_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS ent_dis_retenue_seance_debut_idx ON public.ent_dis_retenue_seance (etablissement_id, debut);
CREATE OR REPLACE FUNCTION public.ent_dis_retenue_seance_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_retenue_seance : une séance s''annule, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat <> 'planifiee' THEN
        RAISE EXCEPTION 'ent_dis_retenue_seance : séance tenue ou annulée' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.cree_par <> OLD.cree_par
       OR NEW.cree_le <> OLD.cree_le OR NEW.gabarit_id IS DISTINCT FROM OLD.gabarit_id THEN
        RAISE EXCEPTION 'ent_dis_retenue_seance : identité fixe' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_retenue_seance_garde_trg ON public.ent_dis_retenue_seance;
CREATE TRIGGER ent_dis_retenue_seance_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_retenue_seance
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_retenue_seance_garde();

-- Affectation d'une punition de nature « retenue » à une séance. Une seule affectation ACTIVE par punition
-- (§32.3 : index partiel sur l'état). Une affectation se termine (séance annulée, report, punition annulée ou
-- levée), elle ne s'efface pas. `presence` est l'appel de retenue (n'est PAS une absence d'assiduité, §8.4).
CREATE TABLE IF NOT EXISTS public.ent_dis_retenue_affectation (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    seance_id UUID NOT NULL,
    punition_id UUID NOT NULL,
    etat TEXT NOT NULL DEFAULT 'active' CHECK (etat IN ('active', 'terminee')),
    -- Une affectation pointée se termine aussi (`effectuee`, `manquee`, `excusee`) : le pointage est figé, et la
    -- punition non faite peut être replanifiée sur une autre séance.
    fin_motif TEXT CHECK (fin_motif IS NULL OR fin_motif IN ('effectuee', 'manquee', 'excusee', 'seance_annulee',
        'reportee', 'punition_annulee', 'punition_levee', 'punition_effectuee')),
    affectee_par UUID NOT NULL,
    affectee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    rappel_emis_le TIMESTAMPTZ,
    presence TEXT CHECK (presence IS NULL OR presence IN ('present', 'absent', 'retard', 'excuse')),
    travail_rendu BOOLEAN,
    pointe_par UUID,
    pointe_le TIMESTAMPTZ,
    fin_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_retenue_affectation_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_retenue_affectation_fin_chk CHECK ((etat = 'terminee') = (fin_le IS NOT NULL AND fin_motif IS NOT NULL)),
    CONSTRAINT ent_dis_retenue_affectation_pointage_chk CHECK ((presence IS NULL) = (pointe_le IS NULL AND pointe_par IS NULL)),
    CONSTRAINT ent_dis_retenue_affectation_seance_fk FOREIGN KEY (etablissement_id, seance_id)
        REFERENCES public.ent_dis_retenue_seance (etablissement_id, id),
    CONSTRAINT ent_dis_retenue_affectation_punition_fk FOREIGN KEY (etablissement_id, punition_id)
        REFERENCES public.ent_dis_punition (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_retenue_affectation_active_uq ON public.ent_dis_retenue_affectation
    (etablissement_id, punition_id) WHERE etat = 'active';
CREATE INDEX IF NOT EXISTS ent_dis_retenue_affectation_seance_idx ON public.ent_dis_retenue_affectation
    (etablissement_id, seance_id) WHERE etat = 'active';
CREATE OR REPLACE FUNCTION public.ent_dis_retenue_affectation_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_retenue_affectation : une affectation se termine, elle ne s''efface pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat = 'terminee' THEN
        RAISE EXCEPTION 'ent_dis_retenue_affectation : affectation terminée' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.seance_id <> OLD.seance_id
       OR NEW.punition_id <> OLD.punition_id OR NEW.affectee_par <> OLD.affectee_par OR NEW.affectee_le <> OLD.affectee_le THEN
        RAISE EXCEPTION 'ent_dis_retenue_affectation : séance et punition sont fixes (reporter = terminer et affecter)' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_retenue_affectation_garde_trg ON public.ent_dis_retenue_affectation;
CREATE TRIGGER ent_dis_retenue_affectation_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_retenue_affectation
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_retenue_affectation_garde();

-- ── Exclusion ponctuelle de cours (DIS-148 à DIS-150, §8.5) ──────────────────────────────────────────────────
-- La punition (nature `exclusion_cours`) et la ligne d'appel du socle 12 (« localisé, vie scolaire », jamais
-- absent, R-DS19) sont écrites dans la même transaction. L'arrivée à la vie scolaire est confirmée une fois ; le
-- rapport écrit du professeur est un texte INTERNE, rendu une fois.
CREATE TABLE IF NOT EXISTS public.ent_dis_exclusion_cours (
    punition_id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    appel_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    exclu_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    accompagne_par TEXT NOT NULL DEFAULT 'seul' CHECK (accompagne_par IN ('seul', 'delegue', 'adulte')),
    arrivee_le TIMESTAMPTZ,
    arrivee_par UUID,
    rapport_texte TEXT CHECK (rapport_texte IS NULL OR char_length(btrim(rapport_texte)) BETWEEN 1 AND 4000),
    rapport_controle TEXT CHECK (rapport_controle IS NULL OR rapport_controle IN ('ok', 'averti')),
    rapport_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_exclusion_cours_etab_id_uq UNIQUE (etablissement_id, punition_id),
    CONSTRAINT ent_dis_exclusion_cours_appel_eleve_uq UNIQUE (etablissement_id, appel_id, eleve_id),
    CONSTRAINT ent_dis_exclusion_cours_arrivee_chk CHECK ((arrivee_le IS NULL) = (arrivee_par IS NULL)),
    CONSTRAINT ent_dis_exclusion_cours_rapport_chk CHECK ((rapport_le IS NULL) = (rapport_texte IS NULL)
        AND (rapport_le IS NULL) = (rapport_controle IS NULL)),
    CONSTRAINT ent_dis_exclusion_cours_punition_fk FOREIGN KEY (etablissement_id, punition_id)
        REFERENCES public.ent_dis_punition (etablissement_id, id),
    CONSTRAINT ent_dis_exclusion_cours_appel_fk FOREIGN KEY (etablissement_id, appel_id)
        REFERENCES public.ent_appel (etablissement_id, id),
    CONSTRAINT ent_dis_exclusion_cours_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_exclusion_cours_jour_idx ON public.ent_dis_exclusion_cours (etablissement_id, exclu_le);
CREATE OR REPLACE FUNCTION public.ent_dis_exclusion_cours_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_exclusion_cours : une exclusion de cours ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF (NEW.punition_id, NEW.etablissement_id, NEW.appel_id, NEW.exclu_le, NEW.arrivee_le, NEW.rapport_le)
           IS NOT DISTINCT FROM (OLD.punition_id, OLD.etablissement_id, OLD.appel_id, OLD.exclu_le, OLD.arrivee_le,
                                 OLD.rapport_le) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_exclusion_cours : l''élève ne change que par une fusion de fiches' USING ERRCODE = '23514';
    END IF;
    IF NEW.punition_id <> OLD.punition_id OR NEW.etablissement_id <> OLD.etablissement_id
       OR NEW.appel_id <> OLD.appel_id OR NEW.exclu_le <> OLD.exclu_le OR NEW.accompagne_par <> OLD.accompagne_par
       OR (OLD.arrivee_le IS NOT NULL AND NEW.arrivee_le IS DISTINCT FROM OLD.arrivee_le)
       OR (OLD.rapport_le IS NOT NULL AND (NEW.rapport_le IS DISTINCT FROM OLD.rapport_le
                                           OR NEW.rapport_texte IS DISTINCT FROM OLD.rapport_texte)) THEN
        RAISE EXCEPTION 'ent_dis_exclusion_cours : arrivée et rapport ne s''écrivent qu''une fois' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_exclusion_cours_garde_trg ON public.ent_dis_exclusion_cours;
CREATE TRIGGER ent_dis_exclusion_cours_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_exclusion_cours
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_exclusion_cours_garde();

-- ── Confiscations (DIS-136, L511-5) ──────────────────────────────────────────────────────────────────────────
-- Une confiscation n'est pas une punition (§32.3 point 8) : une mesure tracée jusqu'à la remise de l'objet.
CREATE TABLE IF NOT EXISTS public.ent_dis_confiscation (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    objet TEXT NOT NULL CHECK (objet IN ('telephone', 'ecouteurs', 'objet_dangereux', 'autre')),
    description TEXT CHECK (description IS NULL OR char_length(btrim(description)) BETWEEN 1 AND 200),
    incident_id UUID,
    remise_prevue TEXT NOT NULL DEFAULT 'eleve_fin_journee' CHECK (remise_prevue IN ('eleve_fin_journee', 'famille')),
    confisque_par UUID NOT NULL,
    confisque_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    rendu_a TEXT CHECK (rendu_a IS NULL OR rendu_a IN ('eleve', 'famille')),
    rendu_par UUID,
    rendu_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_confiscation_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_confiscation_autre_chk CHECK (objet NOT IN ('autre', 'objet_dangereux') OR description IS NOT NULL),
    CONSTRAINT ent_dis_confiscation_rendu_chk CHECK ((rendu_le IS NULL) = (rendu_par IS NULL)
        AND (rendu_le IS NULL) = (rendu_a IS NULL)),
    CONSTRAINT ent_dis_confiscation_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_confiscation_incident_fk FOREIGN KEY (etablissement_id, incident_id)
        REFERENCES public.ent_dis_incident (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_confiscation_non_rendue_idx ON public.ent_dis_confiscation (etablissement_id, confisque_le)
    WHERE rendu_le IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_confiscation_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_confiscation : une confiscation ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF (NEW.id, NEW.etablissement_id, NEW.objet, NEW.confisque_le, NEW.rendu_le)
           IS NOT DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.objet, OLD.confisque_le, OLD.rendu_le) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_confiscation : l''élève ne change que par une fusion de fiches' USING ERRCODE = '23514';
    END IF;
    IF OLD.rendu_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_confiscation : objet déjà rendu' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.objet <> OLD.objet
       OR NEW.confisque_par <> OLD.confisque_par OR NEW.confisque_le <> OLD.confisque_le THEN
        RAISE EXCEPTION 'ent_dis_confiscation : objet, auteur et date sont fixes' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_confiscation_garde_trg ON public.ent_dis_confiscation;
CREATE TRIGGER ent_dis_confiscation_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_confiscation
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_confiscation_garde();

-- ── Contestation d'une punition (DIS-292) ────────────────────────────────────────────────────────────────────
-- Par un parent qui a la vie scolaire ; vers la direction ; réponse motivée avant l'échéance (RG-34). Une seule
-- contestation ouverte par punition ; la réponse s'écrit une fois.
CREATE TABLE IF NOT EXISTS public.ent_dis_punition_contestation (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    punition_id UUID NOT NULL,
    formee_par UUID NOT NULL,
    texte TEXT NOT NULL CHECK (char_length(btrim(texte)) BETWEEN 1 AND 2000),
    recue_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    echeance DATE NOT NULL,
    issue TEXT CHECK (issue IS NULL OR issue IN ('maintenue', 'annulee', 'levee')),
    reponse TEXT CHECK (reponse IS NULL OR char_length(btrim(reponse)) BETWEEN 1 AND 2000),
    repondu_par UUID,
    repondu_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_punition_contestation_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_punition_contestation_reponse_chk CHECK ((repondu_le IS NULL) = (issue IS NULL)
        AND (repondu_le IS NULL) = (reponse IS NULL) AND (repondu_le IS NULL) = (repondu_par IS NULL)),
    CONSTRAINT ent_dis_punition_contestation_punition_fk FOREIGN KEY (etablissement_id, punition_id)
        REFERENCES public.ent_dis_punition (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_punition_contestation_ouverte_uq ON public.ent_dis_punition_contestation
    (etablissement_id, punition_id) WHERE repondu_le IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_punition_contestation_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' OR OLD.repondu_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_punition_contestation : une contestation répondue ne change plus' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.punition_id <> OLD.punition_id
       OR NEW.formee_par <> OLD.formee_par OR NEW.texte <> OLD.texte OR NEW.recue_le <> OLD.recue_le
       OR NEW.echeance <> OLD.echeance THEN
        RAISE EXCEPTION 'ent_dis_punition_contestation : la contestation est fixe' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_punition_contestation_garde_trg ON public.ent_dis_punition_contestation;
CREATE TRIGGER ent_dis_punition_contestation_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_punition_contestation
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_punition_contestation_garde();

SELECT ent_rls_poser(ARRAY['ent_dis_punition_type', 'ent_dis_punition', 'ent_dis_retenue_gabarit',
                           'ent_dis_retenue_seance', 'ent_dis_retenue_affectation', 'ent_dis_exclusion_cours',
                           'ent_dis_confiscation', 'ent_dis_punition_contestation']);
