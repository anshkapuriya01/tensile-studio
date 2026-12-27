import { useLayoutEffect, useRef, type RefObject } from "react"
import { Cancel01Icon, Search01Icon } from "@hugeicons/core-free-icons"
import { Icon } from "./Icon"

export function SearchField({
  placeholder,
  value,
  onChange,
  autoFocus,
  command,
  label = placeholder,
  fieldRef,
  maxLength,
}: {
  placeholder: string
  value: string
  onChange: (value: string) => void
  autoFocus?: boolean
  command?: string
  label?: string
  fieldRef?: RefObject<HTMLDivElement | null>
  maxLength?: number
}) {
  const local = useRef<HTMLDivElement>(null)
  const field = fieldRef ?? local
  function search(query: string) {
    const row = field.current?.closest(".style-filters") ?? field.current
    row?.nextElementSibling?.scrollTo(0, 0)
    onChange(query)
  }
  useLayoutEffect(() => {
    if (autoFocus) field.current?.focus({ preventScroll: true })
  }, [field, autoFocus])
  return (
    <div
      className="search-field"
      ref={field}
      tabIndex={-1}
      onFocus={(e) => {
        if (e.currentTarget === e.target)
          e.currentTarget.querySelector("input")?.focus()
      }}
    >
      <label>
        <Icon icon={Search01Icon} size={18} />
        <input
          type="search"
          autoFocus={autoFocus}
          aria-label={label}
          placeholder={placeholder}
          value={value}
          onChange={(e) => search(e.target.value)}
          data-command={command}
          maxLength={maxLength}
        />
      </label>
      {value && (
        <button
          type="button"
          aria-label="Clear query"
          onClick={() => {
            search("")
            field.current?.querySelector("input")?.focus()
          }}
        >
          <Icon icon={Cancel01Icon} size={14} strokeWidth={2} />
        </button>
      )}
    </div>
  )
}
