-- 2272 — Socle 13, lot D10 « vigilance et pilotage » (`13_DISCIPLINE.md` §13.2, §19.8, §21.4, §25 ; DIS-107,
-- DIS-238 à DIS-241, DIS-259, DIS-264, DIS-286 ; R-DS14 ; RG-17, RG-27). Règles de vigilance déterministes, alertes
-- et les faits qu'elles comptent (leurs raisons), suivi d'un élève par un adulte (durée bornée), signalements externes
-- tracés (« Faits établissement », procureur…, jamais envoyés par ScolIA). Le registre anonymisé, le bilan au conseil
-- d'administration, les indicateurs et le tableau de bord sont des lectures : aucune table.
-- Additive et rejouable (E8) ; à la fin de `migrate.rs` (règle 38) ; aucune colonne JSON ni tableau (D-036) ; clés
-- étrangères composites (E2) ; aucun texte libre sur l'élève ; aucun DELETE (E6) ; RLS par `ent_rls_poser` ;
-- fonctions avec `search_path` fixé ; listes élargies `NOT VALID`.

-- ── Listes élargies ─────────────────────────────────────────────────────────────────────────────────────────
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
    'eloignement', 'situation_lien', 'transmission',
    'vigilance_regle', 'alerte', 'eleve_suivi_adulte', 'signalement_externe', 'pilotage')) NOT VALID;

-- ── Règles de vigilance (DIS-107 ; S-1310 à S-1313) ────────────────────────────────────────────────────────
-- Une règle par indicateur et par établissement ; aucune règle ne sanctionne (R-DS14) ; ni notes ni moyennes lues.
CREATE TABLE IF NOT EXISTS public.ent_dis_vigilance_regle (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    indicateur TEXT NOT NULL CHECK (indicateur IN ('punitions', 'exclusions_cours', 'observations_negatives',
        'retenues_manquees', 'incidents')),
    seuil SMALLINT NOT NULL CHECK (seuil BETWEEN 2 AND 20),
    fenetre_jours SMALLINT NOT NULL CHECK (fenetre_jours BETWEEN 7 AND 120),
    actif BOOLEAN NOT NULL DEFAULT true,
    sensibilite TEXT CHECK (sensibilite IS NULL OR sensibilite IN ('basse', 'normale', 'haute')),
    modifie_par UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_vigilance_regle_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_vigilance_regle_indicateur_uq UNIQUE (etablissement_id, indicateur)
);
CREATE OR REPLACE FUNCTION public.ent_dis_vigilance_regle_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_vigilance_regle : une règle se désactive, elle ne se supprime pas'
            USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.indicateur, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.indicateur, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_dis_vigilance_regle : seuls le seuil, la fenêtre et l''activation se règlent'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_vigilance_regle_garde_trg ON public.ent_dis_vigilance_regle;
CREATE TRIGGER ent_dis_vigilance_regle_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_vigilance_regle
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_vigilance_regle_garde();

-- ── Alertes (DIS-238) et leurs faits (les raisons : des faits comptés, pas un JSON) ─────────────────────────
-- La règle est recopiée sur l'alerte (indicateur, seuil, fenêtre) : un réglage ultérieur ne réécrit pas ses raisons.
CREATE TABLE IF NOT EXISTS public.ent_dis_alerte (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    regle_id UUID NOT NULL,
    indicateur TEXT NOT NULL CHECK (indicateur IN ('punitions', 'exclusions_cours', 'observations_negatives',
        'retenues_manquees', 'incidents')),
    seuil SMALLINT NOT NULL CHECK (seuil BETWEEN 2 AND 20),
    fenetre_jours SMALLINT NOT NULL CHECK (fenetre_jours BETWEEN 7 AND 120),
    constatee_le DATE NOT NULL,
    valeur SMALLINT NOT NULL CHECK (valeur BETWEEN 1 AND 500),
    etat TEXT NOT NULL DEFAULT 'ouverte' CHECK (etat IN ('ouverte', 'prise_en_charge', 'close')),
    pris_en_charge_par UUID,
    pris_en_charge_le TIMESTAMPTZ,
    cloture TEXT CHECK (cloture IS NULL OR cloture IN ('entretien_eleve', 'contact_famille', 'suivi_educatif',
        'mesure_educative', 'deja_connu', 'sans_suite')),
    close_par UUID,
    close_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_alerte_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_alerte_prise_chk CHECK ((pris_en_charge_par IS NULL) = (pris_en_charge_le IS NULL)),
    CONSTRAINT ent_dis_alerte_close_chk CHECK ((etat = 'close') = (close_le IS NOT NULL)
        AND (close_le IS NULL) = (close_par IS NULL) AND (close_le IS NULL) = (cloture IS NULL)),
    CONSTRAINT ent_dis_alerte_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_dis_alerte_regle_fk FOREIGN KEY (etablissement_id, regle_id)
        REFERENCES public.ent_dis_vigilance_regle (etablissement_id, id)
);
-- Une seule alerte non close par élève et par règle : l'évaluation est idempotente.
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_alerte_ouverte_uq ON public.ent_dis_alerte
    (etablissement_id, eleve_id, regle_id) WHERE etat <> 'close';
CREATE INDEX IF NOT EXISTS ent_dis_alerte_etat_idx ON public.ent_dis_alerte (etablissement_id, etat, constatee_le);
CREATE OR REPLACE FUNCTION public.ent_dis_alerte_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_alerte : une alerte se clôt, elle ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.eleve_id, NEW.regle_id, NEW.indicateur, NEW.seuil, NEW.fenetre_jours,
        NEW.constatee_le, NEW.valeur, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.eleve_id, OLD.regle_id, OLD.indicateur, OLD.seuil,
        OLD.fenetre_jours, OLD.constatee_le, OLD.valeur, OLD.cree_le)
       OR OLD.etat = 'close' THEN
        RAISE EXCEPTION 'ent_dis_alerte : une alerte close est figée ; ses raisons ne changent pas'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_alerte_garde_trg ON public.ent_dis_alerte;
CREATE TRIGGER ent_dis_alerte_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_alerte
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_alerte_garde();

CREATE TABLE IF NOT EXISTS public.ent_dis_alerte_fait (
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    alerte_id UUID NOT NULL,
    objet_type TEXT NOT NULL CHECK (objet_type IN ('punition', 'exclusion_cours', 'observation',
        'retenue_affectation', 'implique')),
    objet_id UUID NOT NULL,
    fait_le DATE NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_alerte_fait_pk PRIMARY KEY (etablissement_id, alerte_id, objet_type, objet_id),
    CONSTRAINT ent_dis_alerte_fait_alerte_fk FOREIGN KEY (etablissement_id, alerte_id)
        REFERENCES public.ent_dis_alerte (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS ent_dis_alerte_fait_objet_idx ON public.ent_dis_alerte_fait
    (etablissement_id, objet_type, objet_id);
DROP TRIGGER IF EXISTS ent_dis_alerte_fait_ajout_seul_trg ON public.ent_dis_alerte_fait;
CREATE TRIGGER ent_dis_alerte_fait_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_dis_alerte_fait
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_ajout_seul();

-- ── Suivre un élève (DIS-239) : un adulte reçoit les avis internes de ses punitions et incidents, 90 jours au plus ──
CREATE TABLE IF NOT EXISTS public.ent_dis_eleve_suivi_adulte (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    user_id UUID NOT NULL,
    debut DATE NOT NULL,
    fin DATE NOT NULL,
    arrete_le TIMESTAMPTZ,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_eleve_suivi_adulte_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_eleve_suivi_adulte_duree_chk CHECK (fin > debut AND fin <= debut + 90),
    CONSTRAINT ent_dis_eleve_suivi_adulte_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS ent_dis_eleve_suivi_adulte_actif_uq ON public.ent_dis_eleve_suivi_adulte
    (etablissement_id, eleve_id, user_id) WHERE arrete_le IS NULL;
CREATE OR REPLACE FUNCTION public.ent_dis_eleve_suivi_adulte_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_dis_eleve_suivi_adulte : un suivi s''arrête, il ne se supprime pas'
            USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.eleve_id, NEW.user_id, NEW.debut, NEW.fin, NEW.cree_le)
        IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.eleve_id, OLD.user_id, OLD.debut, OLD.fin, OLD.cree_le)
       OR OLD.arrete_le IS NOT NULL THEN
        RAISE EXCEPTION 'ent_dis_eleve_suivi_adulte : seul l''arrêt se pose, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_dis_eleve_suivi_adulte_garde_trg ON public.ent_dis_eleve_suivi_adulte;
CREATE TRIGGER ent_dis_eleve_suivi_adulte_garde_trg BEFORE UPDATE OR DELETE ON public.ent_dis_eleve_suivi_adulte
    FOR EACH ROW EXECUTE FUNCTION public.ent_dis_eleve_suivi_adulte_garde();

-- ── Signalements externes tracés (DIS-286, RG-17, Q-DS12) : référence et date, sans texte ; ajout seul ─────────
CREATE TABLE IF NOT EXISTS public.ent_dis_signalement_externe (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    destinataire TEXT NOT NULL CHECK (destinataire IN ('faits_etablissement', 'procureur', 'information_preoccupante',
        'police', 'equipe_mobile_securite', 'retrait_contenu')),
    objet_type TEXT NOT NULL CHECK (objet_type IN ('incident', 'situation', 'aucun')),
    objet_id UUID,
    signale_le DATE NOT NULL,
    reference TEXT CHECK (reference IS NULL OR (char_length(btrim(reference)) BETWEEN 1 AND 80
        AND position(E'\n' IN reference) = 0)),
    par_user_id UUID NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_dis_signalement_externe_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_dis_signalement_externe_objet_chk CHECK ((objet_type = 'aucun') = (objet_id IS NULL))
);
CREATE INDEX IF NOT EXISTS ent_dis_signalement_externe_objet_idx ON public.ent_dis_signalement_externe
    (etablissement_id, objet_type, objet_id);
DROP TRIGGER IF EXISTS ent_dis_signalement_externe_ajout_seul_trg ON public.ent_dis_signalement_externe;
CREATE TRIGGER ent_dis_signalement_externe_ajout_seul_trg BEFORE UPDATE OR DELETE
    ON public.ent_dis_signalement_externe FOR EACH ROW EXECUTE FUNCTION public.ent_dis_ajout_seul();

SELECT ent_rls_poser(ARRAY['ent_dis_vigilance_regle', 'ent_dis_alerte', 'ent_dis_alerte_fait',
                           'ent_dis_eleve_suivi_adulte', 'ent_dis_signalement_externe']);
