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


export function largestFirst<T>(
  rows: readonly T[],
  amount: (row: T) => bigint | null,
): T[] {
  return rows
    .map((row, index) => ({ row, index, paise: amount(row) }))
    .sort((left, right) => {
      if (left.paise === null) {
        return right.paise === null ? left.index - right.index : 1;
      }
      if (right.paise === null) {
        return -1;
      }
      if (left.paise === right.paise) {
        return left.index - right.index;
      }
      return right.paise > left.paise ? 1 : -1;
    })
    .map((entry) => entry.row);
}
