import type { FileKind } from "./fileKind";

// Quiet, muted tints: color tells the type at a glance without shouting.
const TINT: Record<FileKind, string> = {
  folder: "text-muted",
  typescript: "text-teal",
  javascript: "text-warn",
  json: "text-warn",
  markdown: "text-muted",
  rust: "text-rust",
  css: "text-accent",
  html: "text-rust",
  config: "text-muted",
  git: "text-faint",
  image: "text-success",
  lock: "text-faint",
  file: "text-muted",
};

export function Chevron({ open }: { open: boolean }) {
  return (
    <svg
      width="12"
      height="12"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className={"flex-none text-muted transition-transform " + (open ? "rotate-90" : "")}
    >
      <path d="M6 3.5L10.5 8 6 12.5" />
    </svg>
  );
}

export function FileIcon({ kind, open = false }: { kind: FileKind; open?: boolean }) {
  return (
    <svg
      data-testid="file-icon"
      aria-hidden="true"
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.2"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={"flex-none " + TINT[kind]}
    >
      {kind === "folder" ? (
        open ? (
          <>
            <path d="M2 12.5V4a1 1 0 0 1 1-1h3l1.5 1.5H12a1 1 0 0 1 1 1V7" />
            <path d="M2.2 12.5l1.6-4.6a1 1 0 0 1 .95-.65h9.3a.6.6 0 0 1 .57.8l-1.5 4.1a1 1 0 0 1-.95.65H2.2z" />
          </>
        ) : (
          <path d="M2 4.5a1 1 0 0 1 1-1h3l1.5 1.5H13a1 1 0 0 1 1 1V12a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z" />
        )
      ) : (
        <>
          <path d="M4 2h5.5L13 5.5V14H4z" />
          <path d="M9.5 2v3.5H13" />
          {kind === "image" ? (
            <>
              <circle cx="7.2" cy="9" r="0.9" />
              <path d="M5.2 12.6l2.4-2.4 1.5 1.5 1.3-1.3 1.4 1.4" />
            </>
          ) : kind === "lock" ? (
            <>
              <rect x="6" y="9.6" width="4.6" height="3.4" rx="0.6" />
              <path d="M7 9.6V8.9a1.3 1.3 0 0 1 2.6 0v0.7" />
            </>
          ) : (
            <path d="M6 9h5M6 11.5h3.5" />
          )}
        </>
      )}
    </svg>
  );
}
