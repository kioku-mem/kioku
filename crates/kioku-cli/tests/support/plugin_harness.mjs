// Runs the plugin of OpenCode that `kioku admin hookup opencode` shows, with a fake `ctx` that keeps the hook `context`
// that the plugin registers, and calls it as OpenCode would: node plugin_harness.mjs <plugin> <folder> <session>...
// The calls go one after the other, or all at once when HARNESS_PARALLEL is 1. When HARNESS_NO_SYSTEM is 1 the event has no
// `system` list (it has one text that was there before the plugin), so that pushing the text fails inside the plugin. It prints one line of JSON.
import { pathToFileURL } from "node:url"

const [, , plugin, dir, ...sessions] = process.argv
const mod = await import(pathToFileURL(plugin).href)
const hooks = {}
const ctx = {
  location: { directory: dir },
  session: {
    hook: async (name, fn) => {
      hooks[name] = fn
    },
  },
}
const out = { id: mod.default && mod.default.id, setup_error: null, registered: [], calls: [] }
try {
  await mod.default.setup(ctx)
} catch (e) {
  out.setup_error = String(e)
}
out.registered = Object.keys(hooks)
const one = async (sid, i) => {
  const seed = { type: "text", text: "already here" }
  const event = process.env.HARNESS_NO_SYSTEM === "1" ? { sessionID: sid } : { sessionID: sid, system: [seed] }
  const started = Date.now()
  try {
    await hooks.context(event)
    out.calls[i] = { sid, system: event.system, ms: Date.now() - started }
  } catch (e) {
    out.calls[i] = { sid, threw: String(e), ms: Date.now() - started }
  }
}
if (process.env.HARNESS_PARALLEL === "1") {
  await Promise.all(sessions.map(one))
} else {
  for (let i = 0; i < sessions.length; i++) {
    await one(sessions[i], i)
  }
}
process.stdout.write(JSON.stringify(out) + "\n", () => process.exit(0))
