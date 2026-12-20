// Runs the plugin of OpenCode that `kioku admin hookup opencode` shows, with a fake `ctx` that keeps the hooks that the
// plugin registers, and calls them as OpenCode would: node plugin_harness.mjs <plugin> <folder> <session>...
// The calls go one after the other, or all at once when HARNESS_PARALLEL is 1. When HARNESS_NO_SYSTEM is 1 the event has no
// `system` list (it has one text that was there before the plugin), so that pushing the text fails inside the plugin.
// When HARNESS_BARE is 1 the fake `ctx` has no `tool` and no `event`, and when HARNESS_THROWING is 1 their registration
// throws, as in a version of OpenCode that does not have them.
// When HARNESS_STEPS is a JSON list, the steps run in order instead of the sessions: {"context": <session>},
// {"tool": <event>}, {"event": <event>}, {"compacting": <session>} and {"wait": <ms>}. A plugin that
// exports `KiokuPlugin` is the plugin of OpenCode 1.x, and the same steps call its hooks. It prints one line of JSON.
import { pathToFileURL } from "node:url"

const [, , plugin, dir, ...sessions] = process.argv
const mod = await import(pathToFileURL(plugin).href)
const v1 = typeof mod.KiokuPlugin === "function"
const hooks = {}
const shellHooks = {}
const toolHooks = {}
const queue = []
let wake = null
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const out = {
  id: v1 ? "v1" : mod.default && mod.default.id,
  setup_error: null,
  registered: [],
  shell_registered: [],
  tool_registered: [],
  event_types: null,
  calls: [],
  steps: [],
}
const events = (options) => {
  out.event_types = options?.types ?? []
  return {
    [Symbol.asyncIterator]() {
      return {
        next: async () => {
          while (queue.length === 0) await new Promise((resolve) => (wake = resolve))
          return { done: false, value: queue.shift() }
        },
      }
    },
  }
}
const refused = () => {
  throw new Error("not in this version")
}
const ctx = {
  location: { directory: dir },
  session: {
    hook: async (name, fn) => {
      hooks[name] = fn
    },
  },
  shell: {
    hook: async (name, fn) => {
      shellHooks[name] = fn
    },
  },
}
if (process.env.HARNESS_BARE !== "1") {
  const throwing = process.env.HARNESS_THROWING === "1"
  ctx.tool = {
    hook: throwing
      ? refused
      : async (name, fn) => {
          toolHooks[name] = fn
        },
  }
  ctx.event = { subscribe: throwing ? refused : events }
}
try {
  if (v1) {
    Object.assign(hooks, await mod.KiokuPlugin({ directory: dir }))
  } else {
    await mod.default.setup(ctx)
  }
} catch (e) {
  out.setup_error = String(e)
}
out.registered = Object.keys(hooks)
out.shell_registered = Object.keys(shellHooks)
out.tool_registered = Object.keys(toolHooks)
// When HARNESS_SHELL_ENV is a JSON object, the hook of the shell is called with an event that has it as its environment
// (and the session of HARNESS_SHELL_SESSION when it is given), and `shell_env` is what the environment is afterwards.
if (process.env.HARNESS_SHELL_ENV) {
  const env = JSON.parse(process.env.HARNESS_SHELL_ENV)
  const sid = process.env.HARNESS_SHELL_SESSION
  if (v1 && hooks["shell.env"]) {
    const output = { env }
    await hooks["shell.env"](sid === undefined ? { cwd: dir } : { cwd: dir, sessionID: sid }, output)
    out.shell_env = output.env
  } else if (shellHooks["create.before"]) {
    const event = { command: "kioku health", cwd: dir, env }
    if (sid !== undefined) event.sessionID = sid
    await shellHooks["create.before"](event)
    out.shell_env = event.env
  }
}
const context = async (sid) => {
  const seed = { type: "text", text: "already here" }
  if (v1) {
    const output = { system: ["already here"] }
    await hooks["experimental.chat.system.transform"]({ sessionID: sid, model: {} }, output)
    return output.system.map((text) => ({ type: "text", text }))
  }
  const event = process.env.HARNESS_NO_SYSTEM === "1" ? { sessionID: sid } : { sessionID: sid, system: [seed] }
  await hooks.context(event)
  return event.system
}
const one = async (sid, i) => {
  const started = Date.now()
  try {
    const system = await context(sid)
    out.calls[i] = { sid, system, ms: Date.now() - started }
  } catch (e) {
    out.calls[i] = { sid, threw: String(e), ms: Date.now() - started }
  }
}
const step = async (item) => {
  if (item.context !== undefined) {
    out.steps.push({ sid: item.context, system: await context(item.context) })
  } else if (item.tool !== undefined) {
    if (v1) {
      await hooks["tool.execute.after"](item.tool, { title: "", output: "", metadata: {} })
    } else if (toolHooks["execute.after"]) {
      await toolHooks["execute.after"](item.tool)
    }
  } else if (item.event !== undefined) {
    if (v1) {
      await hooks.event({ event: item.event })
    } else {
      queue.push(item.event)
      if (wake) wake()
      await sleep(20)
    }
  } else if (item.compacting !== undefined) {
    await hooks["experimental.session.compacting"]({ sessionID: item.compacting }, { context: [] })
  } else if (item.wait !== undefined) {
    await sleep(item.wait)
  }
}
if (process.env.HARNESS_STEPS) {
  for (const item of JSON.parse(process.env.HARNESS_STEPS)) {
    try {
      await step(item)
    } catch (e) {
      out.steps.push({ threw: String(e) })
    }
  }
} else if (process.env.HARNESS_PARALLEL === "1") {
  await Promise.all(sessions.map(one))
} else {
  for (let i = 0; i < sessions.length; i++) {
    await one(sessions[i], i)
  }
}
process.stdout.write(JSON.stringify(out) + "\n", () => process.exit(0))
