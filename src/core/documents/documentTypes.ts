export type DocumentId = string;

export const textEncodings = [
  "utf-8", "utf-8-bom", "utf-16le-bom", "utf-16be-bom",
  "utf-16le-no-bom", "utf-16be-no-bom", "gbk", "latin1",
] as const;

export type TextEncoding = (typeof textEncodings)[number] | "unknown";

export type LineEnding = "LF" | "CRLF" | "CR";

export function restoredTextFormat(
  savedEncoding?: string,
  savedLineEnding?: string,
  disk?: { encoding: TextEncoding; lineEnding: LineEnding },
): { encoding: TextEncoding; lineEnding: LineEnding } {
  const legacyUtf16 = savedEncoding === "utf-16le" ? "utf-16le-bom"
    : savedEncoding === "utf-16be" ? "utf-16be-bom" : undefined;
  const encoding = legacyUtf16
    ?? textEncodings.find((candidate) => candidate === savedEncoding) ?? disk?.encoding ?? "utf-8";
  const lineEnding = savedLineEnding === "LF" || savedLineEnding === "CRLF" || savedLineEnding === "CR"
    ? savedLineEnding : disk?.lineEnding ?? "LF";

  // Old UTF-16 reads treated the zero byte between CR and LF as a separator.
  if (legacyUtf16 && lineEnding === "CR" && disk?.encoding === encoding && disk.lineEnding === "CRLF") {
    return { encoding, lineEnding: "CRLF" };
  }
  return { encoding, lineEnding };
}

export type DocumentMode =
  | "normal-edit"
  | "large-edit"
  | "large-readonly"
  | "binary-preview";

export interface OpenDocument {
  id: DocumentId;
  path?: string;
  title: string;
  content: string;
  encoding: TextEncoding;
  detectedEncoding?: TextEncoding;
  lineEnding: LineEnding;
  languageId: string;
  mode: DocumentMode;
  isDirty: boolean;
  isReadonly: boolean;
  isUntitled: boolean;
  isPinned?: boolean;
  lastAccessedAt?: number;
  fileSize?: number;
  lastSavedAt?: number;
  lastKnownModifiedAt?: number;
}

export interface EditorTab {
  id: string;
  documentId: DocumentId;
  title: string;
  pinned: boolean;
  active: boolean;
  order: number;
}

export interface AppSession {
  version: number;
  lastOpenedAt: number;
  windowState: {
    width: number;
    height: number;
    x?: number;
    y?: number;
    maximized: boolean;
  };
  openTabs: Array<{
    path?: string;
    title: string;
    pinned: boolean;
    active: boolean;
  }>;
  recentFiles: string[];
}

export interface AppSettings {
  theme: "dark" | "light" | "system";
  fontFamily: string;
  fontSize: number;
  tabSize: number;
  insertSpaces: boolean;
  wordWrap: boolean;
  showLineNumbers: boolean;
  showMinimap: boolean;
  defaultEncoding: TextEncoding;
  defaultLineEnding: LineEnding;
  restoreSessionOnStartup: boolean;
  autoSaveRecoveryDraft: boolean;
}
