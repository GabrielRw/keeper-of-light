import type { NoteRefDto } from "@/lib/ipc/bindings";

/**
 * Notes from another app: those the answer cited, and those by other people
 * that fit the question. The model never reads the second kind (ADR 0022).
 */
export function NotesUsed({ notes }: { notes: NoteRefDto[] }) {
  const cited = notes.filter((n) => n.cited).sort((a, b) => a.number - b.number);
  const listed = notes.filter((n) => !n.given).sort((a, b) => a.number - b.number);
  return (
    <>
      <NoteList
        label={cited.length === 1 ? "From one of your notes" : `From ${cited.length} of your notes`}
        notes={cited}
        numbered
      />
      <NoteList label="Also in your saved notes, not used in the answer" notes={listed} />
    </>
  );
}

function NoteList({ label, notes, numbered }: { label: string; notes: NoteRefDto[]; numbered?: boolean }) {
  if (notes.length === 0) return null;
  return (
    <div className="flex flex-col gap-1.5">
      <p className="text-xs text-muted-foreground">{label}</p>
      <ul className="flex flex-col gap-1.5">
        {notes.map((n) => (
          <li key={n.number}>
            <details className="rounded-md border bg-card px-2 py-1 text-xs">
              <summary className="cursor-pointer" title={n.path}>
                {numbered && <span className="font-medium">N{n.number} </span>}
                <span className="text-muted-foreground">{n.title}</span>
              </summary>
              <p className="pt-1 text-muted-foreground">{n.path}</p>
              <p className="py-1 whitespace-pre-wrap">{n.excerpt}</p>
            </details>
          </li>
        ))}
      </ul>
    </div>
  );
}
