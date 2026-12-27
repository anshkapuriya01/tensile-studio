import { useEffect, useState } from "react"
import {
  ArrowLeft01Icon,
  ArrowRight02Icon,
  ArrowUpRight01Icon,
  ChatGptIcon,
  ClaudeIcon,
  Copy01Icon,
  RefreshIcon,
  Tick02Icon,
  Film01Icon,
} from "@hugeicons/core-free-icons"
import { Icon } from "./Icon"
import { BackToTensile } from "./TensileHost"
import { WorkspacePage } from "./WorkspacePage"
import type { Provider } from "./library"
import "./getting-started.css"

type Setup = {
  sample: () => Promise<void>
  tools: Record<string, boolean>
  refresh: () => Promise<void>
  agent: string
  choose: (agent: Provider) => void
  useDefault: boolean
  locked: boolean
  hasComposer: boolean
}
export type GuidePage = "welcome" | "setup"

function GuideLink({ href, children }: { href: string; children: string }) {
  return (
    <button className="guide-link" onClick={() => window.chop.openLink(href)}>
      {children}
      <Icon icon={ArrowUpRight01Icon} size={13} />
    </button>
  )
}

function TerminalHint({ installed }: { installed: boolean }) {
  const [failed, setFailed] = useState(false)
  return (
    <p className="terminal-hint">
      {installed ? "Sign in" : "Install the agent"} by running this command in{" "}
      <button
        className="guide-link"
        onClick={async () => {
          const opened = await window.chop.openTerminal().catch(() => false)
          setFailed(!opened)
        }}
      >
        Terminal
        <Icon icon={ArrowUpRight01Icon} size={13} />
      </button>
      .{failed && <span role="alert"> Open Terminal from Spotlight.</span>}
    </p>
  )
}

function Command({ value }: { value: string }) {
  const [result, setResult] = useState("")
  useEffect(() => {
    if (!result) return
    const timer = setTimeout(() => setResult(""), 2200)
    return () => clearTimeout(timer)
  }, [result])
  return (
    <button
      className="guide-command"
      aria-label={"Copy " + value}
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(value)
          setResult("Copied")
        } catch {
          setResult("Copy failed")
        }
      }}
    >
      <code>{value}</code>
      <span aria-live="polite">{result || "Copy"}</span>
      <Icon icon={result === "Copied" ? Tick02Icon : Copy01Icon} size={14} />
    </button>
  )
}

function Readiness({ ready, label }: { ready: boolean; label: string }) {
  return (
    <span className={ready ? "guide-ready" : "guide-status"} role="status">
      {ready && <Icon icon={Tick02Icon} size={15} strokeWidth={2.5} />}
      {label}
    </span>
  )
}

function ToolSetup({
  setup: { tools, agent, choose, refresh, useDefault, locked, hasComposer },
  close,
  firstRun,
}: {
  setup: Setup
  close: () => void
  firstRun: boolean
}) {
  const [auth, setAuth] = useState<{
    agent: string
    tools: Setup["tools"]
    status: string
  }>()
  const [checking, setChecking] = useState("")
  const installed = !!tools[agent]
  const loaded = Object.keys(tools).length > 0
  const codex = agent === "Codex"
  const status = !loaded
    ? "Checking…"
    : !installed
      ? "Not installed"
      : auth?.agent === agent && auth.tools === tools
        ? auth.status
        : "Checking…"
  useEffect(() => {
    if (!installed) return
    let cancelled = false
    void window.chop
      .authStatus(agent)
      .catch(() => "Check in Terminal")
      .then((status) => {
        if (!cancelled) setAuth({ agent, tools, status })
      })
    return () => {
      cancelled = true
    }
  }, [agent, installed, tools])
  useEffect(() => {
    const check = () =>
      void refresh().catch(() => setChecking("Couldn’t check tools"))
    check()
    window.addEventListener("focus", check)
    return () => window.removeEventListener("focus", check)
  }, [refresh])
  const signedIn = status === "Signed in"
  const needsLogin = status !== "Checking…" && !signedIn
  return (
    <div className="guide-checks">
      <h1>Set up Tensile Studio</h1>
      <p>
        {locked
          ? "Wait for this task to finish to switch agents."
          : useDefault
            ? "Choose an agent to edit with."
            : "Choose an agent for this video."}{" "}
        The agent receives your prompt and project context. By default it has
        full access: it can run commands and change any file on your Mac without
        asking. Limit this in Settings → Agents.
      </p>
      <div className="agent-tabs" role="group" aria-label="Editing agent">
        <button
          disabled={locked}
          aria-pressed={codex}
          onClick={() => choose("codex")}
        >
          <Icon icon={ChatGptIcon} size={19} />
          Codex
        </button>
        <button
          disabled={locked}
          aria-pressed={!codex}
          onClick={() => choose("claude")}
        >
          <Icon icon={ClaudeIcon} size={19} />
          Claude Code
        </button>
      </div>
      <section>
        <div className="guide-row">
          <GuideLink
            href={
              codex
                ? "https://developers.openai.com/codex/cli/"
                : "https://code.claude.com/docs/en/quickstart"
            }
          >
            {agent + " CLI"}
          </GuideLink>
          <Readiness ready={signedIn} label={status} />
        </div>
        {needsLogin && (
          <div className="guide-steps" key={agent}>
            <TerminalHint installed={installed} />
            <Command
              value={
                installed
                  ? codex
                    ? "codex login"
                    : "claude auth login"
                  : codex
                    ? "curl -fsSL https://chatgpt.com/codex/install.sh | sh"
                    : "curl -fsSL https://claude.ai/install.sh | bash"
              }
            />
            <p>
              Return here when you’re done. Tensile Studio will check again.
            </p>
          </div>
        )}
        {signedIn && (
          <p className="guide-connected">You’re ready to edit with {agent}.</p>
        )}
      </section>
      <div className="guide-footer">
        <button
          onClick={async () => {
            setChecking("Checking…")
            try {
              await refresh()
              setChecking("Checked just now")
            } catch {
              setChecking("Couldn’t check tools")
            }
          }}
        >
          <Icon icon={RefreshIcon} size={16} />
          Check again
        </button>
        <button className="guide-primary" autoFocus onClick={close}>
          {firstRun
            ? signedIn
              ? "Start editing"
              : "Continue for now"
            : hasComposer
              ? "Back to video"
              : "Back to editor"}
          <Icon icon={ArrowRight02Icon} size={17} />
        </button>
      </div>
      <div className="guide-feedback" role="status">
        {checking === "Couldn’t check tools" || status !== "Checking…"
          ? checking
          : ""}
      </div>
    </div>
  )
}

export function GettingStarted({
  setup,
  close,
  page,
  change,
  firstRun,
}: {
  setup: Setup
  close: () => void
  page: GuidePage
  change: (page: GuidePage) => void
  firstRun: boolean
}) {
  const [loading, setLoading] = useState(false)
  const [issue, setIssue] = useState("")
  const welcome = page === "welcome"
  const back = () => {
    if (loading) return
    if (!welcome && firstRun) change("welcome")
    else close()
  }
  return (
    <WorkspacePage inline close={back}>
      <div className="guide">
        <div className="guide-pane">
          <div className="guide-bar">
            {window.tensile && <BackToTensile />}
            {!welcome && (
              <button onClick={() => change("welcome")} disabled={loading}>
                <Icon icon={ArrowLeft01Icon} size={15} />
                Welcome
              </button>
            )}
            {welcome && (
              <button onClick={close} disabled={loading}>
                {firstRun ? "Skip setup" : "Back to editor"}
              </button>
            )}
          </div>
          <div className="guide-content" key={page}>
            {welcome ? (
              <div className="guide-intro">
                <span className="tensile-mark" aria-hidden />
                <h1>Welcome to Tensile Studio</h1>
                <p>
                  Turn an idea or your own footage into a first cut, then
                  fine-tune it on the timeline.
                </p>
                <button
                  className="guide-primary"
                  disabled={loading}
                  autoFocus
                  onClick={() => change("setup")}
                >
                  Set up Tensile Studio
                  <Icon icon={ArrowRight02Icon} size={20} />
                </button>
                <button
                  className="guide-sample"
                  disabled={loading}
                  onClick={async () => {
                    setLoading(true)
                    setIssue("")
                    try {
                      await setup.sample()
                    } catch {
                      setIssue(
                        "Couldn’t create the sample. Check library access."
                      )
                      setLoading(false)
                    }
                  }}
                >
                  <Icon icon={Film01Icon} size={18} />
                  {loading ? "Opening…" : "Open sample project"}
                </button>
                {issue ? (
                  <p role="alert">{issue}</p>
                ) : (
                  <small>
                    Try the sample without an account or extra tools.
                  </small>
                )}
              </div>
            ) : (
              <ToolSetup setup={setup} firstRun={firstRun} close={close} />
            )}
          </div>
        </div>
      </div>
    </WorkspacePage>
  )
}
