import { useState, type ReactNode } from "react"
import { ArrowUpRight01Icon } from "@hugeicons/core-free-icons"
import { Icon } from "./Icon"
import { webAddress } from "./links"

export function WebLink({
  href,
  children,
}: {
  href: string
  children?: ReactNode
}) {
  const [error, failed] = useState(false)
  const url = webAddress(href)
  if (!url) return <>{children || href}</>
  return (
    <a
      className="chat-url"
      href={url.href}
      title={url.href}
      onClick={(e) => {
        e.preventDefault()
        void window.chop.openLink(url.href).then(
          (ok) => failed(!ok),
          () => failed(true)
        )
      }}
    >
      {children || href}
      <Icon icon={ArrowUpRight01Icon} size={12} />
      {error && " (couldn’t open)"}
    </a>
  )
}
