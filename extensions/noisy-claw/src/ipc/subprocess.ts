import { spawn, type ChildProcess } from "node:child_process";
import { createInterface, type Interface } from "node:readline";
import { type Command, type AudioEvent, parseEvent, serializeCommand } from "./protocol.js";

export type SubprocessOptions = {
  binaryPath: string;
  onEvent: (event: AudioEvent) => void;
  onError: (error: Error) => void;
  onExit: (code: number | null) => void;
};

export class AudioSubprocess {
  private process: ChildProcess | null = null;
  private readline: Interface | null = null;
  private readonly options: SubprocessOptions;

  constructor(options: SubprocessOptions) {
    this.options = options;
  }

  start(): void {
    if (this.process) {
      throw new Error("Subprocess already running");
    }

    this.process = spawn(this.options.binaryPath, [], {
      stdio: ["pipe", "pipe", "pipe"],
      env: { ...process.env, RUST_LOG: "noisy_claw_audio=info" },
    });

    this.readline = createInterface({ input: this.process.stdout! });

    this.readline.on("line", (line) => {
      const event = parseEvent(line);
      if (event) {
        this.options.onEvent(event);
      }
    });

    this.process.stderr?.on("data", (data) => {
      const msg = data.toString().trim();
      if (msg) {
        console.log(`[noisy-claw-audio] ${msg}`);
      }
    });

    this.process.on("error", (err) => {
      this.options.onError(err);
    });

    this.process.on("exit", (code) => {
      this.process = null;
      this.readline = null;
      this.options.onExit(code);
    });
  }

  send(command: Command): void {
    if (!this.process?.stdin?.writable) {
      throw new Error("Subprocess not running or stdin not writable");
    }
    this.process.stdin.write(serializeCommand(command) + "\n");
  }

  stop(): void {
    if (this.process) {
      this.send({ cmd: "shutdown" });
      const killTimer = setTimeout(() => {
        this.process?.kill("SIGKILL");
      }, 2000);
      this.process.on("exit", () => clearTimeout(killTimer));
    }
  }

  get isRunning(): boolean {
    return this.process !== null;
  }
}
