import { useState, useEffect, type ReactNode } from "react"
import { Icon } from "./Icon"
import { AgentControls } from "./AgentControls"
import {
  ArrowDown01Icon,
  Tick02Icon,
  ArrowUpRight01Icon,
  AlertCircleIcon,
  HierarchyIcon,
  StopCircleIcon,
} from "@hugeicons/core-free-icons"
import "./activity.css"
import Markdown from "react-markdown"
import { WebLink } from "./WebLink"
import { modelName } from "./modelChoices"
import type { MenuItem, PlanLimit, Progress, Provider } from "./library"
export const names = { codex: "Codex", claude: "Claude Code" }
export type Reasoning = {
  defaultModel: string
  defaultEffort: string
  automatic: string
  effort: string
  options: string[]
  pick: (v: string) => void
}
function effortLabel(v: string) {
  return v === "xhigh" ? "Extra high" : v[0].toUpperCase() + v.slice(1)
}
function effortDefault(value: Reasoning) {
  return value.defaultEffort
    ? "Default · " + effortLabel(value.defaultEffort)
    : value.automatic
}
export function ProviderPicker({
  provider,
  choose,
  model,
  choices,
  older,
  labels,
  pickModel,
  reasoning,
  disabled,
}: {
  provider: Provider
  choose: (p: Provider) => void
  model: string
  choices: string[]
  older: string[]
  labels: Record<string, string>
  pickModel: (v: string) => void
  reasoning: Reasoning
  disabled: boolean
}) {
  const effort = reasoning.effort || reasoning.defaultEffort
  const option = (name: string) => ({
    id: "model:" + name,
    label: labels[name] ?? name,
    checked: name === model,
  })
  const controls = [
    {
      key: "agent",
      title: "Agent",
      value: names[provider],
      options: (["codex", "claude"] as const).map((p) => ({
        id: "agent:" + p,
        label: names[p],
        checked: p === provider,
      })),
    },
    {
      key: "model",
      title: "Model",
      value: labels[model] || model || reasoning.defaultModel || "Auto",
      options: [
        {
          id: "model:",
          label: reasoning.defaultModel
            ? "Default · " + reasoning.defaultModel
            : reasoning.automatic,
          checked: !model,
        },
        ...choices.map(option),
        ...(older.length
          ? [{ label: "Older models", children: older.map(option) }]
          : []),
      ],
    },
    {
      key: "effort",
      title: "Reasoning effort",
      value: effort ? effortLabel(effort) : "Auto",
      options: [
        {
          id: "effort:",
          label: effortDefault(reasoning),
          checked: !reasoning.effort,
        },
        ...reasoning.options.map((level) => ({
          id: "effort:" + level,
          label: effortLabel(level),
          checked: level === reasoning.effort,
        })),
      ],
    },
  ]
  async function open(button: HTMLButtonElement, key?: string) {
    const options = key
      ? controls.find((item) => item.key === key)!.options
      : controls.flatMap<MenuItem>((control, i) => [
          ...(i ? [{ label: "-" }] : []),
          { label: control.title, header: true },
          ...control.options,
        ])
    const selected = await window.chop.menu(options)
    if (!selected || !button.isConnected || button.disabled) return
    if (selected === "agent:codex") choose("codex")
    if (selected === "agent:claude") choose("claude")
    if (selected.startsWith("model:")) pickModel(selected.slice(6))
    if (selected.startsWith("effort:")) reasoning.pick(selected.slice(7))
  }
  return (
    <AgentControls
      controls={controls}
      automatic={reasoning.automatic}
      disabled={disabled}
      open={open}
    />
  )
}
// Earlier replies stored their limits as a sentence, such as
// “5h · 14% used · resets …”. Its date is in a past locale, so leave it out.
function planLimits(limits: Progress["limits"]): PlanLimit[] {
  if (!limits) return []
  if (typeof limits !== "string") return limits
  return [...limits.matchAll(/(\w+) · (\d+)% used/g)].map(
    ([, label, used]) => ({ label, used: Number(used) })
  )
}
function resetLabel(at: number | undefined, now: number) {
  if (!at || at <= now) return ""
  const date = new Date(at)
  const time = date.toLocaleTimeString(undefined, {
    hour: "numeric",
    minute: "2-digit",
  })
  if (date.toDateString() === new Date(now).toDateString())
    return "resets " + time
  const day: Intl.DateTimeFormatOptions =
    at - now < 6 * 86400000
      ? { weekday: "short" }
      : { month: "short", day: "numeric" }
  return "resets " + date.toLocaleDateString(undefined, day) + " " + time
}
function Gauge({
  percent,
  title,
  children,
}: {
  percent: number
  title?: string
  children: ReactNode
}) {
  const level = percent >= 95 ? "full" : percent >= 80 ? "high" : undefined
  return (
    <span className="gauge" data-level={level} title={title}>
      <svg width={14} height={14} viewBox="0 0 14 14" aria-hidden="true">
        <circle cx={7} cy={7} r={5.5} />
        <circle
          cx={7}
          cy={7}
          r={5.5}
          pathLength={100}
          strokeDasharray={Math.max(3, Math.min(100, percent)) + " 100"}
        />
      </svg>
      {children}
    </span>
  )
}
function Usage({
  data,
}: {
  data: Pick<Progress, "tokens" | "contextSize" | "limits">
}) {
  const { tokens, contextSize } = data
  const [now] = useState(() => Date.now())
  const limits = planLimits(data.limits)
  if (!tokens && !limits.length) return null
  const context =
    tokens && contextSize ? Math.round((tokens / contextSize) * 100) : 0
  return (
    <div className="token-usage">
      {!!tokens &&
        (contextSize ? (
          <Gauge
            percent={context}
            title={
              tokens.toLocaleString() +
              " of " +
              contextSize.toLocaleString() +
              " tokens"
            }
          >
            {context}% context
          </Gauge>
        ) : (
          <span>{tokens.toLocaleString()} tokens in context</span>
        ))}
      {limits.map(({ label, used, resetsAt }) => {
        const reset = resetLabel(resetsAt, now)
        return (
          <Gauge
            key={label}
            percent={used}
            title={
              resetsAt
                ? "Resets " + new Date(resetsAt).toLocaleString()
                : undefined
            }
          >
            {used}% of {/^\d/.test(label) ? label : label.toLowerCase()} limit
            {reset && <small>{reset}</small>}
          </Gauge>
        )
      })}
    </div>
  )
}
export function Reply({
  usage,
  saveStyle,
  resolvedModel,
  workers,
  id,
  text,
  provider,
}: {
  usage?: Pick<Progress, "tokens" | "contextSize" | "limits">
  saveStyle?: () => void
  resolvedModel?: string
  workers?: Progress["workers"]
  text: string
  provider: Provider
  id?: string
}) {
  const [copy, showCopy] = useState("Copy")
  const [missing, setMissing] = useState(false)
  return (
    <article className="reply">
      <strong>
        {names[provider]}
        {resolvedModel && " · " + modelName(resolvedModel)}
        {id && (
          <button
            className="copy-reply"
            aria-label="Copy reply"
            onClick={async () => {
              try {
                await navigator.clipboard.writeText(text)
                showCopy("Copied")
              } catch {
                showCopy("Couldn’t copy")
              }
              setTimeout(() => showCopy("Copy"), 1600)
            }}
          >
            {copy}
          </button>
        )}
        {saveStyle && (
          <button className="copy-reply" onClick={saveStyle}>
            Save as style
          </button>
        )}
      </strong>
      <Subagents workers={workers} />
      <Markdown
        skipHtml
        components={{
          img: ({ alt }) => <span>{alt}</span>,
          a: ({ children, href }) =>
            id && href && /^(?:\.\/)?[^./:?#][^:?#]*$/.test(href) ? (
              <button
                className="output-link"
                title="Show in Finder"
                onClick={() =>
                  window.chop
                    .output(id, href)
                    .then((ok) => setMissing(!ok))
                    .catch(() => setMissing(true))
                }
              >
                {children} <Icon icon={ArrowUpRight01Icon} size={13} />
              </button>
            ) : href && /^https?:\/\//i.test(href) ? (
              <WebLink href={href}>{children}</WebLink>
            ) : (
              <span>
                {children} {href}
              </span>
            ),
        }}
      >
        {text}
      </Markdown>
      {missing && (
        <small role="status">File unavailable in this video folder.</small>
      )}
      {usage && <Usage data={usage} />}
    </article>
  )
}
function Subagents({
  workers,
  live = false,
}: {
  workers: Progress["workers"]
  live?: boolean
}) {
  if (!workers?.length) return null
  const complete = workers.filter((w) => w.status === "completed").length
  const failed = workers.filter((w) => w.status === "failed").length
  const stopped = workers.filter((w) => w.status === "stopped").length
  const running = workers.length - complete - failed - stopped
  const summary = [
    running && running + " running",
    failed && failed + " failed",
    stopped && stopped + " stopped",
  ].filter(Boolean)
  return (
    <details className="subagents" open={live}>
      <summary>
        <Icon icon={HierarchyIcon} size={15} />
        <span>
          {workers.length} {workers.length === 1 ? "subagent" : "subagents"}
          {" · "}
          {summary.length ? summary.join(" · ") : "Completed"}
        </span>
        <Icon icon={ArrowDown01Icon} size={14} />
      </summary>
      <ol className="activity-log" aria-label="Subagent activity">
        {workers.map(({ id, label, status, activity }) => (
          <li key={id} data-state={status}>
            {status === "starting" || status === "running" ? (
              <i className="spinner" />
            ) : (
              <Icon
                icon={
                  status === "completed"
                    ? Tick02Icon
                    : status === "failed"
                      ? AlertCircleIcon
                      : StopCircleIcon
                }
                size={14}
              />
            )}
            <span>{label}</span>
            <span>{activity || status[0].toUpperCase() + status.slice(1)}</span>
          </li>
        ))}
      </ol>
    </details>
  )
}
function elapsed(ms: number) {
  const seconds = Math.max(0, Math.floor(ms / 1000))
  if (seconds < 60) return seconds + "s"
  return (
    Math.floor(seconds / 60) +
    "m " +
    String(seconds % 60).padStart(2, "0") +
    "s"
  )
}
function Activity({ job, id }: { job: Progress; id: string }) {
  const [now, tick] = useState(() => Date.now())
  useEffect(() => {
    const clock = setInterval(() => tick(Date.now()), 1000)
    return () => clearInterval(clock)
  }, [])
  const steps = job.steps ?? []
  const current = steps.findLast((step) => !step.ended)
  const plan = job.plan ?? []
  const inProgress = plan.find((task) => task.status === "inProgress")
  const waiting = job.questions
    ? "Waiting for your answer"
    : job.approval
      ? "Waiting for permission"
      : null
  const title =
    waiting ||
    job.retryStatus ||
    current?.label ||
    inProgress?.step ||
    job.activity
  const detail = !waiting && !job.retryStatus && current?.detail
  const hasDetails = Boolean(steps.length || plan.length)
  const heading = (
    <>
      {waiting ? (
        <Icon icon={AlertCircleIcon} size={15} />
      ) : (
        <i className="spinner" />
      )}
      <span className="activity-title" role="status">
        {title}
        {detail && <span> · {detail}</span>}
      </span>
      {job.started && <time>{elapsed(now - job.started)}</time>}
    </>
  )
  return (
    <div className="agent-activity">
      {hasDetails ? (
        <details>
          <summary title="Show recent activity">
            {heading}
            <Icon icon={ArrowDown01Icon} size={14} />
          </summary>
          {plan.length > 0 && (
            <ol className="activity-log agent-plan" aria-label="Agent plan">
              {plan.map(({ step, status }, index) => (
                <li key={index} data-state={status}>
                  {status === "completed" ? (
                    <Icon icon={Tick02Icon} size={14} />
                  ) : status === "inProgress" ? (
                    <i className="spinner" />
                  ) : (
                    <span className="plan-index">{index + 1}</span>
                  )}
                  <span>{step}</span>
                </li>
              ))}
            </ol>
          )}
          {steps.length > 0 && (
            <ol className="activity-log" aria-label="Recent agent activity">
              {steps
                .slice()
                .reverse()
                .map((step) => (
                  <li key={step.id}>
                    {step.ended ? (
                      <Icon
                        icon={step.failed ? AlertCircleIcon : Tick02Icon}
                        size={14}
                      />
                    ) : (
                      <i className="spinner" />
                    )}
                    <span>
                      {step.label}
                      {step.detail && <span> · {step.detail}</span>}
                      {step.failed && " · Failed"}
                    </span>
                    <time>{elapsed((step.ended ?? now) - step.started)}</time>
                  </li>
                ))}
            </ol>
          )}
        </details>
      ) : (
        <div className="activity-current">{heading}</div>
      )}
      <button
        className="pill"
        onClick={() => window.chop.stop(id)}
        data-command="Stop agent"
      >
        Stop
      </button>
    </div>
  )
}
export function Turn({
  job,
  id,
  provider,
  retry,
  setup,
}: {
  job?: Progress
  id: string
  provider: Provider
  retry: () => void
  setup: () => void
}) {
  if (!job || job.error)
    return (
      <div className="turn">
        {job?.error && <div role="status">{job.error}</div>}
        {job?.error &&
          /install|sign[ -]?in|authenticat|log[ -]?in/i.test(job.error) && (
            <button className="pill" onClick={setup}>
              Set up Tensile Studio
            </button>
          )}
        <Subagents workers={job?.workers} />
        <button className="pill" onClick={retry}>
          Send to {names[provider]}
        </button>
      </div>
    )
  return (
    <div className="turn">
      {job.text && (
        <Reply
          text={job.text}
          provider={job.provider}
          resolvedModel={job.resolvedModel}
        />
      )}
      <Usage data={job} />
      <Activity job={job} id={id} />
      <Subagents workers={job.workers} live />
      {job.questions ? (
        <form
          key={job.requestId}
          className="permission"
          onSubmit={(event) => {
            event.preventDefault()
            const data = new FormData(event.currentTarget)
            void window.chop.approve(
              id,
              job.requestId!,
              job.questions!.map((_, i) => String(data.get(String(i))))
            )
          }}
        >
          {job.questions.map((q, i) => (
            <label key={i}>
              {q.question}
              <input
                name={String(i)}
                type={q.isSecret ? "password" : "text"}
                required
                list={"answers-" + i}
              />
              <datalist id={"answers-" + i}>
                {q.options?.map((o) => (
                  <option key={o.label} value={o.label}>
                    {o.description}
                  </option>
                ))}
              </datalist>
            </label>
          ))}
          <button className="pill" type="submit">
            Continue
          </button>
        </form>
      ) : (
        job.approval && (
          <div className="permission">
            <strong>
              {job.batchRequest
                ? "Include these videos in this thread?"
                : names[job.provider] + " requests permission"}
            </strong>
            <pre>{job.approval}</pre>
            <div className="row">
              <button
                onClick={() => window.chop.approve(id, job.requestId!, false)}
              >
                Decline
              </button>
              {job.rules && (
                <button
                  className="allow-thread"
                  title={
                    "Stop asking in this thread for:\n" + job.rules.join("\n")
                  }
                  onClick={() =>
                    window.chop.approve(id, job.requestId!, "thread")
                  }
                >
                  Allow for this thread
                </button>
              )}
              <button
                className="pill"
                onClick={() => window.chop.approve(id, job.requestId!, true)}
              >
                {job.batchRequest ? "Include and continue" : "Allow once"}
              </button>
            </div>
          </div>
        )
      )}
    </div>
  )
}
