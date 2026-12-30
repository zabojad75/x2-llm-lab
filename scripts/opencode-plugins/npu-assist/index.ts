// NPU decision-assist plugin — operational variant (stats-only + confidence gate).
// On the opencode V2 "context" hook (agent loop, before model dispatch), when the
// last message is a tool result: ask the GenieX NPU decide lane (d1-2B on the
// Hexagon) for calibrated probabilities on the current state, and append them
// as a tail-only status note. Neutral wording (no "be decisive" directive);
// skips injection unless the step verdict is decisive (top prob >= GATE).
import { Plugin } from "@opencode/plugin"
import { appendFileSync } from "node:fs"

const LOG = "/tmp/opencode/npu-decision-assist.log"
const DECIDE_URL = "http://127.0.0.1:8080/v1/decisions"
const DECIDE_MODEL = "LiquidAI/d1-2B-GGUF:Q4_0"
const MODELS = new Set(["Qwen4-35B-A3B"])
const GATE = 0.6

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

function clip(s: string, n: number) {
  s = s.replace(/\s+/g, " ").trim()
  return s.length <= n ? s : s.slice(0, n) + "…"
}
function textParts(m: any) {
  const out: string[] = []
  for (const p of m?.content ?? []) {
    if (p && (p.type === "text" || p.type === "reasoning")) out.push(String(p.text ?? ""))
  }
  return out.join("\n")
}
function flattenResult(v: unknown): string {
  if (v == null) return ""
  if (typeof v === "string") return v
  if (Array.isArray(v)) return v.map(flattenResult).join("\n")
  if (typeof v === "object") {
    const o = v as any
    if (o.type === "text" || o.type === "json" || o.type === "error" || o.type === "content")
      return flattenResult(o.value)
    return JSON.stringify(v)
  }
  return String(v)
}
function buildState(messages: any[]) {
  const firstUser = messages.find((m) => m?.role === "user")
  let ai: any = null
  for (let i = messages.length - 2; i >= 0; i--) {
    if (messages[i]?.role === "assistant") { ai = messages[i]; break }
    if (messages[i]?.role === "user") break
  }
  const lastTool = messages[messages.length - 1]
  let callName = "", callInput = "", thoughts = ""
  if (ai) {
    for (const p of ai.content ?? []) {
      if (p?.type === "tool-call") { callName = String(p.name ?? ""); callInput = JSON.stringify(p.input ?? null) }
      else if (p?.type === "reasoning") thoughts = String(p.text ?? "")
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
function formatNote(answers: any[]) {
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
    "\nYou may use them as additional evidence."
  )
}

export default Plugin.define({
  id: "npu-decision-assist",
  async setup(ctx) {
    log({ event: "setup", models: [...MODELS], gate: GATE })
    await ctx.session.hook(
      "context",
      async (event: any) => {
        if (!MODELS.has(String(event.model?.id ?? ""))) return
        const messages: any[] = event.messages ?? []
        const last = messages[messages.length - 1]
        if (!last || last.role !== "tool") return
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
          if (!res.ok) { log({ event: "decide_http_error", status: res.status }); return }
          const data: any = await res.json()
          const answers = data.answers ?? []
          if (!answers.length) return
          const step = answers.find((a: any) => a.name === "step")
          const top = step ? Math.max(...(step.probabilities ?? []).map((p: any) => Number(p.probability))) : 0
          if (top < GATE) {
            log({ event: "skipped", ts: Date.now(), ms: Date.now() - t0, top })
            return
          }
          messages.push({ role: "user", content: [{ type: "text", text: formatNote(answers) }] })
          log({ event: "injected", ts: Date.now(), ms: Date.now() - t0, top, answers: answers.map((a: any) => ({ name: a.name, choice: a.choice })) })
        } catch (e: any) {
          log({ event: "decide_error", ms: Date.now() - t0, error: String(e?.message ?? e) })
        }
      },
      { providerID: "unsloth" },
    )
  },
})
