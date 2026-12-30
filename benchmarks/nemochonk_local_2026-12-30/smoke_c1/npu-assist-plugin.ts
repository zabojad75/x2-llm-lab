// NPU decision-assist plugin (experiment C): before each model call that follows
// a tool result, ask the on-device decision model (GenieX /v1/decisions, d1-2B on
// the Hexagon NPU) for calibrated probabilities on the current state, and append
// them as a compact status note at the tail of the outgoing messages.
import { Plugin } from "@opencode/plugin"
import { appendFileSync } from "node:fs"

const LOG = "/tmp/opencode/npu_assist.log"
const DECIDE_URL = process.env.NPU_ASSIST_URL ?? "http://127.0.0.1:8080/v1/decisions"
const DECIDE_MODEL = process.env.NPU_ASSIST_MODEL ?? "LiquidAI/d1-2B-GGUF:Q4_0"
const ENABLED = process.env.NPU_ASSIST !== "off"

function log(o: unknown) {
  try {
    appendFileSync(LOG, JSON.stringify(o) + "\n")
  } catch {}
}

const LABELS: Record<string, Record<string, string>> = {
  step: { A: "proceed", B: "revise", C: "backtrack" },
  done: { A: "continue", B: "finish" },
  conf: { A: "high", B: "medium", C: "low" },
}

const QUESTIONS = [
  {
    name: "step",
    type: "choice",
    instructions:
      "Given the task, the agent's last action and the tool result, should the agent proceed with its current plan, revise the approach, or backtrack?",
    choices: [
      { value: "A", description: "proceed with current plan" },
      { value: "B", description: "revise the approach" },
      { value: "C", description: "backtrack and rethink" },
    ],
  },
  {
    name: "done",
    type: "choice",
    instructions: "Is the overall task already satisfied by the work done so far?",
    choices: [
      { value: "A", description: "not done yet, continue working" },
      { value: "B", description: "done, finish now" },
    ],
  },
  {
    name: "conf",
    type: "choice",
    instructions: "How strong is the evidence that the current approach is on track?",
    choices: [
      { value: "A", description: "high" },
      { value: "B", description: "medium" },
      { value: "C", description: "low" },
    ],
  },
]

function clip(s: string, n: number): string {
  s = s.replace(/\s+/g, " ").trim()
  return s.length <= n ? s : s.slice(0, n) + "…"
}

function textParts(m: any): string {
  const out: string[] = []
  for (const p of m?.content ?? []) {
    if (!p) continue
    if (p.type === "text" || p.type === "reasoning") out.push(String(p.text ?? ""))
  }
  return out.join("\n")
}

function flattenResult(v: unknown): string {
  if (v == null) return ""
  if (typeof v === "string") return v
  if (Array.isArray(v)) return v.map(flattenResult).join("\n")
  if (typeof v === "object") {
    const o = v as any
    if (o.type === "text" || o.type === "json" || o.type === "error") return flattenResult(o.value)
    if (o.type === "content") return flattenResult(o.value)
    return JSON.stringify(v)
  }
  return String(v)
}

function buildState(messages: any[]): string {
  const firstUser = messages.find((m) => m?.role === "user")
  // last assistant message before the trailing tool message(s)
  let ai: any = null
  for (let i = messages.length - 2; i >= 0; i--) {
    if (messages[i]?.role === "assistant") {
      ai = messages[i]
      break
    }
    if (messages[i]?.role === "user") break
  }
  const lastTool = messages[messages.length - 1]
  let callName = ""
  let callInput = ""
  let thoughts = ""
  if (ai) {
    for (const p of ai.content ?? []) {
      if (p?.type === "tool-call") {
        callName = String(p.name ?? "")
        callInput = JSON.stringify(p.input ?? null)
      } else if (p?.type === "reasoning") {
        thoughts = String(p.text ?? "")
      }
    }
  }
  let resultText = ""
  for (const p of lastTool?.content ?? []) {
    if (p?.type === "tool-result") resultText = flattenResult(p.result?.value ?? p.result)
  }
  const parts = []
  if (firstUser) parts.push("TASK: " + clip(textParts(firstUser), 320))
  if (callName) parts.push("LAST ACTION: " + clip(`${callName} ${callInput}`, 200))
  if (resultText) parts.push("TOOL RESULT: " + clip(resultText, 420))
  if (thoughts) parts.push("AGENT THOUGHTS: " + clip(thoughts.slice(-600), 220))
  return parts.join("\n")
}

function formatNote(answers: any[]): string {
  const lines: string[] = []
  for (const a of answers ?? []) {
    const labels = LABELS[a.name] ?? {}
    const probs = (a.probabilities ?? [])
      .map((p: any) => `${labels[p.value] ?? p.value} ${Number(p.probability).toFixed(2)}`)
      .join(", ")
    lines.push(`- ${a.name}: ${probs}`)
  }
  return (
    "[npu-decision-assist] Independent statistics from a small on-device decision model for the current state (automated, not user input):\n" +
    lines.join("\n") +
    "\nUse these calibrated statistics when deciding whether to keep deliberating: if step=proceed has high probability, act on your current plan without re-examining alternatives; if done=finish has high probability, stop working and give the final answer now."
  )
}

export default Plugin.define({
  id: "npu-assist",
  async setup(ctx) {
    if (!ENABLED) {
      log({ event: "disabled" })
      return
    }
    log({ event: "setup", decideURL: DECIDE_URL, model: DECIDE_MODEL })
    await ctx.session.hook(
      "context",
      async (event: any) => {
        const messages: any[] = event.messages ?? []
        const last = messages[messages.length - 1]
        if (!last || last.role !== "tool") return // only at tool-result decision points
        if (event.model?.id !== "Qwen4-35B-A3B") return
        const state = buildState(messages)
        if (!state) return
        const t0 = Date.now()
        try {
          const res = await fetch(DECIDE_URL, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ model: DECIDE_MODEL, input: state, questions: QUESTIONS }),
            signal: AbortSignal.timeout(15000),
          })
          if (!res.ok) {
            log({ event: "decide_http_error", status: res.status, ms: Date.now() - t0 })
            return
          }
          const data: any = await res.json()
          const answers = data.answers ?? []
          if (!answers.length) {
            log({ event: "decide_empty", ms: Date.now() - t0 })
            return
          }
          const note = formatNote(answers)
          messages.push({ role: "user", content: [{ type: "text", text: note }] })
          log({
            event: "injected",
            ts: Date.now(),
            ms: Date.now() - t0,
            stateChars: state.length,
            answers: answers.map((a: any) => ({
              name: a.name,
              choice: a.choice,
              probs: a.probabilities,
            })),
          })
        } catch (e: any) {
          log({ event: "decide_error", ms: Date.now() - t0, error: String(e?.message ?? e) })
        }
      },
      { providerID: "unsloth" },
    )
  },
})
