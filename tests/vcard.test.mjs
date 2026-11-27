import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { highlightingFor, syntaxTree } from "@codemirror/language";
import { EditorState } from "@codemirror/state";
import { getStyleTags } from "@lezer/highlight";
import { detectLanguage, restoredLanguageId } from "../src/core/documents/documentManager.ts";
import { restoredTextFormat } from "../src/core/documents/documentTypes.ts";
import { vcard } from "../src/core/languages/vcard.ts";

test("repairs old UTF-16 CRLF draft metadata and keeps deliberate new format changes", () => {
  const disk = { encoding: "utf-16be-bom", lineEnding: "CRLF" };
  assert.deepEqual(restoredTextFormat("utf-16be", "CR", disk), disk);
  assert.deepEqual(restoredTextFormat("utf-16be-bom", "CR", disk),
    { encoding: "utf-16be-bom", lineEnding: "CR" });
  assert.deepEqual(restoredTextFormat("utf-16le", "LF"),
    { encoding: "utf-16le-bom", lineEnding: "LF" });
  assert.deepEqual(restoredTextFormat("utf-16be-no-bom", "LF", disk),
    { encoding: "utf-16be-no-bom", lineEnding: "LF" });
});

function highlighted(text) {
  const state = EditorState.create({ doc: text, extensions: vcard });
  const result = [];
  const tree = syntaxTree(state);
  tree.iterate({
    enter(node) {
      const style = getStyleTags(node);
      if (!style) return;
      assert.ok(highlightingFor(state, style.tags, tree.type), node.name);
      result.push([node.name, state.sliceDoc(node.from, node.to)]);
    },
  });
  assert.equal(state.doc.toString(), text);
  return result;
}

test("recognizes VCF extensions and legacy session language", () => {
  for (const name of ["contact.vcf", "CONTACT.VCF", "C:\\My Contacts\\PERSON.VcF"]) {
    assert.equal(detectLanguage(name), "vcard");
    assert.equal(restoredLanguageId(name, "plaintext"), "vcard");
  }
  for (const name of ["vcf", ".vcf", "contact", "contact.vcf.bak", "C:\\contacts.vcf\\README"]) {
    assert.equal(detectLanguage(name), "plaintext");
  }
  assert.equal(restoredLanguageId("contact.vcf", "json"), "json");
  assert.equal(restoredLanguageId("contact.txt", "plaintext"), "plaintext");
  assert.equal(detectLanguage("contacts.json"), "json");
  assert.equal(detectLanguage(".env"), "dotenv");
});

test("highlights vCard versions 2.1, 3.0, and 4.0 and adjacent contacts", () => {
  const lines = [
    "BEGIN:VCARD",
    "VERSION:2.1",
    "N;CHARSET=GBK;ENCODING=QUOTED-PRINTABLE:=D5=C5;=C8=FD;;;",
    "FN:张三",
    "TEL;CELL:+1-202-555-0142",
    "END:VCARD",
    "begin:vCard",
    "version:3.0",
    "item1.TeL;TYPE=CELL,VOICE;PREF=1:+1-202-555-0143",
    "EMAIL;TYPE=HOME:demo@example.test",
    "ADR;TYPE=HOME:;;123 Example St;Example City;;;US",
    "ORG:Example Labs",
    "TITLE:Engineer",
    "end:VCARD",
    "Begin:VCard",
    "VERSION:4.0",
    'TEL;TYPE="work,voice";X-EXT="a:b;c":tel:+1-202-555-0144',
    "NOTE:Meeting: 09:30",
    "BDAY:2000-01-01",
    "URL:https://example.test:8443/contact",
    "END:VCARD",
  ];
  const tokens = highlighted(lines.join("\n"));
  assert.deepEqual(tokens.filter(([kind]) => kind === "boundary").map(([, value]) => value),
    lines.filter((line) => /^(BEGIN|END):/i.test(line)));
  for (const token of [
    ["field", "VERSION"], ["name", "FN"], ["name", "N"], ["phone", "TeL"], ["group", "item1."],
    ["email", "EMAIL"], ["address", "ADR"], ["work", "ORG"], ["work", "TITLE"],
    ["field", "NOTE"], ["field", "BDAY"], ["field", "URL"],
    ["parameter", ";CHARSET=GBK;ENCODING=QUOTED-PRINTABLE"], ["parameter", ";CELL"],
    ["parameter", ";TYPE=CELL,VOICE;PREF=1"], ["parameter", ";TYPE=HOME"],
    ["parameter", ';TYPE="work,voice";X-EXT="a:b;c"'],
    ["value", "=D5=C5;=C8=FD;;;"], ["value", "tel:+1-202-555-0144"],
    ["value", "Meeting: 09:30"], ["value", "https://example.test:8443/contact"],
  ]) assert.ok(tokens.some((actual) => actual.toString() === token.toString()), token.toString());
});

test("handles folded parameters and values, unknown properties, and empty lines", () => {
  const lines = [
    'TEL;X-LABEL="desk:',
    '\t north";TYPE=WORK:tel:+1',
    " ;ext=23",
    "X-CUSTOM;X-OPT=1:custom:value",
    "\tcustom continuation: still a value",
    "NOTE:",
    "",
    " unrelated indentation",
    "FN:Another contact",
  ];
  assert.deepEqual(highlighted(lines.join("\n")), [
    ["phone", "TEL"], ["parameter", ';X-LABEL="desk:'],
    ["parameter", 'north";TYPE=WORK'],
    ["value", "tel:+1"], ["value", ";ext=23"],
    ["parameter", ";X-OPT=1"], ["value", "custom:value"],
    ["value", "custom continuation: still a value"],
    ["field", "NOTE"], ["name", "FN"], ["value", "Another contact"],
  ]);
});

test("uses palette variables defined by all six Textlume themes", () => {
  const css = readFileSync(new URL("../src/styles/globals.css", import.meta.url), "utf8");
  const language = readFileSync(new URL("../src/core/languages/vcard.ts", import.meta.url), "utf8");
  const palette = new Set(Array.from(language.matchAll(/var\((--[\w-]+)\)/g), ([, name]) => name));
  assert.ok(palette.size > 0);
  const themes = [...css.matchAll(/\.theme-([\w-]+)\s*\{([^}]+)\}/g)].slice(0, 6);
  assert.deepEqual(themes.map(([, name]) => name), ["dark-plus", "light-plus", "one-dark-pro", "dracula", "monokai", "nord"]);
  for (const [, name, rules] of themes) {
    for (const variable of palette) assert.ok(rules.includes(variable + ":"), name + " " + variable);
  }
});
