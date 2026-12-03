import { NextResponse } from "next/server";
import { requireModule } from "@/app/lib/intranet-auth";
import { listDirectoryMembers } from "@/app/lib/directory-members";

const FAMILY_ROLES = new Set(["parent", "eleve"]);

/** Personnel de l’établissement (nom + e-mail) pour choisir qui reçoit les alertes d’inscription. */
export async function GET() {
  const gate = await requireModule("partenariats");
  if (!gate.ok) return gate.response;
  try {
    const rows = await listDirectoryMembers();
    const members = rows
      // Personnel seulement : un compte qui n’a que des rôles famille (parent, élève) est exclu.
      .filter((u) => u.externalUserId && !u.pending && u.email)
      .filter((u) => u.roles.some((r) => !FAMILY_ROLES.has(r)))
      .map((u) => ({
        externalUserId: u.externalUserId,
        email: u.email,
        firstName: u.firstName,
        lastName: u.lastName,
        displayName: u.displayName,
      }));
    return NextResponse.json({ members });
  } catch (e) {
    console.error("[partenariats/personnel]", e);
    return NextResponse.json({ error: "Chargement impossible." }, { status: 500 });
  }
}
