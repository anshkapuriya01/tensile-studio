import { createElement, useId } from "react"
import { ArrowDown01Icon, Search01Icon } from "@hugeicons/core-free-icons"
import { HugeiconsIcon, type IconSvgElement } from "@hugeicons/react"

type Props = {
  icon: IconSvgElement
  size: number
  strokeWidth?: number
  className?: string
}

export function ComposerChevron() {
  return <Icon icon={ArrowDown01Icon} size={13} strokeWidth={2} />
}

// Tint the assembled silhouette once. Giving each stroke a translucent
// currentColor separately makes intersecting strokes appear darker or brighter.
export function Icon({ icon, size: drawn, strokeWidth, className }: Props) {
  const mask = useId()
  // Small ones grow most: every control should be easy to spot.
  const size = drawn <= 16 ? drawn + 4 : drawn <= 20 ? drawn + 3 : drawn
  // Draw the lens directly at display scale, without an intermediate SVG mask.
  if (icon === Search01Icon)
    return (
      <HugeiconsIcon
        aria-hidden="true"
        icon={icon}
        size={size}
        className={className}
        strokeWidth={strokeWidth ?? 2}
      />
    )
  return (
    <svg
      aria-hidden="true"
      className={className}
      width={size}
      height={size}
      viewBox="0 0 24 24"
    >
      <mask id={mask} color="white" fill="none">
        {icon.map(([tag, attrs]) =>
          createElement(tag, {
            ...attrs,
            strokeWidth: strokeWidth ?? attrs.strokeWidth,
          })
        )}
      </mask>
      <rect width="24" height="24" fill="currentColor" mask={`url(#${mask})`} />
    </svg>
  )
}
