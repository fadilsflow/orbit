import { expect, it } from "vite-plus/test";
import { shortcutDefaults } from "./ade.ts";
import { migrateShortcuts, platformChord, validChord } from "./shortcuts.ts";

it("updates older defaults without overwriting a custom binding", () => {
  const bindings = migrateShortcuts({
    ...shortcutDefaults,
    newSession: "Mod+Shift+Enter",
    splitRight: "Mod+Alt+ArrowRight",
    splitDown: "Mod+Alt+ArrowDown",
    maximize: "Mod+Shift+M",
    closePane: "Mod+Shift+Backspace",
    search: "Mod+D",
  });
  expect(bindings).toMatchObject({
    newSession: "Mod+T",
    search: "Mod+D",
    splitRight: "Mod+Alt+ArrowRight",
    splitDown: "Mod+Shift+D",
    maximize: "Mod+Shift+Enter",
    closePane: "Mod+W",
  });
});

it("uses the reference split defaults for each platform", () => {
  expect(platformChord("splitRight", "Mod+D", true)).toBe("Mod+D");
  expect(platformChord("splitRight", "Mod+D", false)).toBe("Mod+Shift+D");
  expect(platformChord("splitDown", "Mod+Shift+D", false)).toBe("Alt+Shift+D");
  expect(platformChord("splitDown", "Mod+Alt+D", false)).toBe("Mod+Alt+D");
  expect(
    ["Ctrl+Tab", "Ctrl+PageUp", "Alt+Shift+D", "Mod+Shift+Enter", "Mod+,"].every(validChord),
  ).toBe(true);
});
