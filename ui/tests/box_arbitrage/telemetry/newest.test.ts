import { describe, expect, it } from "vitest";
import { largestFirst, newestFirst } from "../../../src/box_arbitrage/telemetry/newest";

type Row = { id: string; at: number | null };

const rows: Row[] = [
  { id: "oldest", at: 100 },
  { id: "newest", at: 300 },
  { id: "unknown", at: null },
  { id: "middle", at: 200 },
];

describe("newest first", () => {
  it("puts the latest row on top and keeps going backwards in time", () => {
    expect(newestFirst(rows, (row) => row.at).map((row) => row.id)).toEqual([
      "newest",
      "middle",
      "oldest",
      "unknown",
    ]);
  });

  it("breaks a tie in favour of the row that arrived later", () => {
    const tied: Row[] = [
      { id: "first", at: 5 },
      { id: "second", at: 5 },
    ];
    expect(newestFirst(tied, (row) => row.at).map((row) => row.id)).toEqual(["second", "first"]);
  });

  it("leaves the rows it was given untouched", () => {
    const before = rows.map((row) => row.id);
    newestFirst(rows, (row) => row.at);
    expect(rows.map((row) => row.id)).toEqual(before);
  });
});


describe("largestFirst", () => {
  it("puts the biggest amount on top and keeps ties in the order given", () => {
    const rows = [
      { id: "a", net: 120n },
      { id: "b", net: 900n },
      { id: "c", net: 120n },
      { id: "d", net: -40n },
    ];
    expect(largestFirst(rows, (row) => row.net).map((row) => row.id)).toEqual([
      "b",
      "a",
      "c",
      "d",
    ]);
  });

  it("puts a row whose amount does not read last rather than treating it as zero", () => {
    const rows = [
      { id: "unreadable", net: null },
      { id: "loss", net: -500n },
    ];
    expect(largestFirst(rows, (row) => row.net).map((row) => row.id)).toEqual([
      "loss",
      "unreadable",
    ]);
  });
});
