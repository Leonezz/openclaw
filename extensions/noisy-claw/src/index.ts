import type { OpenClawPluginApi } from "openclaw/plugin-sdk";
import { emptyPluginConfigSchema } from "openclaw/plugin-sdk";
import { getActiveSession, setStateDir } from "./channel/gateway.js";
import { voiceChannelPlugin } from "./channel/plugin.js";
import { VoiceSession } from "./channel/session.js";
import { registerVoiceCli } from "./cli.js";
import { ensureModels, resolveModelsDir } from "./models/manager.js";
import { createVoiceModeTool } from "./tools/voice-mode.js";
import { createVoiceStatusTool } from "./tools/voice-status.js";

// Fallback session used when the gateway hasn't started yet.
const fallbackSession = new VoiceSession();

const plugin = {
  id: "noisy-claw",
  name: "Noisy Claw",
  description: "Voice channel plugin — bidirectional voice as a first-class channel",
  configSchema: emptyPluginConfigSchema(),

  register(api: OpenClawPluginApi) {
    // Register the voice channel
    api.registerChannel(voiceChannelPlugin);

    // Register agent tools.
    // Tools use the gateway's active session when available,
    // falling back to an idle session before the channel starts.
    api.registerTool(() => createVoiceModeTool(getActiveSession() ?? fallbackSession));
    api.registerTool(() => createVoiceStatusTool(getActiveSession() ?? fallbackSession));

    // CLI: `openclaw voice setup` / `openclaw voice models`
    api.registerCli(
      ({ program }) => {
        const stateDir = api.runtime.state.resolveStateDir();
        registerVoiceCli(program, stateDir);
      },
      { commands: ["voice"] },
    );

    // Service: auto-download missing models at gateway startup
    api.registerService({
      id: "noisy-claw-models",
      start: async (ctx) => {
        const modelsDir = resolveModelsDir(ctx.stateDir);
        setStateDir(ctx.stateDir);

        const result = await ensureModels({
          modelsDir,
          onStatus: (msg) => ctx.logger.info(msg),
          onProgress: (p) => {
            if (p.percent % 25 === 0) {
              ctx.logger.info(`${p.model.filename}: ${p.percent}%`);
            }
          },
        });
        if (result.downloaded.length > 0) {
          ctx.logger.info(`Downloaded models: ${result.downloaded.join(", ")}`);
        }
      },
    });
  },
};

export default plugin;
