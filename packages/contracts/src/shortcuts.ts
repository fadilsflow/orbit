import { shortcutDefaults, type ShortcutAction } from "./ade.ts";

const formerDefaults: Partial<Record<ShortcutAction, string>> = {
  newSession: "Mod+Shift+Enter",
  splitRight: "Mod+Alt+ArrowRight",
  splitDown: "Mod+Alt+ArrowDown",
  maximize: "Mod+Shift+M",
  closePane: "Mod+Shift+Backspace",
  nextTab: "Ctrl+PageDown",
  previousTab: "Ctrl+PageUp",
};

export const shortcutActions = Object.keys(shortcutDefaults) as ReadonlyArray<ShortcutAction>;

export function migrateShortcuts(saved: Readonly<Record<string, string>>) {
  const customized = new Set(
    shortcutActions.filter(
      (action) =>
        saved[action] !== undefined &&
        saved[action] !== formerDefaults[action] &&
        saved[action] !== shortcutDefaults[action],
    ),
  );
  const used = new Set([...customized].map((action) => saved[action]));
  const upgraded: Record<string, string> = {};
  for (const action of shortcutActions) {
    const next = shortcutDefaults[action];
    const former = formerDefaults[action];
    if (customized.has(action)) upgraded[action] = saved[action] ?? "";
    else if (!used.has(next)) {
      upgraded[action] = next;
      used.add(next);
    } else if (former && !used.has(former)) {
      upgraded[action] = former;
      used.add(former);
    } else upgraded[action] = "";
  }
  return upgraded;
}

export const validChord = (chord: string) =>
  chord === "" ||
  /^(?:(?:Mod|Ctrl)\+(?:Alt\+)?|Alt\+)(?:Shift\+)?(?:[A-Z0-9[\],]|Arrow(?:Left|Right|Up|Down)|Enter|Backspace|Tab|PageUp|PageDown)$/.test(
    chord,
  );

export function platformChord(action: ShortcutAction, chord: string, mac: boolean) {
  if (mac || chord !== shortcutDefaults[action]) return chord;
  if (action === "renameTab") return "";
  if (action === "splitRight") return "Mod+Shift+D";
  if (action === "splitDown") return "Alt+Shift+D";
  return chord;
}
