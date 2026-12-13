import { ago } from "./dashboard/metrics";
import { useState } from "react";
import { bytes, date, type Commit, type Tree } from "./workspaces";
// Greedily form strips that minimize the worst rectangle aspect ratio.
export function regions(items: Tree[], w = 800, h = 320) {
  const sum = items.reduce((n, t) => n + t.size, 0);
  const nodes = items
    .filter((t) => t.size > 0)
    .sort((a, b) => b.size - a.size)
    .map((t) => ({ t, area: (t.size * w * h) / sum }));
  const tiles: { t: Tree; x: number; y: number; w: number; h: number }[] = [];
  let x = 0,
    y = 0,
    i = 0;
  while (i < nodes.length) {
    const side = Math.min(w, h),
      vertical = w >= h,
      begin = i;
    let area = 0,
      best = Infinity;
    while (i < nodes.length) {
      const a = nodes[i]!.area,
        combined = area + a;
      const ratio = Math.max(
        (side * side * nodes[begin]!.area) / (combined * combined),
        (combined * combined) / (side * side * a),
      );
      if (ratio > best) break;
      best = ratio;
      area = combined;
      i++;
    }
    const strip = area / side;
    let offset = 0;
    for (let j = begin; j < i; j++) {
      const { t, area } = nodes[j]!,
        len = area / strip;
      tiles.push(
        vertical
          ? { t, x, y: y + offset, w: strip, h: len }
          : { t, x: x + offset, y, w: len, h: strip },
      );
      offset += len;
    }
    if (vertical) {
      x += strip;
      w -= strip;
    } else {
      y += strip;
      h -= strip;
    }
  }
  return tiles;
}
export function Treemap({
  root,
  review,
}: {
  root: Tree;
  review?: ((target: string) => void) | undefined;
}) {
  const [trail, setTrail] = useState<Tree[]>([]);
  const current = trail.at(-1) ?? root;
  const [order, sort] = useState("Size");
  const items = (current.children ?? [])
    .filter((t) => t.size > 0)
    .sort((a, b) =>
      order === "Name" ? a.name.localeCompare(b.name) : b.size - a.size,
    );
  const tiles = regions((current.children ?? []).filter((t) => t.size > 0));
  return (
    <>
      <div className="tools">
        {[root, ...trail].map((t, i) => (
          <button key={i} onClick={() => setTrail(trail.slice(0, i))}>
            {t.name} / {bytes(t.size)}
          </button>
        ))}
      </div>
      {current.target && review && (
        <button onClick={() => review(current.target!)}>
          Review folder cleanup
        </button>
      )}
      {!tiles.length && (
        <p>
          {current.size
            ? current.name + " · " + current.size.toLocaleString() + " bytes"
            : "No measured files"}
        </p>
      )}
      {!!tiles.length && (
        <svg className="map" viewBox="0 0 800 320">
          {tiles.map(({ x, y, w, h, t }, i) => (
            <g key={i} onClick={() => setTrail([...trail, t])}>
              <title>
                {t.name} · {bytes(t.size)}
              </title>
              <rect
                x={x}
                y={y}
                width={w}
                height={h}
                fill={"var(--chart" + (i % 5) + ")"}
                stroke="var(--bg)"
                strokeWidth={2}
              />
              {w > 54 && h > 24 && (
                <text x={x + 8} y={y + 17} fill="var(--chart-text)">
                  {t.name.slice(0, Math.floor((w - 16) / 8))}
                </text>
              )}
              {w > 84 && h > 44 && (
                <text x={x + 8} y={y + 35} fill="var(--chart-text)">
                  {bytes(t.size)}
                </text>
              )}
            </g>
          ))}
        </svg>
      )}
      {!!items.length && (
        <select
          aria-label="Sort storage details"
          value={order}
          onChange={(e) => sort(e.target.value)}
        >
          <option>Size</option>
          <option>Name</option>
        </select>
      )}
      {items.map((t, i) => (
        <button
          key={i}
          className="line"
          title={t.size.toLocaleString() + " bytes"}
          onClick={() => setTrail([...trail, t])}
        >
          <b>{t.name}</b>
          <small>
            {/^(node_modules|dist|target|\.next|\.cache)$/.test(t.name)
              ? "Generated"
              : ""}{" "}
            · {((100 * t.size) / current.size).toFixed(1)}%
          </small>
          {bytes(t.size)}
        </button>
      ))}
    </>
  );
}
export function Graph({
  commits,
  show,
}: {
  commits: Commit[];
  show: (id: string) => void;
}) {
  const [now] = useState(() => Date.now() / 1000);
  const lanes: string[] = [];
  const colors = new Map<string, string>();
  const color = (id: string) => {
    if (!colors.has(id))
      colors.set(id, "var(--chart" + (colors.size % 5) + ")");
    return colors.get(id)!;
  };
  return (
    <>
      {commits.map((c) => {
        if (!lanes.includes(c.id)) lanes.push(c.id);
        const pos = lanes.indexOf(c.id),
          old = [...lanes];
        const ink = color(c.id);
        if (c.parents[0] && !colors.has(c.parents[0]))
          colors.set(c.parents[0], ink);
        lanes.splice(pos, 1, ...c.parents.filter((id) => !lanes.includes(id)));
        const x = (n: number) => 10 + n * 14;
        return (
          <button className="line graph" key={c.id} onClick={() => show(c.id)}>
            <svg
              width={Math.max(66, x(Math.max(old.length, lanes.length)))}
              height="42"
            >
              {old.map((id, i) => (
                <path
                  key={id}
                  d={
                    "M" +
                    x(i) +
                    " 0V21" +
                    (id === c.id ? "" : "L" + x(lanes.indexOf(id)) + " 42")
                  }
                  stroke={color(id)}
                  fill="none"
                />
              ))}
              {c.parents.map((id) => (
                <line
                  key={id}
                  x1={x(pos)}
                  y1={21}
                  x2={x(lanes.indexOf(id))}
                  y2={42}
                  stroke={color(id)}
                />
              ))}
              <circle cx={x(pos)} cy="21" r="4" fill={ink} />
              <rect x={x(pos) - 4} y="17" width="8" height="8" fill={ink} />
            </svg>
            <code>{c.id.slice(0, 7)}</code>
            <b>{c.title}</b>
            <span>{c.refs}</span>
            <small title={date(c.time)}>
              {c.author} · {ago(Number(c.time), now)}
            </small>
          </button>
        );
      })}
    </>
  );
}
