-- Socle 41 (internat), palier I8 « Rentrée et installation » — migration 711 (numéros 711–712 confiés au palier par le
-- coordinateur ; la conception prévoyait 2832, la plage 2830–2839 du socle 41 étant en partie consommée).
-- Réf. : docs/socles/41_INTERNAT.md §15, §19.11 (INT-220 à INT-224), §24 ; livraison : docs/socles/41_INTERNAT_I8_LIVRAISON.md.
--
-- Contenu : la campagne d'installation de rentrée (reprend NI-44 à NI-48, corrige DI-07).
--   1. `ent_internat_installation_campagne` : une campagne par année scolaire (titre, lieu, durée d'un créneau, familles
--      par créneau, fenêtre de réservation) ;
--   2. `ent_internat_installation_jour` : jours et heures d'ouverture (heure MURALE de l'établissement) ;
--   3. `ent_internat_installation_creneau_ferme` : créneaux fermés à la réservation ;
--   4. `ent_internat_installation_reservation` : une réservation CONFIRMÉE au plus par élève et par campagne ; une
--      annulation est datée (jamais supprimée) ; le déplacement annule puis réserve dans la même transaction.
--
-- La réservation désigne un élève du socle 2 (jamais un nom tapé) et naît d'un POST authentifié (DI-07 : aucune
-- confirmation par un GET). Aucune fonction nouvelle (les déclencheurs réutilisent `ent_internat_sans_suppression` de
-- 2820 et `ent_internat_sans_truncate` de 2824). Aucune colonne JSON (D-036), aucun BYTEA (E5). Additive et rejouable (E8).

SET search_path = pg_catalog, public, pg_temp;

-- ───────────────────────── 1. Campagne (INT-220) ─────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_internat_installation_campagne (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    annee_id UUID NOT NULL,
    titre TEXT NOT NULL,
    lieu TEXT,
    duree_creneau_min SMALLINT NOT NULL,
    familles_par_creneau SMALLINT NOT NULL,
    -- Fenêtre de réservation (jours de l'établissement, bornes comprises).
    ouverte_du DATE NOT NULL,
    ouverte_au DATE NOT NULL,
    modifie_par UUID NOT NULL REFERENCES public.ent_user (id),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_internat_installation_campagne_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_internat_installation_campagne_annee_uq UNIQUE (etablissement_id, annee_id),
    CONSTRAINT ent_internat_installation_campagne_annee_cfk FOREIGN KEY (etablissement_id, annee_id)
        REFERENCES public.ent_annee_scolaire (etablissement_id, id),
    CONSTRAINT ent_internat_installation_campagne_titre_chk CHECK (char_length(btrim(titre)) BETWEEN 1 AND 120),
    CONSTRAINT ent_internat_installation_campagne_lieu_chk CHECK (lieu IS NULL OR char_length(lieu) <= 200),
    CONSTRAINT ent_internat_installation_campagne_duree_chk CHECK (duree_creneau_min BETWEEN 5 AND 240),
    CONSTRAINT ent_internat_installation_campagne_familles_chk CHECK (familles_par_creneau BETWEEN 1 AND 50),
    CONSTRAINT ent_internat_installation_campagne_fenetre_chk CHECK (ouverte_au >= ouverte_du)
);

DROP TRIGGER IF EXISTS ent_internat_installation_campagne_sans_suppression ON public.ent_internat_installation_campagne;
CREATE TRIGGER ent_internat_installation_campagne_sans_suppression
    BEFORE DELETE ON public.ent_internat_installation_campagne
    FOR EACH ROW EXECUTE FUNCTION public.ent_internat_sans_suppression();

-- ───────────────────────── 2. Jours d'ouverture ─────────────────────────
-- Remplacés en bloc à chaque configuration (table de paramétrage, sans historique propre : la configuration est tracée
-- par l'événement `internat.installation_configuree`). Un jour ne se retire pas s'il porte une réservation confirmée
-- (contrôlé par le service).
CREATE TABLE IF NOT EXISTS public.ent_internat_installation_jour (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    campagne_id UUID NOT NULL,
    jour DATE NOT NULL,
    ouverture TIME NOT NULL,
    fermeture TIME NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_internat_installation_jour_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_internat_installation_jour_uq UNIQUE (etablissement_id, campagne_id, jour),
    CONSTRAINT ent_internat_installation_jour_campagne_cfk FOREIGN KEY (etablissement_id, campagne_id)
        REFERENCES public.ent_internat_installation_campagne (etablissement_id, id),
    CONSTRAINT ent_internat_installation_jour_heures_chk CHECK (fermeture > ouverture)
);

-- ───────────────────────── 3. Créneaux fermés ─────────────────────────
-- `debut` : heure murale du créneau fermé, le jour donné (comparée aux créneaux calculés).
CREATE TABLE IF NOT EXISTS public.ent_internat_installation_creneau_ferme (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    campagne_id UUID NOT NULL,
    jour DATE NOT NULL,
    debut TIME NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_internat_installation_creneau_ferme_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_internat_installation_creneau_ferme_uq UNIQUE (etablissement_id, campagne_id, jour, debut),
    CONSTRAINT ent_internat_installation_creneau_ferme_campagne_cfk FOREIGN KEY (etablissement_id, campagne_id)
        REFERENCES public.ent_internat_installation_campagne (etablissement_id, id)
);

-- ───────────────────────── 4. Réservations (INT-222 à INT-224) ─────────────────────────
CREATE TABLE IF NOT EXISTS public.ent_internat_installation_reservation (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    campagne_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    -- Créneau réservé : jour et heure murale de début (l'instant UTC se calcule avec le fuseau de l'établissement).
    jour DATE NOT NULL,
    debut TIME NOT NULL,
    -- Compte qui a réservé (titulaire, élève majeur, ou responsable de l'internat pour le compte d'une famille).
    par_user_id UUID NOT NULL REFERENCES public.ent_user (id),
    -- Réservée pour la famille par le responsable de l'internat (famille sans compte, hors fenêtre).
    par_l_internat BOOLEAN NOT NULL,
    statut TEXT NOT NULL,
    annule_le TIMESTAMPTZ,
    annule_par UUID REFERENCES public.ent_user (id),
    -- Réservation qui remplace celle-ci (déplacement), pour relire le parcours.
    remplacee_par UUID,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_internat_installation_reservation_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_internat_installation_reservation_campagne_cfk FOREIGN KEY (etablissement_id, campagne_id)
        REFERENCES public.ent_internat_installation_campagne (etablissement_id, id),
    CONSTRAINT ent_internat_installation_reservation_eleve_cfk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES public.ent_eleve (etablissement_id, id),
    CONSTRAINT ent_internat_installation_reservation_remplacee_cfk FOREIGN KEY (etablissement_id, remplacee_par)
        REFERENCES public.ent_internat_installation_reservation (etablissement_id, id),
    CONSTRAINT ent_internat_installation_reservation_statut_chk CHECK (statut IN ('confirmee', 'annulee')),
    CONSTRAINT ent_internat_installation_reservation_annulation_chk CHECK (
        (statut = 'confirmee' AND annule_le IS NULL AND annule_par IS NULL AND remplacee_par IS NULL)
        OR (statut = 'annulee' AND annule_le IS NOT NULL AND annule_par IS NOT NULL))
);
-- Une seule réservation confirmée par élève et par campagne.
CREATE UNIQUE INDEX IF NOT EXISTS ent_internat_installation_reservation_confirmee_uq
    ON public.ent_internat_installation_reservation (etablissement_id, campagne_id, eleve_id)
    WHERE statut = 'confirmee';
CREATE INDEX IF NOT EXISTS ent_internat_installation_reservation_creneau_idx
    ON public.ent_internat_installation_reservation (etablissement_id, campagne_id, jour, debut)
    WHERE statut = 'confirmee';

DROP TRIGGER IF EXISTS ent_internat_installation_reservation_sans_suppression
    ON public.ent_internat_installation_reservation;
CREATE TRIGGER ent_internat_installation_reservation_sans_suppression
    BEFORE DELETE ON public.ent_internat_installation_reservation
    FOR EACH ROW EXECUTE FUNCTION public.ent_internat_sans_suppression();

-- ───────────────────────── 5. TRUNCATE interdit, RLS ─────────────────────────
DO $$
DECLARE
    t TEXT;
BEGIN
    FOREACH t IN ARRAY ARRAY['ent_internat_installation_campagne', 'ent_internat_installation_jour',
                             'ent_internat_installation_creneau_ferme', 'ent_internat_installation_reservation']
    LOOP
        EXECUTE format('DROP TRIGGER IF EXISTS %I ON public.%I', t || '_sans_truncate', t);
        EXECUTE format('CREATE TRIGGER %I BEFORE TRUNCATE ON public.%I FOR EACH STATEMENT '
                       'EXECUTE FUNCTION public.ent_internat_sans_truncate()', t || '_sans_truncate', t);
    END LOOP;
END
$$;

SELECT public.ent_rls_poser(ARRAY['ent_internat_installation_campagne', 'ent_internat_installation_jour',
                                  'ent_internat_installation_creneau_ferme', 'ent_internat_installation_reservation']);
