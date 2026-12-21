import { useRef } from "react";

export function TitleEditor({
  name,
  label,
  onSave,
  onCancel,
}: {
  name: string;
  label: string;
  onSave: (title: string) => void;
  onCancel: () => void;
}) {
  const settled = useRef(false);
  function commit(value: string) {
    if (settled.current) return;
    settled.current = true;
    const title = value.trim();
    if (title && title !== name) onSave(title);
    else onCancel();
  }
  return (
    <input
      className="terminal-title-input"
      data-title-editor
      aria-label={label}
      defaultValue={name}
      autoFocus
      maxLength={100}
      onFocus={(event) => event.currentTarget.select()}
      onBlur={(event) => commit(event.currentTarget.value)}
      onKeyDown={(event) => {
        if (event.nativeEvent.isComposing) return;
        if (event.key === "Escape") {
          event.preventDefault();
          settled.current = true;
          onCancel();
        } else if (event.key === "Enter" || event.key === "Tab") {
          if (event.key === "Enter") event.preventDefault();
          commit(event.currentTarget.value);
        }
      }}
    />
  );
}
