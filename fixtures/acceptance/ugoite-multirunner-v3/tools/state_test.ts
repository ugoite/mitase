import { canonical_state } from "./state.ts";

Deno.test("stable-state", () => {
  if (canonical_state(" Ready ") !== "ready") {
    throw new Error("state identity was not normalized");
  }
});
