-- 2266 — Socle 13, lot D4 « exécution » (`13_DISCIPLINE.md` §8.9, §10, §6.3, §19.1 DIS-104, §19.5 DIS-180 à
-- DIS-186, §25 « Exécution », §27.1). Annuaire des structures partenaires (R511-13 II), mesures de responsabilisation
-- (sanction 3° ou alternative, convention, accord, heures <= 20, attestation), mesures alternatives à l'exclusion
-- (engagement signé, issue, effacement propre, R511-13 III), révocations de sursis (décision nouvelle après une autre
-- procédure, R-DS13), ÉTATS ATTENDUS publiés aux autres socles (port `etat_attendu` : appel 12, accueil 14, cahier de
-- textes 20, évaluations 21, restauration 40, internat 41), sans motif.
-- Élargit aussi deux listes du socle 12 (situations d'assiduité et lieu d'une ligne d'appel) pour l'exclusion
-- temporaire : l'appel ne compte jamais absent un élève exclu (R-DS19).
-- Additive et rejouable (E8) ; à la fin de `migrate.rs` (règle 38) ; aucune colonne JSON (D-036) ; clés étrangères
-- composites (E2) ; textes bornés ; aucun DELETE d'un objet à historique (E6) ; RLS par `ent_rls_poser` ; fonctions
-- avec `search_path` fixé et relations qualifiées `public.`.

-- `NOT VALID` (comme en 2264 et 2265) : rejouée après des lots plus récents, une migration qui élargit cette liste ne
-- doit pas échouer sur leurs lignes.
ALTER TABLE public.ent_dis_journal DROP CONSTRAINT IF EXISTS ent_dis_journal_objet_type_chk;
ALTER TABLE public.ent_dis_journal ADD CONSTRAINT ent_dis_journal_objet_type_chk CHECK (objet_type IN ('profil',
    'categorie', 'observation', 'incident', 'implique', 'suite', 'piece', 'rapport', 'texte_famille', 'punition',
    'procedure', 'sanction', 'punition_type', 'retenue_gabarit', 'retenue_seance', 'retenue_affectation',
    'exclusion_cours', 'confiscation', 'contestation', 'destinataire', 'piece_procedure', 'exemplaire', 'defense',
    'mesure_conservatoire', 'demande_procedure', 'demande_saisine', 'bordereau', 'eleve',
    'structure', 'responsabilisation', 'alternative', 'revocation', 'etat_attendu', 'suspension_acces',
    'accueil_exclusion', 'remise_eleve')) NOT VALID;

-- ── Socle 12 : l'exclusion temporaire pré-remplit l'appel (« exclu », jamais absent) ──────────────────────────
-- Nature `exclusion_temporaire` (exclusion de l'établissement, mesure conservatoire, suspension de l'accès) ; lieu de
-- ligne `exclu`. L'exclusion de la classe garde la nature existante `exclusion_inclusion` (« à la vie scolaire »).
ALTER TABLE public.ent_asd_situation DROP CONSTRAINT IF EXISTS ent_asd_situation_nature_check;
ALTER TABLE public.ent_asd_situation ADD CONSTRAINT ent_asd_situation_nature_check CHECK (nature IN (
    'declaration', 'dispense_presence', 'localisation', 'sortie', 'pfmp', 'examen', 'mission',
    'exclusion_inclusion', 'mobilite', 'autorisation', 'sortie_anticipee', 'retard_annonce',
    'exclusion_cours', 'prise_en_charge_exterieure', 'exclusion_temporaire')) NOT VALID;
ALTER TABLE public.ent_appel_ligne DROP CONSTRAINT IF EXISTS ent_appel_ligne_lieu_chk;
ALTER TABLE public.ent_appel_ligne ADD CONSTRAINT ent_appel_ligne_lieu_chk CHECK (
    lieu_code IS NULL OR (etat IN ('localise', 'attendu_ailleurs') AND
        lieu_code IN ('infirmerie', 'vie_scolaire', 'cdi', 'entretien', 'autre_activite', 'sortie', 'examen',
                      'instance', 'dispense', 'stage', 'prise_en_charge_exterieure', 'exclu'))) NOT VALID;

-- ── Annuaire des structures partenaires (DIS-104, RG-03) ──────────────────────────────────────────────────────
-- Coordonnées PROFESSIONNELLES seulement. Une structure se retire de l'annuaire, elle ne se supprime pas.
CREATE TABLE IF NOT EXISTS public.ent_dis_structure (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    nom TEXT NOT NULL CHECK (char_length(btrim(nom)) BETWEEN 1 AND 120),
    nature TEXT NOT NULL CHECK (nature IN ('etablissement_scolaire', 'association', 'collectivite',
        'groupement_public', 'administration_etat')),
    contact_professionnel TEXT CHECK (contact_professionnel IS NULL
        OR char_length(btrim(contact_professionnel)) BETWEEN 1 AND 200),
    actif BOOLEAN NOT NULL DEFAULT true,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_structure_etab_id_uq UNIQUE (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_structure_nom_uq ON public.ent_dis_structure
    (etablissement_id, lower(btrim(nom))) WHERE actif;
CREATE OR REPLACE FUNCTION public.ent_dis_structure_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_structure : une structure se retire de l''annuaire, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.cree_par <> OLD.cree_par
       OR NEW.cree_le <> OLD.cree_le THEN
        RAISE EXCEPTION 'ent_dis_structure : identité fixe' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_structure_garde_trg ON public.ent_dis_structure;
CREATE TRIGGER ent_dis_structure_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_structure
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_structure_garde();

-- ── Mesure alternative à une exclusion (R511-13 III, RG-04, DIS-184) ──────────────────────────────────────────
-- Une par sanction (proposée à la décision, `alternative_proposee`). Acceptée = engagement SIGNÉ de l'élève (et de ses
-- représentants s'il est mineur) ; respectée : la mesure seule est inscrite, effacée à la fin de l'année scolaire
-- suivante (`efface_prevu_le`, appliqué à la sanction) ; refusée ou non respectée : l'exclusion s'exécute.
CREATE TABLE IF NOT EXISTS public.ent_dis_alternative (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    sanction_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    issue TEXT NOT NULL DEFAULT 'proposee' CHECK (issue IN ('proposee', 'acceptee', 'refusee', 'respectee',
        'non_respectee')),
    engagement_signe_le DATE,
    engagement_signe_par TEXT CHECK (engagement_signe_par IS NULL OR engagement_signe_par IN ('eleve',
        'eleve_et_representants')),
    issue_motif TEXT CHECK (issue_motif IS NULL OR char_length(btrim(issue_motif)) BETWEEN 1 AND 4000),
    issue_par UUID,
    issue_le TIMESTAMPTZ,
    efface_prevu_le DATE,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_alternative_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_alternative_sanction_uq UNIQUE (etablissement_id, sanction_id),
    CONSTRAINT ent_dis_alternative_engagement_chk CHECK ((engagement_signe_le IS NULL) = (engagement_signe_par IS NULL)
        AND (issue NOT IN ('acceptee', 'respectee', 'non_respectee') OR engagement_signe_le IS NOT NULL)),
    CONSTRAINT ent_dis_alternative_issue_chk CHECK ((issue = 'proposee') = (issue_le IS NULL)
        AND (issue_le IS NULL) = (issue_par IS NULL)
        AND (issue NOT IN ('refusee', 'non_respectee') OR issue_motif IS NOT NULL)),
    CONSTRAINT ent_dis_alternative_efface_chk CHECK ((issue = 'respectee') = (efface_prevu_le IS NOT NULL)),
    CONSTRAINT ent_dis_alternative_sanction_fk FOREIGN KEY (etablissement_id, sanction_id)
        REFERENCES public.ent_dis_sanction (etablissement_id, id),
    CONSTRAINT ent_dis_alternative_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE OR REPLACE FUNCTION public.ent_dis_alternative_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_alternative : une mesure alternative ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_alternative : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    -- Effacement R511-13 IV (R-DS25) : seul le motif de l'issue est réécrit.
    IF NEW.issue_motif = public.ent_dis_texte_efface()
       AND (to_jsonb(NEW) - 'issue_motif' - 'modifie_le') = (to_jsonb(OLD) - 'issue_motif' - 'modifie_le') THEN
        NEW.modifie_le := now();
        RETURN NEW;
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.sanction_id <> OLD.sanction_id
       OR NEW.cree_par <> OLD.cree_par OR NEW.cree_le <> OLD.cree_le THEN
        RAISE EXCEPTION 'ent_dis_alternative : identité fixe' USING ERRCODE = '23514';
    END IF;
    IF OLD.issue IN ('refusee', 'respectee', 'non_respectee') THEN
        RAISE EXCEPTION 'ent_dis_alternative : issue définitive' USING ERRCODE = '23514';
    END IF;
    IF NOT ((OLD.issue = NEW.issue)
            OR (OLD.issue = 'proposee' AND NEW.issue IN ('acceptee', 'refusee'))
            OR (OLD.issue = 'acceptee' AND NEW.issue IN ('respectee', 'non_respectee'))) THEN
        RAISE EXCEPTION 'ent_dis_alternative : transition interdite' USING ERRCODE = '23514';
    END IF;
    IF OLD.engagement_signe_le IS NOT NULL AND (NEW.engagement_signe_le IS DISTINCT FROM OLD.engagement_signe_le
       OR NEW.engagement_signe_par IS DISTINCT FROM OLD.engagement_signe_par) THEN
        RAISE EXCEPTION 'ent_dis_alternative : engagement figé' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_alternative_garde_trg ON public.ent_dis_alternative;
CREATE TRIGGER ent_dis_alternative_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_alternative
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_alternative_garde();

-- ── Mesure de responsabilisation (R511-13 II, §10, DIS-183) ───────────────────────────────────────────────────
-- Pour une sanction 3° (`origine = 'sanction'`) ou une mesure alternative (`origine = 'alternative'`). Dans
-- l'établissement (`structure_id` NULL) ou dans une structure partenaire liée par CONVENTION ; ACCORD de l'élève (et de
-- ses représentants s'il est mineur) quand elle s'exécute en dehors du temps scolaire. Heures <= 20, pointées
-- (`ent_dis_responsabilisation_heure`), jamais au-delà des heures prévues. Une seule mesure ACTIVE par sanction.
CREATE TABLE IF NOT EXISTS public.ent_dis_responsabilisation (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    sanction_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    origine TEXT NOT NULL CHECK (origine IN ('sanction', 'alternative')),
    alternative_id UUID,
    structure_id UUID,
    activite TEXT NOT NULL CHECK (char_length(btrim(activite)) BETWEEN 1 AND 300),
    lieu TEXT CHECK (lieu IS NULL OR char_length(btrim(lieu)) BETWEEN 1 AND 120),
    referent_user_id UUID,
    hors_temps_scolaire BOOLEAN NOT NULL,
    accord_recueilli_le DATE,
    accord_par TEXT CHECK (accord_par IS NULL OR accord_par IN ('eleve', 'eleve_et_representants')),
    convention_signee_le DATE,
    heures_prevues SMALLINT NOT NULL CHECK (heures_prevues BETWEEN 1 AND 20),
    heures_realisees SMALLINT NOT NULL DEFAULT 0 CHECK (heures_realisees BETWEEN 0 AND 20),
    debut DATE NOT NULL,
    fin DATE NOT NULL,
    attestation_recue_le DATE,
    etat TEXT NOT NULL DEFAULT 'prevue' CHECK (etat IN ('prevue', 'en_cours', 'realisee', 'non_realisee', 'annulee')),
    etat_motif TEXT CHECK (etat_motif IS NULL OR char_length(btrim(etat_motif)) BETWEEN 1 AND 1000),
    etat_par UUID,
    etat_le TIMESTAMPTZ,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_responsabilisation_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_responsabilisation_dates_chk CHECK (fin >= debut),
    CONSTRAINT ent_dis_responsabilisation_heures_chk CHECK (heures_realisees <= heures_prevues),
    CONSTRAINT ent_dis_responsabilisation_origine_chk CHECK ((origine = 'alternative') = (alternative_id IS NOT NULL)),
    CONSTRAINT ent_dis_responsabilisation_accord_chk CHECK ((accord_recueilli_le IS NULL) = (accord_par IS NULL)),
    -- Une mesure commencée a réuni ses conditions (R511-13 II) : accord hors temps scolaire, convention en structure.
    CONSTRAINT ent_dis_responsabilisation_conditions_chk CHECK (etat IN ('prevue', 'annulee')
        OR ((NOT hors_temps_scolaire OR accord_recueilli_le IS NOT NULL)
            AND (structure_id IS NULL OR convention_signee_le IS NOT NULL))),
    CONSTRAINT ent_dis_responsabilisation_realisee_chk CHECK (etat <> 'realisee' OR heures_realisees = heures_prevues),
    CONSTRAINT ent_dis_responsabilisation_etat_chk CHECK ((etat IN ('prevue', 'en_cours')) = (etat_le IS NULL)
        AND (etat_le IS NULL) = (etat_par IS NULL)
        AND (etat NOT IN ('non_realisee', 'annulee') OR etat_motif IS NOT NULL)),
    CONSTRAINT ent_dis_responsabilisation_sanction_fk FOREIGN KEY (etablissement_id, sanction_id)
        REFERENCES public.ent_dis_sanction (etablissement_id, id),
    CONSTRAINT ent_dis_responsabilisation_alternative_fk FOREIGN KEY (etablissement_id, alternative_id)
        REFERENCES public.ent_dis_alternative (etablissement_id, id),
    CONSTRAINT ent_dis_responsabilisation_structure_fk FOREIGN KEY (etablissement_id, structure_id)
        REFERENCES public.ent_dis_structure (etablissement_id, id),
    CONSTRAINT ent_dis_responsabilisation_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_responsabilisation_active_uq ON public.ent_dis_responsabilisation
    (etablissement_id, sanction_id) WHERE etat IN ('prevue', 'en_cours');
CREATE INDEX IF NOT EXISTS ent_dis_responsabilisation_suivi_idx ON public.ent_dis_responsabilisation
    (etablissement_id, fin) WHERE etat IN ('prevue', 'en_cours');
CREATE OR REPLACE FUNCTION public.ent_dis_responsabilisation_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_responsabilisation : une mesure s''annule, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_responsabilisation : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    -- Effacement R511-13 IV (R-DS25) : activité, lieu et motif d'état réécrits, rien d'autre.
    IF NEW.activite = public.ent_dis_texte_efface()
       AND (to_jsonb(NEW) - 'activite' - 'lieu' - 'etat_motif' - 'modifie_le')
           = (to_jsonb(OLD) - 'activite' - 'lieu' - 'etat_motif' - 'modifie_le') THEN
        NEW.modifie_le := now();
        RETURN NEW;
    END IF;
    IF OLD.etat IN ('realisee', 'non_realisee', 'annulee') THEN
        RAISE EXCEPTION 'ent_dis_responsabilisation : mesure close' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.sanction_id <> OLD.sanction_id
       OR NEW.origine <> OLD.origine OR NEW.alternative_id IS DISTINCT FROM OLD.alternative_id
       OR NEW.cree_par <> OLD.cree_par OR NEW.cree_le <> OLD.cree_le THEN
        RAISE EXCEPTION 'ent_dis_responsabilisation : identité fixe' USING ERRCODE = '23514';
    END IF;
    -- Une mesure commencée garde son cadre : structure, temps, heures prévues ; les heures réalisées ne baissent pas.
    IF OLD.etat = 'en_cours' AND (NEW.structure_id IS DISTINCT FROM OLD.structure_id
       OR NEW.hors_temps_scolaire <> OLD.hors_temps_scolaire OR NEW.heures_prevues <> OLD.heures_prevues) THEN
        RAISE EXCEPTION 'ent_dis_responsabilisation : mesure commencée, cadre figé' USING ERRCODE = '23514';
    END IF;
    IF NEW.heures_realisees < OLD.heures_realisees THEN
        RAISE EXCEPTION 'ent_dis_responsabilisation : les heures réalisées ne baissent pas' USING ERRCODE = '23514';
    END IF;
    IF (OLD.accord_recueilli_le IS NOT NULL AND NEW.accord_recueilli_le IS DISTINCT FROM OLD.accord_recueilli_le)
       OR (OLD.convention_signee_le IS NOT NULL AND NEW.convention_signee_le IS DISTINCT FROM OLD.convention_signee_le)
       OR (OLD.attestation_recue_le IS NOT NULL AND NEW.attestation_recue_le IS DISTINCT FROM OLD.attestation_recue_le) THEN
        RAISE EXCEPTION 'ent_dis_responsabilisation : accord, convention et attestation figés' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_responsabilisation_garde_trg ON public.ent_dis_responsabilisation;
CREATE TRIGGER ent_dis_responsabilisation_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_responsabilisation
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_responsabilisation_garde();

-- Heures réalisées, pointées par séance (ajout seul) : qui a constaté, quand, combien.
CREATE TABLE IF NOT EXISTS public.ent_dis_responsabilisation_heure (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    responsabilisation_id UUID NOT NULL,
    jour DATE NOT NULL,
    heures SMALLINT NOT NULL CHECK (heures BETWEEN 1 AND 20),
    constate_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_responsabilisation_heure_mesure_fk FOREIGN KEY (etablissement_id, responsabilisation_id)
        REFERENCES public.ent_dis_responsabilisation (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_responsabilisation_heure_idx ON public.ent_dis_responsabilisation_heure
    (etablissement_id, responsabilisation_id, jour);
-- Garde d'ajout seul : `ent_dis_ajout_seul()` (2262).
DROP TRIGGER IF EXISTS ent_dis_responsabilisation_heure_garde_trg ON public.ent_dis_responsabilisation_heure;
CREATE TRIGGER ent_dis_responsabilisation_heure_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_responsabilisation_heure
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_ajout_seul();

-- ── Révocation d'un sursis (R511-13-1, R-DS13, DIS-185) ──────────────────────────────────────────────────────
-- Décision NOUVELLE, après une AUTRE procédure, pour des faits passibles d'un niveau égal ou supérieur ; seule ou avec
-- la nouvelle sanction. Une révocation par sanction ; elle ne s'annule qu'avec la nouvelle procédure (lot D5, recours).
CREATE TABLE IF NOT EXISTS public.ent_dis_sursis_revocation (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    sanction_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    procedure_id UUID NOT NULL,
    nouvelle_sanction_id UUID,
    niveau_nouveaux_faits TEXT NOT NULL CHECK (niveau_nouveaux_faits IN ('avertissement', 'blame', 'responsabilisation',
        'exclusion_classe', 'exclusion_etablissement', 'exclusion_service', 'exclusion_definitive',
        'exclusion_definitive_service')),
    faits_le DATE NOT NULL,
    jours_revoques SMALLINT CHECK (jours_revoques BETWEEN 1 AND 8),
    debut DATE,
    motivation TEXT NOT NULL CHECK (char_length(btrim(motivation)) BETWEEN 20 AND 4000
        OR motivation = 'Contenu effacé (R511-13 IV).'),
    decidee_par UUID NOT NULL,
    decidee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    annulee_le TIMESTAMPTZ,
    annulee_motif TEXT CHECK (annulee_motif IS NULL OR char_length(btrim(annulee_motif)) BETWEEN 1 AND 1000),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_sursis_revocation_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_sursis_revocation_jours_chk CHECK ((jours_revoques IS NULL) = (debut IS NULL)),
    CONSTRAINT ent_dis_sursis_revocation_annulee_chk CHECK ((annulee_le IS NULL) = (annulee_motif IS NULL)),
    CONSTRAINT ent_dis_sursis_revocation_sanction_fk FOREIGN KEY (etablissement_id, sanction_id)
        REFERENCES public.ent_dis_sanction (etablissement_id, id),
    CONSTRAINT ent_dis_sursis_revocation_nouvelle_fk FOREIGN KEY (etablissement_id, nouvelle_sanction_id)
        REFERENCES public.ent_dis_sanction (etablissement_id, id),
    CONSTRAINT ent_dis_sursis_revocation_proc_fk FOREIGN KEY (etablissement_id, procedure_id)
        REFERENCES public.ent_dis_procedure (etablissement_id, id),
    CONSTRAINT ent_dis_sursis_revocation_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_sursis_revocation_active_uq ON public.ent_dis_sursis_revocation
    (etablissement_id, sanction_id) WHERE annulee_le IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_sursis_revocation_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_sursis_revocation : une révocation ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_sursis_revocation : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    IF OLD.annulee_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_sursis_revocation : révocation annulée' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.sanction_id, NEW.procedure_id, NEW.nouvelle_sanction_id,
        NEW.niveau_nouveaux_faits, NEW.faits_le, NEW.jours_revoques, NEW.debut, NEW.decidee_par, NEW.decidee_le,
        NEW.cree_le)
       IS DISTINCT FROM
       (OLD.id, OLD.etablissement_id, OLD.sanction_id, OLD.procedure_id, OLD.nouvelle_sanction_id,
        OLD.niveau_nouveaux_faits, OLD.faits_le, OLD.jours_revoques, OLD.debut, OLD.decidee_par, OLD.decidee_le,
        OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_sursis_revocation : décision figée' USING ERRCODE = '23514';
    END IF;
    IF NEW.motivation IS DISTINCT FROM OLD.motivation AND NEW.motivation <> public.ent_dis_texte_efface() THEN
        RAISE EXCEPTION 'ent_dis_sursis_revocation : motivation figée' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_sursis_revocation_garde_trg ON public.ent_dis_sursis_revocation;
CREATE TRIGGER ent_dis_sursis_revocation_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_sursis_revocation
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_sursis_revocation_garde();

-- ── États attendus (port `etat_attendu`, §6.3, R-DS19, DIS-180) ─────────────────────────────────────────────
-- Ce que les autres socles doivent savoir d'un élève un jour donné, SANS MOTIF : exclu de l'établissement, accueilli
-- hors de la classe, exclu d'un service annexe, sous mesure conservatoire, accès suspendu. Recalculés depuis leurs
-- sources (sanction notifiée et ses jours d'exécution, mesure conservatoire active, suspension de l'accès) ; un état
-- périmé s'annule, il ne s'efface pas. `situation_id` : la situation d'assiduité qui pré-remplit l'appel (socle 12) ;
-- `continuite_id` : la continuité ouverte dans le cahier de textes pour le travail (socle 20).
CREATE TABLE IF NOT EXISTS public.ent_dis_etat_attendu (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    source_type TEXT NOT NULL CHECK (source_type IN ('sanction', 'mesure_conservatoire', 'suspension_acces')),
    source_id UUID NOT NULL,
    etat TEXT NOT NULL CHECK (etat IN ('exclu_etablissement', 'exclu_classe', 'exclu_service', 'mesure_conservatoire',
        'acces_suspendu')),
    service TEXT CHECK (service IS NULL OR service IN ('demi_pension', 'internat', 'autre')),
    debut DATE NOT NULL,
    fin DATE NOT NULL,
    situation_id UUID,
    continuite_id UUID,
    annule_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_etat_attendu_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_etat_attendu_dates_chk CHECK (fin >= debut),
    CONSTRAINT ent_dis_etat_attendu_service_chk CHECK ((etat = 'exclu_service') = (service IS NOT NULL)),
    CONSTRAINT ent_dis_etat_attendu_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_etat_attendu_situation_fk FOREIGN KEY (etablissement_id, situation_id)
        REFERENCES public.ent_asd_situation (etablissement_id, id),
    CONSTRAINT ent_dis_etat_attendu_continuite_fk FOREIGN KEY (etablissement_id, continuite_id)
        REFERENCES public.ent_cdt_continuite (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_etat_attendu_actif_uq ON public.ent_dis_etat_attendu
    (etablissement_id, source_type, source_id, debut) WHERE annule_le IS NULL;
CREATE INDEX IF NOT EXISTS ent_dis_etat_attendu_jour_idx ON public.ent_dis_etat_attendu
    (etablissement_id, debut, fin) WHERE annule_le IS NULL;
CREATE INDEX IF NOT EXISTS ent_dis_etat_attendu_eleve_idx ON public.ent_dis_etat_attendu
    (etablissement_id, eleve_id) WHERE annule_le IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_etat_attendu_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_etat_attendu : un état attendu s''annule, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_etat_attendu : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    IF OLD.annule_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_etat_attendu : état annulé' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.source_type, NEW.source_id, NEW.etat, NEW.service, NEW.debut, NEW.fin,
        NEW.cree_le)
       IS DISTINCT FROM
       (OLD.id, OLD.etablissement_id, OLD.source_type, OLD.source_id, OLD.etat, OLD.service, OLD.debut, OLD.fin,
        OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_etat_attendu : un état change en s''annulant et en se republiant' USING ERRCODE = '23514';
    END IF;
    IF (OLD.situation_id IS NOT NULL AND NEW.situation_id IS DISTINCT FROM OLD.situation_id)
       OR (OLD.continuite_id IS NOT NULL AND NEW.continuite_id IS DISTINCT FROM OLD.continuite_id) THEN
        RAISE EXCEPTION 'ent_dis_etat_attendu : liens figés' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_etat_attendu_garde_trg ON public.ent_dis_etat_attendu;
CREATE TRIGGER ent_dis_etat_attendu_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_etat_attendu
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_etat_attendu_garde();

-- Lecture publiée du port `etat_attendu` (§6.3) pour les socles 12, 14, 20, 21, 40, 41 : états actifs d'un jour, sans
-- motif ni source. Sous RLS de l'appelant (SECURITY INVOKER).
CREATE OR REPLACE FUNCTION public.ent_dis_etats_attendus(p_etab uuid, p_jour date)
RETURNS TABLE (eleve_id uuid, etat text, service text, acces_interdit boolean)
LANGUAGE sql STABLE
SET search_path = pg_catalog, public, pg_temp
AS $$
    SELECT DISTINCT e.eleve_id, e.etat, e.service,
           e.etat IN ('exclu_etablissement', 'mesure_conservatoire', 'acces_suspendu')
      FROM public.ent_dis_etat_attendu e
     WHERE e.etablissement_id = p_etab AND e.annule_le IS NULL AND e.debut <= p_jour AND e.fin >= p_jour
$$;

-- ── Sanction : effacement propre d'une mesure alternative respectée (R511-13 III) ───────────────────────────────
-- La garde de 2265 fige la décision ; elle admet désormais UNE réécriture : avancer `efface_prevu_le` à la date de la
-- mesure alternative respectée de cette sanction (fin de l'année scolaire suivante), jamais la reculer.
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
        NEW.efface_regle, NEW.cree_le)
       IS DISTINCT FROM
       (OLD.id, OLD.etablissement_id, OLD.numero, OLD.procedure_id, OLD.categorie, OLD.service, OLD.duree_jours,
        OLD.debut, OLD.fin, OLD.heures_responsabilisation, OLD.sursis, OLD.sursis_jours, OLD.revocable_jusqu_au,
        OLD.alternative_proposee, OLD.prononcee_par_instance, OLD.prononcee_par, OLD.prononcee_le, OLD.decision_le,
        OLD.efface_regle, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_sanction : décision figée (une erreur s''annule et se redécide)' USING ERRCODE = '23514';
    END IF;
    IF NEW.efface_prevu_le IS DISTINCT FROM OLD.efface_prevu_le THEN
        IF NOT (NEW.efface_prevu_le IS NOT NULL AND OLD.efface_prevu_le IS NOT NULL
                AND NEW.efface_prevu_le < OLD.efface_prevu_le
                AND EXISTS (SELECT 1 FROM public.ent_dis_alternative a
                             WHERE a.etablissement_id = NEW.etablissement_id AND a.sanction_id = NEW.id
                               AND a.issue = 'respectee' AND a.efface_prevu_le = NEW.efface_prevu_le)) THEN
            RAISE EXCEPTION 'ent_dis_sanction : date d''effacement figée (sauf mesure alternative respectée)' USING ERRCODE = '23514';
        END IF;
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

SELECT ent_rls_poser(ARRAY['ent_dis_structure', 'ent_dis_alternative', 'ent_dis_responsabilisation',
                           'ent_dis_responsabilisation_heure', 'ent_dis_sursis_revocation', 'ent_dis_etat_attendu']);
