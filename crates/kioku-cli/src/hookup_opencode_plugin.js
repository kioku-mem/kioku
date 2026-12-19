// Kioku: puts the opening of the memory in the context of every OpenCode session.
import { spawn } from "node:child_process"

const EXE = @EXE@
const AGENT = @AGENT@
const HOME_DIR = @HOME@
const WAIT_MS = @WAIT@
const MISSING = @MISSING@

function opening(cwd, sessionID) {
  return new Promise((resolve) => {
    let out = ""
    let done = false
    let timer
    const finish = (text) => {
      if (done) return
      done = true
      clearTimeout(timer)
      resolve(text)
    }
    try {
      const child = spawn(EXE, ["hook", "opencode", "session-start", "--agent", AGENT, ...(HOME_DIR === null ? [] : ["--home", HOME_DIR])], {
        cwd,
        stdio: ["pipe", "pipe", "ignore"],
      })
      timer = setTimeout(() => {
        child.kill(process.platform === "win32" ? undefined : "SIGKILL")
        finish(MISSING)
      }, WAIT_MS)
      child.on("error", () => finish(MISSING))
      child.stdout.setEncoding("utf8")
      child.stdout.on("data", (chunk) => {
        out += chunk
      })
      child.on("close", () => {
        try {
          const text = JSON.parse(out).additionalContext
          finish(typeof text === "string" && text.length > 0 ? text : MISSING)
        } catch {
          finish(MISSING)
        }
      })
      child.stdin.on("error", () => {})
      child.stdin.end(JSON.stringify({ cwd, sessionID }))
    } catch {
      finish(MISSING)
    }
  })
}

export default {
  id: "kioku",
  async setup(ctx) {
    const texts = new Map()
    await ctx.session.hook("context", async (event) => {
      try {
        let text = texts.get(event.sessionID)
        if (text === undefined) {
          text = opening(ctx.location.directory, event.sessionID)
          texts.set(event.sessionID, text)
        }
        event.system.push({ type: "text", text: await text })
      } catch {
        // a failure here never stops the model call
      }
    })
    try {
      await ctx.shell.hook("create.before", async (event) => {
        try {
          const env = event.env ?? (event.env = {})
          if (env.KIOKU_AGENT === undefined) env.KIOKU_AGENT = AGENT
          if (env.KIOKU_HOME === undefined && HOME_DIR !== null) env.KIOKU_HOME = HOME_DIR
        } catch {
          // a failure here never stops the command
        }
      })
    } catch {
      // without this hook the opening still arrives
    }
  },
}
