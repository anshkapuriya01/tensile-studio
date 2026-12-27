import assert from "node:assert/strict"
import { test } from "node:test"
import { createRequire } from "node:module"
import { EventEmitter } from "node:events"
import { PassThrough } from "node:stream"
import childProcess from "node:child_process"

const require = createRequire(import.meta.url)
const roots = ["/Videos/First take", "/Videos/Second take"]

// Capture both sides of the CLI protocols without starting a real provider.
function start(t, provider, options = {}) {
  const child = Object.assign(new EventEmitter(), {
    stdin: new PassThrough(),
    stdout: new PassThrough(),
    stderr: new PassThrough(),
  })
  const requests = []
  const updates = []
  const spawn = t.mock.method(childProcess, "spawn", () => child)
  child.stdin.on("data", (line) => requests.push(JSON.parse(line)))
  const file = require.resolve("./providers.cjs")
  delete require.cache[file]
  const job = require(file).launch({
    provider,
    writableRoots: roots,
    prompt: "Edit these clips",
    update: (patch) => updates.push(patch),
    ...options,
  })
  t.after(() => {
    job.stop()
    delete require.cache[file]
  })
  const send = (event) => child.stdout.write(JSON.stringify(event) + "\n")
  if (provider === "codex") {
    send({ id: 1, result: {} })
    send({ id: 2, result: { thread: { id: "parent" } } })
  }
  return {
    args: spawn.mock.calls[0].arguments[1],
    job,
    send,
    updates,
    requests,
    workers: () => updates.findLast((u) => u.workers)?.workers,
  }
}

test("Codex scopes resumed edits and separates parallel workers from the parent", async (t) => {
  const { send, requests, workers, job, updates } = start(t, "codex", {
    session: "parent",
  })
  const { method, params } = requests.find((r) => r.id === 2)
  assert.equal(method, "thread/resume")
  assert.equal(params.sandbox, "workspace-write")
  assert.deepEqual(params.config.sandbox_workspace_write.writable_roots, roots)
  assert.equal(params.config.features.multi_agent_v2, true)
  const first = "private-thread-1",
    second = "private-thread-2"
  const event = (item) =>
    send({ method: "item/completed", params: { threadId: "parent", item } })
  event({
    type: "subAgentActivity",
    agentThreadId: first,
    agentPath: "/root/opening_titles",
    kind: "started",
  })
  event({
    type: "collabAgentToolCall",
    tool: "spawnAgent",
    status: "completed",
    receiverThreadIds: [second],
    prompt: "private instructions",
  })
  assert.deepEqual(
    workers().map((w) => w.status),
    ["running", "running"]
  )
  send({
    method: "item/started",
    params: {
      threadId: first,
      item: { type: "commandExecution", command: "ffmpeg private.mp4" },
    },
  })
  assert.equal(workers()[0].activity, "Running FFmpeg")
  send({
    method: "item/agentMessage/delta",
    params: { threadId: second, delta: "private response" },
  })
  event({
    type: "collabAgentToolCall",
    tool: "wait",
    agentsStates: {
      [first]: { status: "completed", message: "private output" },
      [second]: { status: "errored" },
    },
  })
  event({
    type: "collabAgentToolCall",
    tool: "closeAgent",
    agentsStates: { [first]: { status: "shutdown" } },
  })
  event({ type: "subAgentActivity", agentThreadId: second, kind: "completed" })
  event({ type: "agentMessage", text: "One edit complete" })
  send({
    method: "turn/completed",
    params: { threadId: "parent", turn: { status: "completed" } },
  })
  assert.equal((await job.result).text, "One edit complete")
  assert.deepEqual(
    workers().map((w) => [w.label, w.status]),
    [
      ["Opening titles", "completed"],
      ["Agent 2", "failed"],
    ]
  )
  assert.doesNotMatch(JSON.stringify(updates), /private/)
})

test("Claude distinguishes a background launch receipt from completion and ignores child replies", async (t) => {
  const { args, send, workers, job, updates } = start(t, "claude")
  assert.deepEqual(
    args.slice(args.indexOf("--add-dir") + 1, args.indexOf("--verbose")),
    roots
  )
  assert.ok(JSON.parse(args[args.indexOf("--agents") + 1])["chop-editor"])
  const block = { type: "tool_use", id: "worker1", name: "Agent" }
  send({ type: "stream_event", event: { content_block: block } })
  send({
    type: "assistant",
    session_id: "parent",
    message: {
      content: [
        {
          ...block,
          input: {
            description: "Opening",
            prompt: "private notes",
            run_in_background: true,
          },
        },
        {
          ...block,
          id: "worker2",
          name: "Task",
          input: { description: "Closing" },
        },
      ],
    },
  })
  send({
    type: "system",
    subtype: "task_started",
    tool_use_id: "worker1",
    task_id: "bg",
  })
  send({
    type: "user",
    message: {
      content: [
        { type: "tool_result", tool_use_id: "worker1" },
        { type: "tool_result", tool_use_id: "worker2", is_error: true },
      ],
    },
  })
  send({
    type: "assistant",
    session_id: "private session",
    parent_tool_use_id: "worker1",
    message: {
      model: "private model",
      content: [
        { type: "text", text: "private reply" },
        {
          type: "tool_use",
          name: "Read",
          input: { file_path: "private/index.html" },
        },
      ],
    },
  })
  assert.deepEqual(
    workers().map((w) => w.status),
    ["running", "failed"]
  )
  assert.equal(workers()[0].activity, "Reading the composition")
  send({
    type: "system",
    subtype: "task_notification",
    task_id: "bg",
    status: "completed",
  })
  send({ type: "result", subtype: "success", result: "Done" })
  assert.deepEqual(await job.result, { session: "parent", text: "Done" })
  assert.deepEqual(
    workers().map((w) => [w.label, w.status]),
    [
      ["Opening", "completed"],
      ["Closing", "failed"],
    ]
  )
  assert.doesNotMatch(JSON.stringify(updates), /private/)
})

test("Codex keeps ask mode read-only and stops active workers with the parent", async (t) => {
  const { send, job, workers, requests } = start(t, "codex", { mode: "ask" })
  const { params } = requests.find((r) => r.id === 2)
  assert.equal(params.sandbox, "read-only")
  assert.deepEqual(params.config.sandbox_workspace_write.writable_roots, [])
  send({
    method: "item/completed",
    params: {
      threadId: "parent",
      item: {
        type: "collabAgentToolCall",
        tool: "wait",
        agentsStates: {
          a: { status: "completed" },
          b: { status: "pendingInit" },
          c: { status: "running" },
        },
      },
    },
  })
  job.stop()
  assert.equal((await job.result).error, "Stopped")
  assert.deepEqual(
    workers().map((w) => w.status),
    ["completed", "stopped", "stopped"]
  )
})

test("Claude keeps manual approval for ask mode without extra directories", (t) => {
  const { args } = start(t, "claude", { mode: "ask" })
  assert.equal(args[args.indexOf("--permission-mode") + 1], "manual")
  assert.ok(!args.includes("--add-dir"))
})

test("steers preserve the visible prefix and split cumulative completions only once", async (t) => {
  const { send, job, requests, updates } = start(t, "codex")
  send({ id: 3, result: { turn: { id: "running" } } })
  const delta = (delta) =>
    send({
      method: "item/agentMessage/delta",
      params: { threadId: "parent", itemId: "reply", delta },
    })
  const accept = () =>
    send({ id: requests.at(-1).id, result: { turnId: "running" } })
  delta("Before")
  const first = job.steer("First")
  delta(" during")
  accept()
  assert.deepEqual(await first, { before: "Before" })
  assert.equal(updates.at(-1).text, " during")
  const second = job.steer("Second")
  accept()
  assert.deepEqual(await second, { before: " during" })
  delta(" after")
  send({
    method: "item/completed",
    params: {
      threadId: "parent",
      item: { type: "agentMessage", id: "reply", text: "Before during after" },
    },
  })
  send({
    method: "turn/completed",
    params: { threadId: "parent", turn: { status: "completed" } },
  })
  assert.equal((await job.result).text, " after")
})

test("usage indicators handle missing plan data and ignore child contexts", (t) => {
  const { send, updates } = start(t, "codex")
  send({ id: 90, error: { message: "Unavailable" } })
  send({
    method: "thread/tokenUsage/updated",
    params: { threadId: "child", tokenUsage: { last: { totalTokens: 35 } } },
  })
  send({
    method: "thread/tokenUsage/updated",
    params: {
      threadId: "parent",
      tokenUsage: { last: { totalTokens: 2100 }, modelContextWindow: 12000 },
    },
  })
  send({
    method: "account/rateLimits/updated",
    params: {
      rateLimits: { primary: { usedPercent: 14, windowDurationMins: 300 } },
    },
  })
  assert.deepEqual(
    updates.filter((u) => u.tokens),
    [{ tokens: 2100, contextSize: 12000 }]
  )
  assert.deepEqual(updates.at(-1).limits, [
    { label: "5h", used: 14, resetsAt: undefined },
  ])
})
test("Claude usage includes cached context and reported quota", (t) => {
  const { send, updates } = start(t, "claude")
  send({
    type: "assistant",
    message: {
      content: [],
      usage: {
        input_tokens: 100,
        cache_read_input_tokens: 900,
        output_tokens: 10,
      },
    },
  })
  send({
    type: "rate_limit_event",
    rate_limit_info: { utilization: 0.4, rateLimitType: "seven_day" },
  })
  assert.equal(updates.find((u) => u.tokens).tokens, 1010)
  assert.deepEqual(updates.at(-1).limits, [
    { label: "Weekly", used: 40, resetsAt: undefined },
  ])
  send({
    type: "rate_limit_event",
    rate_limit_info: {
      status: "rejected",
      rateLimitType: "five_hour",
      resetsAt: 1798152600,
    },
  })
  assert.deepEqual(updates.at(-1).limits, [
    { label: "5h", used: 100, resetsAt: 1798152600000 },
  ])
  // Well below a limit, only the list of windows carries percentages.
  send({
    type: "rate_limit_event",
    rate_limit_info: {
      status: "allowed",
      rateLimitType: "five_hour",
      resetsAt: 1798241400,
      unifiedWindows: {
        seven_day: { utilization: 0.29, resetsAt: 1798531200 },
        five_hour: { utilization: 0.05, resetsAt: 1798241400 },
      },
    },
  })
  assert.deepEqual(updates.at(-1).limits, [
    { label: "5h", used: 5, resetsAt: 1798241400000 },
    { label: "Weekly", used: 29, resetsAt: 1798531200000 },
  ])
  const count = updates.length
  send({ type: "rate_limit_event", rate_limit_info: { status: "allowed" } })
  assert.equal(updates.length, count)
})

test("each permission mode maps to the matching CLI settings", (t) => {
  const claude = (mode) => {
    const { args } = start(t, "claude", { mode })
    t.mock.restoreAll()
    return args[args.indexOf("--permission-mode") + 1]
  }
  assert.deepEqual(["ask", "edit", "quiet", "auto", "full"].map(claude), [
    "manual",
    "acceptEdits",
    "acceptEdits",
    "auto",
    "bypassPermissions",
  ])
  const codex = (mode) => {
    const { requests } = start(t, "codex", { mode })
    t.mock.restoreAll()
    const { params } = requests.find((r) => r.id === 2)
    return [params.sandbox, params.approvalPolicy, params.approvalsReviewer]
  }
  assert.deepEqual(codex("edit"), ["workspace-write", "on-request", "user"])
  assert.deepEqual(codex("quiet"), ["workspace-write", "never", "user"])
  assert.deepEqual(codex("auto"), [
    "workspace-write",
    "on-request",
    "auto_review",
  ])
  assert.deepEqual(codex("full"), ["danger-full-access", "never", "user"])
})

test("Claude keeps accepting edits when automatic review is unavailable", (t) => {
  const { send, requests } = start(t, "claude", { mode: "auto" })
  const init = { type: "system", subtype: "init", model: "test" }
  // The CLI reports the requested mode first, then the one it settled on.
  send({ ...init, permissionMode: "auto" })
  const status = { type: "system", subtype: "status" }
  send({ ...status, permissionMode: "default" })
  send({ ...status, permissionMode: "acceptEdits" })
  const changes = requests.filter((r) => r.type === "control_request")
  assert.deepEqual(
    changes.map((r) => r.request),
    [{ subtype: "set_permission_mode", mode: "acceptEdits" }]
  )
})

test("allowing a command for the thread returns its rules once", (t) => {
  const { args, send, job, updates, requests } = start(t, "claude", {
    mode: "auto",
    allowed: ["Bash(ffprobe *)"],
  })
  assert.equal(args[args.indexOf("--allowedTools") + 1], "Bash(ffprobe *)")
  const ask = (permission_suggestions, tool_name = "Bash") => {
    send({
      type: "control_request",
      request_id: "1",
      request: {
        subtype: "can_use_tool",
        tool_name,
        input: {},
        permission_suggestions,
      },
    })
    return updates.at(-1)
  }
  const rule = {
    type: "addRules",
    behavior: "allow",
    rules: [{ toolName: "Bash", ruleContent: "python3 -" }],
  }
  const { rules, requestId } = ask([{ ...rule, destination: "localSettings" }])
  assert.deepEqual(rules, ["Bash(python3 -)"])
  assert.deepEqual(job.answer(requestId, "thread"), rules)
  // Never write to the user's own Claude settings.
  assert.deepEqual(requests.at(-1).response.response.updatedPermissions, [
    { ...rule, destination: "session" },
  ])
  // A mode change or an unexplained command can only be allowed once.
  for (const suggested of [[{ type: "setMode", mode: "auto" }], undefined]) {
    const next = ask(suggested)
    assert.equal(next.rules, undefined)
    const count = requests.length
    job.answer(next.requestId, "thread")
    assert.equal(requests.length, count)
    assert.equal(job.answer(next.requestId, true), undefined)
    const { behavior, updatedPermissions } = requests.at(-1).response.response
    assert.equal(behavior, "allow")
    assert.equal(updatedPermissions, undefined)
  }
})

test("Claude takes messages mid-turn and waits for ones it reads late", async (t) => {
  const { send, job, requests, updates } = start(t, "claude")
  const lifecycle = (state, id = requests.at(-1).uuid) =>
    send({ type: "command_lifecycle", command_uuid: id, state })
  const event = (event) => send({ type: "stream_event", event })
  const say = (text) =>
    send({ type: "assistant", message: { content: [{ type: "text", text }] } })
  const steer = async (text) => {
    const sent = job.steer(text)
    await new Promise(setImmediate)
    assert.equal(requests.at(-1).message.content, text)
    assert.equal(requests.at(-1).priority, "next")
    return sent
  }
  lifecycle("started")
  send({ type: "system", subtype: "init", model: "test" })
  say("Checking the clips.")
  // Finished text stays above the message.
  const first = steer("Use the second take")
  await new Promise(setImmediate)
  lifecycle("queued")
  assert.deepEqual(await first, { before: "Checking the clips." })
  lifecycle("started")
  event({ type: "message_start" })
  event({ type: "content_block_start", content_block: { type: "text" } })
  event({
    type: "content_block_delta",
    delta: { type: "text_delta", text: "Do" },
  })
  // A reply still being written stays whole, and its result is not the end.
  const second = steer("Add captions")
  await new Promise(setImmediate)
  lifecycle("queued")
  assert.deepEqual(await second, { before: "" })
  say("Done.")
  send({ type: "result", subtype: "success", result: "Done." })
  lifecycle("started")
  say("Captions added.")
  assert.equal(updates.at(-1).text, "Done.\n\nCaptions added.")
  send({
    type: "result",
    subtype: "success",
    result: "Captions added.",
    session_id: "parent",
  })
  assert.deepEqual(await job.result, {
    text: "Done.\n\nCaptions added.",
    session: "parent",
  })
})

test("Claude versions that can't confirm a message leave it with the user", async (t) => {
  const { send, job, requests } = start(t, "claude")
  send({ type: "system", subtype: "init", model: "test" })
  const count = requests.length
  assert.equal(await job.steer("Hello"), false)
  assert.equal(requests.length, count)
  // A message Claude refuses is not lost, and the finished reply is kept.
  const other = start((t.mock.restoreAll(), t), "claude")
  const [{ uuid }] = other.requests
  other.send({
    type: "command_lifecycle",
    command_uuid: uuid,
    state: "started",
  })
  other.send({ type: "system", subtype: "init", model: "test" })
  const steer = other.job.steer("Too late")
  await new Promise(setImmediate)
  other.send({ type: "result", subtype: "success", result: "Finished" })
  other.send({
    type: "command_lifecycle",
    command_uuid: other.requests.at(-1).uuid,
    state: "discarded",
  })
  assert.equal(await steer, false)
  assert.equal((await other.job.result).text, "Finished")
})
