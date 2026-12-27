import { MotionConfig } from "motion/react"
import { StrictMode } from "react"
import { createRoot } from "react-dom/client"

import "@workspace/ui/globals.css"

import { App } from "./App.tsx"
import "./workflow.css"
import "./tensile.css"

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <MotionConfig
      reducedMotion="user"
      transition={{ type: "spring", stiffness: 440, damping: 38, mass: 0.92 }}
    >
      <App />
    </MotionConfig>
  </StrictMode>
)
