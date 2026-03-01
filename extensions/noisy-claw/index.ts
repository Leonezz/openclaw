import type { OpenClawPluginApi } from "openclaw/plugin-sdk";
import { emptyPluginConfigSchema } from "openclaw/plugin-sdk";
import { getActiveSession } from "./src/channel/gateway.js";
import { voiceChannelPlugin } from "./src/channel/plugin.js";
import { VoiceSession } from "./src/channel/session.js";
import { createVoiceModeTool } from "./src/tools/voice-mode.js";
import { createVoiceStatusTool } from "./src/tools/voice-status.js";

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
  },
};

export default plugin;
