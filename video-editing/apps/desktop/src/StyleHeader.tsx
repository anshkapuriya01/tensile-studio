import type { ReactNode } from "react"

export function StyleHeader({
  tabs,
  actions,
  children,
}: {
  tabs: ReactNode
  actions?: ReactNode
  children?: ReactNode
}) {
  return (
    <>
      <div className="style-heading">
        <h1>Styles</h1>
        {actions}
      </div>
      {tabs}
      {children && <div className="style-filters">{children}</div>}
    </>
  )
}
