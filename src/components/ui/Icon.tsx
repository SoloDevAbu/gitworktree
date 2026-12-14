import { useContext } from "react";
import { Theme } from "@/features/appearance/model";
import {
  House,
  Folder,
  GitFork,
  Database,
  GitBranch,
  Inbox,
  Activity,
  Settings,
  Layers,
  Code,
  HardDrive,
  Leaf,
  ArrowRight,
  Search,
  Plus,
  RefreshCw,
  Check,
  Zap,
  Sparkles,
  Trash2,
  Package,
  Ellipsis,
  Sun,
  Box,
  Infinity as InfinityIcon,
  Hexagon,
  X,
  GitCommitHorizontal,
  GitMerge,
} from "lucide-react";
import * as P from "pixelarticons/react";
const icons = {
  "Time Machine": [RefreshCw, P.Reload],
  Playground: [Layers, P.Box],
  "Merge Studio": [GitMerge, P.GitMerge],
  Projects: [Folder, P.Folder],
  Conflicts: [GitMerge, P.GitMerge],
  Changes: [Code, P.Code],
  Overview: [House, P.Home],
  Repositories: [Folder, P.Folder],
  Worktrees: [GitFork, P.GitPullRequest],
  Storage: [Database, P.Database],
  Branches: [GitBranch, P.GitBranch],
  Stashes: [Inbox, P.Inbox],
  Activity: [Activity, P.ChartLine],
  Settings: [Settings, P.SettingsCog],
  "Git graph": [GitMerge, P.GitMerge],
  Cleanup: [Sparkles, P.Sparkles],
  layers: [Layers, P.Box],
  code: [Code, P.Code],
  disk: [HardDrive, P.Server],
  leaf: [Leaf, P.Leaf],
  arrow: [ArrowRight, P.ArrowRight],
  search: [Search, P.Search],
  plus: [Plus, P.Plus],
  refresh: [RefreshCw, P.Refresh],
  check: [Check, P.Check],
  agents: [Zap, P.Zap],
  trash: [Trash2, P.Trash],
  package: [Package, P.Package],
  more: [Ellipsis, P.MoreHorizontal],
  close: [X, P.Close],
  commit: [GitCommitHorizontal, P.GitCommit],
  "Claude Code": [Sun, P.Sun],
  Cursor: [Box, P.Box],
  Codex: [Hexagon, P.Sparkle],
  Antigravity: [InfinityIcon, P.Infinity],
} as const;
export type IconName = keyof typeof icons;
export function Icon({ name, size = 20 }: { name: IconName; size?: number }) {
  const pixel = useContext(Theme) === "japan-pixel";
  const Shape = icons[name][pixel ? 1 : 0];
  return (
    <Shape className="icon" width={size} height={size} aria-hidden="true" />
  );
}
