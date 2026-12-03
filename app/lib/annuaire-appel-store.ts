import "server-only";

import { getJson, putJson } from "@/app/lib/s3-storage";
import { nettoyerAnnuaire, type AnnuaireEntree } from "@/app/lib/annuaire-appel";

/** Annuaire de l'établissement courant (Paramètres → Annuaire téléphonique). */
const CLE = "settings/annuaire-telephones.json";

export async function chargerAnnuaire(): Promise<AnnuaireEntree[]> {
  const hit = await getJson<unknown>(CLE);
  return hit ? nettoyerAnnuaire(hit.data) : [];
}

export async function enregistrerAnnuaire(entrees: unknown): Promise<AnnuaireEntree[]> {
  const propre = nettoyerAnnuaire(entrees);
  await putJson(CLE, { version: 1, entrees: propre, updatedAt: new Date().toISOString() });
  return propre;
}
