import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { ScrollTable, VISIBLE_ROWS, rowCount } from "../../src/components/ScrollTable";

function sources(directory: string): string[] {
  return readdirSync(directory).flatMap((name) => {
    const path = join(directory, name);
    if (statSync(path).isDirectory()) {
      return sources(path);
    }
    return path.endsWith(".tsx") ? [path] : [];
  });
}

describe("the shared table", () => {
  it("shows eight rows, then scrolls, and says how many it holds and in what order", () => {
    render(
      <ScrollTable className="box-table" rows={12} order="newest first" framed>
        <tbody>
          <tr>
            <td>one</td>
          </tr>
        </tbody>
      </ScrollTable>,
    );

    const scroller = screen.getByRole("table").parentElement;
    expect(scroller).toHaveClass("scroll-table");
    expect(scroller).toHaveClass("box-table-wrap");
    expect(scroller).toHaveAttribute("data-visible-rows", String(VISIBLE_ROWS));
    expect(VISIBLE_ROWS).toBe(8);
    expect(screen.getByText("12 rows, newest first")).toBeInTheDocument();
    expect(rowCount(1)).toBe("1 row");
  });

  it("is the only way the console draws a table", () => {
    const root = join(__dirname, "../../src");
    const drawn = sources(root)
      .filter((path) => !path.endsWith("ScrollTable.tsx"))
      .filter((path) => readFileSync(path, "utf8").includes("<table"));
    expect(drawn, "every table moves to ScrollTable (CON-11)").toEqual([]);
  });
});
