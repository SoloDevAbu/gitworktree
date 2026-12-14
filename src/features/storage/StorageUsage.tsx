import { useContext, useMemo } from "react";
import { Theme } from "@/features/appearance/model";
import { bytes, type Scan, type Group } from "@/features/workspaces";
import { breakdown } from "@/features/dashboard/metrics";
import { Card, PanelTitle } from "@/components/ui/panel";

// Build one path per color on an integer grid. The outline occupies one cell.
function pixelRing(fractions: number[]) {
  const paths = Array<string>(fractions.length + 1).fill("");
  for (let y = 0; y < 96; y++)
    for (let x = 0; x < 96; x++) {
      const dx = x - 47.5,
        dy = y - 47.5,
        r = Math.hypot(dx, dy);
      if (r < 31 || r > 48) continue;
      const a = (Math.atan2(dx, -dy) / (2 * Math.PI) + 1) % 1;
      const i =
        r < 32 || r > 47
          ? fractions.length
          : fractions.findIndex((end) => a < end);
      if (i >= 0) paths[i] += "M" + x + " " + y + "h1v1h-1Z";
    }
  return paths.map((d, i) => (
    <path
      key={i}
      d={d}
      fill={i === fractions.length ? "currentColor" : "var(--chart" + i + ")"}
    />
  ));
}
export function StorageUsage({
  scan,
  groups,
  onScan,
  busy,
}: {
  scan: Scan | undefined;
  groups: Group[];
  onScan?: () => void;
  busy?: string;
}) {
  const pixel = useContext(Theme) === "japan-pixel";
  const segments = useMemo(
    () => (scan ? breakdown(scan, groups) : []),
    [scan, groups],
  );
  const total = segments.reduce((n, t) => n + t.size, 0);
  const ring = useMemo(() => {
    if (!total) return null;
    const ends = segments.map(
      (_, i) =>
        segments.slice(0, i + 1).reduce((sum, t) => sum + t.size, 0) / total,
    );
    if (pixel)
      return (
        <svg viewBox="0 0 96 96" shapeRendering="crispEdges">
          {pixelRing(ends)}
        </svg>
      );
    return (
      <svg viewBox="0 0 100 100">
        {segments.map((t, i) => {
          const offset = ends[i - 1] ?? 0;
          return (
            <circle
              key={i}
              cx="50"
              cy="50"
              r="41"
              fill="none"
              stroke={"var(--chart" + i + ")"}
              strokeWidth="16"
              pathLength="1"
              strokeDasharray={t.size / total + " 1"}
              strokeDashoffset={-offset}
              transform="rotate(-90 50 50)"
            />
          );
        })}
      </svg>
    );
  }, [pixel, total, segments]);
  return (
    <Card className="storage-card">
      <PanelTitle icon="Storage" title="Storage Usage" />
      <div className="usage">
        <div className="donut" aria-hidden="true">
          {ring ?? <div className="empty-ring" />}
          <div>
            <strong>{scan ? bytes(total) : "—"}</strong>
            {scan ? "Total" : "Unscanned"}
          </div>
        </div>
        {scan ? (
          <div className="legend" aria-label="Storage breakdown">
            {segments.map((s, i) => (
              <div key={s.label}>
                <i className={"dot c" + i} />
                <span>{s.label}</span>
                <b>{bytes(s.size)}</b>
                <span>{total ? Math.round((s.size / total) * 100) : 0}%</span>
              </div>
            ))}
            <small>
              Other includes caches and shared links. <br />{" "}
              {scan.errors
                ? "Partial scan · " + scan.errors + " unreadable"
                : "Last scan · " + bytes(total) + " total"}
            </small>
          </div>
        ) : (
          <div>
            <h3>Measure disk usage</h3>
            <p>
              Scan approved workspaces to see local file sizes and shared data.
            </p>
            {onScan && (
              <button disabled={!!busy} onClick={onScan}>
                {busy === "Scanning" ? "Scanning…" : "Scan storage"}
              </button>
            )}
          </div>
        )}
      </div>
    </Card>
  );
}
