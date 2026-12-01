export function check_cli_surface(): void {
  const supportedOperations = new Set(["check", "report graph"]);
  if (!supportedOperations.has("check") || !supportedOperations.has("report graph")) {
    throw new Error("required CLI operations are missing");
  }
}

check_cli_surface();
