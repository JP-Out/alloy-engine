const graphemes = new Intl.Segmenter(undefined, { granularity: "grapheme" });
const invalid = /[\p{Cc}\p{Zl}\p{Zp}]/u;

export function validDeviceName(input: string) {
  const name = input.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, "");
  if (
    !name ||
    invalid.test(name) ||
    new TextEncoder().encode(input).length > 4096
  )
    return null;
  return Array.from(graphemes.segment(name)).length <= 64 ? name : null;
}

export type DeviceNameDraft = { value: string; restoreOriginal?: true };

export function nameForSave(draft: DeviceNameDraft): string | null | undefined {
  if (draft.restoreOriginal) return null;
  return validDeviceName(draft.value) ?? undefined;
}
