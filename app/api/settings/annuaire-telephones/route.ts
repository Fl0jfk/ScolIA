import { NextResponse } from "next/server";
import { requireModule } from "@/app/lib/intranet-auth";
import { requireTenantId } from "@/app/lib/tenant-scope";
import { chargerAnnuaire, enregistrerAnnuaire } from "@/app/lib/annuaire-appel-store";

/** Paramètres → Annuaire téléphonique (« Qui appeler ? »). Administrateurs seulement. */

export const dynamic = "force-dynamic";

const headers = { "Cache-Control": "no-store" };

export async function GET() {
  const gate = await requireModule("admin-settings");
  if (!gate.ok) return gate.response;
  const tenant = await requireTenantId();
  if (!tenant.ok) return tenant.response;
  try {
    return NextResponse.json({ entrees: await chargerAnnuaire() }, { headers });
  } catch (e) {
    console.error("[settings/annuaire-telephones] GET", (e as Error)?.name);
    return NextResponse.json({ error: "Chargement impossible." }, { status: 503, headers });
  }
}

export async function PUT(req: Request) {
  const gate = await requireModule("admin-settings");
  if (!gate.ok) return gate.response;
  const tenant = await requireTenantId();
  if (!tenant.ok) return tenant.response;
  const body = (await req.json().catch(() => null)) as { entrees?: unknown } | null;
  if (!body || !Array.isArray(body.entrees)) {
    return NextResponse.json({ error: "Liste invalide." }, { status: 400, headers });
  }
  try {
    const entrees = await enregistrerAnnuaire(body.entrees);
    return NextResponse.json({ success: true, entrees }, { headers });
  } catch (e) {
    console.error("[settings/annuaire-telephones] PUT", (e as Error)?.name);
    return NextResponse.json({ error: "Enregistrement impossible." }, { status: 503, headers });
  }
}
