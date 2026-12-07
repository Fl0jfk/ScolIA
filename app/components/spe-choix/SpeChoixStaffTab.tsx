"use client";

import { useCallback, useEffect, useMemo, useState } from "react";
import { exportQrSheetsPdf } from "@/app/lib/spe-choix-qr-pdf";
import { exportClassePdf, exportProfPlanningPdf, listProfs } from "@/app/lib/spe-choix-prof-pdf";
import { parseHoraire } from "@/app/lib/spe-choix-rules";
import type { SpeCampagneRecord, SpeOverview } from "@/app/lib/spe-choix-db";

const TZ = "Europe/Paris";
const hm = (iso: string) =>
  new Date(iso).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit", timeZone: TZ }).replace(":", "h");
const dayFr = (iso: string) =>
  new Date(iso).toLocaleDateString("fr-FR", { weekday: "short", day: "numeric", month: "short", timeZone: TZ });

async function api<T = unknown>(url: string, init?: RequestInit): Promise<T> {
  const r = await fetch(url, { cache: "no-store", ...init, headers: { "Content-Type": "application/json", ...(init?.headers || {}) } });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error || "Erreur.");
  return j as T;
}

const btn = "rounded-lg px-3 py-1.5 text-xs font-bold ring-1 ring-slate-300 text-slate-700 hover:bg-slate-50 disabled:opacity-40";
const btnDark = "rounded-lg px-3 py-1.5 text-xs font-bold bg-slate-900 text-white disabled:opacity-40";
const input = "rounded-lg border border-slate-300 px-2 py-1.5 text-sm";

function toLocalInput(iso: string | null): string {
  if (!iso) return "";
  const d = new Date(iso);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}`;
}

export default function SpeChoixStaffTab() {
  const [campagnes, setCampagnes] = useState<SpeCampagneRecord[]>([]);
  const [classes, setClasses] = useState<string[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [ov, setOv] = useState<SpeOverview | null>(null);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState(false);

  const flash = (text: string, ok = true) => setMsg({ ok, text });

  const loadList = useCallback(async () => {
    const j = await api<{ campagnes: SpeCampagneRecord[]; classes: string[] }>("/api/spe-choix");
    setCampagnes(j.campagnes);
    setClasses(j.classes);
    return j.campagnes;
  }, []);

  const loadOv = useCallback(async (id: string) => {
    setOv(await api<SpeOverview>(`/api/spe-choix/${id}`));
  }, []);

  useEffect(() => {
    loadList()
      .then((l) => setSelectedId((cur) => cur ?? l[0]?.id ?? null))
      .catch((e) => flash(e.message, false));
  }, [loadList]);

  useEffect(() => {
    if (selectedId) loadOv(selectedId).catch((e) => flash(e.message, false));
    else setOv(null);
  }, [selectedId, loadOv]);

  async function run(fn: () => Promise<void>, okText?: string) {
    setBusy(true);
    setMsg(null);
    try {
      await fn();
      if (okText) flash(okText);
    } catch (e) {
      flash(e instanceof Error ? e.message : "Erreur.", false);
    } finally {
      setBusy(false);
    }
  }

  /* ─── Nouvelle campagne ─── */
  const [nTitle, setNTitle] = useState("");
  const [nClasses, setNClasses] = useState<string[]>([]);
  const [nMin, setNMin] = useState(4);
  const [nMax, setNMax] = useState(4);
  const [nDeadline, setNDeadline] = useState("");
  const [nEventDate, setNEventDate] = useState("");
  const [creating, setCreating] = useState(false);

  async function createCampagne() {
    await run(async () => {
      const j = await api<{ campagne: SpeCampagneRecord }>("/api/spe-choix", {
        method: "POST",
        body: JSON.stringify({
          title: nTitle,
          classes: nClasses,
          minChoix: nMin,
          maxChoix: nMax,
          deadline: nDeadline ? new Date(nDeadline).toISOString() : null,
          eventDate: nEventDate || null,
        }),
      });
      await loadList();
      setSelectedId(j.campagne.id);
      setCreating(false);
      setNTitle("");
    }, "Campagne créée (en brouillon).");
  }

  const c = ov?.campagne;

  async function patchCampagne(patch: Record<string, unknown>, okText?: string) {
    if (!selectedId) return;
    await run(async () => {
      await api(`/api/spe-choix/${selectedId}`, { method: "PATCH", body: JSON.stringify(patch) });
      await Promise.all([loadList(), loadOv(selectedId)]);
    }, okText);
  }

  /* ─── Créneaux ─── */
  const [cSpe, setCSpe] = useState("");
  const [cProf, setCProf] = useState("");
  const [cStart, setCStart] = useState("");
  const [cEnd, setCEnd] = useState("");
  const [cPlaces, setCPlaces] = useState(8);

  async function addCreneau() {
    if (!selectedId) return;
    await run(async () => {
      await api(`/api/spe-choix/${selectedId}/creneaux`, {
        method: "POST",
        body: JSON.stringify({
          creneaux: [
            {
              spe: cSpe,
              prof: cProf,
              startsAt: new Date(cStart).toISOString(),
              endsAt: new Date(cEnd).toISOString(),
              places: cPlaces,
            },
          ],
        }),
      });
      await loadOv(selectedId);
      setCSpe("");
    }, "Créneau ajouté.");
  }

  async function removeCreneau(id: string, inscrits: number) {
    if (!selectedId) return;
    const force = inscrits > 0;
    if (force && !window.confirm(`${inscrits} élève(s) inscrits sur ce créneau seront retirés (et leur validation levée). Continuer ?`)) return;
    await run(async () => {
      await api(`/api/spe-choix/${selectedId}/creneaux/${id}${force ? "?force=1" : ""}`, { method: "DELETE" });
      await loadOv(selectedId);
    }, "Créneau supprimé.");
  }

  async function editPlaces(id: string, current: number) {
    const v = window.prompt("Nombre de places maximum :", String(current));
    if (!v || !selectedId) return;
    await run(async () => {
      await api(`/api/spe-choix/${selectedId}/creneaux/${id}`, { method: "PATCH", body: JSON.stringify({ places: Number(v) }) });
      await loadOv(selectedId);
    });
  }

  /* ─── Import Excel ─── */
  const [imp, setImp] = useState<{ rows: Array<{ prof: string; spe: string; horaire: string }>; ignorees: number } | null>(null);
  const [impDate, setImpDate] = useState("");
  // Jour de la campagne proposé par défaut pour l'import.
  useEffect(() => {
    setImpDate((cur) => cur || ov?.campagne.eventDate || "");
  }, [ov?.campagne.eventDate]);
  const [impDuree, setImpDuree] = useState(30);
  const [impSpeciales, setImpSpeciales] = useState("STSS=60");
  const [impPlaces, setImpPlaces] = useState(8);
  const [impApercu, setImpApercu] = useState<{ nb: number; erreurs: string[] } | null>(null);

  async function readExcel(file: File) {
    await run(async () => {
      const XLSX = await import("xlsx");
      const wb = XLSX.read(await file.arrayBuffer(), { type: "array" });
      const sheet = wb.Sheets[wb.SheetNames[0]];
      const raw = XLSX.utils.sheet_to_json<unknown[]>(sheet, { header: 1, blankrows: false });
      const rows: Array<{ prof: string; spe: string; horaire: string }> = [];
      let ignorees = 0;
      for (const line of raw) {
        const cells = line.map((x) => String(x ?? "").trim());
        const last = cells[cells.length - 1] || "";
        if (!parseHoraire(last)) {
          if (cells.some(Boolean)) ignorees++;
          continue;
        }
        // « NOM | Prénom | Spé | Horaire » ou « Professeur | Spé | Horaire ».
        if (cells.length >= 4) rows.push({ prof: `${cells[1]} ${cells[0]}`.trim(), spe: cells[2], horaire: last });
        else rows.push({ prof: cells[0], spe: cells[1], horaire: last });
      }
      setImp({ rows, ignorees: Math.max(0, ignorees - 1) });
      setImpApercu(null);
    });
  }

  function importBody(apercu: boolean) {
    const speciales: Record<string, number> = {};
    for (const part of impSpeciales.split(/[;,\n]/)) {
      const [k, v] = part.split("=").map((s) => s.trim());
      if (k && Number(v) >= 5) speciales[k] = Number(v);
    }
    return JSON.stringify({
      import: {
        rows: imp!.rows,
        date: impDate,
        dureeMin: impDuree,
        dureeParSpe: speciales,
        places: impPlaces,
        // getTimezoneOffset : -60 à Paris en hiver (heure locale → UTC).
        utcOffsetMinutes: new Date(`${impDate}T12:00:00`).getTimezoneOffset(),
        apercu,
      },
    });
  }

  async function previewImport() {
    if (!selectedId || !imp || !impDate) return;
    await run(async () => {
      setImpApercu(await api(`/api/spe-choix/${selectedId}/creneaux`, { method: "POST", body: importBody(true) }));
    });
  }

  async function doImport() {
    if (!selectedId || !imp || !impDate) return;
    await run(async () => {
      const j = await api<{ ajoutes: number }>(`/api/spe-choix/${selectedId}/creneaux`, { method: "POST", body: importBody(false) });
      await loadOv(selectedId);
      setImp(null);
      setImpApercu(null);
      flash(`${j.ajoutes} créneaux créés.`);
    });
  }

  /* ─── QR ─── */
  async function generateQr(onlyMissing: boolean, classe?: string) {
    if (!selectedId || !c) return;
    if (!onlyMissing && !window.confirm("Tous les QR déjà imprimés cesseront de fonctionner. Continuer ?")) return;
    await run(async () => {
      const j = await api<{ liens: Array<{ nom: string; prenom: string; classe: string; url: string }> }>(
        `/api/spe-choix/${selectedId}/qr`,
        { method: "POST", body: JSON.stringify({ onlyMissing, classes: classe ? [classe] : undefined }) },
      );
      if (j.liens.length === 0) {
        flash("Aucun nouveau QR à générer.");
        return;
      }
      await exportQrSheetsPdf(c.title, j.liens);
      await loadOv(selectedId);
      flash(`${j.liens.length} QR générés (PDF téléchargé).`);
    });
  }

  /* ─── Export Excel ─── */
  async function exportXlsx() {
    if (!ov) return;
    const XLSX = await import("xlsx");
    const byId = new Map(ov.creneaux.map((x) => [x.id, x]));
    const lignes: Array<Record<string, string>> = [];
    for (const [cid, list] of Object.entries(ov.inscritsParCreneau)) {
      const cr = byId.get(cid);
      if (!cr) continue;
      for (const e of list) {
        lignes.push({
          Spécialité: cr.spe,
          Professeur: cr.prof,
          Jour: dayFr(cr.startsAt),
          Horaire: `${hm(cr.startsAt)}-${hm(cr.endsAt)}`,
          Classe: e.classe,
          Nom: e.nom,
          Prénom: e.prenom,
        });
      }
    }
    lignes.sort((a, b) => a["Spécialité"].localeCompare(b["Spécialité"]) || a.Horaire.localeCompare(b.Horaire) || a.Nom.localeCompare(b.Nom));
    const suivi = ov.eleves.map((e) => ({
      Classe: e.classe,
      Nom: e.nom,
      Prénom: e.prenom,
      "Nb choix": e.nbChoix,
      Validé: e.valide ? "oui" : "non",
    }));
    const wb = XLSX.utils.book_new();
    XLSX.utils.book_append_sheet(wb, XLSX.utils.json_to_sheet(lignes), "Inscrits par créneau");
    XLSX.utils.book_append_sheet(wb, XLSX.utils.json_to_sheet(suivi), "Suivi élèves");
    XLSX.writeFile(wb, "choix-specialites.xlsx");
  }

  const [onlyIncomplete, setOnlyIncomplete] = useState(true);
  const [openCreneau, setOpenCreneau] = useState<string | null>(null);
  const stats = useMemo(() => {
    if (!ov) return null;
    const total = ov.eleves.length;
    const valides = ov.eleves.filter((e) => e.valide).length;
    const sansQr = ov.eleves.filter((e) => !e.qrEmis).length;
    return { total, valides, sansQr };
  }, [ov]);

  return (
    <div className="space-y-4">
      {msg && (
        <div role="status" className={`rounded-xl px-4 py-2 text-sm font-semibold ${msg.ok ? "bg-emerald-50 text-emerald-800" : "bg-rose-50 text-rose-800"}`}>
          {msg.text}
        </div>
      )}

      <div className="flex flex-wrap items-center gap-2">
        {campagnes.map((x) => (
          <button
            key={x.id}
            type="button"
            onClick={() => setSelectedId(x.id)}
            className={`rounded-full px-3 py-1.5 text-xs font-bold ${x.id === selectedId ? "bg-slate-900 text-white" : "bg-white text-slate-700 ring-1 ring-slate-300"}`}
          >
            {x.title} · {x.status}
          </button>
        ))}
        <button type="button" className={btn} onClick={() => setCreating((v) => !v)}>
          + Nouvelle campagne
        </button>
      </div>

      {creating && (
        <div className="space-y-3 rounded-2xl bg-white p-4 ring-1 ring-slate-200">
          <input className={`${input} w-full`} placeholder="Titre (ex. Semaine de l'orientation — choix de spécialités)" value={nTitle} onChange={(e) => setNTitle(e.target.value)} />
          <div className="flex flex-wrap gap-3 text-sm">
            <label>
              Minimum de choix <input type="number" min={1} max={20} className={`${input} w-16`} value={nMin} onChange={(e) => { setNMin(Number(e.target.value)); if (Number(e.target.value) > nMax) setNMax(Number(e.target.value)); }} />
            </label>
            <label>
              Maximum <input type="number" min={1} max={20} className={`${input} w-16`} value={nMax} onChange={(e) => setNMax(Number(e.target.value))} />
            </label>
            <label>
              Jour de l&apos;événement <input type="date" className={input} value={nEventDate} onChange={(e) => setNEventDate(e.target.value)} />
            </label>
            <label>
              Date limite <input type="datetime-local" className={input} value={nDeadline} onChange={(e) => setNDeadline(e.target.value)} />
            </label>
          </div>
          <div>
            <div className="mb-1 text-xs font-bold text-slate-600">Classes concernées</div>
            <div className="flex flex-wrap gap-1.5">
              {classes.map((cl) => (
                <button
                  key={cl}
                  type="button"
                  onClick={() => setNClasses((cur) => (cur.includes(cl) ? cur.filter((x) => x !== cl) : [...cur, cl]))}
                  className={`rounded-md px-2 py-1 text-xs font-semibold ${nClasses.includes(cl) ? "bg-slate-900 text-white" : "bg-slate-100 text-slate-700"}`}
                >
                  {cl}
                </button>
              ))}
            </div>
          </div>
          <button type="button" disabled={busy || !nTitle.trim() || nClasses.length === 0} className={btnDark} onClick={createCampagne}>
            Créer
          </button>
        </div>
      )}

      {c && ov && (
        <>
          <div className="space-y-3 rounded-2xl bg-white p-4 ring-1 ring-slate-200">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-lg font-bold text-slate-900">{c.title}</h2>
              <div className="flex flex-wrap gap-2">
                {c.status !== "ouverte" && (
                  <button type="button" className={btnDark} disabled={busy || ov.creneaux.length === 0} onClick={() => patchCampagne({ status: "ouverte" }, "Campagne ouverte aux élèves.")}>
                    Ouvrir aux élèves
                  </button>
                )}
                {c.status === "ouverte" && (
                  <button type="button" className={btn} disabled={busy} onClick={() => patchCampagne({ status: "close" }, "Campagne fermée.")}>
                    Fermer les choix
                  </button>
                )}
                <button
                  type="button"
                  className={btn}
                  disabled={busy}
                  onClick={() => {
                    if (window.confirm("Supprimer cette campagne, ses créneaux et tous les choix ?")) {
                      run(async () => {
                        await api(`/api/spe-choix/${c.id}`, { method: "DELETE" });
                        const l = await loadList();
                        setSelectedId(l[0]?.id ?? null);
                      }, "Campagne supprimée.");
                    }
                  }}
                >
                  Supprimer
                </button>
              </div>
            </div>
            <div className="flex flex-wrap items-end gap-3 text-sm">
              <label>
                Min <input type="number" min={1} max={20} defaultValue={c.minChoix} key={`min${c.minChoix}`} className={`${input} w-16`} onBlur={(e) => Number(e.target.value) !== c.minChoix && patchCampagne({ minChoix: Number(e.target.value) })} />
              </label>
              <label>
                Max <input type="number" min={1} max={20} defaultValue={c.maxChoix} key={`max${c.maxChoix}`} className={`${input} w-16`} onBlur={(e) => Number(e.target.value) !== c.maxChoix && patchCampagne({ maxChoix: Number(e.target.value) })} />
              </label>
              <label>
                Jour de l&apos;événement{" "}
                <input type="date" defaultValue={c.eventDate ?? ""} key={c.eventDate ?? "noday"} className={input} onBlur={(e) => patchCampagne({ eventDate: e.target.value || null })} />
              </label>
              <label>
                Date limite{" "}
                <input type="datetime-local" defaultValue={toLocalInput(c.deadline)} key={c.deadline ?? "none"} className={input} onBlur={(e) => patchCampagne({ deadline: e.target.value ? new Date(e.target.value).toISOString() : null })} />
              </label>
              <span className="text-xs text-slate-500">Classes : {c.classes.join(", ") || "—"}</span>
            </div>
            {stats && (
              <div className="text-sm text-slate-700">
                <b>{stats.valides}</b> / {stats.total} élèves ont validé · {stats.sansQr} sans QR
              </div>
            )}
            <div className="flex flex-wrap gap-2">
              <button type="button" className={btnDark} disabled={busy} onClick={() => generateQr(true)}>
                QR codes (élèves sans QR) → PDF
              </button>
              <button type="button" className={btn} disabled={busy} onClick={() => generateQr(false)}>
                Tout régénérer (invalide les anciens)
              </button>
              <button type="button" className={btn} onClick={exportXlsx}>
                Exporter en Excel
              </button>
              <button type="button" className={btn} disabled={ov.creneaux.length === 0} onClick={() => run(() => exportProfPlanningPdf(ov), "PDF des professeurs téléchargé.")}>
                PDF de tous les professeurs
              </button>
              <select className={input} value="" disabled={ov.creneaux.length === 0} onChange={(e) => e.target.value && run(() => exportProfPlanningPdf(ov, e.target.value), "PDF téléchargé.")}>
                <option value="">PDF d'un professeur…</option>
                {listProfs(ov).map((p) => <option key={p} value={p}>{p}</option>)}
              </select>
              <button type="button" className={btn} disabled={ov.eleves.length === 0} onClick={() => run(() => exportClassePdf(ov), "PDF des classes téléchargé.")}>
                PDF de toutes les classes
              </button>
              <select className={input} value="" disabled={ov.eleves.length === 0} onChange={(e) => e.target.value && run(() => exportClassePdf(ov, e.target.value), "PDF téléchargé.")}>
                <option value="">PDF d'une classe…</option>
                {[...new Set(ov.eleves.map((x) => x.classe || "Sans classe"))].sort((a, b) => a.localeCompare(b, "fr", { numeric: true })).map((cl) => <option key={cl} value={cl}>{cl}</option>)}
              </select>
            </div>
          </div>

          <div className="space-y-3 rounded-2xl bg-white p-4 ring-1 ring-slate-200">
            <h3 className="text-sm font-bold text-slate-900">Créneaux ({ov.creneaux.length})</h3>
            <div className="flex flex-wrap items-end gap-2 text-sm">
              <input className={`${input} w-28`} placeholder="Spé" value={cSpe} onChange={(e) => setCSpe(e.target.value)} />
              <input className={`${input} w-40`} placeholder="Professeur" value={cProf} onChange={(e) => setCProf(e.target.value)} />
              <input type="datetime-local" className={input} value={cStart} onChange={(e) => { setCStart(e.target.value); if (!cEnd) setCEnd(e.target.value); }} />
              <input type="datetime-local" className={input} value={cEnd} onChange={(e) => setCEnd(e.target.value)} />
              <input type="number" min={1} className={`${input} w-20`} value={cPlaces} onChange={(e) => setCPlaces(Number(e.target.value))} title="Places" />
              <button type="button" className={btnDark} disabled={busy || !cSpe.trim() || !cStart || !cEnd} onClick={addCreneau}>
                Ajouter
              </button>
            </div>

            <div className="rounded-xl bg-slate-50 p-3 text-sm">
              <div className="mb-2 font-semibold text-slate-800">Importer depuis un Excel (professeur · spé · horaire)</div>
              <input type="file" accept=".xlsx,.xls" onChange={(e) => e.target.files?.[0] && readExcel(e.target.files[0])} />
              {imp && (
                <div className="mt-3 space-y-2">
                  <div className="text-xs text-slate-600">
                    {imp.rows.length} ligne(s) lues{imp.ignorees ? `, ${imp.ignorees} ignorée(s) (sans horaire)` : ""}.
                  </div>
                  <div className="flex flex-wrap items-end gap-3">
                    <label>
                      Jour <input type="date" className={input} value={impDate} onChange={(e) => setImpDate(e.target.value)} />
                    </label>
                    <label>
                      Durée d&apos;un groupe (min) <input type="number" min={5} className={`${input} w-16`} value={impDuree} onChange={(e) => setImpDuree(Number(e.target.value))} />
                    </label>
                    <label>
                      Durées spéciales <input className={`${input} w-32`} value={impSpeciales} onChange={(e) => setImpSpeciales(e.target.value)} />
                    </label>
                    <label>
                      Places par groupe <input type="number" min={1} className={`${input} w-16`} value={impPlaces} onChange={(e) => setImpPlaces(Number(e.target.value))} />
                    </label>
                    <button type="button" className={btn} disabled={busy || !impDate} onClick={previewImport}>
                      Aperçu
                    </button>
                    <button type="button" className={btnDark} disabled={busy || !impDate || !impApercu || impApercu.nb === 0} onClick={doImport}>
                      Créer les créneaux
                    </button>
                  </div>
                  {impApercu && (
                    <div className="text-xs text-slate-700">
                      {impApercu.nb} créneau(x) seront créés.
                      {impApercu.erreurs.map((er) => (
                        <div key={er} className="text-amber-700">{er}</div>
                      ))}
                    </div>
                  )}
                </div>
              )}
            </div>

            <div className="overflow-x-auto">
              <table className="w-full text-left text-sm">
                <thead className="text-xs uppercase text-slate-500">
                  <tr><th className="py-1 pr-3">Spé</th><th className="pr-3">Professeur</th><th className="pr-3">Jour</th><th className="pr-3">Horaire</th><th className="pr-3">Inscrits</th><th /></tr>
                </thead>
                <tbody>
                  {ov.creneaux.map((x) => (
                    <FragmentRow key={x.id} open={openCreneau === x.id}
                      onToggle={() => setOpenCreneau(openCreneau === x.id ? null : x.id)}
                      cells={[x.spe, x.prof || "—", dayFr(x.startsAt), `${hm(x.startsAt)}-${hm(x.endsAt)}`, `${x.inscrits} / ${x.places}`]}
                      actions={<>
                        <button type="button" className={btn} onClick={() => editPlaces(x.id, x.places)}>Places</button>{" "}
                        <button type="button" className={btn} onClick={() => removeCreneau(x.id, x.inscrits)}>Supprimer</button>
                      </>}
                      detail={(ov.inscritsParCreneau[x.id] || []).map((e) => (
                        <li key={e.choixId} className="flex items-center justify-between gap-2">
                          <span>{e.classe} · {e.nom} {e.prenom}</span>
                          <button type="button" className="text-xs font-bold text-rose-700" onClick={() => run(async () => { await api(`/api/spe-choix/${c.id}/choix/${e.choixId}`, { method: "DELETE" }); await loadOv(c.id); }, "Élève retiré.")}>Retirer</button>
                        </li>
                      ))}
                    />
                  ))}
                </tbody>
              </table>
            </div>
          </div>

          <div className="space-y-2 rounded-2xl bg-white p-4 ring-1 ring-slate-200">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-bold text-slate-900">Suivi des élèves</h3>
              <label className="text-xs text-slate-600">
                <input type="checkbox" checked={onlyIncomplete} onChange={(e) => setOnlyIncomplete(e.target.checked)} /> seulement les non validés
              </label>
            </div>
            <div className="overflow-x-auto">
              <table className="w-full text-left text-sm">
                <thead className="text-xs uppercase text-slate-500">
                  <tr><th className="py-1 pr-3">Classe</th><th className="pr-3">Élève</th><th className="pr-3">Choix</th><th className="pr-3">Validé</th><th>QR</th></tr>
                </thead>
                <tbody>
                  {ov.eleves.filter((e) => !onlyIncomplete || !e.valide).map((e) => (
                    <tr key={e.id} className="border-t border-slate-100">
                      <td className="py-1 pr-3">{e.classe}</td>
                      <td className="pr-3">{e.nom} {e.prenom}</td>
                      <td className="pr-3">{e.nbChoix} / {c.maxChoix}</td>
                      <td className="pr-3">{e.valide ? "✔" : "—"}</td>
                      <td>{e.qrEmis ? "émis" : <span className="text-amber-700">à générer</span>}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </>
      )}
      {!c && campagnes.length === 0 && <p className="text-sm text-slate-600">Aucune campagne pour l&apos;instant. Créez-en une pour commencer.</p>}
    </div>
  );
}

function FragmentRow({ cells, actions, detail, open, onToggle }: {
  cells: string[]; actions: React.ReactNode; detail: React.ReactNode; open: boolean; onToggle: () => void;
}) {
  return (
    <>
      <tr className="cursor-pointer border-t border-slate-100" onClick={onToggle}>
        {cells.map((t, i) => <td key={i} className="py-1 pr-3">{t}</td>)}
        <td onClick={(e) => e.stopPropagation()} className="whitespace-nowrap text-right">{actions}</td>
      </tr>
      {open && (
        <tr><td colSpan={6} className="bg-slate-50 px-3 py-2"><ul className="space-y-1 text-sm">{detail}</ul></td></tr>
      )}
    </>
  );
}
