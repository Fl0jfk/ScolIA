-- 2267 — Socle 13, lot D5 « conseil de discipline (EPLE) » (`13_DISCIPLINE.md` §5.2 RG-18 à RG-31, §8.10, §12,
-- §19.6 DIS-187 à DIS-210, §25, §27.1). Membres du conseil (titulaires et suppléants, R511-20), séances (date, lieu,
-- délocalisation, conseil départemental), procédures inscrites, sièges d'une séance avec déports (D511-34) et
-- présences (quorum, D511-35), auditions (D511-36 à D511-40), votes à bulletin secret (comptes seulement, D511-41,
-- R-DS24), procès-verbal signé et copie au recteur (D511-42), recours et leur issue (R511-49, D511-51).
-- Convocations et notification : pièces et exemplaires de D3 (nature `convocation_conseil`, destinataires `membre`
-- et `temoin`). Additive et rejouable (E8) ; à la fin de `migrate.rs` (règle 38) ; aucune colonne JSON ni tableau
-- (D-036) ; clés étrangères composites (E2) ; textes bornés ; aucun DELETE (E6) ; RLS par `ent_rls_poser` ; fonctions
-- avec `search_path` fixé.

-- ── Listes élargies (`NOT VALID` : rejouée après des lots plus récents, elle ne doit pas échouer sur leurs lignes) ──
ALTER TABLE public.ent_dis_journal DROP CONSTRAINT IF EXISTS ent_dis_journal_objet_type_chk;
ALTER TABLE public.ent_dis_journal ADD CONSTRAINT ent_dis_journal_objet_type_chk CHECK (objet_type IN ('profil',
    'categorie', 'observation', 'incident', 'implique', 'suite', 'piece', 'rapport', 'texte_famille', 'punition',
    'procedure', 'sanction', 'punition_type', 'retenue_gabarit', 'retenue_seance', 'retenue_affectation',
    'exclusion_cours', 'confiscation', 'contestation', 'destinataire', 'piece_procedure', 'exemplaire', 'defense',
    'mesure_conservatoire', 'demande_procedure', 'demande_saisine', 'bordereau', 'eleve',
    'structure', 'responsabilisation', 'alternative', 'revocation', 'etat_attendu', 'suspension_acces',
    'accueil_exclusion', 'remise_eleve',
    'gel', 'demande_effacement', 'fin_scolarite', 'archive', 'contestation_faits', 'purge',
    'instance_membre', 'seance', 'siege', 'audition', 'vote', 'recours')) NOT VALID;

ALTER TABLE public.ent_dis_piece DROP CONSTRAINT IF EXISTS ent_dis_piece_nature_check;
ALTER TABLE public.ent_dis_piece ADD CONSTRAINT ent_dis_piece_nature_check CHECK (nature IN ('information_prealable',
    'mesure_conservatoire', 'levee_mesure', 'notification_sanction', 'classement', 'information_parent',
    'refus_saisine', 'convocation_conseil')) NOT VALID;

ALTER TABLE public.ent_dis_procedure_destinataire DROP CONSTRAINT IF EXISTS ent_dis_procedure_destinataire_qualite_check;
ALTER TABLE public.ent_dis_procedure_destinataire ADD CONSTRAINT ent_dis_procedure_destinataire_qualite_check
    CHECK (qualite IN ('eleve', 'representant_legal', 'parent_information', 'personne_assistante', 'demandeur',
        'membre', 'temoin')) NOT VALID;

ALTER TABLE public.ent_dis_procedure DROP CONSTRAINT IF EXISTS ent_dis_procedure_instance_check;
ALTER TABLE public.ent_dis_procedure ADD CONSTRAINT ent_dis_procedure_instance_check
    CHECK (instance IN ('chef', 'conseil', 'conseil_departemental')) NOT VALID;

-- Une sanction réformée sur recours est annulée et remplacée par la décision de l'autorité de recours, sur la même
-- procédure : une seule sanction NON annulée par procédure (au lieu d'une seule sanction).
ALTER TABLE public.ent_dis_sanction DROP CONSTRAINT IF EXISTS ent_dis_sanction_procedure_uq;
-- Contre-revue E1 : « en vigueur » = jamais annulée (`annulee_le IS NULL`), et non `etat <> 'annulee'` : une sanction
-- annulée puis effacée (état `effacee`) ne doit pas entrer en conflit avec la sanction réformée qui l'a remplacée.
DROP INDEX IF EXISTS public.ent_dis_sanction_procedure_active_uq;
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_sanction_procedure_vigueur_uq ON public.ent_dis_sanction
    (etablissement_id, procedure_id) WHERE annulee_le IS NULL;
ALTER TABLE public.ent_dis_sanction DROP CONSTRAINT IF EXISTS ent_dis_sanction_prononcee_par_instance_check;
ALTER TABLE public.ent_dis_sanction ADD CONSTRAINT ent_dis_sanction_prononcee_par_instance_check
    CHECK (prononcee_par_instance IN ('chef', 'conseil', 'conseil_departemental', 'recteur', 'hors_scolia')) NOT VALID;

-- L'archive chiffrée de D7 reçoit aussi les résumés d'audition retirés à l'effacement.
ALTER TABLE public.ent_dis_archive_texte DROP CONSTRAINT IF EXISTS ent_dis_archive_texte_objet_type_check;
ALTER TABLE public.ent_dis_archive_texte ADD CONSTRAINT ent_dis_archive_texte_objet_type_check
    CHECK (objet_type IN ('sanction', 'procedure', 'piece', 'defense', 'contestation_faits', 'revocation',
        'responsabilisation', 'alternative', 'audition')) NOT VALID;

-- ── Membres du conseil (R511-20 à R511-22, DIS-201) ─────────────────────────────────────────────────────────
-- Un compte par membre, une qualité, titulaire ou suppléant d'un titulaire de la même qualité, sur une période
-- (élus chaque année). Une fin se pose une fois ; rien ne se supprime.
CREATE TABLE IF NOT EXISTS public.ent_dis_instance_membre (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    user_id UUID NOT NULL REFERENCES public.ent_user (id),
    qualite TEXT NOT NULL CHECK (qualite IN ('president', 'adjoint', 'cpe', 'gestionnaire', 'personnel_enseignement',
        'personnel_atss', 'parent', 'eleve')),
    titulaire BOOLEAN NOT NULL,
    suppleant_de UUID,
    debut DATE NOT NULL,
    fin DATE,
    fin_motif TEXT CHECK (fin_motif IS NULL OR char_length(btrim(fin_motif)) BETWEEN 1 AND 1000),
    ajoute_par UUID NOT NULL,
    termine_par UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_instance_membre_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_instance_membre_suppleant_chk CHECK (titulaire = (suppleant_de IS NULL)),
    CONSTRAINT ent_dis_instance_membre_fin_chk CHECK (fin IS NULL OR fin >= debut),
    CONSTRAINT ent_dis_instance_membre_termine_chk CHECK ((termine_par IS NULL) = (fin_motif IS NULL)),
    CONSTRAINT ent_dis_instance_membre_suppleant_fk FOREIGN KEY (etablissement_id, suppleant_de)
        REFERENCES public.ent_dis_instance_membre (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_instance_membre_periode_idx ON public.ent_dis_instance_membre
    (etablissement_id, qualite, debut, fin);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_instance_membre_ouvert_uq ON public.ent_dis_instance_membre
    (etablissement_id, user_id, qualite) WHERE fin IS NULL;

CREATE OR REPLACE FUNCTION public.ent_dis_instance_membre_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_instance_membre : un mandat se termine, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.user_id, NEW.qualite, NEW.titulaire, NEW.suppleant_de, NEW.debut,
        NEW.ajoute_par, NEW.cree_le)
       IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.user_id, OLD.qualite, OLD.titulaire, OLD.suppleant_de,
                         OLD.debut, OLD.ajoute_par, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_instance_membre : membre, qualité et début figés' USING ERRCODE = '23514';
    END IF;
    IF OLD.termine_par IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_instance_membre : mandat déjà terminé' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_instance_membre_garde_trg ON public.ent_dis_instance_membre;
CREATE TRIGGER ent_dis_instance_membre_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_instance_membre
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_instance_membre_garde();

-- ── Séances (DIS-200, DIS-205, DIS-206, DIS-208, DIS-210) ───────────────────────────────────────────────────
-- Une séance tenue, reportée ou annulée est figée ; seuls le procès-verbal (signé une fois par le président et
-- une fois par le secrétaire, texte figé à la première signature) et la copie au recteur s'y ajoutent ensuite.
CREATE TABLE IF NOT EXISTS public.ent_dis_seance (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    numero TEXT NOT NULL CHECK (numero ~ '^CD-[0-9]{4}-[0-9]{4,6}$'),
    instance TEXT NOT NULL CHECK (instance IN ('conseil', 'conseil_departemental')),
    formation TEXT NOT NULL CHECK (formation IN ('college', 'lycee')),
    debut TIMESTAMPTZ NOT NULL,
    lieu TEXT NOT NULL CHECK (char_length(btrim(lieu)) BETWEEN 1 AND 160),
    delocalisee BOOLEAN NOT NULL DEFAULT false,
    delocalisation_motif TEXT CHECK (delocalisation_motif IS NULL
        OR char_length(btrim(delocalisation_motif)) BETWEEN 1 AND 1000),
    president_user_id UUID NOT NULL,
    secretaire_user_id UUID,
    seconde_reunion BOOLEAN NOT NULL DEFAULT false,
    report_de UUID,
    urgence_motif TEXT CHECK (urgence_motif IS NULL OR char_length(btrim(urgence_motif)) BETWEEN 1 AND 1000),
    etat TEXT NOT NULL DEFAULT 'planifiee' CHECK (etat IN ('planifiee', 'ouverte', 'tenue', 'reportee', 'annulee')),
    etat_motif TEXT CHECK (etat_motif IS NULL OR char_length(btrim(etat_motif)) BETWEEN 1 AND 1000),
    presents SMALLINT CHECK (presents BETWEEN 0 AND 14),
    quorum_atteint BOOLEAN,
    ouverte_le TIMESTAMPTZ,
    ouverte_par UUID,
    tenue_le TIMESTAMPTZ,
    pv_texte TEXT CHECK (pv_texte IS NULL OR char_length(pv_texte) BETWEEN 1 AND 60000),
    pv_president_le TIMESTAMPTZ,
    pv_secretaire_le TIMESTAMPTZ,
    copie_recteur_due_le DATE,
    copie_recteur_le TIMESTAMPTZ,
    copie_recteur_par UUID,
    cree_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_seance_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_seance_numero_uq UNIQUE (etablissement_id, numero),
    CONSTRAINT ent_dis_seance_report_fk FOREIGN KEY (etablissement_id, report_de)
        REFERENCES public.ent_dis_seance (etablissement_id, id),
    CONSTRAINT ent_dis_seance_delocalisee_chk CHECK (delocalisee = (delocalisation_motif IS NOT NULL)),
    CONSTRAINT ent_dis_seance_seconde_chk CHECK (NOT seconde_reunion OR report_de IS NOT NULL),
    CONSTRAINT ent_dis_seance_motif_chk CHECK ((etat IN ('reportee', 'annulee')) = (etat_motif IS NOT NULL)),
    CONSTRAINT ent_dis_seance_ouverte_chk CHECK ((etat IN ('ouverte', 'tenue')) <= (ouverte_le IS NOT NULL
        AND presents IS NOT NULL AND quorum_atteint IS NOT NULL AND secretaire_user_id IS NOT NULL)),
    CONSTRAINT ent_dis_seance_tenue_chk CHECK ((etat = 'tenue') = (tenue_le IS NOT NULL)),
    CONSTRAINT ent_dis_seance_pv_chk CHECK ((pv_president_le IS NULL AND pv_secretaire_le IS NULL) OR pv_texte IS NOT NULL),
    CONSTRAINT ent_dis_seance_pv_tenue_chk CHECK (pv_texte IS NULL OR etat = 'tenue'),
    CONSTRAINT ent_dis_seance_copie_chk CHECK (copie_recteur_le IS NULL
        OR (pv_president_le IS NOT NULL AND pv_secretaire_le IS NOT NULL AND copie_recteur_par IS NOT NULL))
);
CREATE INDEX IF NOT EXISTS ent_dis_seance_debut_idx ON public.ent_dis_seance (etablissement_id, debut);
CREATE INDEX IF NOT EXISTS ent_dis_seance_copie_idx ON public.ent_dis_seance (etablissement_id, copie_recteur_due_le)
    WHERE copie_recteur_le IS NULL AND etat = 'tenue';

CREATE OR REPLACE FUNCTION public.ent_dis_seance_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_seance : une séance s''annule, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.numero, NEW.instance, NEW.formation, NEW.president_user_id, NEW.seconde_reunion,
        NEW.report_de, NEW.cree_par, NEW.cree_le)
       IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.numero, OLD.instance, OLD.formation, OLD.president_user_id,
                         OLD.seconde_reunion, OLD.report_de, OLD.cree_par, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_seance : instance, formation et président figés' USING ERRCODE = '23514';
    END IF;
    -- Date et lieu ne bougent qu'avant l'ouverture (une séance reportée en crée une autre).
    IF OLD.etat <> 'planifiee' AND (NEW.debut, NEW.lieu, NEW.delocalisee, NEW.delocalisation_motif)
       IS DISTINCT FROM (OLD.debut, OLD.lieu, OLD.delocalisee, OLD.delocalisation_motif) THEN
        RAISE EXCEPTION 'ent_dis_seance : date et lieu figés à l''ouverture' USING ERRCODE = '23514';
    END IF;
    IF OLD.etat IN ('tenue', 'reportee', 'annulee') THEN
        IF NEW.etat <> OLD.etat OR (NEW.etat_motif, NEW.presents, NEW.quorum_atteint, NEW.ouverte_le, NEW.ouverte_par,
            NEW.tenue_le, NEW.secretaire_user_id, NEW.urgence_motif, NEW.copie_recteur_due_le)
           IS DISTINCT FROM (OLD.etat_motif, OLD.presents, OLD.quorum_atteint, OLD.ouverte_le, OLD.ouverte_par,
                             OLD.tenue_le, OLD.secretaire_user_id, OLD.urgence_motif, OLD.copie_recteur_due_le) THEN
            RAISE EXCEPTION 'ent_dis_seance : séance close' USING ERRCODE = '23514';
        END IF;
    END IF;
    IF OLD.etat = 'ouverte' AND NEW.etat = 'planifiee' THEN
        RAISE EXCEPTION 'ent_dis_seance : retour en arrière interdit' USING ERRCODE = '23514';
    END IF;
    IF OLD.ouverte_le IS NOT NULL AND (NEW.ouverte_le, NEW.presents, NEW.quorum_atteint, NEW.secretaire_user_id)
       IS DISTINCT FROM (OLD.ouverte_le, OLD.presents, OLD.quorum_atteint, OLD.secretaire_user_id) THEN
        RAISE EXCEPTION 'ent_dis_seance : présences et quorum constatés à l''ouverture' USING ERRCODE = '23514';
    END IF;
    -- Procès-verbal : texte figé dès la première signature ; une signature ne se reprend pas.
    IF (OLD.pv_president_le IS NOT NULL OR OLD.pv_secretaire_le IS NOT NULL)
       AND NEW.pv_texte IS DISTINCT FROM OLD.pv_texte THEN
        RAISE EXCEPTION 'ent_dis_seance : procès-verbal signé, texte figé' USING ERRCODE = '23514';
    END IF;
    IF (OLD.pv_president_le IS NOT NULL AND NEW.pv_president_le IS DISTINCT FROM OLD.pv_president_le)
       OR (OLD.pv_secretaire_le IS NOT NULL AND NEW.pv_secretaire_le IS DISTINCT FROM OLD.pv_secretaire_le)
       OR (OLD.copie_recteur_le IS NOT NULL AND (NEW.copie_recteur_le, NEW.copie_recteur_par)
           IS DISTINCT FROM (OLD.copie_recteur_le, OLD.copie_recteur_par)) THEN
        RAISE EXCEPTION 'ent_dis_seance : signature ou transmission déjà enregistrée' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_seance_garde_trg ON public.ent_dis_seance;
CREATE TRIGGER ent_dis_seance_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_seance
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_seance_garde();

-- Une convocation est émise POUR une séance : une séance reportée exige de nouvelles convocations (DIS-210).
ALTER TABLE public.ent_dis_piece ADD COLUMN IF NOT EXISTS seance_id UUID;
ALTER TABLE public.ent_dis_piece DROP CONSTRAINT IF EXISTS ent_dis_piece_seance_fk;
ALTER TABLE public.ent_dis_piece ADD CONSTRAINT ent_dis_piece_seance_fk FOREIGN KEY (etablissement_id, seance_id)
    REFERENCES public.ent_dis_seance (etablissement_id, id);
ALTER TABLE public.ent_dis_piece DROP CONSTRAINT IF EXISTS ent_dis_piece_seance_chk;
ALTER TABLE public.ent_dis_piece ADD CONSTRAINT ent_dis_piece_seance_chk
    CHECK ((nature = 'convocation_conseil') = (seance_id IS NOT NULL)) NOT VALID;

-- Procédures inscrites à une séance, dans l'ordre d'examen ; l'issue se pose une fois (sanction, aucune sanction,
-- reportée avec la séance).
CREATE TABLE IF NOT EXISTS public.ent_dis_seance_procedure (
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    seance_id UUID NOT NULL,
    procedure_id UUID NOT NULL,
    ordre SMALLINT NOT NULL CHECK (ordre BETWEEN 1 AND 10),
    issue TEXT CHECK (issue IN ('sanction', 'sans_sanction', 'reportee', 'retiree')),
    issue_le TIMESTAMPTZ,
    ajoute_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (etablissement_id, seance_id, procedure_id),
    CONSTRAINT ent_dis_seance_procedure_issue_chk CHECK ((issue IS NULL) = (issue_le IS NULL)),
    CONSTRAINT ent_dis_seance_procedure_seance_fk FOREIGN KEY (etablissement_id, seance_id)
        REFERENCES public.ent_dis_seance (etablissement_id, id),
    CONSTRAINT ent_dis_seance_procedure_proc_fk FOREIGN KEY (etablissement_id, procedure_id)
        REFERENCES public.ent_dis_procedure (etablissement_id, id)
);
-- Une procédure n'est en attente que devant une seule séance à la fois.
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_seance_procedure_attente_uq ON public.ent_dis_seance_procedure
    (etablissement_id, procedure_id) WHERE issue IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_seance_procedure_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_seance_procedure : une inscription se retire, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.issue IS NOT NULL OR (NEW.etablissement_id, NEW.seance_id, NEW.procedure_id, NEW.ordre, NEW.ajoute_par,
        NEW.cree_le) IS DISTINCT FROM (OLD.etablissement_id, OLD.seance_id, OLD.procedure_id, OLD.ordre,
                                       OLD.ajoute_par, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_seance_procedure : inscription figée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_seance_procedure_garde_trg ON public.ent_dis_seance_procedure;
CREATE TRIGGER ent_dis_seance_procedure_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_seance_procedure
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_seance_procedure_garde();

-- ── Sièges d'une séance : composition arrêtée, déports, présences (DIS-201, DIS-206, D511-34, D511-35) ──────
-- Un siège par membre appelé (titulaire, ou suppléant qui remplace un titulaire déporté ou empêché) ; un déport est
-- motivé (proposé par le serveur ou déclaré) ; la présence se constate à l'ouverture.
CREATE TABLE IF NOT EXISTS public.ent_dis_seance_siege (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    seance_id UUID NOT NULL,
    membre_id UUID NOT NULL,
    user_id UUID NOT NULL,
    qualite TEXT NOT NULL CHECK (qualite IN ('president', 'adjoint', 'cpe', 'gestionnaire', 'personnel_enseignement',
        'personnel_atss', 'parent', 'eleve')),
    remplace_membre_id UUID,
    deport_motif TEXT CHECK (deport_motif IN ('lien_personnel', 'parent_eleve_concerne', 'eleve_sous_procedure',
        'eleve_exclu', 'demandeur', 'victime_temoin', 'autre')),
    deport_detail TEXT CHECK (deport_detail IS NULL OR char_length(btrim(deport_detail)) BETWEEN 1 AND 1000),
    deport_propose BOOLEAN NOT NULL DEFAULT false,
    present BOOLEAN,
    arrete_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_seance_siege_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_seance_siege_membre_uq UNIQUE (etablissement_id, seance_id, membre_id),
    CONSTRAINT ent_dis_seance_siege_seance_fk FOREIGN KEY (etablissement_id, seance_id)
        REFERENCES public.ent_dis_seance (etablissement_id, id),
    CONSTRAINT ent_dis_seance_siege_membre_fk FOREIGN KEY (etablissement_id, membre_id)
        REFERENCES public.ent_dis_instance_membre (etablissement_id, id),
    CONSTRAINT ent_dis_seance_siege_remplace_fk FOREIGN KEY (etablissement_id, remplace_membre_id)
        REFERENCES public.ent_dis_instance_membre (etablissement_id, id),
    -- Un membre déporté ne siège pas : il n'est ni présent ni absent.
    CONSTRAINT ent_dis_seance_siege_deport_chk CHECK (deport_motif IS NULL OR present IS NULL),
    CONSTRAINT ent_dis_seance_siege_detail_chk CHECK (deport_motif IS DISTINCT FROM 'autre' OR deport_detail IS NOT NULL)
);
CREATE OR REPLACE FUNCTION public.ent_dis_seance_siege_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_seance_siege : un siège ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.seance_id, NEW.membre_id, NEW.user_id, NEW.qualite, NEW.remplace_membre_id,
        NEW.arrete_par, NEW.cree_le)
       IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.seance_id, OLD.membre_id, OLD.user_id, OLD.qualite,
                         OLD.remplace_membre_id, OLD.arrete_par, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_seance_siege : siège figé' USING ERRCODE = '23514';
    END IF;
    IF OLD.present IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_seance_siege : présence constatée, siège figé' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_seance_siege_garde_trg ON public.ent_dis_seance_siege;
CREATE TRIGGER ent_dis_seance_siege_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_seance_siege
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_seance_siege_garde();

-- ── Auditions (DIS-206, D511-36 à D511-40) ──────────────────────────────────────────────────────────────────
-- Ajout seul. Un résumé n'est réécrit que par l'effacement (archivé chiffré par D7, puis remplacé).
CREATE TABLE IF NOT EXISTS public.ent_dis_audition (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    seance_id UUID NOT NULL,
    procedure_id UUID NOT NULL,
    qualite TEXT NOT NULL CHECK (qualite IN ('eleve', 'representant_legal', 'personne_assistante', 'professeur',
        'delegue', 'temoin', 'autre')),
    user_id UUID,
    libelle TEXT CHECK (libelle IS NULL OR char_length(btrim(libelle)) BETWEEN 1 AND 120),
    resume TEXT CHECK (resume IS NULL OR char_length(btrim(resume)) BETWEEN 1 AND 4000),
    silence BOOLEAN NOT NULL DEFAULT false,
    saisie_par UUID NOT NULL,
    saisie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    efface_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_audition_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_audition_qui_chk CHECK (num_nonnulls(user_id, libelle) <= 1),
    -- Le droit de se taire est celui de l'élève (R511-12-1) : son silence n'a pas de résumé.
    CONSTRAINT ent_dis_audition_silence_chk CHECK (NOT silence OR (qualite = 'eleve' AND resume IS NULL)),
    CONSTRAINT ent_dis_audition_resume_chk CHECK (silence OR resume IS NOT NULL),
    CONSTRAINT ent_dis_audition_inscrite_fk FOREIGN KEY (etablissement_id, seance_id, procedure_id)
        REFERENCES public.ent_dis_seance_procedure (etablissement_id, seance_id, procedure_id)
);
CREATE INDEX IF NOT EXISTS ent_dis_audition_proc_idx ON public.ent_dis_audition (etablissement_id, procedure_id);
CREATE OR REPLACE FUNCTION public.ent_dis_audition_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND OLD.efface_le IS NULL AND NEW.efface_le IS NOT NULL
       AND NEW.resume IS NOT DISTINCT FROM (CASE WHEN OLD.resume IS NULL THEN NULL ELSE public.ent_dis_texte_efface() END)
       AND (to_jsonb(NEW) - 'resume' - 'efface_le') = (to_jsonb(OLD) - 'resume' - 'efface_le') THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'ent_dis_audition : une audition saisie est figée' USING ERRCODE = '23514';
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_audition_garde_trg ON public.ent_dis_audition;
CREATE TRIGGER ent_dis_audition_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_audition
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_audition_garde();
DROP TRIGGER IF EXISTS ent_dis_audition_sans_truncate_trg ON public.ent_dis_audition;
CREATE TRIGGER ent_dis_audition_sans_truncate_trg BEFORE TRUNCATE ON public.ent_dis_audition
    FOR EACH STATEMENT EXECUTE FUNCTION public.ent_dis_ajout_seul();

-- ── Votes (DIS-207, D511-41, R511-27, R-DS24) ───────────────────────────────────────────────────────────────
-- Comptes d'un tour, par proposition : jamais le vote d'un membre. Ajout seul, figé.
CREATE TABLE IF NOT EXISTS public.ent_dis_conseil_vote (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    seance_id UUID NOT NULL,
    procedure_id UUID NOT NULL,
    tour SMALLINT NOT NULL CHECK (tour BETWEEN 1 AND 5),
    categorie TEXT NOT NULL CHECK (categorie IN ('avertissement', 'blame', 'responsabilisation', 'exclusion_classe',
        'exclusion_etablissement', 'exclusion_service', 'exclusion_definitive', 'exclusion_definitive_service')),
    duree_jours SMALLINT CHECK (duree_jours BETWEEN 1 AND 8),
    avec_sursis BOOLEAN NOT NULL DEFAULT false,
    proposition TEXT NOT NULL CHECK (char_length(btrim(proposition)) BETWEEN 1 AND 300),
    pour SMALLINT NOT NULL CHECK (pour >= 0),
    contre SMALLINT NOT NULL CHECK (contre >= 0),
    blancs_nuls SMALLINT NOT NULL CHECK (blancs_nuls >= 0),
    preponderante BOOLEAN NOT NULL DEFAULT false,
    adoptee BOOLEAN NOT NULL,
    saisi_par UUID NOT NULL,
    saisi_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_conseil_vote_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_conseil_vote_tour_uq UNIQUE (etablissement_id, seance_id, procedure_id, tour),
    CONSTRAINT ent_dis_conseil_vote_total_chk CHECK (pour + contre + blancs_nuls BETWEEN 1 AND 14),
    CONSTRAINT ent_dis_conseil_vote_preponderante_chk CHECK (NOT preponderante OR (pour = contre AND pour > 0)),
    CONSTRAINT ent_dis_conseil_vote_inscrite_fk FOREIGN KEY (etablissement_id, seance_id, procedure_id)
        REFERENCES public.ent_dis_seance_procedure (etablissement_id, seance_id, procedure_id)
);
DROP TRIGGER IF EXISTS ent_dis_conseil_vote_fige_trg ON public.ent_dis_conseil_vote;
CREATE TRIGGER ent_dis_conseil_vote_fige_trg BEFORE UPDATE OR DELETE ON public.ent_dis_conseil_vote
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_ajout_seul();
DROP TRIGGER IF EXISTS ent_dis_conseil_vote_sans_truncate_trg ON public.ent_dis_conseil_vote;
CREATE TRIGGER ent_dis_conseil_vote_sans_truncate_trg BEFORE TRUNCATE ON public.ent_dis_conseil_vote
    FOR EACH STATEMENT EXECUTE FUNCTION public.ent_dis_ajout_seul();

-- ── Recours (DIS-187, DIS-189, RG-31, RG-32) ────────────────────────────────────────────────────────────────
-- Un recours ouvert à la fois par sanction ; il gèle le dossier (D7) tant qu'il court ; l'issue se pose une fois
-- (une réforme désigne la sanction qui remplace l'ancienne).
CREATE TABLE IF NOT EXISTS public.ent_dis_recours (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    sanction_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    nature TEXT NOT NULL CHECK (nature IN ('gracieux', 'hierarchique', 'appel_recteur', 'interne_prive',
        'mediation_tutelle', 'contentieux_administratif', 'contentieux_judiciaire')),
    auteur TEXT NOT NULL CHECK (auteur IN ('eleve_majeur', 'representant', 'chef')),
    forme_le DATE NOT NULL,
    au_plus_tard DATE,
    dans_le_delai BOOLEAN NOT NULL,
    decision_due_le DATE,
    gel_id UUID,
    issue TEXT CHECK (issue IN ('confirmee', 'reformee', 'annulee', 'irrecevable', 'desistement')),
    issue_le DATE,
    issue_motif TEXT CHECK (issue_motif IS NULL OR char_length(btrim(issue_motif)) BETWEEN 1 AND 1000),
    sanction_nouvelle_id UUID,
    saisi_par UUID NOT NULL,
    tranche_par UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_recours_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_recours_issue_chk CHECK ((issue IS NULL) = (issue_le IS NULL)
        AND (issue IS NULL) = (tranche_par IS NULL) AND (issue IS NULL OR issue_motif IS NOT NULL)),
    CONSTRAINT ent_dis_recours_reforme_chk CHECK ((issue = 'reformee') = (sanction_nouvelle_id IS NOT NULL)),
    CONSTRAINT ent_dis_recours_delai_chk CHECK (au_plus_tard IS NOT NULL OR dans_le_delai),
    CONSTRAINT ent_dis_recours_sanction_fk FOREIGN KEY (etablissement_id, sanction_id)
        REFERENCES public.ent_dis_sanction (etablissement_id, id),
    CONSTRAINT ent_dis_recours_nouvelle_fk FOREIGN KEY (etablissement_id, sanction_nouvelle_id)
        REFERENCES public.ent_dis_sanction (etablissement_id, id),
    CONSTRAINT ent_dis_recours_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_recours_gel_fk FOREIGN KEY (etablissement_id, gel_id)
        REFERENCES public.ent_dis_gel (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_recours_ouvert_uq ON public.ent_dis_recours (etablissement_id, sanction_id)
    WHERE issue IS NULL;
CREATE INDEX IF NOT EXISTS ent_dis_recours_echeance_idx ON public.ent_dis_recours (etablissement_id, decision_due_le)
    WHERE issue IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_recours_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_recours : un recours se tranche, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_recours : l''élève ne change que par une fusion de fiches' USING ERRCODE = '23514';
    END IF;
    IF OLD.issue IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_recours : recours tranché' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.sanction_id, NEW.nature, NEW.auteur, NEW.forme_le, NEW.au_plus_tard,
        NEW.dans_le_delai, NEW.decision_due_le, NEW.gel_id, NEW.saisi_par, NEW.cree_le)
       IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.sanction_id, OLD.nature, OLD.auteur, OLD.forme_le,
                         OLD.au_plus_tard, OLD.dans_le_delai, OLD.decision_due_le, OLD.gel_id, OLD.saisi_par,
                         OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_recours : recours figé à l''enregistrement' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_recours_garde_trg ON public.ent_dis_recours;
CREATE TRIGGER ent_dis_recours_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_recours
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_recours_garde();

SELECT ent_rls_poser(ARRAY['ent_dis_instance_membre', 'ent_dis_seance', 'ent_dis_seance_procedure', 'ent_dis_seance_siege',
                           'ent_dis_audition', 'ent_dis_conseil_vote', 'ent_dis_recours']);
