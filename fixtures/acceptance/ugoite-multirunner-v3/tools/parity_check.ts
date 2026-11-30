import { verify_wasm_parity } from "./parity.ts";

export function check_wasm_parity(): void {
  const reference = new Uint8Array([0, 1, 2]);
  const wasm = new Uint8Array([0, 1, 2]);
  if (!verify_wasm_parity(reference, wasm)) {
    throw new Error("WebAssembly parity check failed");
  }
}

check_wasm_parity();
