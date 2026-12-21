import { HealthResponse } from "@orbit/contracts/domain";
import * as Effect from "effect/Effect";
import * as Schema from "effect/Schema";

const decodeHealth = Schema.decodeUnknownEffect(HealthResponse);

export const fetchServiceHealth = Effect.fn("client.fetchServiceHealth")(function* (url: string) {
  const response = yield* Effect.tryPromise({
    try: () => fetch(url, { headers: { accept: "application/json" } }),
    catch: (cause) => new Error(`Failed to reach ${url}`, { cause }),
  });

  if (!response.ok) {
    return yield* Effect.fail(new Error(`Unexpected HTTP ${response.status} from ${url}`));
  }

  const body: unknown = yield* Effect.tryPromise({
    try: () => response.json(),
    catch: (cause) => new Error(`Invalid JSON from ${url}`, { cause }),
  });

  return yield* decodeHealth(body);
});
