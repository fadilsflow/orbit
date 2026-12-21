import { fetchServiceHealth } from "@orbit/client-runtime/health";
import { computeProjectMetrics, formatRatioPercent } from "@orbit/contracts/domain";
import { Button } from "@orbit/ui/button";
import * as Effect from "effect/Effect";
import { FolderGit2, LayoutDashboard, RefreshCw, ShieldCheck, TerminalSquare } from "lucide-react";
import { useCallback, useEffect, useState } from "react";

type ServerStatus =
  | { readonly state: "loading" }
  | { readonly state: "online"; readonly timestamp: string; readonly version: string }
  | { readonly state: "offline"; readonly message: string };

type Surface = "ade" | "control-center";

const sampleMetrics = computeProjectMetrics({
  reportedProgress: 0,
  tasks: [],
  readinessChecks: [],
});

function OrbitMark() {
  return (
    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <path
        d="M 19.083 7.900 A 8.200 8.200 0 1 1 16.100 4.917"
        stroke="currentColor"
        strokeWidth="2.55"
        strokeLinecap="round"
      />
      <circle cx="12" cy="12" r="2.8" fill="currentColor" />
      <circle cx="17.80" cy="6.20" r="1.85" fill="currentColor" />
    </svg>
  );
}

export function App() {
  const [surface, setSurface] = useState<Surface>("ade");
  const [status, setStatus] = useState<ServerStatus>({ state: "loading" });

  const checkHealth = useCallback(() => {
    setStatus({ state: "loading" });
    void Effect.runPromise(fetchServiceHealth("/api/health")).then(
      (health) => {
        setStatus({
          state: "online",
          timestamp: health.timestamp,
          version: health.version,
        });
      },
      (error: unknown) => {
        setStatus({
          state: "offline",
          message: error instanceof Error ? error.message : "Server unreachable",
        });
      },
    );
  }, []);

  useEffect(() => {
    checkHealth();
  }, [checkHealth]);

  return (
    <div className="flex min-h-screen flex-col bg-canvas text-foreground">
      <header className="flex h-11 items-center justify-between border-b border-border bg-surface px-4">
        <div className="flex items-center gap-2.5">
          <OrbitMark />
          <span className="text-sm font-semibold tracking-tight">Orbit</span>
          <span className="rounded border border-border px-1.5 py-0.5 font-mono text-[10px] text-muted">
            Effect 4
          </span>
        </div>

        <nav className="flex items-center gap-1" aria-label="Workspace surfaces">
          <Button
            size="sm"
            variant={surface === "ade" ? "default" : "ghost"}
            onClick={() => setSurface("ade")}
          >
            <TerminalSquare className="size-3.5" />
            ADE
          </Button>
          <Button
            size="sm"
            variant={surface === "control-center" ? "default" : "ghost"}
            onClick={() => setSurface("control-center")}
          >
            <LayoutDashboard className="size-3.5" />
            Control Center
          </Button>
        </nav>

        <div className="flex items-center gap-2">
          <span
            className={
              status.state === "online"
                ? "size-2 rounded-full bg-success"
                : status.state === "offline"
                  ? "size-2 rounded-full bg-danger"
                  : "size-2 rounded-full bg-warning"
            }
          />
          <span className="font-mono text-[11px] text-muted">
            {status.state === "online"
              ? `server v${status.version}`
              : status.state === "offline"
                ? "server offline"
                : "checking..."}
          </span>
          <Button size="sm" variant="outline" onClick={checkHealth} aria-label="Refresh health">
            <RefreshCw className="size-3" />
          </Button>
        </div>
      </header>

      <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-6 p-6">
        <section className="rounded-lg border border-border bg-surface p-5">
          <h1 className="text-base font-semibold tracking-tight">
            {surface === "ade" ? "Local Agentic Development Environment" : "Project Control Center"}
          </h1>
          <p className="mt-1.5 text-xs leading-relaxed text-muted">
            {surface === "ade"
              ? "Private prompts, source code, and terminal output remain local in @orbit/server (node:sqlite + Effect)."
              : "Metadata-only workspace visibility powered by @orbit/api (100% Effect + PostgreSQL + fail-closed RBAC)."}
          </p>
        </section>

        <section className="grid gap-3 sm:grid-cols-3">
          <MetricCard
            icon={<FolderGit2 className="size-4 text-muted" />}
            label="Reported progress"
            value={`${sampleMetrics.reportedProgress}%`}
          />
          <MetricCard
            icon={<LayoutDashboard className="size-4 text-muted" />}
            label="Completed tasks"
            value={formatRatioPercent(sampleMetrics.completedTaskRatio)}
          />
          <MetricCard
            icon={<ShieldCheck className="size-4 text-muted" />}
            label="Verified readiness"
            value={formatRatioPercent(sampleMetrics.verifiedReadinessRatio)}
          />
        </section>

        <section className="rounded-lg border border-border bg-surface p-4 text-xs text-muted">
          {status.state === "online" ? (
            <span>
              Connected to <code className="font-mono text-foreground">@orbit/server</code> (last
              check: {status.timestamp}).
            </span>
          ) : status.state === "offline" ? (
            <span>
              Start local server with{" "}
              <code className="font-mono text-foreground">vp run dev:server</code> ({status.message}
              ).
            </span>
          ) : (
            <span>Checking local runtime health...</span>
          )}
        </section>
      </main>
    </div>
  );
}

function MetricCard(props: {
  readonly icon: React.ReactNode;
  readonly label: string;
  readonly value: string;
}) {
  return (
    <div className="rounded-lg border border-border bg-surface p-4">
      <div className="flex items-center justify-between text-xs text-muted">
        <span>{props.label}</span>
        {props.icon}
      </div>
      <div className="mt-2 font-mono text-xl font-semibold text-foreground">{props.value}</div>
    </div>
  );
}
