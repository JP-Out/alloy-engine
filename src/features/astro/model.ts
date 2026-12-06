import type { AstroSnapshot, DeviceId } from "../../lib/contracts";

type SnapshotVersion = Pick<
  AstroSnapshot,
  "contractVersion" | "id" | "generation" | "revision"
>;

export function acceptsAstroSnapshot(
  previous: SnapshotVersion | null,
  incoming: SnapshotVersion,
  context: { version: number; id: DeviceId; generation: number },
) {
  return (
    incoming.contractVersion === context.version &&
    incoming.id === context.id &&
    incoming.generation === context.generation &&
    (previous === null || previous.revision < incoming.revision)
  );
}
