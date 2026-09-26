export function newestFirst<T>(
  rows: readonly T[],
  at: (row: T) => number | null | undefined,
): T[] {
  return rows
    .map((row, index) => ({ row, index, time: at(row) ?? null }))
    .sort((left, right) => {
      if (left.time !== right.time) {
        if (left.time === null) {
          return 1;
        }
        if (right.time === null) {
          return -1;
        }
        return right.time - left.time;
      }
      return right.index - left.index;
    })
    .map((entry) => entry.row);
}
