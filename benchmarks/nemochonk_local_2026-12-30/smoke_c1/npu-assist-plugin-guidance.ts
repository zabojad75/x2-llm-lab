// Ablation arm "guidance-only": no NPU call; injects only a decisiveness
// reminder at each tool-result decision point (same trigger/placement as the
// full plugin).
import { Plugin } from "@opencode/plugin"
import { appendFileSync } from "node:fs"

const LOG = "/tmp/opencode/npu_assist_ablation.log"

function log(o: unknown) {
  try {
    appendFileSync(LOG, JSON.stringify(o) + "\n")
  } catch {}
}

const GUIDANCE =
  "[npu-decision-assist] Guidance for the current state: act on your current plan without re-examining alternatives; if the task looks complete, stop working and give the final answer now."

export default Plugin.define({
  id: "npu-assist-guidance",
  async setup(ctx) {
    log({ event: "setup", mode: "guidance" })
    await ctx.session.hook(
      "context",
      async (event: any) => {
        const messages: any[] = event.messages ?? []
        const last = messages[messages.length - 1]
        if (!last || last.role !== "tool") return
        if (event.model?.id !== "Qwen4-35B-A3B") return
        messages.push({ role: "user", content: [{ type: "text", text: GUIDANCE }] })
        log({ event: "injected", ts: Date.now(), mode: "guidance", ms: 0 })
      },
      { providerID: "unsloth" },
    )
  },
})
