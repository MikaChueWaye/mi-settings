import { ref } from "vue";
import type { Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { BuiltinId, BuiltinTweak } from "../types";

/**
 * Single source of truth for built-in tweaks (DESIGN3.md §A). Same
 * non-optimistic pattern as useStatus/useTweaks: the UI always mirrors the
 * last `Vec<BuiltinTweak>` received — either a command's return value or the
 * backend-emitted `builtins` event. An apply failure comes back as an Ok list
 * with `lastResult.ok = false` and `enabled` unchanged.
 */
const builtins: Ref<BuiltinTweak[] | null> = ref(null);
let initialized = false;

function apply(next: BuiltinTweak[]): void {
  builtins.value = next;
}

async function fetchInitial(): Promise<void> {
  try {
    apply(await invoke<BuiltinTweak[]>("list_builtins"));
  } catch {
    // Backend may not be ready yet — retry once after 500 ms.
    window.setTimeout(() => {
      invoke<BuiltinTweak[]>("list_builtins")
        .then(apply)
        .catch((err) => console.error("list_builtins failed after retry:", err));
    }, 500);
  }
}

function init(): void {
  if (initialized) return;
  initialized = true;
  void listen<BuiltinTweak[]>("builtins", (event) => apply(event.payload));
  void fetchInitial();
}

/** Runs a mutating command and mirrors the returned list. Rethrows on failure. */
async function mutate(command: string, args: Record<string, unknown>): Promise<void> {
  apply(await invoke<BuiltinTweak[]>(command, args));
}

export function useBuiltins() {
  init();
  return {
    builtins,
    setEnabled: (id: BuiltinId, enabled: boolean) =>
      mutate("set_builtin_enabled", { id, enabled }).catch((err) =>
        console.error("set_builtin_enabled failed:", err),
      ),
    /** Rethrows on failure (invalid/conflicting hotkey) so the editor can surface it inline. */
    configure: (id: BuiltinId, pinToTray: boolean, hotkey: string | null) =>
      mutate("configure_builtin", { id, pinToTray, hotkey }),
  };
}
