"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import {
  SettingsLoading,
  SettingsNotice,
  SettingsSection,
  settingsInputClass,
} from "@/app/components/settings/SettingsChrome";
import {
  COLONNES_EXCEL,
  NIVEAUX_LIBELLES,
  annuaireVersLignes,
  lignesVersAnnuaire,
  lireEmails,
  nettoyerAnnuaire,
  normaliser,
  nouvelIdAnnuaire,
  rapprocherComptes,
  type AnnuaireEntree,
  type CompteAnnuaire,
  type AnnuaireNiveau,
} from "@/app/lib/annuaire-appel";

/** Paramètres → Annuaire téléphonique : la liste utilisée par « Qui appeler ? ». */

const cellule = `${settingsInputClass} mt-0 h-9 px-2 py-1 text-sm`;

function vide(): AnnuaireEntree {
  return {
    id: nouvelIdAnnuaire(),
    prenom: "",
    nom: "",
    fonction: "",
    groupe: "",
    niveau: "",
    poste: "",
    portable: "",
    autre: "",
    emails: [],
    motsCles: [],
    compteId: "",
  };
}

export default function AnnuaireTelephonesPanel() {
  const [entrees, setEntrees] = useState<AnnuaireEntree[]>([]);
  /** Texte brut des mots-clés en cours de saisie (pour garder les virgules). */
  const [motsClesSaisis, setMotsClesSaisis] = useState<Record<string, string>>({});
  /** Idem pour les e-mails (plusieurs par personne, séparés par « ; »). */
  const [emailsSaisis, setEmailsSaisis] = useState<Record<string, string>>({});
  /** Comptes du personnel (pour lier une fiche à une personne réelle). */
  const [comptes, setComptes] = useState<CompteAnnuaire[]>([]);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [modifie, setModifie] = useState(false);
  const [filtre, setFiltre] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const fichierRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    (async () => {
      try {
        const res = await fetch("/api/settings/annuaire-telephones", { cache: "no-store" });
        const j = await res.json().catch(() => ({}));
        if (!res.ok) throw new Error(j.error || "Chargement impossible.");
        setEntrees(nettoyerAnnuaire(j.entrees));
        setComptes(Array.isArray(j.comptes) ? (j.comptes as CompteAnnuaire[]) : []);
      } catch (e) {
        setError(e instanceof Error ? e.message : "Chargement impossible.");
      } finally {
        setLoading(false);
      }
    })();
  }, []);

  useEffect(() => {
    if (!modifie) return;
    const avertir = (e: BeforeUnloadEvent) => e.preventDefault();
    window.addEventListener("beforeunload", avertir);
    return () => window.removeEventListener("beforeunload", avertir);
  }, [modifie]);

  const visibles = useMemo(() => {
    const f = normaliser(filtre);
    if (!f) return entrees;
    return entrees.filter((e) =>
      normaliser(
        [e.prenom, e.nom, e.fonction, e.groupe, e.poste, e.portable, e.autre, ...e.emails, ...e.motsCles].join(" "),
      ).includes(f),
    );
  }, [entrees, filtre]);

  const compteParId = useMemo(() => new Map(comptes.map((c) => [c.id, c])), [comptes]);
  const nbLiees = entrees.filter((e) => e.compteId && compteParId.has(e.compteId)).length;
  const nbPersonnes = entrees.filter((e) => e.prenom).length;

  /** Lie les fiches aux comptes ScolIA quand prénom et nom correspondent sans ambiguïté. */
  function rapprocher(liste: AnnuaireEntree[], silencieux = false): AnnuaireEntree[] {
    if (comptes.length === 0) {
      if (!silencieux) setError("Aucun compte du personnel trouvé pour cet établissement.");
      return liste;
    }
    const r = rapprocherComptes(liste, comptes);
    if (!silencieux || r.liees > 0) {
      setMsg(
        `${r.liees} fiche${r.liees > 1 ? "s" : ""} liée${r.liees > 1 ? "s" : ""} à un compte ScolIA.` +
          (r.sansCompte > 0
            ? ` ${r.sansCompte} personne${r.sansCompte > 1 ? "s" : ""} sans compte trouvé (à lier à la main si besoin).`
            : "") +
          (r.liees > 0 ? " Cliquez sur « Enregistrer »." : ""),
      );
    }
    if (r.liees > 0) setModifie(true);
    return r.entrees;
  }

  function changer(id: string, patch: Partial<AnnuaireEntree>) {
    setEntrees((prev) => prev.map((e) => (e.id === id ? { ...e, ...patch } : e)));
    setModifie(true);
    setMsg(null);
  }

  function ajouter() {
    const e = vide();
    setEntrees((prev) => [e, ...prev]);
    setFiltre("");
    setModifie(true);
    setMsg(null);
  }

  function supprimer(e: AnnuaireEntree) {
    const nom = [e.prenom, e.nom].filter(Boolean).join(" ") || "cette fiche";
    if (!window.confirm(`Supprimer ${nom} de l'annuaire ?`)) return;
    setEntrees((prev) => prev.filter((x) => x.id !== e.id));
    setModifie(true);
    setMsg(null);
  }

  async function enregistrer() {
    setSaving(true);
    setError(null);
    setMsg(null);
    try {
      const res = await fetch("/api/settings/annuaire-telephones", {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ entrees }),
      });
      const j = await res.json().catch(() => ({}));
      if (!res.ok) throw new Error(j.error || "Enregistrement impossible.");
      const propres = nettoyerAnnuaire(j.entrees);
      const ignorees = entrees.length - propres.length;
      const emailsRejetes = entrees.reduce((n, e) => n + (e.emails.length - lireEmails(e.emails).length), 0);
      setEntrees(propres);
      setMotsClesSaisis({});
      setEmailsSaisis({});
      setModifie(false);
      setMsg(
        `Annuaire enregistré (${propres.length} fiche${propres.length > 1 ? "s" : ""}).` +
          (ignorees > 0 ? ` ${ignorees} ligne${ignorees > 1 ? "s" : ""} sans nom ignorée${ignorees > 1 ? "s" : ""}.` : "") +
          (emailsRejetes > 0 ? ` ${emailsRejetes} e-mail${emailsRejetes > 1 ? "s" : ""} invalide${emailsRejetes > 1 ? "s" : ""} retiré${emailsRejetes > 1 ? "s" : ""}.` : ""),
      );
    } catch (e) {
      setError(e instanceof Error ? e.message : "Enregistrement impossible.");
    } finally {
      setSaving(false);
    }
  }

  async function importer(fichier: File) {
    setError(null);
    setMsg(null);
    try {
      const XLSX = await import("xlsx");
      const wb = XLSX.read(await fichier.arrayBuffer(), { type: "array" });
      const feuille = wb.Sheets[wb.SheetNames[0]];
      if (!feuille) throw new Error("Fichier vide.");
      const lignes = XLSX.utils.sheet_to_json<Record<string, unknown>>(feuille, { defval: "" });
      const nouvelles = lignesVersAnnuaire(lignes);
      if (nouvelles.length === 0) {
        throw new Error(`Aucune fiche trouvée. Colonnes attendues : ${COLONNES_EXCEL.join(", ")}.`);
      }
      const remplacer =
        entrees.length === 0 ||
        window.confirm(
          `${nouvelles.length} fiches trouvées.\n\nOK : remplacer l'annuaire actuel (${entrees.length} fiches).\nAnnuler : les ajouter à la suite.`,
        );
      setEntrees(rapprocher(remplacer ? nouvelles : [...entrees, ...nouvelles], true));
      setMotsClesSaisis({});
      setEmailsSaisis({});
      setModifie(true);
      setMsg((m) => `${nouvelles.length} fiches importées.${m ? ` ${m}` : ""} Vérifiez puis cliquez sur « Enregistrer ».`);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Import impossible.");
    }
  }

  async function exporter() {
    const XLSX = await import("xlsx");
    const ws = XLSX.utils.json_to_sheet(annuaireVersLignes(entrees), { header: [...COLONNES_EXCEL] });
    const wb = XLSX.utils.book_new();
    XLSX.utils.book_append_sheet(wb, ws, "Annuaire");
    XLSX.writeFile(wb, "annuaire-telephones.xlsx");
  }

  if (loading) return <SettingsLoading label="Chargement de l'annuaire…" />;

  return (
    <SettingsSection
      icon="📞"
      title="Annuaire téléphonique"
      description={
        <>
          La liste utilisée par l&apos;icône <strong>« Qui appeler ? »</strong> de la barre de gauche (tout le
          personnel sauf les professeurs). On peut chercher par prénom, nom, fonction, groupe, niveau ou mot-clé.
        </>
      }
    >
      <p className="text-xs text-slate-500">
        Laissez le prénom vide pour un lieu ou un service (CDI, cuisine…). Le niveau sert à départager
        (« Quelle directrice : école, collège ou lycée ? »). Liez chaque personne à son compte ScolIA : son
        e-mail de connexion et sa photo s&apos;affichent alors automatiquement ; ajoutez d&apos;autres e-mails si
        besoin (séparés par « ; »). Les mots-clés, séparés par des virgules, aident la
        recherche (ex. « secrétariat, standard »). Import / export Excel avec les colonnes :{" "}
        {COLONNES_EXCEL.join(", ")}.
      </p>

      {error ? <SettingsNotice tone="error">{error}</SettingsNotice> : null}
      {msg ? <SettingsNotice tone="ok">{msg}</SettingsNotice> : null}

      <div className="flex flex-wrap items-center gap-2">
        <button
          type="button"
          onClick={ajouter}
          className="rounded-2xl border border-white/70 bg-white/70 px-4 py-2 text-sm font-semibold text-[var(--dash-primary)] shadow-sm"
        >
          + Ajouter une personne ou un service
        </button>
        <button
          type="button"
          onClick={() => fichierRef.current?.click()}
          className="rounded-2xl border border-white/70 bg-white/70 px-4 py-2 text-sm font-semibold text-slate-700 shadow-sm"
        >
          Importer un fichier Excel
        </button>
        <input
          ref={fichierRef}
          type="file"
          accept=".xlsx,.xls,.csv"
          className="hidden"
          onChange={(e) => {
            const f = e.target.files?.[0];
            e.target.value = "";
            if (f) void importer(f);
          }}
        />
        <button
          type="button"
          onClick={() => void exporter()}
          disabled={entrees.length === 0}
          className="rounded-2xl border border-white/70 bg-white/70 px-4 py-2 text-sm font-semibold text-slate-700 shadow-sm disabled:opacity-40"
        >
          Exporter en Excel
        </button>
        <button
          type="button"
          onClick={() => setEntrees((prev) => rapprocher(prev))}
          disabled={entrees.length === 0}
          title="Lier chaque personne à son compte ScolIA (même prénom et même nom)"
          className="rounded-2xl border border-white/70 bg-white/70 px-4 py-2 text-sm font-semibold text-slate-700 shadow-sm disabled:opacity-40"
        >
          Rapprocher avec les comptes ScolIA
        </button>
        <span className="text-xs text-slate-500">
          {nbLiees} / {nbPersonnes} personne{nbPersonnes > 1 ? "s" : ""} liée{nbLiees > 1 ? "s" : ""}
        </span>
        <span className="flex-1" />
        <input
          value={filtre}
          onChange={(e) => setFiltre(e.target.value)}
          placeholder="Filtrer…"
          className={`${settingsInputClass} mt-0 w-48`}
          aria-label="Filtrer l'annuaire"
        />
      </div>

      {entrees.length === 0 ? (
        <p className="text-sm text-slate-500">
          L&apos;annuaire est vide. Ajoutez des fiches une par une ou importez un fichier Excel.
        </p>
      ) : (
        <div className="overflow-x-auto rounded-2xl border border-white/70 bg-white/45">
          <table className="w-full min-w-[1450px] text-left text-sm">
            <thead className="text-[10px] font-bold uppercase tracking-wide text-slate-500">
              <tr>
                <th className="px-2 py-2">Prénom</th>
                <th className="px-2 py-2">Nom / service</th>
                <th className="px-2 py-2">Fonction</th>
                <th className="px-2 py-2">Groupe</th>
                <th className="px-2 py-2">Niveau</th>
                <th className="px-2 py-2">Poste</th>
                <th className="px-2 py-2">Portable</th>
                <th className="px-2 py-2">Autre numéro</th>
                <th className="px-2 py-2">Compte ScolIA</th>
                <th className="px-2 py-2">E-mails</th>
                <th className="px-2 py-2">Mots-clés</th>
                <th className="px-2 py-2" />
              </tr>
            </thead>
            <tbody>
              {visibles.map((e) => (
                <tr key={e.id} className="border-t border-white/70 align-top">
                  <td className="px-1 py-1">
                    <input className={`${cellule} w-28`} value={e.prenom} aria-label="Prénom"
                      onChange={(ev) => changer(e.id, { prenom: ev.target.value })} />
                  </td>
                  <td className="px-1 py-1">
                    <input className={`${cellule} w-36`} value={e.nom} aria-label="Nom ou service"
                      onChange={(ev) => changer(e.id, { nom: ev.target.value })} />
                  </td>
                  <td className="px-1 py-1">
                    <input className={`${cellule} w-44`} value={e.fonction} aria-label="Fonction"
                      onChange={(ev) => changer(e.id, { fonction: ev.target.value })} />
                  </td>
                  <td className="px-1 py-1">
                    <input className={`${cellule} w-32`} value={e.groupe} aria-label="Groupe"
                      onChange={(ev) => changer(e.id, { groupe: ev.target.value })} />
                  </td>
                  <td className="px-1 py-1">
                    <select className={`${cellule} w-24`} value={e.niveau} aria-label="Niveau"
                      onChange={(ev) => changer(e.id, { niveau: ev.target.value as AnnuaireNiveau })}>
                      <option value="">—</option>
                      {Object.entries(NIVEAUX_LIBELLES).map(([v, l]) => (
                        <option key={v} value={v}>{l}</option>
                      ))}
                    </select>
                  </td>
                  <td className="px-1 py-1">
                    <input className={`${cellule} w-20`} value={e.poste} aria-label="Poste" inputMode="tel"
                      onChange={(ev) => changer(e.id, { poste: ev.target.value })} />
                  </td>
                  <td className="px-1 py-1">
                    <input className={`${cellule} w-20`} value={e.portable} aria-label="Portable" inputMode="tel"
                      onChange={(ev) => changer(e.id, { portable: ev.target.value })} />
                  </td>
                  <td className="px-1 py-1">
                    <input className={`${cellule} w-32`} value={e.autre} aria-label="Autre numéro" inputMode="tel"
                      onChange={(ev) => changer(e.id, { autre: ev.target.value })} />
                  </td>
                  <td className="px-1 py-1">
                    <select
                      className={`${cellule} w-48`}
                      aria-label="Compte ScolIA"
                      value={compteParId.has(e.compteId) ? e.compteId : ""}
                      onChange={(ev) => changer(e.id, { compteId: ev.target.value })}
                    >
                      <option value="">— Non lié —</option>
                      {comptes.map((c) => (
                        <option key={c.id} value={c.id}>
                          {[c.nom.toUpperCase(), c.prenom].filter(Boolean).join(" ") || c.email}
                        </option>
                      ))}
                    </select>
                    {compteParId.get(e.compteId)?.email ? (
                      <p className="mt-0.5 max-w-48 truncate px-1 text-[10px] text-slate-500" title="E-mail du compte, ajouté automatiquement">
                        ✓ {compteParId.get(e.compteId)!.email}
                      </p>
                    ) : null}
                  </td>
                  <td className="px-1 py-1">
                    <input
                      className={`${cellule} w-56`}
                      aria-label="E-mails (séparés par ;)"
                      placeholder="a@… ; b@…"
                      value={emailsSaisis[e.id] ?? e.emails.join(" ; ")}
                      onChange={(ev) => {
                        const v = ev.target.value;
                        setEmailsSaisis((m) => ({ ...m, [e.id]: v }));
                        changer(e.id, { emails: v.split(/[;,\s]+/).map((x) => x.trim()).filter(Boolean) });
                      }}
                    />
                  </td>
                  <td className="px-1 py-1">
                    <input
                      className={`${cellule} w-44`}
                      aria-label="Mots-clés"
                      value={motsClesSaisis[e.id] ?? e.motsCles.join(", ")}
                      onChange={(ev) => {
                        const v = ev.target.value;
                        setMotsClesSaisis((m) => ({ ...m, [e.id]: v }));
                        changer(e.id, {
                          motsCles: v.split(",").map((s) => s.trim()).filter(Boolean),
                        });
                      }}
                    />
                  </td>
                  <td className="px-1 py-1">
                    <button type="button" onClick={() => supprimer(e)}
                      className="h-9 px-2 text-xs font-bold text-red-600 hover:text-red-800">
                      Supprimer
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <div className="flex flex-wrap items-center gap-3">
        <button
          type="button"
          disabled={saving || !modifie}
          onClick={() => void enregistrer()}
          className="rounded-2xl bg-[var(--dash-primary)] px-4 py-2 text-sm font-semibold text-white shadow-[0_12px_28px_-16px_rgba(15,23,42,0.55)] disabled:opacity-50"
        >
          {saving ? "Enregistrement…" : "Enregistrer"}
        </button>
        <span className="text-xs text-slate-500">
          {entrees.length} fiche{entrees.length > 1 ? "s" : ""}
          {modifie ? " · modifications non enregistrées" : ""}
        </span>
      </div>
    </SettingsSection>
  );
}
