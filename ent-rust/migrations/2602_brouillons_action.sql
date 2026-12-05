-- 2602 — Socle 30, lot CH3 : brouillons d'action, table PARTAGÉE par l'assistant, la palette (29) et les règles (31)
-- (`30_ASSISTANT_IA.md` §26.2, IA_COEUR §6.1). Un brouillon est une commande préparée avec son aperçu : rien n'est écrit dans le
-- métier tant qu'un geste humain n'a pas confirmé. Les paramètres sont TYPÉS (une seule colonne de valeur remplie, contrôlée) :
-- aucune colonne JSON, tableau ni BYTEA (D-036). Textes de contenu SCELLÉS (`champs_chiffres`). Additive, rejouable, RLS.
-- Règle 38 : fin de tableau ; les fonctions portent leur `search_path`.

CREATE TABLE IF NOT EXISTS public.ent_brouillon_action (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    origine TEXT NOT NULL,
    commande_code TEXT NOT NULL,
    auteur_user_id UUID,
    destinataire_user_id UUID,
    destinataire_mission_id UUID,
    regle_execution_id UUID,
    conversation_id UUID,
    niveau TEXT NOT NULL,
    empreinte TEXT NOT NULL,
    apercu_texte_scelle TEXT NOT NULL,
    commentaire_ia_scelle TEXT,
    etat TEXT NOT NULL DEFAULT 'propose',
    expire_le TIMESTAMPTZ NOT NULL,
    session_creation_id UUID,
    cle_idempotence TEXT NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_brouillon_action_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_brouillon_action_idem_uq UNIQUE (etablissement_id, cle_idempotence),
    CONSTRAINT ent_brouillon_action_origine_chk CHECK (origine IN ('assistant', 'palette', 'regle', 'controle')),
    CONSTRAINT ent_brouillon_action_niveau_chk CHECK (niveau IN ('N1', 'N2', 'N3')),
    CONSTRAINT ent_brouillon_action_etat_chk CHECK (etat IN (
        'propose', 'confirme', 'execute', 'abandonne', 'expire', 'refuse_reverification', 'echec')),
    CONSTRAINT ent_brouillon_action_empreinte_chk CHECK (empreinte ~ '^[0-9a-f]{64}$'),
    -- Une règle ou un contrôle n'a pas d'auteur ; tout autre brouillon en a un.
    CONSTRAINT ent_brouillon_action_auteur_chk CHECK ((origine IN ('regle', 'controle')) = (auteur_user_id IS NULL)),
    -- Un seul destinataire : une personne OU une mission (jamais les deux).
    CONSTRAINT ent_brouillon_action_dest_chk CHECK (destinataire_user_id IS NULL OR destinataire_mission_id IS NULL),
    -- Le destinataire d'un brouillon de règle ou de contrôle est obligatoire (sinon personne ne peut le confirmer).
    CONSTRAINT ent_brouillon_action_dest_regle_chk CHECK (
        origine NOT IN ('regle', 'controle') OR destinataire_user_id IS NOT NULL OR destinataire_mission_id IS NOT NULL),
    CONSTRAINT ent_brouillon_action_code_chk CHECK (length(btrim(commande_code)) > 0 AND length(btrim(cle_idempotence)) > 0)
);
CREATE INDEX IF NOT EXISTS ent_brouillon_action_auteur_idx ON public.ent_brouillon_action (etablissement_id, auteur_user_id, etat);
CREATE INDEX IF NOT EXISTS ent_brouillon_action_expire_idx ON public.ent_brouillon_action (etablissement_id, expire_le) WHERE etat = 'propose';

CREATE TABLE IF NOT EXISTS public.ent_brouillon_parametre (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    brouillon_id UUID NOT NULL,
    nom TEXT NOT NULL,
    type TEXT NOT NULL,
    valeur_uuid UUID,
    valeur_date DATE,
    valeur_instant TIMESTAMPTZ,
    valeur_entier BIGINT,
    valeur_decimal NUMERIC(18, 4),
    valeur_texte_scelle TEXT,
    valeur_code TEXT,
    valeur_booleen BOOLEAN,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_brouillon_parametre_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_brouillon_parametre_nom_uq UNIQUE (etablissement_id, brouillon_id, nom),
    CONSTRAINT ent_brouillon_parametre_type_chk CHECK (type IN (
        'uuid', 'date', 'instant', 'entier', 'decimal', 'texte_court', 'code', 'booleen')),
    -- Une seule colonne de valeur remplie, celle du type.
    CONSTRAINT ent_brouillon_parametre_valeur_chk CHECK (
        (CASE WHEN valeur_uuid IS NOT NULL THEN 1 ELSE 0 END + CASE WHEN valeur_date IS NOT NULL THEN 1 ELSE 0 END
         + CASE WHEN valeur_instant IS NOT NULL THEN 1 ELSE 0 END + CASE WHEN valeur_entier IS NOT NULL THEN 1 ELSE 0 END
         + CASE WHEN valeur_decimal IS NOT NULL THEN 1 ELSE 0 END + CASE WHEN valeur_texte_scelle IS NOT NULL THEN 1 ELSE 0 END
         + CASE WHEN valeur_code IS NOT NULL THEN 1 ELSE 0 END + CASE WHEN valeur_booleen IS NOT NULL THEN 1 ELSE 0 END) = 1
        AND CASE type
            WHEN 'uuid' THEN valeur_uuid IS NOT NULL
            WHEN 'date' THEN valeur_date IS NOT NULL
            WHEN 'instant' THEN valeur_instant IS NOT NULL
            WHEN 'entier' THEN valeur_entier IS NOT NULL
            WHEN 'decimal' THEN valeur_decimal IS NOT NULL
            WHEN 'texte_court' THEN valeur_texte_scelle IS NOT NULL
            WHEN 'code' THEN valeur_code IS NOT NULL
            WHEN 'booleen' THEN valeur_booleen IS NOT NULL
            ELSE false END),
    CONSTRAINT ent_brouillon_parametre_brouillon_fk FOREIGN KEY (etablissement_id, brouillon_id)
        REFERENCES public.ent_brouillon_action (etablissement_id, id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS public.ent_brouillon_element (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    brouillon_id UUID NOT NULL,
    rang SMALLINT NOT NULL,
    objet_type TEXT NOT NULL,
    objet_id UUID NOT NULL,
    retenu BOOLEAN NOT NULL DEFAULT true,
    motif_ecart TEXT,
    apercu_ligne_scelle TEXT,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    modifie_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_brouillon_element_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_brouillon_element_rang_uq UNIQUE (etablissement_id, brouillon_id, rang),
    CONSTRAINT ent_brouillon_element_rang_chk CHECK (rang BETWEEN 1 AND 50),
    CONSTRAINT ent_brouillon_element_motif_chk CHECK (motif_ecart IS NULL OR motif_ecart IN (
        'ambigu', 'hors_portee', 'deja_traite', 'decoche', 'donnee_changee')),
    CONSTRAINT ent_brouillon_element_brouillon_fk FOREIGN KEY (etablissement_id, brouillon_id)
        REFERENCES public.ent_brouillon_action (etablissement_id, id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS public.ent_brouillon_evenement (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    brouillon_id UUID NOT NULL,
    etat_avant TEXT,
    etat_apres TEXT NOT NULL,
    par_user_id UUID,
    instant TIMESTAMPTZ NOT NULL DEFAULT now(),
    motif TEXT,
    CONSTRAINT ent_brouillon_evenement_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT ent_brouillon_evenement_motif_chk CHECK (motif IS NULL OR motif IN (
        'preparation', 'geste_humain', 'expiration', 'droit_retire', 'empreinte_changee', 'session_invalide',
        'commande_non_branchee', 'echec_execution', 'restauration')),
    CONSTRAINT ent_brouillon_evenement_brouillon_fk FOREIGN KEY (etablissement_id, brouillon_id)
        REFERENCES public.ent_brouillon_action (etablissement_id, id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_brouillon_evenement_idx ON public.ent_brouillon_evenement (etablissement_id, brouillon_id, instant);

-- Machine d'états du brouillon : identité figée, transitions permises seulement, jamais de suppression.
CREATE OR REPLACE FUNCTION public.ent_brouillon_action_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'brouillon d''action : une ligne ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF NEW.id IS DISTINCT FROM OLD.id OR NEW.etablissement_id IS DISTINCT FROM OLD.etablissement_id
       OR NEW.origine IS DISTINCT FROM OLD.origine OR NEW.commande_code IS DISTINCT FROM OLD.commande_code
       OR NEW.auteur_user_id IS DISTINCT FROM OLD.auteur_user_id OR NEW.empreinte IS DISTINCT FROM OLD.empreinte
       OR NEW.niveau IS DISTINCT FROM OLD.niveau OR NEW.cle_idempotence IS DISTINCT FROM OLD.cle_idempotence
       OR NEW.apercu_texte_scelle IS DISTINCT FROM OLD.apercu_texte_scelle OR NEW.expire_le IS DISTINCT FROM OLD.expire_le
       OR NEW.cree_le IS DISTINCT FROM OLD.cree_le THEN
        RAISE EXCEPTION 'brouillon d''action : paramètres, aperçu et empreinte sont figés' USING ERRCODE = '23514';
    END IF;
    IF NEW.etat IS DISTINCT FROM OLD.etat THEN
        IF NOT ((OLD.etat = 'propose' AND NEW.etat IN ('confirme', 'abandonne', 'expire', 'refuse_reverification'))
             OR (OLD.etat = 'confirme' AND NEW.etat IN ('execute', 'echec'))) THEN
            RAISE EXCEPTION 'brouillon d''action : transition % -> % interdite', OLD.etat, NEW.etat USING ERRCODE = '23514';
        END IF;
    END IF;
    RETURN NEW;
END
$$;
DROP TRIGGER IF EXISTS ent_brouillon_action_garde_trg ON public.ent_brouillon_action;
CREATE TRIGGER ent_brouillon_action_garde_trg BEFORE UPDATE OR DELETE ON public.ent_brouillon_action
    FOR EACH ROW EXECUTE FUNCTION public.ent_brouillon_action_garde();

-- Éléments : seul `retenu` (et son motif) change, et seulement tant que le brouillon est proposé.
CREATE OR REPLACE FUNCTION public.ent_brouillon_element_garde() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE v_etat TEXT;
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'brouillon d''action : un élément ne se supprime pas' USING ERRCODE = '23514';
    END IF;
    IF (NEW.id, NEW.etablissement_id, NEW.brouillon_id, NEW.rang, NEW.objet_type, NEW.objet_id, NEW.apercu_ligne_scelle)
       IS DISTINCT FROM (OLD.id, OLD.etablissement_id, OLD.brouillon_id, OLD.rang, OLD.objet_type, OLD.objet_id, OLD.apercu_ligne_scelle) THEN
        RAISE EXCEPTION 'brouillon d''action : seul le choix de retenir un élément change' USING ERRCODE = '23514';
    END IF;
    SELECT etat INTO v_etat FROM public.ent_brouillon_action WHERE etablissement_id = NEW.etablissement_id AND id = NEW.brouillon_id;
    IF v_etat IS DISTINCT FROM 'propose' THEN
        RAISE EXCEPTION 'brouillon d''action : les éléments ne changent plus une fois le brouillon décidé' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$$;
DROP TRIGGER IF EXISTS ent_brouillon_element_garde_trg ON public.ent_brouillon_element;
CREATE TRIGGER ent_brouillon_element_garde_trg BEFORE UPDATE OR DELETE ON public.ent_brouillon_element
    FOR EACH ROW EXECUTE FUNCTION public.ent_brouillon_element_garde();

-- Paramètres et événements : ajout seul.
CREATE OR REPLACE FUNCTION public.ent_brouillon_ajout_seul() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    RAISE EXCEPTION 'brouillon d''action : ajout seul (% interdit)', TG_OP USING ERRCODE = '23514';
END
$$;
DROP TRIGGER IF EXISTS ent_brouillon_parametre_ajout_seul_trg ON public.ent_brouillon_parametre;
CREATE TRIGGER ent_brouillon_parametre_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_brouillon_parametre
    FOR EACH ROW EXECUTE FUNCTION public.ent_brouillon_ajout_seul();
DROP TRIGGER IF EXISTS ent_brouillon_evenement_ajout_seul_trg ON public.ent_brouillon_evenement;
CREATE TRIGGER ent_brouillon_evenement_ajout_seul_trg BEFORE UPDATE OR DELETE ON public.ent_brouillon_evenement
    FOR EACH ROW EXECUTE FUNCTION public.ent_brouillon_ajout_seul();

SELECT ent_rls_poser(ARRAY['ent_brouillon_action', 'ent_brouillon_parametre', 'ent_brouillon_element', 'ent_brouillon_evenement']);
