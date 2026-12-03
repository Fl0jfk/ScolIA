"use client";

import { useEffect, useMemo, useState } from "react";
import { DirectoryPeopleSelect } from "@/app/components/settings/DirectoryPersonSelect";
import type { DirectoryMemberOption } from "@/app/components/prof-room/ProfRoomAdminPicker";
import { joinNotifyEmails, parseNotifyEmails } from "@/app/lib/partenariats-types";

/**
 * Choix des personnes de l’établissement prévenues à chaque nouvelle inscription.
 * Valeur = adresses séparées par des virgules (champ `notifyEmail` de l’offre).
 */
export default function PartenariatNotifyPicker({
  value,
  onChange,
}: {
  value: string;
  onChange: (value: string) => void;
}) {
  const [members, setMembers] = useState<DirectoryMemberOption[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [manual, setManual] = useState("");
  const [manualError, setManualError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const res = await fetch("/api/partenariats/personnel", { cache: "no-store" });
        const data = (await res.json().catch(() => null)) as {
          members?: DirectoryMemberOption[];
          error?: string;
        } | null;
        if (!res.ok) throw new Error(data?.error || "Chargement impossible.");
        if (!cancelled) setMembers(data?.members ?? []);
      } catch (e) {
        if (!cancelled) setLoadError(e instanceof Error ? e.message : "Chargement impossible.");
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const emails = useMemo(() => parseNotifyEmails(value), [value]);
  const emit = (next: string[]) => onChange(joinNotifyEmails(next) ?? "");

  const addManual = () => {
    const parsed = parseNotifyEmails(manual);
    if (parsed.length === 0) {
      setManualError("Adresse e-mail invalide.");
      return;
    }
    setManualError(null);
    emit([...emails, ...parsed]);
    setManual("");
  };

  return (
    <div className="space-y-2">
      {loadError ? <p className="text-xs text-rose-600">{loadError}</p> : null}
      <DirectoryPeopleSelect
        members={members}
        selectedEmails={emails}
        onChange={emit}
        loading={loading}
        minQueryLength={2}
        searchPlaceholder="Chercher une personne de l’établissement…"
      />
      <div className="flex flex-wrap items-center gap-2">
        <input
          className="min-w-0 flex-1 rounded-xl border border-slate-200 px-3 py-2 text-sm font-medium text-slate-900"
          value={manual}
          onChange={(e) => setManual(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              addManual();
            }
          }}
          placeholder="Ou une autre adresse (personne sans compte)"
          type="email"
        />
        <button
          type="button"
          className="cursor-pointer rounded-xl border border-slate-300 px-3 py-2 text-xs font-bold text-slate-700 hover:bg-slate-50"
          onClick={addManual}
        >
          Ajouter
        </button>
      </div>
      {manualError ? <p className="text-xs text-rose-600">{manualError}</p> : null}
    </div>
  );
}
