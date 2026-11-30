-- Socle 21, lot V15 « secrétariat des bulletins » (717, plage d'extension 701–719 du socle 21) : contrôle avant
-- publication (EVA-246), publication programmée (EVA-247), destinataires figés à la publication (R-V47), lots
-- d'impression et renvoi de la seule version rectifiée (EVA-248, EVA-249), duplicata (EVA-251), recherche dans les
-- archives journalisée (EVA-252), registre annuel (EVA-254) et dossier de transfert (EVA-255).
--
-- Additive et rejouable (rejouée à chaque démarrage) ; aucune migration versée n'est modifiée (règle 25) ; posée en fin
-- de tableau, APRÈS 690 (règle 38) ; aucune fonction ici (les gardes sont en 718). Sans colonne JSON (D-036).
-- Aucune donnée de protection n'est copiée : une exclusion est un CODE (« restriction »), jamais un motif, une
-- consigne ou un fondement (R-N51, EVA-244). Aucune adresse n'est copiée : elle est relue à l'impression.

-- 1. Contrôle avant publication (EVA-246) : un passage par classe et période, puis ses lignes. ---------------------------
CREATE TABLE IF NOT EXISTS eva_v15_controle (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    classe_id UUID NOT NULL,
    periode_id UUID NOT NULL REFERENCES ent_note_periode (id),
    nb_eleves INTEGER NOT NULL CHECK (nb_eleves >= 0),
    nb_bloquants INTEGER NOT NULL CHECK (nb_bloquants >= 0),
    nb_avertissements INTEGER NOT NULL CHECK (nb_avertissements >= 0),
    realise_par UUID NOT NULL,
    realise_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT eva_v15_controle_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT eva_v15_controle_classe_fk FOREIGN KEY (etablissement_id, classe_id)
        REFERENCES ent_classe (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS eva_v15_controle_classe_idx
    ON eva_v15_controle (etablissement_id, classe_id, periode_id, realise_le DESC);

CREATE TABLE IF NOT EXISTS eva_v15_controle_ligne (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    controle_id UUID NOT NULL,
    eleve_id UUID NOT NULL,
    gravite TEXT NOT NULL CHECK (gravite IN ('bloquant', 'avertissement')),
    code TEXT NOT NULL CHECK (code IN (
        -- bloquants
        'bulletin_absent', 'sans_moyenne', 'destinataire_sans_canal', 'aucun_destinataire',
        'restriction_non_rattachee',
        -- avertissements
        'appreciation_vide', 'texte_trop_long', 'prenom_autre_eleve')),
    -- Ce qui aide l'agent à corriger (matière, nombre) ; jamais un motif de protection ni un texte d'appréciation.
    detail TEXT CHECK (detail IS NULL OR length(detail) <= 200),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT eva_v15_controle_ligne_controle_fk FOREIGN KEY (etablissement_id, controle_id)
        REFERENCES eva_v15_controle (etablissement_id, id),
    CONSTRAINT eva_v15_controle_ligne_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES ent_eleve (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS eva_v15_controle_ligne_controle_idx
    ON eva_v15_controle_ligne (etablissement_id, controle_id);

-- 2. Publication programmée (EVA-247) : une seule programmation active par classe et période. ----------------------------
CREATE TABLE IF NOT EXISTS eva_v15_programmation (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    classe_id UUID NOT NULL,
    periode_id UUID NOT NULL REFERENCES ent_note_periode (id),
    controle_id UUID NOT NULL,
    publier_a TIMESTAMPTZ NOT NULL,
    -- « Remis en main propre le … » : jour d'établissement, imprimé sur le lot, sans effet sur la mise en ligne.
    remise_main_propre_le DATE,
    statut TEXT NOT NULL DEFAULT 'programmee'
        CHECK (statut IN ('programmee', 'executee', 'annulee', 'echouee')),
    programme_par UUID NOT NULL,
    programme_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    executee_le TIMESTAMPTZ,
    nb_publies INTEGER CHECK (nb_publies IS NULL OR nb_publies >= 0),
    annulee_par UUID,
    annulee_le TIMESTAMPTZ,
    annulation_motif TEXT CHECK (annulation_motif IS NULL OR length(btrim(annulation_motif)) BETWEEN 3 AND 300),
    echec_code TEXT CHECK (echec_code IS NULL OR echec_code IN
        ('droit_retire', 'periode_rouverte', 'controle_perime', 'controle_bloquant', 'publication_impossible')),
    CONSTRAINT eva_v15_programmation_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT eva_v15_programmation_controle_fk FOREIGN KEY (etablissement_id, controle_id)
        REFERENCES eva_v15_controle (etablissement_id, id),
    CONSTRAINT eva_v15_programmation_classe_fk FOREIGN KEY (etablissement_id, classe_id)
        REFERENCES ent_classe (etablissement_id, id),
    CONSTRAINT eva_v15_programmation_execution_chk CHECK ((statut = 'executee') = (executee_le IS NOT NULL)),
    CONSTRAINT eva_v15_programmation_annulation_chk CHECK (
        (statut = 'annulee') = (annulee_le IS NOT NULL)
        AND (annulee_le IS NULL) = (annulee_par IS NULL)
        AND (annulee_le IS NULL) = (annulation_motif IS NULL)),
    CONSTRAINT eva_v15_programmation_echec_chk CHECK ((statut = 'echouee') = (echec_code IS NOT NULL))
);
CREATE UNIQUE INDEX IF NOT EXISTS eva_v15_programmation_active_uq
    ON eva_v15_programmation (etablissement_id, classe_id, periode_id) WHERE statut = 'programmee';
CREATE INDEX IF NOT EXISTS eva_v15_programmation_due_idx
    ON eva_v15_programmation (publier_a) WHERE statut = 'programmee';

-- 3. Destinataires figés à la publication (R-V47) : une ligne par personne retenue et par version publiée. -------------
-- Le canal « papier » vise une personne sans compte qui a une adresse lisible (non protégée) ; « ent » un compte.
CREATE TABLE IF NOT EXISTS eva_v15_destinataire (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    bulletin_id UUID NOT NULL REFERENCES ent_bulletin (id),
    eleve_id UUID NOT NULL,
    qualite TEXT NOT NULL CHECK (qualite IN ('responsable', 'eleve')),
    personne_id UUID,
    user_id UUID,
    canal TEXT NOT NULL CHECK (canal IN ('ent', 'papier')),
    fige_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT eva_v15_destinataire_qui_chk CHECK (
        (qualite = 'responsable' AND personne_id IS NOT NULL) OR (qualite = 'eleve' AND user_id IS NOT NULL)),
    CONSTRAINT eva_v15_destinataire_canal_chk CHECK (canal = 'papier' OR user_id IS NOT NULL),
    CONSTRAINT eva_v15_destinataire_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES ent_eleve (etablissement_id, id)
);
CREATE UNIQUE INDEX IF NOT EXISTS eva_v15_destinataire_uq
    ON eva_v15_destinataire (bulletin_id, qualite, COALESCE(personne_id, user_id));
CREATE INDEX IF NOT EXISTS eva_v15_destinataire_bulletin_idx
    ON eva_v15_destinataire (etablissement_id, bulletin_id);

-- 4. Lots d'impression (EVA-248) et renvoi de la seule version rectifiée (EVA-249). --------------------------------------
CREATE TABLE IF NOT EXISTS eva_v15_lot (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    classe_id UUID NOT NULL,
    periode_id UUID NOT NULL REFERENCES ent_note_periode (id),
    nature TEXT NOT NULL CHECK (nature IN ('initial', 'rectificatif')),
    nb_envois INTEGER NOT NULL CHECK (nb_envois >= 0),
    nb_bulletins INTEGER NOT NULL CHECK (nb_bulletins >= 0),
    nb_pages INTEGER NOT NULL CHECK (nb_pages >= 0),
    -- Destinataires papier figés qui ne le sont plus à l'impression (droits relus, R-V39) : un nombre, jamais un nom.
    nb_ecartes INTEGER NOT NULL CHECK (nb_ecartes >= 0),
    storage_key TEXT NOT NULL,
    empreinte TEXT NOT NULL,
    octets INTEGER NOT NULL CHECK (octets >= 0),
    produit_par UUID NOT NULL,
    produit_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT eva_v15_lot_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT eva_v15_lot_classe_fk FOREIGN KEY (etablissement_id, classe_id)
        REFERENCES ent_classe (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS eva_v15_lot_classe_idx ON eva_v15_lot (etablissement_id, classe_id, periode_id);

-- Une enveloppe : un destinataire (ou les responsables d'un même foyer à la même adresse), un ou plusieurs bulletins
-- (fratrie). Jamais deux responsables de foyers différents dans une enveloppe (R-27).
CREATE TABLE IF NOT EXISTS eva_v15_lot_piece (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    lot_id UUID NOT NULL,
    enveloppe INTEGER NOT NULL CHECK (enveloppe >= 1),
    personne_id UUID NOT NULL,
    bulletin_id UUID NOT NULL REFERENCES ent_bulletin (id),
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT eva_v15_lot_piece_lot_fk FOREIGN KEY (etablissement_id, lot_id)
        REFERENCES eva_v15_lot (etablissement_id, id),
    CONSTRAINT eva_v15_lot_piece_uq UNIQUE (lot_id, personne_id, bulletin_id)
);
CREATE INDEX IF NOT EXISTS eva_v15_lot_piece_lot_idx ON eva_v15_lot_piece (etablissement_id, lot_id, enveloppe);
CREATE INDEX IF NOT EXISTS eva_v15_lot_piece_bulletin_idx ON eva_v15_lot_piece (etablissement_id, bulletin_id);

-- 5. Duplicata (EVA-251) : qui l'a demandé (qualité, personne), qui l'a délivré, quand, quel fichier. ---------------------
CREATE TABLE IF NOT EXISTS eva_v15_duplicata (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    bulletin_id UUID NOT NULL REFERENCES ent_bulletin (id),
    eleve_id UUID NOT NULL,
    demandeur_qualite TEXT NOT NULL CHECK (demandeur_qualite IN ('responsable', 'eleve')),
    demandeur_personne_id UUID,
    empreinte TEXT NOT NULL,
    delivre_par UUID NOT NULL,
    delivre_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT eva_v15_duplicata_demandeur_chk CHECK (
        (demandeur_qualite = 'responsable') = (demandeur_personne_id IS NOT NULL)),
    CONSTRAINT eva_v15_duplicata_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES ent_eleve (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS eva_v15_duplicata_eleve_idx ON eva_v15_duplicata (etablissement_id, eleve_id, delivre_le DESC);

-- 6. Recherche dans les archives (EVA-252, R-V26) : qui a cherché, quand, sur quels critères (leurs NOMS, jamais leurs
-- valeurs), combien de résultats. Minimisation : le journal ne refait pas l'annuaire des anciens élèves.
CREATE TABLE IF NOT EXISTS eva_v15_archive_recherche (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    par_user_id UUID NOT NULL,
    criteres TEXT[] NOT NULL CHECK (cardinality(criteres) >= 1
        AND criteres <@ ARRAY['nom', 'prenom', 'naissance', 'ine', 'annee']::text[]),
    nb_resultats INTEGER NOT NULL CHECK (nb_resultats >= 0),
    recherche_le TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS eva_v15_archive_recherche_idx ON eva_v15_archive_recherche (etablissement_id, recherche_le DESC);

-- 7. Registre annuel (EVA-254) : exemplaire de l'établissement, par classe et année, versionné ; DUA 50 ans par défaut
-- (R-35). Chaque pièce garde l'empreinte du bulletin publié qu'elle référence (le bulletin est immuable, 182).
CREATE TABLE IF NOT EXISTS eva_v15_registre (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    annee_id UUID NOT NULL,
    classe_id UUID NOT NULL,
    version INTEGER NOT NULL CHECK (version >= 1),
    nb_bulletins INTEGER NOT NULL CHECK (nb_bulletins >= 0),
    dua_ans INTEGER NOT NULL DEFAULT 50 CHECK (dua_ans IN (10, 50)),
    conserver_jusqu_au DATE NOT NULL,
    storage_key TEXT NOT NULL,
    empreinte TEXT NOT NULL,
    octets INTEGER NOT NULL CHECK (octets >= 0),
    constitue_par UUID NOT NULL,
    constitue_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT eva_v15_registre_etab_id_uq UNIQUE (etablissement_id, id),
    CONSTRAINT eva_v15_registre_version_uq UNIQUE (etablissement_id, annee_id, classe_id, version),
    CONSTRAINT eva_v15_registre_classe_fk FOREIGN KEY (etablissement_id, classe_id)
        REFERENCES ent_classe (etablissement_id, id)
);

CREATE TABLE IF NOT EXISTS eva_v15_registre_piece (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    registre_id UUID NOT NULL,
    bulletin_id UUID NOT NULL REFERENCES ent_bulletin (id),
    empreinte TEXT NOT NULL,
    cree_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT eva_v15_registre_piece_registre_fk FOREIGN KEY (etablissement_id, registre_id)
        REFERENCES eva_v15_registre (etablissement_id, id),
    CONSTRAINT eva_v15_registre_piece_uq UNIQUE (registre_id, bulletin_id)
);
CREATE INDEX IF NOT EXISTS eva_v15_registre_piece_idx ON eva_v15_registre_piece (etablissement_id, registre_id);

-- 8. Dossier de transfert (EVA-255) : produit depuis l'état publié et figé au départ (R-V42) ; à un tiers, donc état
-- civil (R-V36) et jamais la rubrique « accompagnements » (R-V37).
CREATE TABLE IF NOT EXISTS eva_v15_transfert (
    id UUID PRIMARY KEY,
    etablissement_id UUID NOT NULL CHECK (etablissement_id <> '00000000-0000-0000-0000-000000000000'::uuid),
    eleve_id UUID NOT NULL,
    date_depart DATE NOT NULL,
    nb_bulletins INTEGER NOT NULL CHECK (nb_bulletins >= 0),
    storage_key TEXT NOT NULL,
    empreinte TEXT NOT NULL,
    octets INTEGER NOT NULL CHECK (octets >= 0),
    produit_par UUID NOT NULL,
    produit_le TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT eva_v15_transfert_eleve_fk FOREIGN KEY (etablissement_id, eleve_id)
        REFERENCES ent_eleve (etablissement_id, id)
);
CREATE INDEX IF NOT EXISTS eva_v15_transfert_eleve_idx ON eva_v15_transfert (etablissement_id, eleve_id);

SELECT ent_rls_poser(ARRAY[
        'eva_v15_controle', 'eva_v15_controle_ligne', 'eva_v15_programmation', 'eva_v15_destinataire',
        'eva_v15_lot', 'eva_v15_lot_piece', 'eva_v15_duplicata', 'eva_v15_archive_recherche',
        'eva_v15_registre', 'eva_v15_registre_piece', 'eva_v15_transfert'
]);
