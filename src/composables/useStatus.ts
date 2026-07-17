import { ref } from "vue";
import type { Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Status } from "../types";

/**
 * Single source of truth for app state. No optimistic updates:
 * the UI always reflects the last `Status` received — either the return
 * value of a command or the backend-emitted `status` event.
 */
const status: Ref<Status | null> = ref(null);
let initialized = false;

function apply(next: Status): void {
  status.value = next;
}

async function fetchInitial(): Promise<void> {
  try {
    apply(await invoke<Status>("get_status"));
  } catch {
    // Backend may not be ready yet — retry once after 500 ms.
    window.setTimeout(() => {
      invoke<Status>("get_status")
        .then(apply)
        .catch((err) => console.error("get_status failed after retry:", err));
    }, 500);
  }
}

function init(): void {
  if (initialized) return;
  initialized = true;
  void listen<Status>("status", (event) => apply(event.payload));
  void fetchInitial();
}

async function run(command: string, args: Record<string, unknown>): Promise<void> {
  try {
    apply(await invoke<Status>(command, args));
  } catch (err) {
    console.error(`${command} failed:`, err);
  }
}

export function useStatus() {
  init();
  return {
    status,
    setSmartLid: (enabled: boolean) => run("set_smart_lid", { enabled }),
    setLidAction: (action: number) => run("set_lid_action", { action }),
    setCaffeine: (enabled: boolean) => run("set_caffeine", { enabled }),
    setAutostart: (enabled: boolean) => run("set_autostart", { enabled }),
  };
}
