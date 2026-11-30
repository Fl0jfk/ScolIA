-- 2269 — Socle 13, lot D7 « effacement, gel, archives, droits » (`13_DISCIPLINE.md` §9.3, §17.3 CD-44 à CD-53,
-- §19.7 DIS-222 à DIS-228, §19.10 DIS-265, DIS-275, §21.3, §25 « Effacement, gel, reprise », §32.5 DIS-316, DIS-317,
-- DIS-320) : gel d'un dossier (l'effacement est reporté), demande d'effacement au changement d'établissement (deux
-- mois, le silence vaut acceptation), terme de la scolarité dans le second degré, archive CHIFFRÉE des textes effacés
-- et son sort final, contestation des faits jointe par la famille, purge à durée des observations et des punitions.
-- Additive et rejouable (E8) ; à la fin de `migrate.rs` (règle 38) ; aucune colonne JSON (D-036) ; clés étrangères
-- composites (E2) ; aucun DELETE d'un objet à historique (E6) ; RLS par `ent_rls_poser` ; fonctions avec
-- `search_path` fixé et relations qualifiées `public.`.

-- ── Journal du socle : types d'objet du lot (NOT VALID, comme en 2264 à 2266) ───────────────────────────────────
ALTER TABLE public.ent_dis_journal DROP CONSTRAINT IF EXISTS ent_dis_journal_objet_type_chk;
ALTER TABLE public.ent_dis_journal ADD CONSTRAINT ent_dis_journal_objet_type_chk CHECK (objet_type IN ('profil',
    'categorie', 'observation', 'incident', 'implique', 'suite', 'piece', 'rapport', 'texte_famille', 'punition',
    'procedure', 'sanction', 'punition_type', 'retenue_gabarit', 'retenue_seance', 'retenue_affectation',
    'exclusion_cours', 'confiscation', 'contestation', 'destinataire', 'piece_procedure', 'exemplaire', 'defense',
    'mesure_conservatoire', 'demande_procedure', 'demande_saisine', 'bordereau', 'eleve',
    'structure', 'responsabilisation', 'alternative', 'revocation', 'etat_attendu', 'suspension_acces',
    'accueil_exclusion', 'remise_eleve',
    'gel', 'demande_effacement', 'fin_scolarite', 'archive', 'contestation_faits', 'purge')) NOT VALID;

-- ── Registre des effacements (719) : motifs du lot ─────────────────────────────────────────────────────────────
-- Toujours sans texte ni catégorie (contre-revue M9 de D0) : identifiant, échéance, motif codé, instant.
ALTER TABLE public.ent_dis_effacement DROP CONSTRAINT IF EXISTS ent_dis_effacement_motif_chk;
ALTER TABLE public.ent_dis_effacement ADD CONSTRAINT ent_dis_effacement_motif_chk
    CHECK (motif IN ('delai_reglementaire', 'rejeu', 'demande', 'fin_scolarite')) NOT VALID;

-- Texte qui remplace un contenu purgé à l'échéance de sa durée de conservation (§21.3) : distinct de l'effacement
-- R511-13 IV, qui ne vise que les sanctions.
CREATE OR REPLACE FUNCTION public.ent_dis_texte_purge() RETURNS text
LANGUAGE sql IMMUTABLE
SET search_path = pg_catalog, public, pg_temp
AS $$ SELECT 'Contenu purgé (durée de conservation échue).'::text $$;

-- ── Gel d'un dossier (DIS-225, CD-48, CD-53) ─────────────────────────────────────────────────────────────────
-- Recours, contentieux, réquisition : tant qu'un gel tient, AUCUNE sanction de l'élève ne s'efface (ni à l'échéance,
-- ni sur demande, ni au terme de la scolarité) et aucun texte n'est purgé ; tout reprend à la levée, à la prochaine
-- passe de la tâche. Motivé ; revu au plus tard douze mois après le début (la revue se reporte, tracée) ; levé une fois.
CREATE TABLE IF NOT EXISTS public.ent_dis_gel (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    motif_code TEXT NOT NULL CHECK (motif_code IN ('recours', 'contentieux', 'requisition', 'autre')),
    reference TEXT CHECK (reference IS NULL OR char_length(btrim(reference)) BETWEEN 1 AND 120),
    motivation TEXT NOT NULL CHECK (char_length(btrim(motivation)) BETWEEN 20 AND 1000),
    debut DATE NOT NULL,
    revue_le DATE NOT NULL,
    pose_par UUID NOT NULL,
    pose_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    leve_le TIMESTAMPTZ,
    leve_par UUID,
    levee_motif TEXT CHECK (levee_motif IS NULL OR char_length(btrim(levee_motif)) BETWEEN 20 AND 1000),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_gel_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_gel_revue_chk CHECK (revue_le > debut),
    CONSTRAINT ent_dis_gel_levee_chk CHECK ((leve_le IS NULL) = (leve_par IS NULL)
        AND (leve_le IS NULL) = (levee_motif IS NULL)),
    CONSTRAINT ent_dis_gel_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_gel_actif_idx ON public.ent_dis_gel (etablissement_id, eleve_id) WHERE leve_le IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_gel_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_gel : un gel se lève, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_gel : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    IF OLD.leve_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_gel : gel levé' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.motif_code, NEW.reference, NEW.motivation, NEW.debut, NEW.pose_par,
        NEW.pose_le, NEW.cree_le)
       IS DISTINCT FROM
       (OLD.id, OLD.etablissement_id, OLD.motif_code, OLD.reference, OLD.motivation, OLD.debut, OLD.pose_par,
        OLD.pose_le, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_gel : décision figée (seules la revue et la levée changent)' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_gel_garde_trg ON public.ent_dis_gel;
CREATE TRIGGER ent_dis_gel_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_gel
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_gel_garde();

-- Un gel tient-il pour cet élève ? (lu par la tâche d'effacement et les purges)
CREATE OR REPLACE FUNCTION public.ent_dis_eleve_gele(p_etab uuid, p_eleve uuid) RETURNS boolean
LANGUAGE sql STABLE
SET search_path = pg_catalog, public, pg_temp
AS $$ SELECT EXISTS (SELECT 1 FROM public.ent_dis_gel g
                      WHERE g.etablissement_id = p_etab AND g.eleve_id = p_eleve AND g.leve_le IS NULL) $$;

-- ── Demande d'effacement au changement d'établissement (R511-13 IV, DIS-223, CD-47) ───────────────────────────
-- Par l'élève majeur ou un titulaire de l'autorité parentale (en ligne, ou saisie par la direction qui la reçoit par
-- écrit). Réponse due sous deux mois : le silence vaut acceptation (tâche quotidienne). L'exclusion définitive n'est
-- jamais visée. Une acceptation s'exécute dès qu'aucun gel ne tient. Une seule demande ouverte par élève.
CREATE TABLE IF NOT EXISTS public.ent_dis_demande_effacement (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    qualite TEXT NOT NULL CHECK (qualite IN ('eleve_majeur', 'titulaire')),
    demandeur_user_id UUID,
    saisie_par UUID NOT NULL,
    demandee_le DATE NOT NULL,
    nouvel_etablissement TEXT CHECK (nouvel_etablissement IS NULL
        OR char_length(btrim(nouvel_etablissement)) BETWEEN 1 AND 200),
    reponse_due_le DATE NOT NULL,
    decision TEXT CHECK (decision IS NULL OR decision IN ('acceptee', 'refusee', 'acceptee_silence')),
    decision_motif TEXT CHECK (decision_motif IS NULL OR char_length(btrim(decision_motif)) BETWEEN 20 AND 1000),
    decidee_par UUID,
    decidee_le TIMESTAMPTZ,
    executee_le TIMESTAMPTZ,
    sanctions_effacees SMALLINT,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_demande_effacement_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_demande_effacement_delai_chk CHECK (reponse_due_le > demandee_le),
    CONSTRAINT ent_dis_demande_effacement_decision_chk CHECK ((decision IS NULL) = (decidee_le IS NULL)),
    -- R-DS8 : un refus se motive ; une acceptation n'a pas de motif.
    CONSTRAINT ent_dis_demande_effacement_motif_chk CHECK ((decision_motif IS NULL OR decision = 'refusee')
        AND (decision IS DISTINCT FROM 'refusee' OR decision_motif IS NOT NULL)),
    -- Le silence n'a pas d'auteur ; une décision explicite en a un.
    CONSTRAINT ent_dis_demande_effacement_auteur_chk CHECK ((decidee_par IS NOT NULL)
        = (decision IS NOT NULL AND decision <> 'acceptee_silence')),
    CONSTRAINT ent_dis_demande_effacement_execution_chk CHECK (executee_le IS NULL
        OR decision IN ('acceptee', 'acceptee_silence')),
    CONSTRAINT ent_dis_demande_effacement_compte_chk CHECK ((executee_le IS NULL) = (sanctions_effacees IS NULL)),
    CONSTRAINT ent_dis_demande_effacement_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_demande_effacement_ouverte_uq
    ON public.ent_dis_demande_effacement (etablissement_id, eleve_id) WHERE decision IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_demande_effacement_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_demande_effacement : une demande se décide, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_demande_effacement : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.qualite, NEW.demandeur_user_id, NEW.saisie_par, NEW.demandee_le,
        NEW.nouvel_etablissement, NEW.reponse_due_le, NEW.cree_le)
       IS DISTINCT FROM
       (OLD.id, OLD.etablissement_id, OLD.qualite, OLD.demandeur_user_id, OLD.saisie_par, OLD.demandee_le,
        OLD.nouvel_etablissement, OLD.reponse_due_le, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_demande_effacement : demande figée' USING ERRCODE = '23514';
    END IF;
    IF OLD.decision IS NOT NULL AND (NEW.decision, NEW.decision_motif, NEW.decidee_par, NEW.decidee_le)
       IS DISTINCT FROM (OLD.decision, OLD.decision_motif, OLD.decidee_par, OLD.decidee_le) THEN
        RAISE EXCEPTION 'ent_dis_demande_effacement : décision figée' USING ERRCODE = '23514';
    END IF;
    IF OLD.executee_le IS NOT NULL AND (NEW.executee_le, NEW.sanctions_effacees)
       IS DISTINCT FROM (OLD.executee_le, OLD.sanctions_effacees) THEN
        RAISE EXCEPTION 'ent_dis_demande_effacement : exécution figée' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_demande_effacement_garde_trg ON public.ent_dis_demande_effacement;
CREATE TRIGGER ent_dis_demande_effacement_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_demande_effacement
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_demande_effacement_garde();

-- ── Terme de la scolarité dans le second degré (DIS-222, RG-05, CD-46) ─────────────────────────────────────────
-- Constaté par la direction (sortie sans poursuite dans le second degré) : TOUTES les sanctions s'effacent, exclusion
-- définitive comprise, dès qu'aucun gel ne tient. Une ligne par élève.
CREATE TABLE IF NOT EXISTS public.ent_dis_fin_scolarite (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    terme_le DATE NOT NULL,
    constatee_par UUID NOT NULL,
    constatee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    executee_le TIMESTAMPTZ,
    sanctions_effacees SMALLINT,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_fin_scolarite_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_fin_scolarite_eleve_uq UNIQUE (etablissement_id, eleve_id),
    CONSTRAINT ent_dis_fin_scolarite_compte_chk CHECK ((executee_le IS NULL) = (sanctions_effacees IS NULL)),
    CONSTRAINT ent_dis_fin_scolarite_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE OR REPLACE FUNCTION public.ent_dis_fin_scolarite_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_fin_scolarite : un constat ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_fin_scolarite : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.terme_le, NEW.constatee_par, NEW.constatee_le, NEW.cree_le)
       IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.terme_le, OLD.constatee_par, OLD.constatee_le, OLD.cree_le)
       OR (OLD.executee_le IS NOT NULL AND (NEW.executee_le, NEW.sanctions_effacees)
           IS DISTINCT FROM (OLD.executee_le, OLD.sanctions_effacees)) THEN
        RAISE EXCEPTION 'ent_dis_fin_scolarite : constat figé' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_fin_scolarite_garde_trg ON public.ent_dis_fin_scolarite;
CREATE TRIGGER ent_dis_fin_scolarite_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_fin_scolarite
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_fin_scolarite_garde();

-- ── Archive CHIFFRÉE des textes effacés (§25, E11 ; RG-06) ─────────────────────────────────────────────────────
-- À l'effacement, chaque texte retiré (motivation de la sanction, faits reprochés, pièces, défense, contestations,
-- textes de l'exécution) est DÉPLACÉ ici, scellé par l'application (AES-256-GCM, `champs_chiffres`, AAD liée à la
-- ligne), avant d'être remplacé dans sa table. Accès : direction et DPO, sur motif codé tracé au journal. Sort final :
-- dix ans après l'effacement (tri, RG-46), le texte est éliminé (NULL) et la ligne reste comme preuve.
CREATE TABLE IF NOT EXISTS public.ent_dis_archive_texte (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    sanction_id UUID NOT NULL,
    objet_type TEXT NOT NULL CHECK (objet_type IN ('sanction', 'procedure', 'piece', 'defense', 'contestation_faits',
        'revocation', 'responsabilisation', 'alternative')),
    objet_id UUID NOT NULL,
    colonne TEXT NOT NULL CHECK (colonne ~ '^[a-z_]{3,40}$'),
    texte TEXT CHECK (texte IS NULL OR texte LIKE 'enc:v1:%'),
    archive_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    sort_final_le DATE NOT NULL,
    elimine_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_archive_texte_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_archive_texte_objet_uq UNIQUE (etablissement_id, objet_type, objet_id, colonne),
    CONSTRAINT ent_dis_archive_texte_sort_chk CHECK ((elimine_le IS NULL) = (texte IS NOT NULL)),
    CONSTRAINT ent_dis_archive_texte_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_archive_texte_sanction_fk FOREIGN KEY (etablissement_id, sanction_id)
        REFERENCES public.ent_dis_sanction (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_archive_texte_eleve_idx ON public.ent_dis_archive_texte (etablissement_id, eleve_id);
CREATE INDEX IF NOT EXISTS ent_dis_archive_texte_sort_idx ON public.ent_dis_archive_texte (etablissement_id, sort_final_le)
    WHERE elimine_le IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_archive_texte_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_archive_texte : une archive s''élimine à son sort final, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_archive_texte : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    -- Seule écriture permise : l'élimination au sort final (texte retiré, date posée).
    IF OLD.elimine_le IS NULL AND NEW.elimine_le IS NOT NULL AND NEW.texte IS NULL
       AND public.ent_dis_seul_eleve_change(to_jsonb(OLD) - 'texte' - 'elimine_le', to_jsonb(NEW) - 'texte' - 'elimine_le') THEN
        NEW.modifie_le := now();
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'ent_dis_archive_texte : archive figée (seule l''élimination au sort final est permise)' USING ERRCODE = '23514';
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_archive_texte_garde_trg ON public.ent_dis_archive_texte;
CREATE TRIGGER ent_dis_archive_texte_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_archive_texte
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_archive_texte_garde();

-- ── Contestation des faits (DIS-316) ───────────────────────────────────────────────────────────────────────────
-- Jointe par un destinataire famille de la procédure (titulaire, élève majeur) : annexée au dossier, les faits ne
-- changent pas. Ajout seul ; vidée (et archivée) à l'effacement de la sanction de la procédure.
CREATE TABLE IF NOT EXISTS public.ent_dis_contestation_faits (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    procedure_id UUID NOT NULL,
    auteur_user_id UUID NOT NULL,
    texte TEXT NOT NULL CHECK (char_length(btrim(texte)) BETWEEN 1 AND 4000),
    deposee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    efface_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_contestation_faits_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_contestation_faits_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_contestation_faits_procedure_fk FOREIGN KEY (etablissement_id, procedure_id)
        REFERENCES public.ent_dis_procedure (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_contestation_faits_proc_idx
    ON public.ent_dis_contestation_faits (etablissement_id, procedure_id, deposee_le);
CREATE OR REPLACE FUNCTION public.ent_dis_contestation_faits_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_contestation_faits : ajout seul' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_contestation_faits : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    -- Seule réécriture : l'effacement R511-13 IV (texte remplacé, date posée une fois).
    IF OLD.efface_le IS NULL AND NEW.efface_le IS NOT NULL AND NEW.texte = public.ent_dis_texte_efface()
       AND public.ent_dis_seul_eleve_change(to_jsonb(OLD) - 'texte' - 'efface_le', to_jsonb(NEW) - 'texte' - 'efface_le') THEN
        NEW.modifie_le := now();
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'ent_dis_contestation_faits : ajout seul (seul l''effacement réécrit le texte)' USING ERRCODE = '23514';
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_contestation_faits_garde_trg ON public.ent_dis_contestation_faits;
CREATE TRIGGER ent_dis_contestation_faits_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_contestation_faits
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_contestation_faits_garde();

-- ── Purge à durée (DIS-227, §21.3) : observations et punitions ─────────────────────────────────────────────────
-- Observations : fin de l'année scolaire suivante ; punitions : un an (« cahiers de punitions », tri 2005). La ligne
-- reste (compteurs, chronologie neutre), ses textes sont remplacés une fois par `ent_dis_texte_purge()` et
-- `purge_le` est posée ; une ligne purgée ne bouge plus (sauf la fusion d'élèves). Les gardes de 2262 et 2264 sont
-- recréées à l'identique, avec cette seule écriture en plus.
ALTER TABLE public.ent_dis_observation ADD COLUMN IF NOT EXISTS purge_le TIMESTAMPTZ;
ALTER TABLE public.ent_dis_punition ADD COLUMN IF NOT EXISTS purge_le TIMESTAMPTZ;

CREATE OR REPLACE FUNCTION public.ent_dis_observation_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_observation : une observation se retire, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    -- Fusion de fiches d'élèves (socle 2, `TABLES_ELEVE`) : seul l'élève change, même sur une observation retirée.
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF (NEW.id, NEW.etablissement_id, NEW.auteur_user_id, NEW.sens, NEW.texte, NEW.etat, NEW.visible_famille, NEW.cree_le)
           IS NOT DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.auteur_user_id, OLD.sens, OLD.texte, OLD.etat, OLD.visible_famille, OLD.cree_le)
           AND NEW.purge_le IS NOT DISTINCT FROM OLD.purge_le THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_observation : l''élève ne change que par une fusion de fiches' USING ERRCODE = '23514';
    END IF;
    -- Lot D7 : purge à durée (§21.3), une fois, même sur une observation retirée.
    IF OLD.purge_le IS NULL AND NEW.purge_le IS NOT NULL THEN
        IF NEW.texte = public.ent_dis_texte_purge()
           AND public.ent_dis_seul_eleve_change(to_jsonb(OLD) - 'texte' - 'purge_le', to_jsonb(NEW) - 'texte' - 'purge_le') THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_observation : la purge ne remplace que le texte' USING ERRCODE = '23514';
    END IF;
    IF OLD.purge_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_observation : observation purgée' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat = 'retiree' THEN
        RAISE EXCEPTION 'ent_dis_observation : une observation retirée ne se modifie plus' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id
       OR NEW.auteur_user_id <> OLD.auteur_user_id OR NEW.cree_le <> OLD.cree_le OR NEW.sens <> OLD.sens THEN
        RAISE EXCEPTION 'ent_dis_observation : auteur, sens et date sont fixes' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;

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
                                 OLD.donnee_par)
           AND NEW.purge_le IS NOT DISTINCT FROM OLD.purge_le THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_punition : l''élève ne change que par une fusion de fiches' USING ERRCODE = '23514';
    END IF;
    -- Lot D7 : purge à durée (§21.3), une fois, quel que soit l'état : motifs, travail et motif d'état remplacés.
    IF OLD.purge_le IS NULL AND NEW.purge_le IS NOT NULL THEN
        IF NEW.motif_famille = public.ent_dis_texte_purge() AND NEW.motif_interne IS NULL AND NEW.travail IS NULL
           AND NEW.etat_motif IS NOT DISTINCT FROM (CASE WHEN OLD.etat_motif IS NULL THEN NULL ELSE public.ent_dis_texte_purge() END)
           AND public.ent_dis_seul_eleve_change(
                   to_jsonb(OLD) - 'motif_famille' - 'motif_interne' - 'travail' - 'etat_motif' - 'purge_le',
                   to_jsonb(NEW) - 'motif_famille' - 'motif_interne' - 'travail' - 'etat_motif' - 'purge_le') THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_punition : la purge ne remplace que les textes' USING ERRCODE = '23514';
    END IF;
    IF OLD.purge_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_punition : punition purgée' USING ERRCODE = '23514';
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

-- ── Effacement d'une sanction ANNULÉE (contre-revue E1) ──────────────────────────────────────────────────────
-- La passe quotidienne (D0/D3), la demande et le terme de la scolarité effacent aussi les sanctions annulées (dont
-- celles réformées sur recours, lot D5). La contrainte d'état de 2265 et la garde de 2266 l'interdisaient : la passe
-- échouait sur la première sanction annulée échue et plus rien ne s'effaçait dans l'établissement. Une sanction
-- annulée passe donc à `effacee` en gardant la trace de son annulation (date, auteur) ; sa motivation et son motif
-- d'annulation sont remplacés (après archivage chiffré). La contrainte nouvelle est impliquée par l'ancienne.
ALTER TABLE public.ent_dis_sanction DROP CONSTRAINT IF EXISTS ent_dis_sanction_etat_chk;
ALTER TABLE public.ent_dis_sanction ADD CONSTRAINT ent_dis_sanction_etat_chk CHECK (
    (etat <> 'annulee' OR annulee_le IS NOT NULL)
    AND (annulee_le IS NULL OR etat IN ('annulee', 'effacee'))
    AND (annulee_le IS NULL) = (annulee_motif IS NULL)
    AND (etat = 'effacee') = (efface_le IS NOT NULL));

-- Garde de 2266 recréée à l'identique, avec la seule transition « annulée → effacée » en plus.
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
    -- Lot D7 : effacement R511-13 IV d'une sanction annulée, une fois : état, date et textes seulement.
    IF OLD.etat = 'annulee' AND NEW.etat = 'effacee' THEN
        IF NEW.efface_le IS NOT NULL
           AND NEW.motivation IS NOT DISTINCT FROM
               (CASE WHEN OLD.motivation IS NULL THEN NULL ELSE public.ent_dis_texte_efface() END)
           AND NEW.annulee_motif IS NOT DISTINCT FROM
               (CASE WHEN OLD.annulee_motif IS NULL THEN NULL ELSE public.ent_dis_texte_efface() END)
           AND public.ent_dis_seul_eleve_change(
                   to_jsonb(OLD) - 'etat' - 'efface_le' - 'motivation' - 'annulee_motif',
                   to_jsonb(NEW) - 'etat' - 'efface_le' - 'motivation' - 'annulee_motif') THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_sanction : l''effacement d''une sanction annulée ne remplace que ses textes' USING ERRCODE = '23514';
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

SELECT ent_rls_poser(ARRAY['ent_dis_gel', 'ent_dis_demande_effacement', 'ent_dis_fin_scolarite', 'ent_dis_archive_texte',
                           'ent_dis_contestation_faits']);
