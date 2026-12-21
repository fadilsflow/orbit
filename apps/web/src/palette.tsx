import { ArrowDown, ArrowUp, Search } from "lucide-react";
import type { ReactNode } from "react";
import { useEffect, useRef, useState } from "react";
import { Modal } from "./chrome.tsx";

export type PaletteItem = {
  id: string;
  group: string;
  label: string;
  detail?: string;
  keys?: string;
  icon: ReactNode;
  run: () => void;
};
export function CommandPalette({
  items,
  initialQuery,
  onClose,
}: {
  items: ReadonlyArray<PaletteItem>;
  initialQuery: string;
  onClose: () => void;
}) {
  const [query, setQuery] = useState(initialQuery);
  const [focused, setFocused] = useState(0);
  const results = useRef<HTMLDivElement>(null);
  const tokens = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const filtered = items.filter((item) =>
    tokens.every((word) =>
      (item.label + " " + item.group + " " + (item.detail ?? "")).toLowerCase().includes(word),
    ),
  );
  const current = Math.min(focused, Math.max(filtered.length - 1, 0));
  useEffect(() => {
    results.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }, [current, query]);
  function select(item: PaletteItem | undefined) {
    if (!item) return;
    onClose();
    item.run();
  }
  return (
    <Modal title="Command palette" className="palette" onClose={onClose}>
      <div className="palette-search">
        <Search />
        <input
          autoFocus
          aria-label="Search commands"
          aria-controls="palette-results"
          aria-activedescendant={filtered[current] ? `palette-${current}` : undefined}
          role="combobox"
          aria-expanded="true"
          autoComplete="off"
          placeholder="Search actions, projects, sessions…"
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setFocused(0);
          }}
          onKeyDown={(event) => {
            if (!filtered.length) return;
            if (event.key === "ArrowDown" || event.key === "ArrowUp") {
              event.preventDefault();
              setFocused(
                (current + (event.key === "ArrowDown" ? 1 : -1) + filtered.length) %
                  filtered.length,
              );
            }
            if (event.key === "Enter") {
              event.preventDefault();
              select(filtered[current]);
            }
          }}
        />
      </div>
      <div
        className="palette-results"
        id="palette-results"
        role="listbox"
        aria-label="Commands"
        ref={results}
      >
        {filtered.map((item, index) => (
          <div key={item.id}>
            {filtered[index - 1]?.group !== item.group && (
              <div className="palette-group">{item.group}</div>
            )}
            <button
              type="button"
              tabIndex={-1}
              role="option"
              id={`palette-${index}`}
              aria-selected={index === current}
              onMouseMove={() => setFocused(index)}
              onClick={() => select(item)}
            >
              {item.icon}
              <span>{item.label}</span>
              {item.detail && <small>{item.detail}</small>}
              {item.keys && <kbd>{item.keys}</kbd>}
            </button>
          </div>
        ))}
        {!filtered.length && <p className="sidebar-empty">No matches for “{query}”.</p>}
      </div>
      <div className="palette-footer">
        <span>
          <ArrowUp />
          <ArrowDown /> Navigate
        </span>
        <span>
          <kbd>↵</kbd> Run
        </span>
        <span>
          <kbd>Esc</kbd> Close
        </span>
      </div>
    </Modal>
  );
}
