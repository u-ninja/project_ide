export interface NoteBlock {
  kind: "heading" | "item" | "paragraph";
  text: string;
}

/** Splits release notes (light Markdown) into blocks. Everything stays plain text: the notes
 *  come from a release page, so they are never interpreted as HTML. */
export function parseNotes(markdown: string): NoteBlock[] {
  const blocks: NoteBlock[] = [];
  for (const raw of markdown.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line) continue;
    const heading = /^#{1,6}\s+(.*)$/.exec(line);
    const item = /^[-*]\s+(.*)$/.exec(line);
    if (heading) blocks.push({ kind: "heading", text: heading[1] });
    else if (item) blocks.push({ kind: "item", text: item[1] });
    else blocks.push({ kind: "paragraph", text: line });
  }
  return blocks;
}
