import { SignalHighIcon } from "@hugeicons/core-free-icons"
import { ComposerChevron, Icon } from "./Icon"

type Control = { key: string; title: string; value: string }

export function AgentControls({
  controls,
  automatic,
  disabled,
  open,
}: {
  controls: Control[]
  automatic?: string
  disabled?: boolean
  open?: (button: HTMLButtonElement, key?: string) => void
}) {
  const [agent, model, effort] = controls
  const description = (control: Control) =>
    control.title +
    " · " +
    (control.value === "Auto" && automatic ? automatic : control.value)
  const summary = controls.map(description).join(", ")
  return (
    <div className="agent-controls">
      <button
        type="button"
        data-control="combined"
        data-command="Change agent, model or reasoning effort"
        className="agent-summary"
        disabled={disabled}
        aria-haspopup="menu"
        aria-label={summary}
        title={summary}
        onClick={(e) => open?.(e.currentTarget)}
      >
        <span>{agent.value === "Claude Code" ? "Claude" : agent.value}</span>
        <span className="summary-model">· {model.value}</span>
        <span className="summary-effort">· {effort.value}</span>
        <ComposerChevron />
      </button>
      {controls.map((control) => (
        <button
          type="button"
          key={control.key}
          data-control={control.key}
          data-command={"Change " + control.title.toLowerCase()}
          className="agent-trigger"
          disabled={disabled}
          aria-haspopup="menu"
          aria-label={control.title + " · " + control.value}
          title={description(control)}
          onClick={(e) => open?.(e.currentTarget, control.key)}
        >
          {control.key === "effort" && (
            <Icon icon={SignalHighIcon} size={15} strokeWidth={2} />
          )}
          <span>{control.value}</span>
          {control.key !== "effort" && <ComposerChevron />}
        </button>
      ))}
    </div>
  )
}
