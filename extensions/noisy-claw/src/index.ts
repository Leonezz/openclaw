import type { OpenClawPluginApi } from "openclaw/plugin-sdk";
import { emptyPluginConfigSchema } from "openclaw/plugin-sdk";

const plugin = {
  id: "noisy-claw",
  name: "Noisy Claw",
  description: "Voice channel plugin — bidirectional voice as a first-class channel",
  configSchema: emptyPluginConfigSchema(),
  register(api: OpenClawPluginApi) {
    // TODO: register channel and tools
    console.log("[noisy-claw] plugin registered");
  },
};

export default plugin;
