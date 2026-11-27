import { HighlightStyle, StreamLanguage, syntaxHighlighting } from "@codemirror/language";
import { Tag } from "@lezer/highlight";

const tokens = {
  boundary: Tag.define(),
  field: Tag.define(),
  name: Tag.define(),
  phone: Tag.define(),
  email: Tag.define(),
  address: Tag.define(),
  work: Tag.define(),
  group: Tag.define(),
  parameter: Tag.define(),
  value: Tag.define(),
};

const properties = new Map<string, keyof typeof tokens>([
  ["VERSION", "field"], ["NOTE", "field"], ["BDAY", "field"], ["URL", "field"],
  ["FN", "name"], ["N", "name"], ["TEL", "phone"], ["EMAIL", "email"], ["ADR", "address"],
  ["ORG", "work"], ["TITLE", "work"],
]);

interface VCardState {
  part: "plain" | "property" | "parameters" | "value";
  quoted: boolean;
}

const language = StreamLanguage.define<VCardState>({
  name: "vcard",
  tokenTable: tokens,
  startState: () => ({ part: "plain", quoted: false }),
  blankLine(state) {
    state.part = "plain";
    state.quoted = false;
  },
  token(stream, state) {
    if (stream.sol()) {
      if (!stream.eatSpace()) {
        state.quoted = false;
        if (stream.match(/^(?:BEGIN|END):VCARD[ \t]*$/i)) {
          state.part = "plain";
          return "boundary";
        }
        state.part = "property";
      } else {
        // Preserve the preceding content line's context after the folding whitespace.
        return null;
      }
    }

    if (state.part === "property") {
      if (stream.match(/^[a-z0-9-]+\.(?=[a-z0-9-])/i)) return "group";
      const property = stream.match(/^[a-z0-9-]+(?=[;:]|$)/i);
      if (Array.isArray(property)) {
        state.part = "parameters";
        return properties.get(property[0].toUpperCase()) ?? null;
      }
      state.part = "plain";
    }

    if (state.part === "parameters") {
      if (stream.eat('"')) {
        state.quoted = !state.quoted;
      } else if (state.quoted) {
        stream.match(/^[^"]+/);
      } else if (stream.eat(":")) {
        state.part = "value";
        return null;
      } else {
        stream.match(/^[^":]+/);
      }
      return "parameter";
    }

    stream.skipToEnd();
    return state.part === "value" ? "value" : null;
  },
});

const highlight = HighlightStyle.define([
  { tag: tokens.boundary, color: "var(--text-primary)", backgroundColor: "var(--accent-muted)", fontWeight: "700" },
  { tag: tokens.field, color: "color-mix(in srgb, var(--accent) 75%, var(--text-primary))" },
  { tag: tokens.name, color: "color-mix(in srgb, var(--accent) 75%, var(--text-primary))", fontWeight: "700" },
  { tag: tokens.phone, color: "var(--green)", fontWeight: "600" },
  { tag: tokens.email, color: "var(--green)", textDecoration: "underline" },
  { tag: tokens.address, color: "color-mix(in srgb, var(--yellow) 70%, var(--text-primary))", fontWeight: "600" },
  { tag: tokens.work, color: "color-mix(in srgb, var(--yellow) 70%, var(--text-primary))", fontStyle: "italic" },
  { tag: tokens.group, color: "var(--text-secondary)" },
  { tag: tokens.parameter, color: "var(--text-secondary)", fontStyle: "italic" },
  { tag: tokens.value, color: "color-mix(in srgb, var(--text-primary) 80%, var(--green))" },
], { scope: language });

export const vcard = [language, syntaxHighlighting(highlight)];
