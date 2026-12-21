import * as Schema from "effect/Schema";

export class AdeFailure extends Schema.TaggedError<AdeFailure>()("AdeFailure", {
  status: Schema.Number,
  message: Schema.String,
}) {}

export const fail = (message: string, status = 400): never => {
  throw new AdeFailure({ status, message });
};
