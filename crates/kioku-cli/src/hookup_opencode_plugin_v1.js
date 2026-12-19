// Kioku: puts the opening of the memory in the context of every OpenCode 1.x session.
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
      const child = spawn(
        EXE,
        ["hook", "opencode", "session-start", "--agent", AGENT, ...(HOME_DIR === null ? [] : ["--home", HOME_DIR])],
        {
          cwd,
          stdio: ["pipe", "pipe", "ignore"],
        },
      )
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
      const payload = typeof sessionID === "string" && sessionID.length > 0 ? { cwd, sessionID } : { cwd }
      child.stdin.end(JSON.stringify(payload))
    } catch {
      finish(MISSING)
    }
  })
}

export const KiokuPlugin = async ({ directory }) => {
  const texts = new Map()
  return {
    "experimental.chat.system.transform": async (input, output) => {
      try {
        const key = typeof input?.sessionID === "string" ? input.sessionID : ""
        let text = texts.get(key)
        if (text === undefined) {
          text = opening(directory, input?.sessionID)
          texts.set(key, text)
        }
        if (Array.isArray(output?.system)) {
          output.system.push(await text)
        }
      } catch {
        // a failure here never stops the model call
      }
    },
    "shell.env": async (_input, output) => {
      try {
        const env = output.env ?? (output.env = {})
        if (env.KIOKU_AGENT === undefined) env.KIOKU_AGENT = AGENT
        if (env.KIOKU_HOME === undefined && HOME_DIR !== null) env.KIOKU_HOME = HOME_DIR
      } catch {
        // a failure here never stops the command
      }
    },
  }
}
