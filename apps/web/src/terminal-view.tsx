import { SearchAddon } from "@xterm/addon-search";
import { FitAddon } from "@xterm/addon-fit";
import { SerializeAddon } from "@xterm/addon-serialize";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { Terminal, type ITheme } from "@xterm/xterm";
import type { ConnectionState, TerminalTransport } from "@orbit/client-runtime/terminals";
import type { LocalSession, Preferences } from "@orbit/contracts/ade";
import { ArrowDown, ArrowUp, Search, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { IconButton, isLive } from "./chrome.tsx";

const dark: ITheme = {
  background: "#1f1f1f",
  foreground: "#cccccc",
  cursor: "#aeafad",
  selectionBackground: "#264f78",
  black: "#2f3337",
  red: "#cd3131",
  green: "#0dbc79",
  yellow: "#e5e510",
  blue: "#2472c8",
  magenta: "#bc3fbc",
  cyan: "#11a8cd",
  white: "#e5e5e5",
  brightBlack: "#666666",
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
type View = { terminal: Terminal; search: SearchAddon; serialize: SerializeAddon; fit: () => void };

export function TerminalView({
  session,
  transport,
  connection,
  appearance,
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
  theme: "dark" | "light";
  request: ViewRequest | null;
  onFocus: () => void;
  onError: (message: string) => void;
  onFile: (path: string) => void;
}) {
  const mount = useRef<HTMLDivElement>(null);
  const api = useRef<View | null>(null);
  const callbacks = useRef({ onFocus, onError, onFile, appearance, theme });
  callbacks.current = { onFocus, onError, onFile, appearance, theme };
  const [truncated, setTruncated] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [match, setMatch] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const [gpu, setGpu] = useState(false);
  const [ready, setReady] = useState(false);
  const received = useRef(false);

  useEffect(() => {
    if (!mount.current) return;
    const node = mount.current;
    const options = callbacks.current.appearance;
    const terminal = new Terminal({
      allowProposedApi: true,
      cursorBlink: true,
      fontFamily: options.fontFamily,
      fontSize: options.fontSize,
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
    const resize = () => {
      cancelAnimationFrame(scheduled);
      scheduled = requestAnimationFrame(() => {
        if (disposed || node.clientWidth < 15 || node.clientHeight < 20) return;
        fit.fit();
        transport.resize(session.id, terminal.cols, terminal.rows);
      });
    };
    api.current = { terminal, search, serialize: serializer, fit: resize };
    const observer = new ResizeObserver(resize);
    observer.observe(node);
    resize();
    const attach = transport.attach(session.id, (frame, ack) => {
      if (frame.type === "snapshot") {
        terminal.reset();
        setTruncated(frame.truncated);
      }
      if (frame.type === "snapshot" || frame.type === "output") {
        terminal.write((frame.type === "snapshot" ? "\x1bc" : "") + frame.data, () => {
          if (disposed) return;
          ack(frame.sequence);
          if (!received.current) {
            received.current = true;
            setReady(true);
          }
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
      received.current = false;
      setReady(false);
      node.removeEventListener("focusin", focus);
      observer.disconnect();
      attach();
      data.dispose();
      results.dispose();
      sourceLinks.dispose();
      terminal.dispose();
      api.current = null;
    };
  }, [session.id, transport]);

  useEffect(() => {
    const view = api.current;
    if (!view) return;
    view.terminal.options = {
      fontFamily: appearance.fontFamily,
      fontSize: appearance.fontSize,
      lineHeight: appearance.lineHeight,
      scrollback: appearance.scrollback,
      theme: theme === "dark" ? dark : light,
    };
    view.fit();
  }, [
    session.id,
    transport,
    appearance.fontFamily,
    appearance.fontSize,
    appearance.lineHeight,
    appearance.scrollback,
    theme,
  ]);

  useEffect(() => {
    const view = api.current;
    if (!appearance.webgl || !view) return;
    let disposed = false;
    let release: (() => void) | undefined;
    void import("@xterm/addon-webgl").then(
      ({ WebglAddon }) => {
        if (disposed) return;
        try {
          const addon = new WebglAddon();
          release = () => {
            addon.dispose();
            setGpu(false);
          };
          addon.onContextLoss(() => {
            release?.();
            release = undefined;
          });
          view.terminal.loadAddon(addon);
          setGpu(true);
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
  }, [appearance.webgl, session.id, transport]);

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
  }, [request, session.id]);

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
