import { defineApp } from "convex/server"
import auth from "@convex-dev/auth/convex.config.js"
import password from "@convex-dev/auth/components/password/convex.config.js"
import username from "@convex-dev/auth/components/username/convex.config.js"
import rateLimiter from "@convex-dev/rate-limiter/convex.config.js"

const app = defineApp()
app.use(auth)
app.use(password)
app.use(username)
app.use(rateLimiter)
export default app
