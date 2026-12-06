-- 6410 — Socle 34 santé, lot S2a « mouvements et registre » (`34_SANTE.md` §10.1, §14.2, §22, §30.6, §30.7 ;
-- SAN-120 à 129, 134 à 136, 301, 302, 318 ; R-S9, R-S35, R-S43, R-S50 ; CS-14, CS-17, CS-18, CS-63, CS-65).
-- Numéro pris dans la plage « 3000 + 100 × socle » du socle 34 (6400–6499), réserve 6410–6489 : la plage d'extension
-- 720–721 est épuisée ; 6410–6412 vérifiés libres sur ENT et sur toutes les branches distantes le 2026-11-30
-- (S2a 6410, S2b 6411, S2c 6412).
--
-- 1. Fermetures de l'infirmerie (`ent_san_fermeture`) : absence, poste vacant, formation… ; datées, rouvertes une fois.
--    Infirmerie fermée = fermeture en cours OU aucun soignant en fonction au cercle (calculé par le service, CS-63).
-- 2. Mouvements (`ent_san_mouvement`, partie N-1 du registre, évolution de `ent_infirmerie_passage`) : envoi, arrivée
--    (heure déclarée et heure de saisie, R-S9), repos, issue, appel des secours, premiers secours validés,
--    confidentialité (R-S50 : aucun lieu publié). **Aucun motif, aucun soin, aucun texte libre** : N-1 ne porte pas
--    de donnée de soins (R-S2). Les faits ne se réécrivent pas : chaque étape se pose une fois ; une erreur se corrige
--    par une entrée liée (`ent_san_mouvement_correction`, ajout seul).
-- 3. Mesures de premiers secours (`ent_san_mouvement_mesure`) : liste fermée de codes, une ligne par mesure (D-036).
-- 4. Journal des accès santé : catégories `registre`, `registre_export`, `mouvements`.
-- Les passages hérités (`ent_infirmerie_passage`) ne sont pas repris ici (MIG-7, lot S2 suivant) : l'UI historique
-- continue de les écrire. Additive et rejouable ; fonctions à `search_path` fixé, relations `public.` ; RLS par
-- `ent_rls_poser`.

-- ─────────────────────────── 1. Fermetures de l'infirmerie ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_fermeture (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    debut TIMESTAMPTZ NOT NULL,
    fin_prevue TIMESTAMPTZ,
    motif TEXT NOT NULL CHECK (motif IN ('absence', 'poste_vacant', 'formation', 'sortie_scolaire', 'autre')),
    declaree_par UUID NOT NULL,
    declaree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    rouverte_le TIMESTAMPTZ,
    rouverte_par UUID,
    CONSTRAINT ent_san_fermeture_etab_id_uniq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_san_fermeture_dates_chk CHECK (fin_prevue IS NULL OR fin_prevue > debut),
    CONSTRAINT ent_san_fermeture_reouverture_chk CHECK ((rouverte_le IS NULL) = (rouverte_par IS NULL))
);
CREATE INDEX IF NOT EXISTS ent_san_fermeture_etab_idx ON public.ent_san_fermeture (etablissement_id, debut);

CREATE OR REPLACE FUNCTION public.ent_san_fermeture_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_fermeture : une fermeture ne se supprime pas (réouverture datée)' USING ERRCODE = '23514';
    END IF;
    IF OLD.rouverte_le IS NOT NULL OR NEW.rouverte_le IS NULL
       OR (NEW.id, NEW.etablissement_id, NEW.debut, NEW.fin_prevue, NEW.motif, NEW.declaree_par, NEW.declaree_le)
          IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.debut, OLD.fin_prevue, OLD.motif, OLD.declaree_par,
                            OLD.declaree_le) THEN
        RAISE EXCEPTION 'ent_san_fermeture : seule la réouverture se pose, une fois' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;
DROP TRIGGER IF EXISTS ent_san_fermeture_garde_trg ON public.ent_san_fermeture;
CREATE TRIGGER ent_san_fermeture_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_fermeture
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_fermeture_garde();

-- ─────────────────────────── 2. Mouvements ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_mouvement (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    -- Envoyé (professeur, vie scolaire), venu seul, ou premiers secours saisis infirmerie fermée (SAN-125).
    origine TEXT NOT NULL CHECK (origine IN ('envoye', 'venu_seul', 'premiers_secours')),
    envoye_par UUID,
    envoye_le TIMESTAMPTZ,
    -- SAN-302 : prioritaire signalé par l'envoyeur, sans motif.
    urgent BOOLEAN NOT NULL DEFAULT false,
    -- Arrivée : heure déclarée (SAN-301, saisie différée) et heure de saisie, toutes deux gardées.
    arrivee_le TIMESTAMPTZ,
    arrivee_saisie_le TIMESTAMPTZ,
    arrivee_par UUID,
    contexte TEXT NOT NULL DEFAULT 'journee' CHECK (contexte IN ('journee', 'nuit_internat', 'sortie')),
    -- R-S50 : aucun lieu publié, aucun avis, exclu des vues de la vie scolaire, de la famille et des statistiques
    -- nominatives. Se décide à l'arrivée, par l'infirmière.
    confidentiel BOOLEAN NOT NULL DEFAULT false,
    -- Situation « à l'infirmerie » (ou neutre) publiée à l'appel (socle 12), posée une fois après l'arrivée.
    situation_id UUID,
    repos_jusqua TIMESTAMPTZ,
    issue TEXT CHECK (issue IS NULL OR issue IN ('retour_classe', 'domicile', 'transport_famille', 'internat',
        'secours', 'parti_sans_autorisation', 'non_arrive')),
    issue_le TIMESTAMPTZ,
    issue_saisie_le TIMESTAMPTZ,
    issue_par UUID,
    -- SAN-136 : appel des secours (numéro, heure d'appel, heure d'arrivée) ; l'hôpital d'orientation attend N-2.
    secours_numero TEXT CHECK (secours_numero IS NULL OR secours_numero IN ('15', '18', '112', '114')),
    secours_appel_le TIMESTAMPTZ,
    secours_arrivee_le TIMESTAMPTZ,
    -- SAN-126 : un mouvement de premiers secours est validé une fois par l'infirmière.
    valide_le TIMESTAMPTZ,
    valide_par UUID,
    -- Annulation (saisie sur le mauvais élève…) : seulement par une correction tracée (R-S9).
    annule_le TIMESTAMPTZ,
    annule_par UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_san_mouvement_etab_id_uniq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_san_mouvement_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id) ON DELETE RESTRICT,
    CONSTRAINT ent_san_mouvement_envoi_chk CHECK ((origine = 'envoye') = (envoye_par IS NOT NULL)
        AND (envoye_par IS NULL) = (envoye_le IS NULL) AND (urgent = false OR origine = 'envoye')),
    CONSTRAINT ent_san_mouvement_arrivee_chk CHECK ((arrivee_le IS NULL) = (arrivee_saisie_le IS NULL)
        AND (arrivee_le IS NULL) = (arrivee_par IS NULL)
        AND (origine = 'envoye' OR arrivee_le IS NOT NULL)
        AND (envoye_le IS NULL OR arrivee_le IS NULL OR arrivee_le >= envoye_le - interval '5 minutes')),
    CONSTRAINT ent_san_mouvement_issue_chk CHECK ((issue IS NULL) = (issue_le IS NULL)
        AND (issue IS NULL) = (issue_saisie_le IS NULL)
        -- Auteur de l'issue obligatoire, sauf « jamais arrivé » posé par la péremption d'un envoi d'un jour passé.
        AND (issue IS NOT NULL OR issue_par IS NULL) AND (issue_par IS NOT NULL OR issue IS NULL OR issue = 'non_arrive')
        AND ((issue = 'non_arrive') = (issue IS NOT NULL AND arrivee_le IS NULL))),
        -- L'ordre arrivée → issue se vérifie au service sur les heures EFFECTIVES (corrections comprises), pas ici.
    CONSTRAINT ent_san_mouvement_secours_chk CHECK ((secours_numero IS NULL) = (secours_appel_le IS NULL)
        AND (secours_numero IS NULL OR issue = 'secours') AND (issue IS DISTINCT FROM 'secours' OR secours_numero IS NOT NULL)
        AND (secours_arrivee_le IS NULL OR (secours_appel_le IS NOT NULL AND secours_arrivee_le >= secours_appel_le))),
    CONSTRAINT ent_san_mouvement_validation_chk CHECK ((valide_le IS NULL) = (valide_par IS NULL)
        AND (valide_le IS NULL OR origine = 'premiers_secours')),
    CONSTRAINT ent_san_mouvement_confidentiel_chk CHECK (NOT confidentiel OR origine <> 'premiers_secours'),
    CONSTRAINT ent_san_mouvement_repos_chk CHECK (repos_jusqua IS NULL OR (arrivee_le IS NOT NULL AND repos_jusqua > arrivee_le)),
    CONSTRAINT ent_san_mouvement_annulation_chk CHECK ((annule_le IS NULL) = (annule_par IS NULL))
);
CREATE INDEX IF NOT EXISTS ent_san_mouvement_jour_idx ON public.ent_san_mouvement (etablissement_id, arrivee_le);
CREATE INDEX IF NOT EXISTS ent_san_mouvement_eleve_idx ON public.ent_san_mouvement (etablissement_id, eleve_id, cree_le);
-- Un seul mouvement ouvert par élève (envoyé ou présent, sans issue ni annulation).
CREATE UNIQUE INDEX IF NOT EXISTS ent_san_mouvement_ouvert_uniq ON public.ent_san_mouvement (etablissement_id, eleve_id)
    WHERE issue IS NULL AND annule_le IS NULL;

CREATE OR REPLACE FUNCTION public.ent_san_mouvement_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'ent_san_mouvement : un mouvement ne se supprime pas (annulation par correction)'
            USING ERRCODE = '23514';
    END IF;
    -- Identité et envoi : figés.
    IF (NEW.id, NEW.etablissement_id, NEW.eleve_id, NEW.origine, NEW.envoye_par, NEW.envoye_le, NEW.urgent, NEW.cree_le)
       IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.eleve_id, OLD.origine, OLD.envoye_par, OLD.envoye_le,
                         OLD.urgent, OLD.cree_le) THEN
        RAISE EXCEPTION 'ent_san_mouvement : l''élève et l''envoi sont figés' USING ERRCODE = '23514';
    END IF;
    -- Arrivée, contexte et confidentialité : posés une fois, avec l'arrivée.
    IF OLD.arrivee_le IS NOT NULL AND (NEW.arrivee_le, NEW.arrivee_saisie_le, NEW.arrivee_par, NEW.contexte,
                                       NEW.confidentiel)
          IS DISTINCT FROM (OLD.arrivee_le, OLD.arrivee_saisie_le, OLD.arrivee_par, OLD.contexte, OLD.confidentiel) THEN
        RAISE EXCEPTION 'ent_san_mouvement : l''arrivée se pose une fois (corriger par une entrée liée)'
            USING ERRCODE = '23514';
    END IF;
    IF OLD.arrivee_le IS NULL AND NEW.arrivee_le IS NULL
       AND (NEW.contexte, NEW.confidentiel) IS DISTINCT FROM (OLD.contexte, OLD.confidentiel) THEN
        RAISE EXCEPTION 'ent_san_mouvement : contexte et confidentialité se posent à l''arrivée' USING ERRCODE = '23514';
    END IF;
    IF OLD.situation_id IS NOT NULL AND NEW.situation_id IS DISTINCT FROM OLD.situation_id THEN
        RAISE EXCEPTION 'ent_san_mouvement : la situation publiée se pose une fois' USING ERRCODE = '23514';
    END IF;
    -- Issue et secours : posés une fois ; l'heure d'arrivée des secours se pose une fois, après l'appel.
    IF OLD.issue IS NOT NULL AND (NEW.issue, NEW.issue_le, NEW.issue_saisie_le, NEW.issue_par, NEW.secours_numero,
                                  NEW.secours_appel_le, NEW.repos_jusqua)
          IS DISTINCT FROM (OLD.issue, OLD.issue_le, OLD.issue_saisie_le, OLD.issue_par, OLD.secours_numero,
                            OLD.secours_appel_le, OLD.repos_jusqua) THEN
        RAISE EXCEPTION 'ent_san_mouvement : l''issue se pose une fois (corriger par une entrée liée)'
            USING ERRCODE = '23514';
    END IF;
    IF OLD.secours_arrivee_le IS NOT NULL AND NEW.secours_arrivee_le IS DISTINCT FROM OLD.secours_arrivee_le THEN
        RAISE EXCEPTION 'ent_san_mouvement : l''arrivée des secours se pose une fois' USING ERRCODE = '23514';
    END IF;
    IF OLD.valide_le IS NOT NULL AND (NEW.valide_le, NEW.valide_par) IS DISTINCT FROM (OLD.valide_le, OLD.valide_par) THEN
        RAISE EXCEPTION 'ent_san_mouvement : la validation se pose une fois' USING ERRCODE = '23514';
    END IF;
    -- Annulation : une fois, seulement avec la correction « annulation » déjà écrite (R-S9).
    IF OLD.annule_le IS NOT NULL AND (NEW.annule_le, NEW.annule_par) IS DISTINCT FROM (OLD.annule_le, OLD.annule_par) THEN
        RAISE EXCEPTION 'ent_san_mouvement : l''annulation se pose une fois' USING ERRCODE = '23514';
    END IF;
    IF OLD.annule_le IS NULL AND NEW.annule_le IS NOT NULL AND NOT EXISTS (
           SELECT 1 FROM public.ent_san_mouvement_correction c
            WHERE c.etablissement_id = NEW.etablissement_id AND c.mouvement_id = NEW.id AND c.champ = 'annulation') THEN
        RAISE EXCEPTION 'ent_san_mouvement : une annulation exige une correction tracée' USING ERRCODE = '23514';
    END IF;
    IF OLD.annule_le IS NOT NULL AND ROW(NEW.*) IS DISTINCT FROM ROW(OLD.*) THEN
        RAISE EXCEPTION 'ent_san_mouvement : un mouvement annulé ne change plus' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

-- ─────────────────────────── 3. Corrections (ajout seul, R-S9) ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_mouvement_correction (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    mouvement_id UUID NOT NULL,
    champ TEXT NOT NULL CHECK (champ IN ('arrivee_le', 'issue_le', 'annulation')),
    valeur TIMESTAMPTZ,
    motif TEXT NOT NULL CHECK (length(btrim(motif)) BETWEEN 10 AND 300 AND motif !~ '[\r\n]'),
    par UUID NOT NULL,
    le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_san_mouvement_correction_valeur_chk CHECK ((champ = 'annulation') = (valeur IS NULL)),
    CONSTRAINT ent_san_mouvement_correction_mouvement_fk FOREIGN KEY (etablissement_id, mouvement_id)
        REFERENCES public.ent_san_mouvement (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_san_mouvement_correction_idx
    ON public.ent_san_mouvement_correction (etablissement_id, mouvement_id, le);
DROP TRIGGER IF EXISTS ent_san_mouvement_correction_ajout_seul_trg ON public.ent_san_mouvement_correction;
CREATE TRIGGER ent_san_mouvement_correction_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_mouvement_correction
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

-- La garde du mouvement lit les corrections : créée après elles.
DROP TRIGGER IF EXISTS ent_san_mouvement_garde_trg ON public.ent_san_mouvement;
CREATE TRIGGER ent_san_mouvement_garde_trg BEFORE UPDATE OR DELETE ON public.ent_san_mouvement
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_mouvement_garde();

-- ─────────────────────────── 4. Mesures de premiers secours (codes, ajout seul) ───────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_san_mouvement_mesure (
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    mouvement_id UUID NOT NULL,
    code TEXT NOT NULL CHECK (code IN ('repos_allonge', 'froid', 'pansement', 'lavage_plaie', 'surveillance',
        'position_laterale', 'sucre', 'appel_15', 'appel_famille', 'appel_infirmiere')),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (etablissement_id, mouvement_id, code),
    CONSTRAINT ent_san_mouvement_mesure_mouvement_fk FOREIGN KEY (etablissement_id, mouvement_id)
        REFERENCES public.ent_san_mouvement (etablissement_id, id) ON DELETE RESTRICT
);
DROP TRIGGER IF EXISTS ent_san_mouvement_mesure_ajout_seul_trg ON public.ent_san_mouvement_mesure;
CREATE TRIGGER ent_san_mouvement_mesure_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_san_mouvement_mesure
    FOR EACH ROW EXECUTE FUNCTION public.ent_san_ajout_seul();

-- ─────────────────────────── 5. Journal des accès : catégories du registre ───────────────────────────
-- `NOT VALID` : le rejeu de 721 (CREATE TABLE IF NOT EXISTS) ne touche pas la contrainte ; aucune ligne existante
-- n'est hors liste (la liste ne fait que s'élargir).
ALTER TABLE public.ent_san_acces DROP CONSTRAINT IF EXISTS ent_san_acces_categorie_check;
ALTER TABLE public.ent_san_acces ADD CONSTRAINT ent_san_acces_categorie_check CHECK (categorie IN ('fiche', 'fiche_pdf',
    'pai', 'pai_piece', 'pai_organisation', 'pai_a_reviser', 'passages', 'fiche_urgence', 'fiche_urgence_complete',
    'journal', 'configuration', 'dossier_dpo', 'registre', 'registre_export', 'mouvements')) NOT VALID;

SELECT public.ent_rls_poser(ARRAY['ent_san_fermeture', 'ent_san_mouvement', 'ent_san_mouvement_correction',
    'ent_san_mouvement_mesure']);
