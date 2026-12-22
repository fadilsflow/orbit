import * as Effect from "effect/Effect";
import * as Queue from "effect/Queue";
import * as Schema from "effect/Schema";
import { HttpServerResponse as Response } from "effect/http";
import type { HttpServerRequest } from "effect/http/HttpServerRequest";
import { CloseEvent, SocketCloseError } from "effect/socket/Socket";
import { TerminalClientFrame, type TerminalServerFrame } from "@orbit/contracts/domain";
import { AdeFailure } from "./failure.ts";
import type { TerminalManager } from "./terminals.ts";

const decode = Schema.decodeUnknownSync(TerminalClientFrame, { onExcessProperty: "error" });
const text = new TextDecoder("utf-8", { fatal: true });

export function terminalSocket(request: HttpServerRequest, terminals: TerminalManager) {
  return Effect.gen(function* () {
    const socket = yield* request.upgrade;
    const reader = yield* socket.reader;
    const writer = yield* socket.writer;
    const queue = yield* Queue.dropping<TerminalServerFrame>(48);
    const overflow = yield* Queue.dropping<boolean>(1);
    const send = (frame: TerminalServerFrame) => {
      if (!Queue.offerUnsafe(queue, frame)) Queue.offerUnsafe(overflow, true);
    };
    yield* Effect.addFinalizer(() => Effect.sync(() => terminals.disconnect(send)));
    terminals.subscribeActivity(send);
    const write = Effect.forever(
      Queue.take(queue).pipe(Effect.flatMap((frame) => writer.write(JSON.stringify(frame)))),
    );
    const read = Effect.gen(function* () {
      while (true) {
        const batch = yield* reader.pull;
        for (const chunk of batch) {
          let frame: TerminalClientFrame;
          try {
            frame = decode(JSON.parse(typeof chunk === "string" ? chunk : text.decode(chunk)));
          } catch {
            yield* writer.write(
              JSON.stringify({
                type: "error",
                sessionId: null,
                code: "invalid_frame",
                message: "Malformed terminal frame",
              }),
            );
            yield* writer.write(new CloseEvent(1008, "Invalid terminal frame"));
            return;
          }
          try {
            terminals.frame(send, frame);
          } catch (cause) {
            if (!(cause instanceof AdeFailure)) console.error("Orbit terminal frame failed", cause);
            send({
              type: "error",
              sessionId: frame.sessionId,
              code: "rejected",
              message: cause instanceof AdeFailure ? cause.message : "Terminal operation failed",
            });
          }
        }
      }
    });
    const closeSlowPeer = Queue.take(overflow).pipe(
      Effect.flatMap(() => writer.write(new CloseEvent(1013, "Terminal receiver fell behind"))),
    );
    yield* Effect.raceAllFirst([read, write, closeSlowPeer]).pipe(
      Effect.catchTag("SocketError", (cause) =>
        cause.reason instanceof SocketCloseError
          ? Effect.void
          : Effect.logDebug("Terminal socket disconnected", cause),
      ),
    );
    return Response.empty();
  }).pipe(Effect.scoped);
}
