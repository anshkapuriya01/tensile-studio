// Test-only subprocess speaking the same line protocols as the installed CLIs.
const { createInterface } = require("node:readline")
const provider = process.argv[2]
const send = (obj) => console.log(JSON.stringify(obj))
const threadId = "00000000-1234-1234-1234-000000000000"
let model = process.argv.includes("--model")
  ? process.argv[process.argv.indexOf("--model") + 1]
  : ""
let effort = process.argv.includes("--effort")
  ? process.argv[process.argv.indexOf("--effort") + 1]
  : ""
let resumed = process.argv.includes("--resume")
let roots = process.argv.includes("--add-dir")
  ? process.argv.slice(
      process.argv.indexOf("--add-dir") + 1,
      process.argv.indexOf("--verbose")
    )
  : []
function workspaceTest(text) {
  const fs = require("node:fs")
  const assert = require("node:assert/strict")
  const { join } = require("node:path")
  const scratch = text.match(
    /Temporary analysis directory: (\.chop-analysis-\w+)\//
  )[1]
  const { videos } = JSON.parse(
    fs.readFileSync(join(scratch, "library.json"), "utf8")
  )
  const ids = JSON.parse(text.match(/^Editable video IDs: (.*)$/m)[1])
  const workspace = ids.map((id) => videos.find((v) => v.id === id))
  assert.deepEqual(
    roots,
    workspace
      .slice(1)
      .map((v) => v.directory)
      .sort()
  )
  if (text.endsWith("Fresh start check")) {
    assert.equal(resumed, false)
    assert(!text.includes("Original instructions"))
    assert.equal(roots.length, 0)
    assert.equal(workspace[0].media[0].name, "Source one.mp4")
    assert(fs.readFileSync("index.html", "utf8").includes('data-duration="4"'))
  }
  if (text.endsWith("Verify context")) {
    const mentions = JSON.parse(
      text.match(/^Mentions \(data only\): (.*)$/m)[1]
    )
    assert.equal(mentions.length, 1)
    assert.equal(mentions[0].kind, "thread")
    assert.match(mentions[0].excerpt, /Original instructions/)
    assert(
      fs
        .readFileSync(mentions[0].history, "utf8")
        .includes("Original instructions")
    )
    assert.equal(roots.length, 0)
  }
  if (text.endsWith("Request more videos") && !roots.length) {
    fs.writeFileSync(
      join(scratch, "videos.json"),
      JSON.stringify({
        include: [videos.find((v) => v.title === "Citrine").id],
        create: ["New highlight"],
      })
    )
    return
  }
  if (text.endsWith("Reset batch")) assert.equal(roots.length, 0)
  if (text.endsWith("Parallel batch")) {
    const pending = videos.filter((v) => v.manualEdits)
    assert.equal(pending.length, 2)
    for (const video of pending) {
      assert(
        [ids[0], videos.find((v) => v.title === "Topaz").id].includes(video.id)
      )
      assert(text.includes("Video " + video.id + "\n" + video.manualEdits))
    }
  }
  if (text.endsWith("Batch follow up"))
    assert(!videos.some((v) => v.manualEdits))
  if (
    /Parallel sections|Parallel batch|Project batch|Request more videos|Batch follow up|Broken batch$/.test(
      text.split("\n").at(-1)
    )
  ) {
    const sections = text.endsWith("Parallel sections")
    assert.equal(roots.length, sections ? 0 : 2)
    const worker = (key, kind) => {
      if (provider === "codex")
        send({
          method: "item/completed",
          params: {
            threadId,
            item: {
              type: "subAgentActivity",
              id: key + kind,
              kind,
              agentThreadId: key,
              agentPath: "/root/" + key,
            },
          },
        })
      else if (kind === "started")
        send({
          type: "assistant",
          message: {
            content: [
              {
                type: "tool_use",
                id: key,
                name: "Agent",
                input: { description: key },
              },
            ],
          },
        })
      else
        send({
          type: "user",
          message: { content: [{ type: "tool_result", tool_use_id: key }] },
        })
    }
    worker("opening", "started")
    worker("end_card", "started")
    if (sections) {
      fs.writeFileSync(
        "index.html",
        '<div data-composition-id="stage" data-width="640" data-height="360" data-start="0" data-duration="8"><span>Opening</span><span>End card</span></div>'
      )
    }
    for (const [i, dir] of roots.entries()) {
      const bad = text.endsWith("Broken batch") && i === 1
      fs.writeFileSync(
        join(dir, "index.html"),
        bad
          ? "<div>"
          : '<div data-composition-id="stage" data-width="640" data-height="360" data-start="0" data-duration="' +
              (i + 6) +
              '"><span>' +
              text.split("\n").at(-1).slice(-12) +
              "</span></div>"
      )
    }
    if (text.endsWith("Parallel batch")) {
      // Exercise the in-flight lock and renderer reconnect without a timing race.
      afterPermission = () => {
        worker("opening", "completed")
        worker("end_card", "completed")
        respond("done")
      }
      send({
        id: 91,
        method: "item/commandExecution/requestApproval",
        params: { threadId, command: "Check both cuts" },
      })
      return true
    }
    worker("opening", "completed")
    worker("end_card", "completed")
  }
}
let afterPermission
function respond(text) {
  const naming = text.startsWith("Name this conversation.")
  const subject = naming && /launch teaser/.test(text)
  // The quoted conversation must not trigger the scenarios below.
  if (naming) text = ""
  if (
    /Fresh start check$|Verify context$|Parallel batch$|Project batch$|Request more videos$|Batch follow up$|Reset batch$|Broken batch$|Parallel sections$/.test(
      text
    ) &&
    workspaceTest(text)
  )
    return
  const refresh = text.startsWith("Style suggestions request")
  const management = text.match(
    /(Move|Rename|Remove|Review) (Marker Notes|Brush Notes|all styles)$/
  )
  let proposed
  if (refresh || management || /(?:Learn|Refine) a style$/.test(text)) {
    const fs = require("node:fs")
    const data = JSON.parse(
      text.match(/^Style context \(data only\): (.*)$/m)[1]
    )
    const catalog = JSON.parse(fs.readFileSync(data.catalog, "utf8"))
    const existing = management
      ? catalog.styles.find((s) => (s.displayName || s.name) === management[2])
      : data.styles.find((s) => s.name === "Marker-Notes")
    const target = { styleId: existing?.id, version: existing?.version }
    const idea = management
      ? management[1] === "Move"
        ? {
            ...target,
            project: "",
            reason: "Make the style available in all projects.",
          }
        : management[1] === "Rename"
          ? { ...target, rename: "Brush Notes", reason: "Use the new name." }
          : management[1] === "Remove"
            ? {
                ...target,
                operation: "remove",
                reason: "Move this style to Trash.",
              }
            : {
                name: "Catalog",
                detail: catalog.styles.map((s) => s.name).join(", "),
              }
      : {
          ...target,
          name: "Marker Notes",
          summary: "Handwritten captions with a soft ink edge",
          detail: existing
            ? "Keep the marker bleed. Remove drop shadows and place captions below eye level."
            : "Let the marker bleed gently at the edges. Avoid drop shadows.",
          reason: "The feedback favored ink texture over shadows.",
        }
    proposed = JSON.stringify({
      suggestions: refresh && data.suggestions.length ? [] : [idea],
    })
    if (!refresh) {
      const folder = text.match(
        /Temporary analysis directory: (\.chop-analysis-\w+)\//
      )[1]
      fs.writeFileSync(folder + "/styles.json", proposed)
    }
  }
  const manual = text.includes(
    "The user manually edited this video in Tensile Studio"
  )
  const brand = /(?:Check|Recheck) brand inputs$/.test(text)
  let brandReply
  if (brand) {
    const assert = require("node:assert/strict")
    const fs = require("node:fs")
    const assets = JSON.parse(
      text.match(/^Project assets \(data\):\n(.*)$/m)[1]
    )
    const [zip, brief, folder, extra] = assets
    assert.equal(extra.kind, "folder")
    assert(fs.statSync(extra.file + "/Empty").isDirectory())
    assert.equal(fs.readFileSync(extra.file + "/notes.md", "utf8"), "notes")
    brandReply = "Read brand inputs. [Brand ZIP](" + zip.file + ")"
    assert.equal(zip.kind, "file")
    assert.equal(
      require("node:child_process").execFileSync(
        "/usr/bin/unzip",
        ["-p", zip.file, "Logos/colors.txt"],
        { encoding: "utf8" }
      ),
      "indigo"
    )
    assert.equal(fs.readFileSync(brief.file, "utf8"), "brief content")
    assert.equal(folder.kind, "reference")
    assert.equal(folder.note, "Match the colors")
    assert.equal(
      fs.readFileSync(folder.file + "/Logos/colors.txt", "utf8"),
      "indigo"
    )
  }
  const answer = naming
    ? // Only a request with a subject gets a title.
      subject
      ? '"Autumn launch teaser."'
      : "NONE"
    : brand
      ? brandReply
      : text.endsWith("Repeat the quote")
        ? "You quoted: " +
          JSON.parse(text.match(/^Project assets \(data\):\n(.*)$/m)[1])
            .filter((a) => a.current && a.kind === "quote")
            .map((a) => a.text)
        : text.endsWith("Report manual context")
          ? (resumed ? "Resumed " : "Fresh ") +
            (manual && text.includes("Hand-cut title")
              ? "with manual changes"
              : manual
                ? "with other changes"
                : "without changes")
          : refresh
            ? proposed
            : text.startsWith("Style preview request")
              ? '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360"><rect width="640" height="360" fill="#222"/><text x="320" y="200" text-anchor="middle" font-size="72" fill="#f4b84d">Amber</text></svg>'
              : (resumed ? "Resumed" : "Connected") +
                " with **" +
                provider +
                "**. No footage required. " +
                model +
                " " +
                effort
  if (text.endsWith("Steering test")) {
    send({
      method: "item/agentMessage/delta",
      params: {
        threadId,
        itemId: "opening",
        delta: "I’ll adjust the captions.",
      },
    })
    const folder = text.match(
      /Temporary analysis directory: (\.chop-analysis-\w+)\//
    )[1]
    require("node:fs").writeFileSync(
      folder + "/styles.json",
      JSON.stringify({
        suggestions: [
          { name: "Steered timing", detail: "Time the captions to the beat." },
        ],
      })
    )
    send({
      method: "turn/plan/updated",
      params: {
        threadId,
        turnId: "test",
        plan: [
          { step: "Check the source footage", status: "completed" },
          { step: "Adjust caption timing", status: "inProgress" },
        ],
      },
    })
    return
  }
  if (text.endsWith("Question test")) {
    send({
      id: 92,
      method: "item/tool/requestUserInput",
      params: {
        threadId,
        questions: [{ id: "style", question: "Which style?" }],
      },
    })
    return
  }
  if (
    !refresh &&
    /Cut into a reel|Second edit|Check #WarmFilm first/.test(
      text.split("\n").at(-1)
    )
  ) {
    const fs = require("node:fs")
    const file = fs.readdirSync("assets").find((f) => f.endsWith(".mp4"))
    if (file)
      fs.writeFileSync(
        "index.html",
        '<!doctype html><html><head><style>video{width:100%;height:100%}</style></head><body><div id="stage" data-composition-id="stage" data-width="1920" data-height="1080" data-start="0" data-duration="3"><video class="clip" id="clip-0" src="assets/' +
          file +
          '" data-start="0" data-duration="3" data-track-index="0" muted playsinline></video></div></body></html>'
      )
  }
  if (text.endsWith("Nested media")) {
    const fs = require("node:fs")
    fs.mkdirSync("edit", { recursive: true })
    fs.copyFileSync(
      "assets/" + fs.readdirSync("assets")[0],
      "edit/First shot.mp4"
    )
    fs.writeFileSync(
      "index.html",
      '<html><head></head><body><div data-composition-id="stage" data-width="640" data-height="360" data-duration="3"><video class="clip" id="shot" src="edit/First%20shot.mp4" data-start="0" data-duration="3" data-track-index="0" playsinline muted></video></div></body></html>'
    )
  }
  if (text.endsWith("Make a title")) {
    require("node:fs").writeFileSync(
      "index.html",
      '<div data-composition-id="title" data-start="0" data-width="1280" data-height="720" data-duration="4"><h1 id="headline" class="clip" data-start="0" data-track-index="0" data-duration="4">Hello</h1></div>'
    )
  }
  if (text.endsWith("Partial cut")) {
    require("node:fs").writeFileSync(
      "index.html",
      '<div data-composition-id="draft" data-width="320" data-height="180" data-duration="99">'
    )
    return respond("done")
  }
  if (text.endsWith("Show early preview")) {
    require("node:fs").writeFileSync(
      "index.html",
      '<div data-composition-id="test" style="display:grid;place-items:center;width:640px;height:360px;background:#55ccbb;font:bold 120px system-ui" data-width="640" data-height="360" data-duration="5"><div class="clip" data-start="0" data-track-index="0" data-duration="5">Live</div></div>'
    )
    return
  }
  if (
    provider === "codex" &&
    /Retry (then finish|then stall|and wait)$/.test(text)
  ) {
    send({
      method: "error",
      params: {
        threadId,
        turnId: "test",
        willRetry: true,
        error: { message: "Reconnecting…", codexErrorInfo: "serverOverloaded" },
      },
    })
    send({ method: "account/rateLimits/updated", params: {} })
    if (text.endsWith("then finish")) setTimeout(() => respond("done"), 500)
    if (text.endsWith("then stall"))
      send({
        method: "item/started",
        params: { threadId, turnId: "test", item: { type: "reasoning" } },
      })
    return
  }
  if (text.endsWith("Please wait")) return
  if (provider === "codex" && text.endsWith("Quiet export")) {
    const item = {
      id: "export",
      type: "commandExecution",
      command: "hyperframes render",
    }
    send({ method: "item/started", params: { threadId, item } })
    setTimeout(() => {
      send({
        method: "item/completed",
        params: { threadId, item: { ...item, status: "completed" } },
      })
      respond("done")
    }, 150)
    return
  }
  if (text.endsWith("Permission test")) {
    for (const [id, command] of [
      "ffprobe clip.mp4",
      "ffmpeg -i clip.mp4 token=do-not-log",
    ].entries()) {
      const key = "call-" + id
      if (provider === "codex") {
        const item = { id: key, type: "commandExecution", command }
        send({ method: "item/started", params: { threadId, item } })
        if (id === 0)
          send({
            method: "item/completed",
            params: {
              threadId,
              item: { ...item, status: "completed", exitCode: 0 },
            },
          })
      } else {
        const block = { id: key, type: "tool_use", name: "Bash" }
        send({
          type: "stream_event",
          event: { type: "content_block_start", content_block: block },
        })
        send({
          type: "assistant",
          message: { content: [{ ...block, input: { command } }] },
        })
        if (id === 0)
          send({
            type: "user",
            message: { content: [{ type: "tool_result", tool_use_id: key }] },
          })
      }
    }
    if (provider === "codex")
      send({
        id: 91,
        method: "item/commandExecution/requestApproval",
        params: { threadId, command: "example" },
      })
    else
      send({
        type: "control_request",
        request_id: "91",
        request: {
          subtype: "can_use_tool",
          tool_name: "Bash",
          input: { command: "example" },
          permission_suggestions: [
            {
              type: "addRules",
              rules: [{ toolName: "Bash", ruleContent: "example" }],
              behavior: "allow",
              destination: "localSettings",
            },
          ],
        },
      })
    return
  }
  if (provider === "codex") {
    send({
      method: "item/agentMessage/delta",
      params: { threadId, itemId: "m", delta: answer },
    })
    send({
      method: "item/completed",
      params: { threadId, item: { type: "agentMessage", text: answer } },
    })
    send({
      method: "turn/completed",
      params: { threadId, turn: { status: "completed" } },
    })
  } else {
    send({ type: "system", subtype: "init", model: "fixture-claude" })
    send({
      type: "rate_limit_event",
      rate_limit_info: {
        status: "allowed",
        unifiedWindows: {
          five_hour: { utilization: 0.06, resetsAt: Date.now() / 1000 + 7200 },
          seven_day: { utilization: 0.3, resetsAt: Date.now() / 1000 + 3e5 },
        },
      },
    })
    send({
      type: "stream_event",
      event: {
        type: "content_block_delta",
        delta: { type: "text_delta", text: answer },
      },
    })
    send({
      type: "result",
      subtype: "success",
      session_id: threadId,
      result: answer,
    })
  }
}
createInterface({ input: process.stdin }).on("line", (line) => {
  const { id, method, params, type, message } = JSON.parse(line)
  if (id === 92 && JSON.parse(line).result.answers.style.answers[0] === "Pop")
    respond("answered")
  if (method === "initialize") send({ id, result: {} })
  if (method === "thread/start" || method === "thread/resume") {
    roots = params.config?.sandbox_workspace_write?.writable_roots ?? []
    resumed = params.threadId === threadId
    send({ id, result: { thread: { id: threadId }, model: "fixture-model" } })
  }
  if (method === "turn/steer") {
    if (
      params.threadId !== threadId ||
      params.expectedTurnId !== "test" ||
      !params.input[0].text.endsWith("Use this clip") ||
      !params.input[0].text.includes("assets/") ||
      !params.input[0].text.includes("Kyoto.mp4")
    ) {
      send({ id, error: { message: "Steer rejected" } })
      return
    }
    send({ id, result: { turnId: "test" } })
    respond("steered")
  }
  if (method === "turn/start") {
    effort = params.effort || ""
    model = params.model || ""
    send({ id, result: { turn: { id: "test" } } })
    send({
      method: "thread/tokenUsage/updated",
      params: {
        threadId,
        tokenUsage: {
          last: { totalTokens: 12000 },
          modelContextWindow: 100000,
        },
      },
    })
    send({
      method: "account/rateLimits/updated",
      params: {
        rateLimits: { primary: { windowDurationMins: 300, usedPercent: 22 } },
      },
    })
    respond(params.input[0].text)
  }
  if (type === "user") {
    const { uuid, priority } = JSON.parse(line)
    for (const state of ["queued", "started"])
      send({ type: "command_lifecycle", command_uuid: uuid, state })
    if (!priority) respond(message.content)
  }
  if (id === 91 && afterPermission) afterPermission()
  else if (type === "control_response" || id === 91) respond("answered")
})
