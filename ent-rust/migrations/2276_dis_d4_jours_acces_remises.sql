-- 2276 — Socle 13, lot D4, ajouts personas (`13_DISCIPLINE.md` §32.7, §32.8 : réserve 2274–2277) : jours d'exclusion
-- exécutés (plafond cumulé de huit jours, RG-02), suspension conservatoire de l'accès d'un élève ou d'un parent
-- (R421-12-1, DIS-284), portée d'une mesure conservatoire (Q-DS31), accueil des exclus de la classe sur une séance
-- (DIS-181, DIS-287 : même objet que la séance de retenue, `usage`), remise contrôlée d'un élève (R-DS41, DIS-296) et
-- retour anticipé d'un séjour (DIS-297).
-- Additive et rejouable (E8) ; à la fin de `migrate.rs` (règle 38) ; aucune colonne JSON (D-036) ; clés étrangères
-- composites (E2) ; aucun DELETE d'un objet à historique (E6) ; RLS par `ent_rls_poser` ; fonctions avec
-- `search_path` fixé et relations qualifiées `public.`.

-- ── Jours d'exclusion d'une sanction (§32.7 `ent_dis_sanction_jour`) ─────────────────────────────────────────
-- Un jour de classe d'exécution par ligne : décision (jours fermes), reprogrammation (alternative refusée ou non
-- respectée), révocation du sursis. `executee` est posé par la tâche quotidienne une fois le jour passé ; un jour qui
-- ne s'exécute plus (sanction annulée, report) s'annule. Base du plafond de huit jours cumulés (R511-13-1).
CREATE TABLE IF NOT EXISTS public.ent_dis_sanction_jour (
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    sanction_id UUID NOT NULL,
    jour DATE NOT NULL,
    origine TEXT NOT NULL CHECK (origine IN ('decision', 'reprogrammation', 'revocation')),
    revocation_id UUID,
    executee BOOLEAN NOT NULL DEFAULT false,
    annule_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (etablissement_id, sanction_id, jour),
    CONSTRAINT ent_dis_sanction_jour_revocation_chk CHECK ((origine = 'revocation') = (revocation_id IS NOT NULL)),
    CONSTRAINT ent_dis_sanction_jour_annule_chk CHECK (annule_le IS NULL OR NOT executee),
    CONSTRAINT ent_dis_sanction_jour_sanction_fk FOREIGN KEY (etablissement_id, sanction_id)
        REFERENCES public.ent_dis_sanction (etablissement_id, id),
    CONSTRAINT ent_dis_sanction_jour_revocation_fk FOREIGN KEY (etablissement_id, revocation_id)
        REFERENCES public.ent_dis_sursis_revocation (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_sanction_jour_a_executer_idx ON public.ent_dis_sanction_jour
    (etablissement_id, jour) WHERE annule_le IS NULL AND NOT executee;
CREATE OR REPLACE FUNCTION public.ent_dis_sanction_jour_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_sanction_jour : un jour s''annule, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF OLD.annule_le IS NOT NULL OR OLD.executee THEN
        RAISE EXCEPTION 'ent_dis_sanction_jour : jour exécuté ou annulé' USING ERRCODE = '23514';
    END IF;
    IF (NEW.etablissement_id, NEW.sanction_id, NEW.jour, NEW.origine, NEW.revocation_id, NEW.cree_le)
       IS DISTINCT FROM (OLD.etablissement_id, OLD.sanction_id, OLD.jour, OLD.origine, OLD.revocation_id, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_sanction_jour : jour figé' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_sanction_jour_garde_trg ON public.ent_dis_sanction_jour;
CREATE TRIGGER ent_dis_sanction_jour_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_sanction_jour
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_sanction_jour_garde();

-- ── Suspension conservatoire de l'accès (R421-12-1, DIS-284) ─────────────────────────────────────────────────
-- D'un élève ou d'un PARENT dont le comportement menace un membre de la communauté éducative : cinq jours au plus,
-- saisine du DASEN datée ; AUCUN effet sur le dossier disciplinaire de l'élève (pas une sanction) ; motif codé, sans
-- texte libre. Publiée à l'accueil (accès interdit).
CREATE TABLE IF NOT EXISTS public.ent_dis_suspension_acces (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    qualite TEXT NOT NULL CHECK (qualite IN ('eleve', 'parent')),
    eleve_id UUID NOT NULL,
    personne_id UUID,
    debut DATE NOT NULL,
    fin DATE NOT NULL,
    motif_code TEXT NOT NULL CHECK (motif_code IN ('menaces', 'violences', 'trouble_grave')),
    saisine_dasen_le DATE,
    decidee_par UUID NOT NULL,
    decidee_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    levee_le TIMESTAMPTZ,
    levee_par UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_suspension_acces_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_suspension_acces_duree_chk CHECK (fin >= debut AND fin - debut <= 4),
    CONSTRAINT ent_dis_suspension_acces_qualite_chk CHECK ((qualite = 'parent') = (personne_id IS NOT NULL)),
    CONSTRAINT ent_dis_suspension_acces_levee_chk CHECK ((levee_le IS NULL) = (levee_par IS NULL)),
    CONSTRAINT ent_dis_suspension_acces_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_suspension_acces_personne_fk FOREIGN KEY (etablissement_id, personne_id)
        REFERENCES public.ent_personne (etablissement_id, id)
);
CREATE OR REPLACE FUNCTION public.ent_dis_suspension_acces_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_suspension_acces : une suspension se lève, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_suspension_acces : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    IF OLD.levee_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_suspension_acces : suspension levée' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.qualite, NEW.personne_id, NEW.debut, NEW.fin, NEW.motif_code,
        NEW.decidee_par, NEW.decidee_le, NEW.cree_le)
       IS DISTINCT FROM
       (OLD.id, OLD.etablissement_id, OLD.qualite, OLD.personne_id, OLD.debut, OLD.fin, OLD.motif_code,
        OLD.decidee_par, OLD.decidee_le, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_suspension_acces : décision figée (seules la saisine et la levée s''ajoutent)' USING ERRCODE = '23514';
    END IF;
    IF OLD.saisine_dasen_le IS NOT NULL AND NEW.saisine_dasen_le IS DISTINCT FROM OLD.saisine_dasen_le THEN
        RAISE EXCEPTION 'ent_dis_suspension_acces : date de saisine figée' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_suspension_acces_garde_trg ON public.ent_dis_suspension_acces;
CREATE TRIGGER ent_dis_suspension_acces_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_suspension_acces
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_suspension_acces_garde();

-- ── Mesure conservatoire : portée (§32.7 ; « internat seul » soumis au juriste, Q-DS31) ────────────────────────
ALTER TABLE public.ent_dis_mesure_conservatoire ADD COLUMN IF NOT EXISTS portee TEXT NOT NULL DEFAULT 'etablissement';
ALTER TABLE public.ent_dis_mesure_conservatoire DROP CONSTRAINT IF EXISTS ent_dis_mesure_conservatoire_portee_chk;
ALTER TABLE public.ent_dis_mesure_conservatoire ADD CONSTRAINT ent_dis_mesure_conservatoire_portee_chk
    CHECK (portee IN ('etablissement', 'internat', 'demi_pension'));
-- La garde de 2265 ne connaît pas la colonne : la portée est figée par un déclencheur à part.
CREATE OR REPLACE FUNCTION public.ent_dis_mesure_conservatoire_portee_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF NEW.portee IS DISTINCT FROM OLD.portee THEN
        RAISE EXCEPTION 'ent_dis_mesure_conservatoire : portée figée' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_mesure_conservatoire_portee_trg ON public.ent_dis_mesure_conservatoire;
CREATE TRIGGER ent_dis_mesure_conservatoire_portee_trg BEFORE UPDATE ON public.ent_dis_mesure_conservatoire
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_mesure_conservatoire_portee_garde();

-- ── Accueil des exclus de la classe (DIS-181, DIS-287) ────────────────────────────────────────────────────────
-- Même objet que la séance de retenue (§32.7 `usage`) : salle, surveillant, capacité, réservation d'agenda. Une séance
-- d'accueil ne reçoit jamais une punition ; une séance de retenue ne reçoit jamais un exclu.
ALTER TABLE public.ent_dis_retenue_seance ADD COLUMN IF NOT EXISTS usage TEXT NOT NULL DEFAULT 'retenue';
ALTER TABLE public.ent_dis_retenue_seance DROP CONSTRAINT IF EXISTS ent_dis_retenue_seance_usage_chk;
ALTER TABLE public.ent_dis_retenue_seance ADD CONSTRAINT ent_dis_retenue_seance_usage_chk
    CHECK (usage IN ('retenue', 'accueil_exclusion'));
CREATE OR REPLACE FUNCTION public.ent_dis_retenue_seance_usage_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF NEW.usage IS DISTINCT FROM OLD.usage THEN
        RAISE EXCEPTION 'ent_dis_retenue_seance : usage figé' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_retenue_seance_usage_trg ON public.ent_dis_retenue_seance;
CREATE TRIGGER ent_dis_retenue_seance_usage_trg BEFORE UPDATE ON public.ent_dis_retenue_seance
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_retenue_seance_usage_garde();
-- Une punition ne s'affecte qu'à une séance de retenue.
CREATE OR REPLACE FUNCTION public.ent_dis_retenue_affectation_usage() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM public.ent_dis_retenue_seance s
                WHERE s.etablissement_id = NEW.etablissement_id AND s.id = NEW.seance_id AND s.usage <> 'retenue') THEN
        RAISE EXCEPTION 'ent_dis_retenue_affectation : séance d''accueil des exclus, pas de retenue' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_retenue_affectation_usage_trg ON public.ent_dis_retenue_affectation;
CREATE TRIGGER ent_dis_retenue_affectation_usage_trg BEFORE INSERT ON public.ent_dis_retenue_affectation
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_retenue_affectation_usage();

-- Un élève exclu de la classe, accueilli sur une séance d'accueil (lieu, adulte, travail). Présence pointée ;
-- l'absence d'un élève exclu de la classe relève de l'assiduité (socle 12), jamais d'une nouvelle punition (R-DS15).
CREATE TABLE IF NOT EXISTS public.ent_dis_accueil_exclusion (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    seance_id UUID NOT NULL,
    sanction_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    travail_prevu BOOLEAN NOT NULL DEFAULT false,
    presence TEXT CHECK (presence IS NULL OR presence IN ('present', 'absent')),
    pointe_par UUID,
    pointe_le TIMESTAMPTZ,
    annule_le TIMESTAMPTZ,
    affecte_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_accueil_exclusion_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_accueil_exclusion_pointage_chk CHECK ((presence IS NULL) = (pointe_le IS NULL)
        AND (pointe_le IS NULL) = (pointe_par IS NULL)),
    CONSTRAINT ent_dis_accueil_exclusion_seance_fk FOREIGN KEY (etablissement_id, seance_id)
        REFERENCES public.ent_dis_retenue_seance (etablissement_id, id),
    CONSTRAINT ent_dis_accueil_exclusion_sanction_fk FOREIGN KEY (etablissement_id, sanction_id)
        REFERENCES public.ent_dis_sanction (etablissement_id, id),
    CONSTRAINT ent_dis_accueil_exclusion_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_accueil_exclusion_actif_uq ON public.ent_dis_accueil_exclusion
    (etablissement_id, seance_id, eleve_id) WHERE annule_le IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_accueil_exclusion_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'INSERT' THEN
        IF NOT EXISTS (SELECT 1 FROM public.ent_dis_retenue_seance s
                        WHERE s.etablissement_id = NEW.etablissement_id AND s.id = NEW.seance_id
                          AND s.usage = 'accueil_exclusion') THEN
            RAISE EXCEPTION 'ent_dis_accueil_exclusion : séance de retenue, pas d''accueil des exclus' USING ERRCODE = '23514';
        END IF;
        RETURN NEW;
    END IF;
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_accueil_exclusion : un accueil s''annule, il ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.eleve_id <> OLD.eleve_id THEN
        IF public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
            NEW.modifie_le := now();
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'ent_dis_accueil_exclusion : l''élève ne change que par une fusion' USING ERRCODE = '23514';
    END IF;
    IF OLD.annule_le IS NOT NULL OR OLD.pointe_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_accueil_exclusion : accueil pointé ou annulé' USING ERRCODE = '23514';
    END IF;
    IF NEW.id <> OLD.id OR NEW.etablissement_id <> OLD.etablissement_id OR NEW.seance_id <> OLD.seance_id
       OR NEW.sanction_id <> OLD.sanction_id OR NEW.affecte_par <> OLD.affecte_par OR NEW.cree_le <> OLD.cree_le THEN
        RAISE EXCEPTION 'ent_dis_accueil_exclusion : identité fixe' USING ERRCODE = '23514';
    END IF;
    NEW.modifie_le := now();
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_accueil_exclusion_garde_trg ON public.ent_dis_accueil_exclusion;
CREATE TRIGGER ent_dis_accueil_exclusion_garde_trg BEFORE INSERT OR UPDATE OR DELETE ON public.ent_dis_accueil_exclusion
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_accueil_exclusion_garde();

-- ── Remise contrôlée d'un élève (R-DS41, DIS-296) et retour anticipé d'un séjour (DIS-297) ─────────────────────
-- Toujours à une personne que la règle de remise unique de l'ENT autorise ce jour-là (`ent_internat_remise`, même
-- point d'entrée que l'internat et l'infirmerie) ; jamais à une personne interdite. Ajout seul. Un élève majeur peut
-- partir seul (`remis_a_personne_id` NULL, `seul_majeur`). Le retour anticipé est une mesure de SÛRETÉ, distincte d'une
-- sanction : rattaché au séjour (socle 42), motif codé, sans texte libre.
CREATE TABLE IF NOT EXISTS public.ent_dis_remise_eleve (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    motif TEXT NOT NULL CHECK (motif IN ('mesure_conservatoire', 'exclusion', 'suspension_acces', 'retour_anticipe')),
    source_type TEXT CHECK (source_type IS NULL OR source_type IN ('sanction', 'mesure_conservatoire',
        'suspension_acces')),
    source_id UUID,
    sortie_id UUID,
    remis_a_personne_id UUID,
    seul_majeur BOOLEAN NOT NULL DEFAULT false,
    relation TEXT CHECK (relation IS NULL OR char_length(relation) <= 120),
    remis_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    remis_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_remise_eleve_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_remise_eleve_source_chk CHECK ((source_type IS NULL) = (source_id IS NULL)),
    CONSTRAINT ent_dis_remise_eleve_personne_chk CHECK (seul_majeur = (remis_a_personne_id IS NULL)),
    CONSTRAINT ent_dis_remise_eleve_sortie_chk CHECK ((motif = 'retour_anticipe') = (sortie_id IS NOT NULL)),
    CONSTRAINT ent_dis_remise_eleve_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_remise_eleve_personne_fk FOREIGN KEY (etablissement_id, remis_a_personne_id)
        REFERENCES public.ent_personne (etablissement_id, id),
    CONSTRAINT ent_dis_remise_eleve_sortie_fk FOREIGN KEY (etablissement_id, sortie_id)
        REFERENCES public.ent_sortie (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_remise_eleve_idx ON public.ent_dis_remise_eleve (etablissement_id, eleve_id, remis_le);
-- Ajout seul, sauf la fusion d'élèves (seule la colonne élève change).
CREATE OR REPLACE FUNCTION public.ent_dis_remise_eleve_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND NEW.eleve_id <> OLD.eleve_id
       AND public.ent_dis_seul_eleve_change(to_jsonb(OLD), to_jsonb(NEW)) THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'ent_dis_remise_eleve : ajout seul' USING ERRCODE = '23514';
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_remise_eleve_garde_trg ON public.ent_dis_remise_eleve;
CREATE TRIGGER ent_dis_remise_eleve_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_remise_eleve
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_remise_eleve_garde();

SELECT ent_rls_poser(ARRAY['ent_dis_sanction_jour', 'ent_dis_suspension_acces', 'ent_dis_accueil_exclusion',
                           'ent_dis_remise_eleve']);

-- ── Contre-revue D3 (M2) : effacement R511-13 IV du motif d'une mesure conservatoire ────────────────────────────
-- La garde de 2265 figeait le motif et refusait toute écriture après la levée : l'effacement en profondeur (R-DS25)
-- ne pouvait pas vider le motif de la mesure ni celui de sa levée. Recréée à l'identique, plus cette seule réécriture
-- (vers le texte d'effacement, toutes les autres colonnes inchangées).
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
    IF NEW.motif = public.ent_dis_texte_efface() AND OLD.motif <> NEW.motif
       AND NEW.levee_motif IS NOT DISTINCT FROM
           (CASE WHEN OLD.levee_motif IS NULL THEN NULL ELSE public.ent_dis_texte_efface() END)
       AND public.ent_dis_seul_eleve_change(to_jsonb(OLD) - 'motif' - 'levee_motif',
                                            to_jsonb(NEW) - 'motif' - 'levee_motif') THEN
        NEW.modifie_le := now();
        RETURN NEW;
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
