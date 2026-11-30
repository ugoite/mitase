export function verify_wasm_parity(reference: Uint8Array, wasm: Uint8Array): boolean {
  return reference.length === wasm.length && reference.every((byte, index) => byte === wasm[index]);
}
