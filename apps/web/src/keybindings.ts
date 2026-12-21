import { shortcutDefaults, type ShortcutAction } from "@orbit/contracts/ade";
import { platformChord, shortcutActions } from "@orbit/contracts/shortcuts";

type KeyStroke = Pick<
  KeyboardEvent,
  "key" | "code" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey"
>;

export const isMac = () => /Mac|iPhone|iPad/.test(navigator.platform);

export function binding(event: KeyStroke, mac = isMac()) {
  if (
    (!event.ctrlKey && !event.metaKey && !event.altKey) ||
    (event.metaKey && (!mac || event.ctrlKey))
  )
    return "";
  const key =
    event.code === "BracketLeft"
      ? "["
      : event.code === "BracketRight"
        ? "]"
        : event.key.length === 1
          ? event.key.toUpperCase()
          : event.key;
  if (["Shift", "Control", "Alt", "Meta"].includes(key)) return "";
  const primary = event.metaKey || (!mac && event.ctrlKey) ? "Mod+" : event.ctrlKey ? "Ctrl+" : "";
  return primary + (event.altKey ? "Alt+" : "") + (event.shiftKey ? "Shift+" : "") + key;
}

export function shortcutAction(
  event: KeyStroke & Pick<KeyboardEvent, "getModifierState">,
  shortcuts: Readonly<Record<string, string>>,
  mac = isMac(),
) {
  const chord = binding(event, mac);
  if (!chord || event.getModifierState("AltGraph")) return;
  const action = shortcutActions.find((action) => {
    const saved = shortcuts[action] ?? shortcutDefaults[action];
    const effective = platformChord(action, saved, mac);
    return chord === (mac ? effective : effective.replace(/^Ctrl\+/, "Mod+"));
  });
  if (action) return action;
  const pageChord = mac ? chord : chord.replace(/^Mod\+/, "Ctrl+");
  if (pageChord === "Ctrl+PageDown" && shortcuts.nextTab === shortcutDefaults.nextTab)
    return "nextTab";
  if (pageChord === "Ctrl+PageUp" && shortcuts.previousTab === shortcutDefaults.previousTab)
    return "previousTab";
  // Keep the requested Ctrl+T alias on Mac and leave other raw control keys to the terminal.
  if (mac && chord === "Ctrl+T" && shortcuts.newSession === shortcutDefaults.newSession)
    return "newSession";
  if (
    chord === (mac ? "Ctrl+Shift+Tab" : "Mod+Shift+Tab") &&
    shortcuts.recentTab === shortcutDefaults.recentTab
  )
    return "previousTab";
}

export function effectiveShortcut(
  action: ShortcutAction,
  bindings: Readonly<Record<string, string>>,
) {
  return platformChord(action, bindings[action] ?? shortcutDefaults[action], isMac());
}
