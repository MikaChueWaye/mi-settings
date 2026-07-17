import { ref } from "vue";
import type { Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { CustomTweak, TweakSide } from "../types";

/**
 * Single source of truth for custom tweaks. Same non-optimistic pattern as
 * useStatus: the UI always mirrors the last `Vec<CustomTweak>` received —
 * either a command's return value or the backend-emitted `tweaks` event.
 */
const tweaks: Ref<CustomTweak[] | null> = ref(null);
let initialized = false;

function apply(next: CustomTweak[]): void {
  tweaks.value = next;
}

async function fetchInitial(): Promise<void> {
  try {
    apply(await invoke<CustomTweak[]>("list_tweaks"));
  } catch {
    // Backend may not be ready yet — retry once after 500 ms.
    window.setTimeout(() => {
      invoke<CustomTweak[]>("list_tweaks")
        .then(apply)
        .catch((err) => console.error("list_tweaks failed after retry:", err));
    }, 500);
  }
}

function init(): void {
  if (initialized) return;
  initialized = true;
  void listen<CustomTweak[]>("tweaks", (event) => apply(event.payload));
  void fetchInitial();
}

/** Runs a mutating command and mirrors the returned list. Rethrows on failure. */
async function mutate(command: string, args: Record<string, unknown>): Promise<void> {
  apply(await invoke<CustomTweak[]>(command, args));
}

export function useTweaks() {
  init();
  return {
    tweaks,
    /** Rethrows on failure so the editor can surface the error inline. */
    upsertTweak: (tweak: CustomTweak) => mutate("upsert_tweak", { tweak }),
    deleteTweak: (id: string) =>
      mutate("delete_tweak", { id }).catch((err) =>
        console.error("delete_tweak failed:", err),
      ),
    setTweakEnabled: (id: string, enabled: boolean) =>
      mutate("set_tweak_enabled", { id, enabled }).catch((err) =>
        console.error("set_tweak_enabled failed:", err),
      ),
    /** Runs one side without saving; resolves with the backend message, rejects with the error text. */
    testTweak: (tweak: CustomTweak, side: TweakSide) =>
      invoke<string>("test_tweak", { tweak, side }),
  };
}
