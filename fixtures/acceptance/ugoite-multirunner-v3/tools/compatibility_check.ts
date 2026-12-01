type StoredSpace = { id?: string; spaceId?: string };

function stable_space_id(record: StoredSpace): string {
  const value = record.spaceId ?? record.id;
  if (!value) {
    throw new Error("stored space has no supported identity field");
  }
  return value;
}

export function check_compatibility_surface(): void {
  if (stable_space_id({ id: "legacy-space" }) !== "legacy-space") {
    throw new Error("legacy stored space IDs are no longer readable");
  }
  if (stable_space_id({ spaceId: "current-space" }) !== "current-space") {
    throw new Error("current stored space IDs are no longer readable");
  }
}

check_compatibility_surface();
