import { SearchAddon } from "@xterm/addon-search";
import { FitAddon } from "@xterm/addon-fit";
import type { WebglAddon } from "@xterm/addon-webgl";
import { SerializeAddon } from "@xterm/addon-serialize";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { Terminal, type ITheme } from "@xterm/xterm";
import type { ConnectionState, TerminalTransport } from "@orbit/client-runtime/terminals";
import type { LocalSession, Preferences } from "@orbit/contracts/ade";
import { ArrowDown, ArrowUp, Search, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { observeTerminalBlocks } from "./terminal-block-glyphs.ts";
import { IconButton, isLive } from "./chrome.tsx";

const dark: ITheme = {
  background: "#1f1f1f",
  foreground: "#d4d7dc",
  cursor: "#b5c7db",
  selectionBackground: "#264f78",
  black: "#2f3337",
  red: "#cd3131",
  green: "#0dbc79",
  yellow: "#e5e510",
  blue: "#2472c8",
  magenta: "#bc3fbc",
  cyan: "#11a8cd",
  white: "#e5e5e5",
  brightBlack: "#85878e",
  brightRed: "#f14c4c",
  brightGreen: "#23d18b",
  brightYellow: "#f5f543",
  brightBlue: "#3b8eea",
  brightMagenta: "#d670d6",
  brightCyan: "#29b8db",
  brightWhite: "#e5e5e5",
};
const light: ITheme = {
  background: "#ffffff",
  foreground: "#212328",
  cursor: "#265ad9",
  selectionBackground: "#dce6fd",
  black: "#27292e",
  red: "#ae3434",
  green: "#047454",
  yellow: "#a35c13",
  blue: "#265ad9",
  magenta: "#6744a2",
  cyan: "#116d7f",
  white: "#656971",
  brightBlack: "#676b74",
  brightRed: "#be3d48",
  brightGreen: "#0d7d5d",
  brightYellow: "#95501c",
  brightBlue: "#315cdd",
  brightMagenta: "#754fb4",
  brightCyan: "#006e81",
  brightWhite: "#343740",
};
export type TerminalViewAction =
  | "search"
  | "clear"
  | "focus"
  | "copy"
  | "copySelection"
  | "paste"
  | "selectAll";
export type ViewRequest = { id: string; action: TerminalViewAction; stamp: number };
type View = {
  terminal: Terminal;
  search: SearchAddon;
  serialize: SerializeAddon;
  fit: () => void;
  present: () => void;
  webgl: WebglAddon | null;
};

let terminalFontLoad: Promise<void> | undefined;
function loadTerminalFonts() {
  terminalFontLoad ??= Promise.all([
    document.fonts.load('400 15px "JetBrains Mono"'),
    document.fonts.load('600 15px "JetBrains Mono"'),
  ]).then(
    () => undefined,
    () => {
      console.warn(
        "Orbit could not load the bundled terminal font. Using the configured fallback.",
      );
    },
  );
  return terminalFontLoad;
}

const validGrid = ({ cols, rows }: { cols: number; rows: number }) =>
  Number.isSafeInteger(cols) &&
  cols >= 2 &&
  cols <= 400 &&
  Number.isSafeInteger(rows) &&
  rows >= 2 &&
  rows <= 160;

export function TerminalView({
  session,
  transport,
  connection,
  appearance,
  fontSize,
  allowWebgl,
  theme,
  request,
  onFocus,
  onError,
  onFile,
}: {
  session: LocalSession;
  transport: TerminalTransport;
  connection: ConnectionState;
  appearance: Preferences;
  fontSize: number;
  allowWebgl: boolean;
  theme: "dark" | "light";
  request: ViewRequest | null;
  onFocus: () => void;
  onError: (message: string) => void;
  onFile: (path: string) => void;
}) {
  const mount = useRef<HTMLDivElement>(null);
  const api = useRef<View | null>(null);
  const callbacks = useRef({
    onFocus,
    onError,
    onFile,
    appearance,
    fontSize,
    theme,
    live: isLive(session),
  });
  callbacks.current = {
    onFocus,
    onError,
    onFile,
    appearance,
    fontSize,
    theme,
    live: isLive(session),
  };
  const [truncated, setTruncated] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [match, setMatch] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const [gpu, setGpu] = useState(false);
  const [ready, setReady] = useState(false);
  const received = useRef(false);
  const [fontsReady, setFontsReady] = useState(false);

  useEffect(() => {
    let disposed = false;
    void loadTerminalFonts().then(() => {
      if (!disposed) setFontsReady(true);
    });
    return () => {
      disposed = true;
    };
  }, []);

  useEffect(() => {
    if (!fontsReady || !mount.current) return;
    const node = mount.current;
    const options = callbacks.current.appearance;
    const terminal = new Terminal({
      allowProposedApi: true,
      cursorBlink: true,
      cursorStyle: "bar",
      cursorWidth: 2,
      cursorInactiveStyle: "none",
      fontWeight: 400,
      fontWeightBold: 600,
      customGlyphs: true,
      minimumContrastRatio: callbacks.current.theme === "dark" ? 3 : 4.5,
      fontFamily: options.fontFamily,
      fontSize: callbacks.current.fontSize,
      lineHeight: options.lineHeight,
      scrollback: options.scrollback,
      theme: callbacks.current.theme === "dark" ? dark : light,
      rightClickSelectsWord: true,
      screenReaderMode: false,
    });
    const search = new SearchAddon();
    const serializer = new SerializeAddon();
    const fit = new FitAddon();
    terminal.loadAddon(fit);
    terminal.loadAddon(search);
    terminal.loadAddon(serializer);
    terminal.loadAddon(new Unicode11Addon());
    terminal.unicode.activeVersion = "11";
    terminal.loadAddon(
      new WebLinksAddon((event, link) => {
        event.preventDefault();
        if (/^https?:\/\//i.test(link)) window.open(link, "_blank", "noopener,noreferrer");
      }),
    );
    terminal.open(node);
    const sourceLinks = terminal.registerLinkProvider({
      provideLinks(lineNumber, callback) {
        const line = terminal.buffer.active.getLine(lineNumber - 1)?.translateToString(true) ?? "";
        const links = [
          ...line.matchAll(
            /(?:^|[\s(])((?:\.\/)?[\w.-]+(?:\/[\w.-]+)+\.[\w-]+)(?::\d+(?::\d+)?)?/g,
          ),
        ]
          .filter((hit) => !hit[1]?.startsWith("../") && hit[1] !== undefined)
          .map((hit) => {
            const path = hit[1] ?? "";
            const x = (hit.index ?? 0) + hit[0].indexOf(path) + 1;
            return {
              text: path,
              range: {
                start: { x, y: lineNumber },
                end: { x: x + path.length - 1, y: lineNumber },
              },
              activate: () => callbacks.current.onFile(path.replace(/^\.\//, "")),
            };
          });
        callback(links);
      },
    });
    let disposed = false;
    let scheduled = 0;
    let paintFrame = 0;
    let settle: ReturnType<typeof setTimeout> | undefined;
    let visible = false;
    let dpr = window.devicePixelRatio;
    let lastRequested = "";
    const resizeTo = (size: { cols: number; rows: number }) => {
      if (validGrid(size) && (terminal.cols !== size.cols || terminal.rows !== size.rows))
        terminal.resize(size.cols, size.rows);
    };
    const resize = () => {
      cancelAnimationFrame(scheduled);
      scheduled = requestAnimationFrame(() => {
        if (disposed) return;
        const measurable = node.clientWidth >= 15 && node.clientHeight >= 20 && !document.hidden;
        if (!measurable) {
          visible = false;
          clearTimeout(settle);
          return;
        }
        if (!visible || dpr !== window.devicePixelRatio) {
          view.present();
          dpr = window.devicePixelRatio;
        }
        visible = true;
        if (!received.current) return;
        const proposed = fit.proposeDimensions();
        if (!proposed) return;
        const size = { cols: Math.min(proposed.cols, 400), rows: Math.min(proposed.rows, 160) };
        if (!validGrid(size)) return;
        if (!callbacks.current.live) {
          resizeTo(size);
          return;
        }
        const key = size.cols + "x" + size.rows;
        clearTimeout(settle);
        if (key === lastRequested) return;
        // Keep the canvas stable while the divider is moving. A TUI redraws once the grid settles.
        settle = setTimeout(() => {
          lastRequested = key;
          transport.resize(session.id, size.cols, size.rows);
        }, 65);
      });
    };
    const view: View = {
      terminal,
      search,
      serialize: serializer,
      fit: resize,
      webgl: null,
      present: () => {
        cancelAnimationFrame(paintFrame);
        paintFrame = requestAnimationFrame(() => {
          if (!disposed && node.clientHeight) terminal.refresh(0, terminal.rows - 1);
        });
      },
    };
    api.current = view;
    const stopBlockObserver = observeTerminalBlocks(node);
    const observer = new ResizeObserver(resize);
    observer.observe(node);
    const reveal = () => {
      visible = false;
      resize();
    };
    window.addEventListener("resize", resize);
    document.addEventListener("visibilitychange", reveal);
    void document.fonts.ready.then(() => {
      if (!disposed) reveal();
    });
    resize();
    const attach = transport.attach(session.id, (frame, ack) => {
      if (frame.type === "geometry") {
        terminal.write("", () => {
          if (!disposed) resizeTo(frame);
        });
      } else if (frame.type === "snapshot") {
        setTruncated(frame.truncated);
        // Earlier output must be parsed before a snapshot resets the screen. Replay at the PTY's actual grid.
        terminal.write("", () => {
          if (disposed) return;
          terminal.reset();
          if (frame.size) resizeTo(frame.size);
        });
        terminal.write(frame.data, () => {
          if (disposed) return;
          ack(frame.sequence);
          if (!received.current) {
            received.current = true;
            setReady(true);
          }
          resize();
          view.present();
        });
      } else if (frame.type === "output") {
        terminal.write(frame.data, () => {
          if (!disposed) ack(frame.sequence);
        });
      }
    });
    const data = terminal.onData((value) => {
      if (received.current && !transport.input(session.id, value))
        callbacks.current.onError("Terminal input could not be sent");
    });
    const results = search.onDidChangeResults(({ resultIndex, resultCount }) =>
      setMatch(resultCount ? `${resultIndex + 1} / ${resultCount}` : "No matches"),
    );
    const focus = () => callbacks.current.onFocus();
    node.addEventListener("focusin", focus);
    return () => {
      disposed = true;
      cancelAnimationFrame(scheduled);
      clearTimeout(settle);
      cancelAnimationFrame(paintFrame);
      window.removeEventListener("resize", resize);
      document.removeEventListener("visibilitychange", reveal);
      received.current = false;
      setReady(false);
      node.removeEventListener("focusin", focus);
      observer.disconnect();
      attach();
      data.dispose();
      results.dispose();
      sourceLinks.dispose();
      stopBlockObserver();
      terminal.dispose();
      api.current = null;
    };
  }, [fontsReady, session.id, transport]);

  useEffect(() => {
    const view = api.current;
    if (!view) return;
    view.terminal.options = {
      fontFamily: appearance.fontFamily,
      fontSize,
      lineHeight: appearance.lineHeight,
      scrollback: appearance.scrollback,
      theme: theme === "dark" ? dark : light,
      minimumContrastRatio: theme === "dark" ? 3 : 4.5,
    };
    view.fit();
    view.present();
  }, [
    fontsReady,
    session.id,
    transport,
    appearance.fontFamily,
    fontSize,
    appearance.lineHeight,
    appearance.scrollback,
    theme,
  ]);

  useEffect(() => {
    const view = api.current;
    if (!appearance.webgl || !allowWebgl || !view) return;
    let disposed = false;
    let release: (() => void) | undefined;
    let observeCanvas: ResizeObserver | undefined;
    let checkCanvas = 0;
    void import("@xterm/addon-webgl").then(
      ({ WebglAddon }) => {
        if (disposed) return;
        try {
          const addon = new WebglAddon();
          release = () => {
            observeCanvas?.disconnect();
            cancelAnimationFrame(checkCanvas);
            view.webgl = null;
            setGpu(false);
            if (api.current === view) {
              addon.dispose();
              view.fit();
              view.present();
            }
          };
          addon.onContextLoss(() => {
            release?.();
            release = undefined;
          });
          view.terminal.loadAddon(addon);
          view.webgl = addon;
          setGpu(true);
          const canvas = view.terminal.element?.querySelector<HTMLCanvasElement>(
            ".xterm-screen > canvas:last-of-type",
          );
          if (canvas) {
            const checkBackingSize = () => {
              cancelAnimationFrame(checkCanvas);
              checkCanvas = requestAnimationFrame(() => {
                if (disposed || !release || !canvas.clientWidth || !canvas.clientHeight) return;
                const ratio = window.devicePixelRatio;
                const bounds = canvas.getBoundingClientRect();
                // A stale device-pixel backing stretches glyphs despite correct CSS dimensions.
                if (
                  Math.abs(canvas.width - bounds.width * ratio) > Math.max(2, ratio) ||
                  Math.abs(canvas.height - bounds.height * ratio) > Math.max(2, ratio)
                ) {
                  release();
                  release = undefined;
                }
              });
            };
            observeCanvas = new ResizeObserver(checkBackingSize);
            observeCanvas.observe(canvas, { box: "device-pixel-content-box" });
            checkBackingSize();
          }
          view.fit();
          view.present();
        } catch {
          release?.();
          release = undefined;
        }
      },
      () => {
        if (!disposed) setGpu(false);
      },
    );
    return () => {
      disposed = true;
      release?.();
    };
  }, [allowWebgl, appearance.webgl, fontsReady, session.id, transport]);

  useEffect(() => {
    if (!request || request.id !== session.id) return;
    const view = api.current;
    if (!view) return;
    if (request.action === "search") {
      setSearchOpen(true);
      setTimeout(() => {
        input.current?.focus();
        input.current?.select();
      }, 0);
    } else if (request.action === "clear") view.terminal.clear();
    else if (request.action === "focus") view.terminal.focus();
    else if (request.action === "selectAll") view.terminal.selectAll();
    else if (request.action === "paste") {
      view.terminal.focus();
      const paste =
        window.orbitDesktop?.pasteTerminal?.() ??
        navigator.clipboard.readText().then((text) => view.terminal.paste(text));
      void paste.catch((cause: unknown) => callbacks.current.onError(String(cause)));
    } else {
      const text =
        request.action === "copySelection"
          ? view.terminal.getSelection()
          : view.serialize.serialize();
      if (text) {
        const copy =
          window.orbitDesktop?.copyTerminal?.(text) ?? navigator.clipboard.writeText(text);
        void copy.catch((cause: unknown) => callbacks.current.onError(String(cause)));
      }
    }
  }, [fontsReady, request, session.id]);

  const runSearch = (value: string, previous = false) => {
    const options = {
      decorations: {
        matchBackground: "#796939",
        activeMatchBackground: "#b38122",
        matchOverviewRuler: "#c29d45",
        activeMatchColorOverviewRuler: "#eac061",
      },
    };
    if (!value) {
      api.current?.search.clearDecorations();
      setMatch("");
    } else if (previous) api.current?.search.findPrevious(value, options);
    else api.current?.search.findNext(value, options);
  };
  const closeSearch = () => {
    setSearchOpen(false);
    api.current?.search.clearDecorations();
    api.current?.terminal.focus();
  };

  return (
    <div className="terminal-area" data-renderer={gpu ? "webgl" : "dom"}>
      {searchOpen && (
        <div className="terminal-search">
          <Search />
          <input
            aria-label="Find in terminal"
            ref={input}
            value={query}
            placeholder="Find in terminal"
            onChange={(event) => {
              setQuery(event.target.value);
              runSearch(event.target.value);
            }}
            onKeyDown={(event) => {
              if (event.key === "Escape") closeSearch();
              if (event.key === "Enter") runSearch(query, event.shiftKey);
            }}
          />
          <span aria-live="polite">{match}</span>
          <IconButton label="Previous match" onClick={() => runSearch(query, true)}>
            <ArrowUp />
          </IconButton>
          <IconButton label="Next match" onClick={() => runSearch(query)}>
            <ArrowDown />
          </IconButton>
          <IconButton label="Close terminal search" onClick={closeSearch}>
            <X />
          </IconButton>
        </div>
      )}
      {truncated && <div className="terminal-notice">Earlier scrollback was trimmed</div>}
      {connection !== "online" && <div className="terminal-notice">Reconnecting to terminal…</div>}
      {connection === "online" && !ready && <div className="terminal-notice">Attaching…</div>}
      {session.error && <div className="terminal-notice">{session.error}</div>}
      <div className="xterm-mount" ref={mount} aria-label={session.title + " terminal"} />
      {!isLive(session) && !session.error && (
        <div className="terminal-exit">
          Process exited{session.exitCode === null ? "" : " · " + session.exitCode}
        </div>
      )}
    </div>
  );
}
