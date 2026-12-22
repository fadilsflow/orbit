import * as Schema from "effect/Schema";
import { TerminalServerFrame, type TerminalClientFrame } from "@orbit/contracts/domain";

type Listener = (frame: TerminalServerFrame, acknowledge: (sequence: number) => void) => void;
export type ConnectionState = "connecting" | "online" | "offline";
const decode = Schema.decodeUnknownSync(TerminalServerFrame, { onExcessProperty: "error" });
const encoder = new TextEncoder();

export function terminalTransport(
  onState: (state: ConnectionState) => void,
  onError: (message: string) => void,
  onStatus: (frame: Extract<TerminalServerFrame, { type: "status" | "agent-activity" }>) => void,
) {
  const listeners = new Map<string, Set<Listener>>();
  const dimensions = new Map<string, Extract<TerminalClientFrame, { type: "resize" }>>();
  let socket: WebSocket | undefined;
  let stopped = false;
  let attempts = 0;
  let retry: ReturnType<typeof setTimeout> | undefined;
  let deadline: ReturnType<typeof setTimeout> | undefined;

  function send(frame: TerminalClientFrame) {
    if (socket?.readyState !== WebSocket.OPEN || socket.bufferedAmount > 256 * 1024) return false;
    socket.send(JSON.stringify(frame));
    return true;
  }

  function attach(id: string) {
    send({ type: "attach", sessionId: id });
    const size = dimensions.get(id);
    if (size) send(size);
  }

  function connect() {
    if (stopped) return;
    onState("connecting");
    const url = new URL("/api/ws/terminals", location.href);
    url.protocol = location.protocol === "https:" ? "wss:" : "ws:";
    const current = new WebSocket(url);
    socket = current;
    deadline = setTimeout(() => current.close(), 5000);
    current.onopen = () => {
      clearTimeout(deadline);
      attempts = 0;
      onState("online");
      for (const id of listeners.keys()) attach(id);
    };
    current.onmessage = (event: MessageEvent<unknown>) => {
      let frame: TerminalServerFrame;
      try {
        if (typeof event.data !== "string") throw new Error("Expected text frame");
        frame = decode(JSON.parse(event.data));
      } catch {
        onError("Orbit received an invalid terminal frame");
        current.close(1002, "Invalid frame");
        return;
      }
      if (frame.type === "error") {
        onError(frame.message);
        return;
      }
      if (frame.type === "status" || frame.type === "agent-activity") onStatus(frame);
      for (const listener of listeners.get(frame.sessionId) ?? []) {
        listener(frame, (sequence) => {
          if (socket === current) send({ type: "ack", sessionId: frame.sessionId, sequence });
        });
      }
    };
    current.onclose = () => {
      clearTimeout(deadline);
      if (stopped) return;
      onState("offline");
      retry = setTimeout(
        connect,
        Math.min(5000, 250 * 2 ** Math.min(attempts++, 5)) * (0.75 + Math.random() / 2),
      );
    };
  }
  retry = setTimeout(connect, 0);

  return {
    attach: (id: string, listener: Listener) => {
      const existing = listeners.get(id);
      if (existing) existing.add(listener);
      else {
        listeners.set(id, new Set([listener]));
        attach(id);
      }
      return () => {
        const group = listeners.get(id);
        group?.delete(listener);
        if (!group?.size) {
          listeners.delete(id);
          dimensions.delete(id);
          send({ type: "detach", sessionId: id });
        }
      };
    },
    resize: (id: string, cols: number, rows: number) => {
      const frame = { type: "resize" as const, sessionId: id, cols, rows };
      dimensions.set(id, frame);
      send(frame);
    },
    input: (id: string, text: string) => {
      if (!listeners.has(id) || encoder.encode(text).length > 64 * 1024) return false;
      return send({ type: "input", sessionId: id, data: text });
    },
    dispose: () => {
      stopped = true;
      clearTimeout(retry);
      clearTimeout(deadline);
      if (socket) {
        socket.onopen = socket.onclose = socket.onmessage = null;
        socket.close();
      }
      listeners.clear();
      dimensions.clear();
    },
  };
}
export type TerminalTransport = ReturnType<typeof terminalTransport>;
