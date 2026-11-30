-- 720 — Socle 34 santé, lot S0 « correctifs urgents » (34_SANTE.md §2.2, §23 MIG-4) : partie base.
-- Remplace la plage 580 prévue par la conception (prise depuis par le registre RLS) : plage d'extension 720–721.
-- Migration **additive et rejouable** (règle 25 : aucune migration versée modifiée) ; règle 38 : en FIN du tableau de
-- `migrate.rs` ; chaque fonction créée ici porte `SET search_path = pg_catalog, public, pg_temp` et qualifie ses
-- relations `public.`.
--
-- 1. `ent_san_famille_autorisee` (SD-08) : seule règle d'accès d'un compte « famille » aux données de santé d'un élève.
--    Lien actif avec **autorité parentale** ; personne non visée par une interdiction en cours (chaîne de fusions
--    comprise, tout objet : une interdiction de communication vaut aussi pour la santé) ; élève **mineur et non
--    émancipé** (majeur sous tutelle : le tuteur garde l'accès). Relue par le service Rust à chaque lecture.
-- 2. Passage à l'infirmerie (SD-14) : la clôture (`cloture_le`) n'a lieu **qu'une fois** ; après, issue, soins, heure de sortie et
--    personne qui récupère ne changent plus que par une **correction** tracée (`ent_infirmerie_passage_correction`,
--    ajout seul : qui, quand, motif, valeurs avant et après scellées). Le déclencheur refuse toute autre réécriture.
-- 3. Versions du PAI (SD-12) : chaque version écrite est **figée** dans `ent_pai_version_instantane` (ajout seul,
--    contenu scellé copié tel quel : il reste lisible avec la clé et l'AAD de `ent_pai`). Les versions courantes
--    existantes sont reprises à la pose (idempotent).

-- ─────────────────────────── 1. Accès des familles à la santé ───────────────────────────
CREATE OR REPLACE FUNCTION ent_san_famille_autorisee(p_etab UUID, p_compte UUID, p_eleve UUID)
RETURNS BOOLEAN
LANGUAGE sql STABLE
SET search_path = pg_catalog, public, pg_temp
AS $$
    SELECT NOT public.ent_internat_eleve_majeur(p_etab, p_eleve, public.ent_aujourdhui_etab(p_etab))
       AND EXISTS (
           SELECT 1 FROM public.ent_eleve_lien_actif l
            WHERE l.etablissement_id = p_etab AND l.user_id = p_compte AND l.eleve_id = p_eleve
              AND l.autorite_parentale
              AND NOT EXISTS (
                  SELECT 1 FROM public.ent_eleve_interdiction i
                   WHERE i.etablissement_id = l.etablissement_id AND i.eleve_id = l.eleve_id
                     AND i.levee_le IS NULL
                     AND (i.au IS NULL OR i.au >= public.ent_aujourdhui_etab(p_etab))
                     AND i.personne_id IN (SELECT public.ent_internat_personne_chaine(p_etab, l.personne_id))))
$$;

-- ─────────────────────────── 2. Passage : clôture unique, corrections ───────────────────────────
-- `cloture_le` : posé une seule fois par la clôture (`cloturer_passage`) ; un passage enregistré avec une issue mais
-- jamais clôturé reste ouvert. Les passages hérités ne sont pas réputés clôturés (aucune donnée modifiée).
ALTER TABLE ent_infirmerie_passage ADD COLUMN IF NOT EXISTS cloture_le TIMESTAMPTZ;

CREATE TABLE IF NOT EXISTS ent_infirmerie_passage_correction (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    passage_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    champ TEXT NOT NULL CHECK (champ IN ('issue', 'soins', 'heure_sortie')),
    -- Valeurs scellées (AES-GCM, AAD de la correction) pour les soins ; en clair pour l'issue et l'heure (codes).
    avant TEXT,
    apres TEXT,
    motif TEXT NOT NULL CHECK (length(btrim(motif)) BETWEEN 5 AND 300),
    corrige_par UUID NOT NULL,
    corrige_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_infirmerie_passage_correction_passage_fk
        FOREIGN KEY (passage_id) REFERENCES ent_infirmerie_passage (id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS ent_infirmerie_passage_correction_passage_idx
    ON ent_infirmerie_passage_correction (etablissement_id, passage_id, corrige_le);

-- Ajout seul : ni modification ni suppression d'une correction.
CREATE OR REPLACE FUNCTION ent_trg_infirmerie_passage_correction_ajout_seul() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    RAISE EXCEPTION 'correction de passage en ajout seul' USING ERRCODE = 'check_violation';
END
$$;
DROP TRIGGER IF EXISTS ent_infirmerie_passage_correction_ajout_seul ON ent_infirmerie_passage_correction;
CREATE TRIGGER ent_infirmerie_passage_correction_ajout_seul
    BEFORE UPDATE OR DELETE ON ent_infirmerie_passage_correction
    FOR EACH ROW EXECUTE FUNCTION ent_trg_infirmerie_passage_correction_ajout_seul();

-- Un passage clôturé (`cloture_le` posé) ne se réécrit plus, sauf dans la transaction d'une correction : le service pose
-- `app.san_correction_passage` (SET LOCAL) à l'identifiant du passage, **après** avoir inséré la ligne de correction ;
-- le déclencheur vérifie que cette ligne existe dans la transaction courante. Les colonnes de l'information de la
-- famille restent modifiables (l'avis peut partir après la clôture), ainsi que l'élève (fusion d'élèves, socle 2).
CREATE OR REPLACE FUNCTION ent_trg_infirmerie_passage_cloture_unique() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF OLD.cloture_le IS NULL THEN
        RETURN NEW;
    END IF;
    IF NEW.cloture_le IS DISTINCT FROM OLD.cloture_le THEN
        RAISE EXCEPTION 'un passage se clôture une seule fois' USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.issue IS NOT DISTINCT FROM OLD.issue
       AND NEW.soins IS NOT DISTINCT FROM OLD.soins
       AND NEW.heure_sortie IS NOT DISTINCT FROM OLD.heure_sortie
       AND NEW.recupere_par_nom IS NOT DISTINCT FROM OLD.recupere_par_nom
       AND NEW.recupere_par_personne_id IS NOT DISTINCT FROM OLD.recupere_par_personne_id
       AND NEW.motif IS NOT DISTINCT FROM OLD.motif
       AND NEW.note_soins IS NOT DISTINCT FROM OLD.note_soins
       AND NEW.jour IS NOT DISTINCT FROM OLD.jour THEN
        RETURN NEW;
    END IF;
    IF NEW.issue = 'non_renseignee' THEN
        RAISE EXCEPTION 'un passage clôturé ne se rouvre pas' USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.motif IS DISTINCT FROM OLD.motif OR NEW.note_soins IS DISTINCT FROM OLD.note_soins
       OR NEW.jour IS DISTINCT FROM OLD.jour THEN
        RAISE EXCEPTION 'passage clôturé : motif et jour sont figés' USING ERRCODE = 'check_violation';
    END IF;
    IF current_setting('app.san_correction_passage', true) IS DISTINCT FROM OLD.id::text
       OR NOT EXISTS (SELECT 1 FROM public.ent_infirmerie_passage_correction c
                       WHERE c.etablissement_id = OLD.etablissement_id AND c.passage_id = OLD.id
                         AND c.xmin::text::bigint = (txid_current() & 4294967295)) THEN
        RAISE EXCEPTION 'passage clôturé : une correction tracée est requise' USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END
$$;
DROP TRIGGER IF EXISTS ent_infirmerie_passage_cloture_unique ON ent_infirmerie_passage;
CREATE TRIGGER ent_infirmerie_passage_cloture_unique
    BEFORE UPDATE ON ent_infirmerie_passage
    FOR EACH ROW EXECUTE FUNCTION ent_trg_infirmerie_passage_cloture_unique();

-- ─────────────────────────── 3. Versions figées du PAI ───────────────────────────
CREATE TABLE IF NOT EXISTS ent_pai_version_instantane (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    etablissement_id UUID NOT NULL
        CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    pai_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    version INTEGER NOT NULL CHECK (version >= 1),
    -- Contenu scellé copié de `ent_pai` (même clé, même AAD : table `ent_pai`, colonne, identifiant du PAI).
    motif TEXT NOT NULL,
    mesures_accueil TEXT NOT NULL,
    protocole_urgence TEXT NOT NULL,
    note_interne TEXT NOT NULL,
    date_debut DATE NOT NULL,
    date_fin DATE,
    actif BOOLEAN NOT NULL,
    date_revision DATE,
    trousse_urgence BOOLEAN NOT NULL,
    trousse_lieu TEXT NOT NULL,
    trousse_peremption DATE,
    ecrit_par UUID NOT NULL,
    ecrit_le TIMESTAMPTZ NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT ent_pai_version_instantane_uq UNIQUE (etablissement_id, pai_id, version),
    CONSTRAINT ent_pai_version_instantane_pai_fk
        FOREIGN KEY (pai_id) REFERENCES ent_pai (id) ON DELETE RESTRICT
);

CREATE OR REPLACE FUNCTION ent_trg_pai_version_instantane_ajout_seul() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    RAISE EXCEPTION 'version de PAI figée' USING ERRCODE = 'check_violation';
END
$$;
DROP TRIGGER IF EXISTS ent_pai_version_instantane_ajout_seul ON ent_pai_version_instantane;
CREATE TRIGGER ent_pai_version_instantane_ajout_seul
    BEFORE UPDATE OR DELETE ON ent_pai_version_instantane
    FOR EACH ROW EXECUTE FUNCTION ent_trg_pai_version_instantane_ajout_seul();

-- Chaque nouvelle version (création, ou écriture qui incrémente `version`) est figée dans la même transaction. Une
-- écriture qui change le contenu SANS changer la version est refusée : on ne réécrit jamais ce qui a pu être signé.
CREATE OR REPLACE FUNCTION ent_trg_pai_version_figer() RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND NEW.version = OLD.version THEN
        IF NEW.motif IS DISTINCT FROM OLD.motif OR NEW.mesures_accueil IS DISTINCT FROM OLD.mesures_accueil
           OR NEW.protocole_urgence IS DISTINCT FROM OLD.protocole_urgence
           OR NEW.note_interne IS DISTINCT FROM OLD.note_interne
           OR NEW.date_debut IS DISTINCT FROM OLD.date_debut OR NEW.date_fin IS DISTINCT FROM OLD.date_fin THEN
            RAISE EXCEPTION 'PAI : tout changement de contenu crée une nouvelle version' USING ERRCODE = 'check_violation';
        END IF;
        RETURN NEW;
    END IF;
    INSERT INTO public.ent_pai_version_instantane
        (etablissement_id, pai_id, eleve_id, version, motif, mesures_accueil, protocole_urgence, note_interne,
         date_debut, date_fin, actif, date_revision, trousse_urgence, trousse_lieu, trousse_peremption,
         ecrit_par, ecrit_le)
    VALUES (NEW.etablissement_id, NEW.id, NEW.eleve_id, NEW.version, NEW.motif, NEW.mesures_accueil,
            NEW.protocole_urgence, NEW.note_interne, NEW.date_debut, NEW.date_fin, NEW.actif, NEW.date_revision,
            NEW.trousse_urgence, NEW.trousse_lieu, NEW.trousse_peremption, NEW.updated_by_user_id, NEW.updated_at)
    ON CONFLICT (etablissement_id, pai_id, version) DO NOTHING;
    RETURN NEW;
END
$$;
DROP TRIGGER IF EXISTS ent_pai_version_figer ON ent_pai;
CREATE TRIGGER ent_pai_version_figer
    AFTER INSERT OR UPDATE ON ent_pai
    FOR EACH ROW EXECUTE FUNCTION ent_trg_pai_version_figer();

-- Reprise : la version courante de chaque PAI existant est figée (rejouable).
INSERT INTO ent_pai_version_instantane
    (etablissement_id, pai_id, eleve_id, version, motif, mesures_accueil, protocole_urgence, note_interne,
     date_debut, date_fin, actif, date_revision, trousse_urgence, trousse_lieu, trousse_peremption, ecrit_par, ecrit_le)
SELECT p.etablissement_id, p.id, p.eleve_id, p.version, p.motif, p.mesures_accueil, p.protocole_urgence, p.note_interne,
       p.date_debut, p.date_fin, p.actif, p.date_revision, p.trousse_urgence, p.trousse_lieu, p.trousse_peremption,
       p.updated_by_user_id, p.updated_at
  FROM ent_pai p
ON CONFLICT (etablissement_id, pai_id, version) DO NOTHING;

-- ─────────────────────────── RLS des nouvelles tables ───────────────────────────
SELECT public.ent_rls_poser(ARRAY['ent_infirmerie_passage_correction', 'ent_pai_version_instantane']);
