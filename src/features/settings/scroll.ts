export function activeCategory(
  positions: readonly number[],
  top: number,
  viewport: number,
  height: number,
) {
  if (height > viewport && top >= height - viewport - 2) {
    return Math.max(0, positions.length - 1);
  }
  for (let index = positions.length - 1; index > 0; index--) {
    if ((positions[index] ?? Infinity) <= top + 24) return index;
  }
  return 0;
}
