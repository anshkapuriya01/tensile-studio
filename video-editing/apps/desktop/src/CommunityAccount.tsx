import { useState } from "react"
import {
  useSignInWithUsernamePassword,
  useSignUpWithUsernamePassword,
  type SignInWithUsernamePasswordResult,
  type SignUpWithUsernamePasswordResult,
} from "@convex-dev/auth/methods/username-password/react"
import { DEFAULT_MIN_PASSWORD_LENGTH } from "@convex-dev/auth/methods/username-password"
import { api } from "../convex/_generated/api"

function message(
  result: SignInWithUsernamePasswordResult | SignUpWithUsernamePasswordResult
) {
  if (result.status === "complete") return ""
  const issue = result.userError
  switch (issue.error) {
    case "USERNAME_TAKEN":
      return "That username is taken. Choose another or sign in."
    case "USERNAME_TOO_SHORT":
      return "Enter a username."
    case "USERNAME_TOO_LONG":
      return "Choose a shorter username."
    case "USERNAME_HAS_INVALID_CHARACTERS":
    case "USERNAME_HAS_SURROUNDING_WHITESPACE":
      return "Choose a different username."
    case "PASSWORD_TOO_SHORT":
      return "Use at least " + issue.minimumLength + " characters."
    case "PASSWORD_TOO_LONG":
      return "Use at most " + issue.maximumLength + " characters."
    case "PASSWORD_HAS_SURROUNDING_WHITESPACE":
      return "Remove spaces at the start or end of your password."
    case "PASSWORD_TOO_COMMON":
      return "That password is too common. Choose another."
    case "USER_NOT_FOUND":
    case "INVALID_CREDENTIALS":
      return "Check your username and password."
    case "RATE_LIMITED":
      return (
        "Try again in " + Math.ceil(issue.retryAfterMs / 1000) + " seconds."
      )
    case "OTHER_ERROR":
      return "Couldn’t connect. Check your connection and try again."
    default:
      issue satisfies never
      return "Try again."
  }
}

export function CommunityAccount({
  done,
}: {
  done: (username: string) => void
}) {
  const [creating, create] = useState(false)
  const [problem, warn] = useState("")
  const login = useSignInWithUsernamePassword(api.auth)
  const signup = useSignUpWithUsernamePassword(api.auth)
  const pending = login.pending || signup.pending
  return (
    <form
      className="community-account"
      onSubmit={async (e) => {
        e.preventDefault()
        if (pending) return
        const data = new FormData(e.currentTarget)
        const credentials = {
          username: String(data.get("username")).trim(),
          password: String(data.get("password")),
        }
        const result = await (creating ? signup.signUp : login.signIn)(
          credentials
        )
        if (result.status === "complete") done(credentials.username)
        else warn(message(result))
      }}
    >
      <p>
        {creating
          ? "Your username will appear on shared styles. Keep your password somewhere safe. There’s no email reset yet."
          : "Sign in to publish your styles and like other people’s work. Browsing and saving are open to everyone."}
      </p>
      <label>
        Username
        <input
          autoFocus
          required
          name="username"
          maxLength={100}
          autoComplete="username"
          spellCheck={false}
        />
      </label>
      <label>
        Password
        <input
          key={String(creating)}
          type="password"
          required
          name="password"
          autoComplete={creating ? "new-password" : "current-password"}
          minLength={creating ? DEFAULT_MIN_PASSWORD_LENGTH : undefined}
          placeholder={
            creating
              ? "At least " + DEFAULT_MIN_PASSWORD_LENGTH + " characters"
              : undefined
          }
        />
      </label>
      {problem && <p role="alert">{problem}</p>}
      <div className="row">
        <button
          type="button"
          onClick={() => {
            create(!creating)
            warn("")
          }}
          disabled={pending}
        >
          {creating ? "Sign in instead" : "Create account"}
        </button>
        <button type="submit" className="community-primary" disabled={pending}>
          {pending ? "Connecting…" : creating ? "Create account" : "Sign in"}
        </button>
      </div>
    </form>
  )
}
