// Kioku: puts the memory in the context of every OpenCode 1.x session: the opening, what comes back after a compact and
// a reminder of work written without Kioku; files the notes of a session away when the session is deleted.
import { spawn } from "node:child_process"

const EXE = @EXE@
const AGENT = @AGENT@
const HOME_DIR = @HOME@
const WAIT_MS = @WAIT@
const WAIT_COMPACT_MS = @WAIT_COMPACT@
const WAIT_END_MS = @WAIT_END@
const WAIT_REMINDER_MS = @WAIT_REMINDER@
const MISSING = @MISSING@
const WRITES = new Set(["write", "edit", "patch", "apply_patch"])
const SHELLS = new Set(["bash", "shell"])
const SESSION = /^[A-Za-z0-9_-]{1,128}$/
const KIOKU_TOOL = /^(mcp__)?kioku(_|\.)/i
const KIOKU_COMMAND = /(^|[\s;&|(\/])kioku(\s|$)/
const COMMIT = /(^|[\s;&|(])git(\s+-[Cc]\s+\S+|\s+--?[\w-]+(=\S+)?)*\s+commit(\s|$)/

// Runs `kioku hook opencode <moment>` with `input` and gives the object it answers, or null for any failure.
function ask(moment, cwd, input, wait) {
  return new Promise((resolve) => {
    let out = ""
    let done = false
    let timer
    const finish = (value) => {
      if (done) return
      done = true
      clearTimeout(timer)
      resolve(value)
    }
    try {
      const child = spawn(
        EXE,
        ["hook", "opencode", moment, "--agent", AGENT, ...(HOME_DIR === null ? [] : ["--home", HOME_DIR])],
        {
          cwd,
          stdio: ["pipe", "pipe", "ignore"],
        },
      )
      timer = setTimeout(() => {
        child.kill(process.platform === "win32" ? undefined : "SIGKILL")
        finish(null)
      }, wait)
      child.on("error", () => finish(null))
      child.stdout.setEncoding("utf8")
      child.stdout.on("data", (chunk) => {
        out += chunk
      })
      child.on("close", () => {
        try {
          const value = JSON.parse(out)
          finish(value !== null && typeof value === "object" ? value : null)
        } catch {
          finish(null)
        }
      })
      child.stdin.on("error", () => {})
      child.stdin.end(JSON.stringify(input))
    } catch {
      finish(null)
    }
  })
}

// The text that an answer carries for the model, or `fallback` when it carries none.
function textOf(answer, fallback) {
  const text = answer?.additionalContext
  return typeof text === "string" && text.length > 0 ? text : fallback
}

// The session that an event of OpenCode names, or undefined.
function sessionOf(event) {
  const sid = event?.properties?.sessionID ?? event?.properties?.info?.id ?? event?.data?.sessionID
  return typeof sid === "string" && sid.length > 0 ? sid : undefined
}

// The input of a moment: the folder and, when there is one, the session.
function inputOf(cwd, sessionID) {
  return typeof sessionID === "string" && sessionID.length > 0 ? { cwd, sessionID } : { cwd }
}

export const KiokuPlugin = async ({ directory }) => {
  const openings = new Map()
  const compacted = new Set()
  const backs = new Map()
  const work = new Map()
  const opening = (sid) => {
    const key = typeof sid === "string" ? sid : ""
    let text = openings.get(key)
    if (text === undefined) {
      text = ask("session-start", directory, inputOf(directory, sid), WAIT_MS).then((answer) => textOf(answer, MISSING))
      openings.set(key, text)
    }
    return text
  }
  const afterCompact = (sid) => {
    if (compacted.delete(sid)) {
      backs.set(sid, ask("session-compact", directory, inputOf(directory, sid), WAIT_COMPACT_MS).then((answer) => textOf(answer, null)))
    }
    return backs.get(sid) ?? null
  }
  const reminder = async (sid) => {
    const seen = work.get(sid)
    if (seen === undefined) return null
    const key = `${seen.writes} ${seen.commits}`
    if (seen.asked === key) return null
    seen.asked = key
    const input = { cwd: directory, sessionID: sid, writes: seen.writes, commits: seen.commits, since: seen.since }
    const text = textOf(await ask("reminder", directory, input, WAIT_REMINDER_MS), null)
    if (text !== null && work.get(sid) === seen) work.delete(sid)
    return text
  }
  return {
    "experimental.chat.system.transform": async (input, output) => {
      try {
        const sid = input?.sessionID
        const texts = [await opening(sid), await afterCompact(sid), await reminder(sid)]
        if (Array.isArray(output?.system)) {
          for (const text of texts) {
            if (text !== null) output.system.push(text)
          }
        }
      } catch {
        // a failure here never stops the model call
      }
    },
    "experimental.session.compacting": async (input) => {
      try {
        if (typeof input?.sessionID === "string" && input.sessionID.length > 0) compacted.add(input.sessionID)
      } catch {
        // a failure here never stops the compact
      }
    },
    "tool.execute.after": async (input) => {
      try {
        const sid = input?.sessionID
        if (typeof sid !== "string" || sid.length === 0) return
        const name = typeof input.tool === "string" ? input.tool : ""
        const command = SHELLS.has(name) && typeof input.args?.command === "string" ? input.args.command : ""
        if (KIOKU_TOOL.test(name) || KIOKU_COMMAND.test(command)) {
          work.delete(sid)
          return
        }
        const writes = WRITES.has(name) ? 1 : 0
        const commits = COMMIT.test(command) ? 1 : 0
        if (writes + commits === 0) return
        const seen = work.get(sid) ?? { writes: 0, commits: 0, since: Date.now(), asked: "" }
        seen.writes += writes
        seen.commits += commits
        work.set(sid, seen)
      } catch {
        // a failure here never stops the tool
      }
    },
    event: async ({ event }) => {
      try {
        const sid = sessionOf(event)
        if (sid === undefined) return
        if (event.type === "session.compacted") {
          compacted.add(sid)
        } else if (event.type === "session.deleted") {
          ask("session-end", directory, inputOf(directory, sid), WAIT_END_MS)
          for (const kept of [openings, backs, work]) kept.delete(sid)
          compacted.delete(sid)
        }
      } catch {
        // a failure here never stops the events
      }
    },
    "shell.env": async (input, output) => {
      try {
        const env = output.env ?? (output.env = {})
        if (env.KIOKU_AGENT === undefined) env.KIOKU_AGENT = AGENT
        if (env.KIOKU_HOME === undefined && HOME_DIR !== null) env.KIOKU_HOME = HOME_DIR
        if (env.KIOKU_SESSION === undefined && SESSION.test(input?.sessionID ?? "")) env.KIOKU_SESSION = input.sessionID
      } catch {
        // a failure here never stops the command
      }
    },
  }
}
