import assert from "node:assert/strict";
import { test } from "node:test";
import { isoToDateTimeLocal, partenariatCsv } from "./partenariats-types";

test("la date d'inscription reste identique après un aller-retour", () => {
  for (const iso of ["2026-01-15T08:30:00.000Z", "2026-07-15T23:45:00.000Z"]) {
    assert.equal(new Date(isoToDateTimeLocal(iso)).toISOString(), iso);
  }
  assert.equal(isoToDateTimeLocal(null), "");
  assert.equal(isoToDateTimeLocal("n'importe quoi"), "");
});

test("l'export neutralise les formules et garde les numéros", () => {
  const csv = partenariatCsv([["=1+1", "@x", "-2+3", "+cmd|x", "+33 6 12 34 56 78", 'a"b', "Léa"]]);
  assert.equal(csv, '﻿"\'=1+1";"\'@x";"\'-2+3";"\'+cmd|x";"+33 6 12 34 56 78";"a""b";"Léa"');
});
