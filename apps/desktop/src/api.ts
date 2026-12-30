import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface DeviceStatus {
  supported: boolean;
  name: string;
  notes: string;
}

export interface EngineState {
  enabled: boolean;
  armed: boolean;
  mode: "disabled" | "idle" | "armed";
  paused_until_ms: number | null;
  device_supported: boolean;
  device_name: string;
  active_profile_id: string;
  effective_profile_id?: string;
  activation_key: string;
}

export interface ProfileSummary {
  id: string;
  name: string;
  is_global: boolean;
  enabled: boolean;
  binding_count: number;
}

export type Trigger =
  | { type: "edge_slide"; edge: "left" | "right" | "top" | "bottom" }
  | { type: "top_zone_tap"; zone_index: number; zones: number }
  | { type: "corner_tap"; corner: "top_left" | "top_right" | "bottom_left" | "bottom_right" }
  | { type: "draw_stroke"; gesture_id: string };

export interface Binding {
  id: string;
  enabled: boolean;
  trigger: Trigger;
  action_id: string;
  sensitivity: number;
}

export interface Profile {
  id: string;
  name: string;
  is_global: boolean;
  app_matchers: string[];
  enabled: boolean;
  bindings: Binding[];
  draw_templates?: Record<string, [number, number][]>;
}

export interface ActionDefinition {
  id: string;
  label: string;
  category: string;
  payload: string;
}

export interface StatsSummary {
  gestures_today: number;
  total_events: number;
  most_used_action: string;
  top_action_count: number;
  action_counts: Record<string, number>;
}

export interface AppConfig {
  version: number;
  app_name: string;
  theme: { obsidian: string; volt_lime: string; cloud: string };
  engine: { enabled: boolean; activation_key: string; low_resource_mode: boolean };
  overlay: { enabled: boolean; position: string; duration_ms: number };
  privacy: { telemetry_enabled: boolean; local_api_enabled: boolean; local_api_bind: string };
  profiles: Profile[];
}

export interface ConfigPatch {
  enabled?: boolean;
  activation_key?: string;
  low_resource_mode?: boolean;
  overlay_enabled?: boolean;
  overlay_position?: string;
  overlay_duration_ms?: number;
  telemetry_enabled?: boolean;
  local_api_enabled?: boolean;
}

export interface GestureEvent {
  type: "edge_slide" | "tap" | "draw_recognized" | "mode_changed" | "debug";
  [key: string]: unknown;
}

export const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>, fallback?: T): Promise<T> {
  if (!isTauri()) {
    if (fallback !== undefined) return fallback;
    throw new Error(`Tauri runtime unavailable (${cmd})`);
  }
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    if (fallback !== undefined) {
      console.warn(`[noctyl] ${cmd} failed, using local fallback:`, err);
      return fallback;
    }
    throw err;
  }
}

export const api = {
  deviceGetStatus: () => call<DeviceStatus>("device_get_status"),
  deviceGetCapabilities: () =>
    call("device_get_capabilities"),
  engineGetState: () => call<EngineState>("engine_get_state"),
  engineSetEnabled: (enabled: boolean) =>
    call<EngineState>("engine_set_enabled", { enabled }),
  enginePause: (durationMs = 600_000) =>
    call<EngineState>("engine_pause", { durationMs }),
  engineResume: () => call<EngineState>("engine_resume"),
  profilesList: () => call<ProfileSummary[]>("profiles_list"),
  profilesGet: (profileId: string) =>
    call<Profile>("profiles_get", { profileId }),
  profilesUpsert: (profile: Profile) =>
    call<Profile>("profiles_upsert", { profile }),
  profilesDelete: (profileId: string) =>
    call<{ deleted: boolean }>("profiles_delete", { profileId }),
  profilesSetActive: (profileId: string) =>
    call<{ active_profile_id: string }>("profiles_set_active", { profileId }),
  bindingsUpsert: (profileId: string, binding: Binding) =>
    call<Binding>("bindings_upsert", { profileId, binding }),
  bindingsDelete: (profileId: string, bindingId: string) =>
    call<{ deleted: boolean }>("bindings_delete", {
      profileId,
      bindingId,
    }),
  gestureTestStart: (profileId: string) =>
    call<{ session_id: string }>("gesture_test_start", { profileId }),
  gestureTestStop: () => call<{ stopped: boolean }>("gesture_test_stop"),
  actionsCatalog: () => call<ActionDefinition[]>("actions_catalog"),
  actionsTestExecute: (action: ActionDefinition) =>
    call<{ ok: boolean }>("actions_test_execute", {
      action: {
        id: action.id,
        label: action.label,
        action_type: "key_combo",
        payload: action.payload,
        category: action.category,
        enabled: true,
      },
    }),
  configGet: () => call<AppConfig>("config_get"),
  configUpdate: (patch: ConfigPatch) => call<AppConfig>("config_update", { patch }),
  configExport: (path?: string) => call<{ path: string }>("config_export", { path }),
  configImport: (path: string, mode: "merge" | "replace" = "merge") =>
    call<{ ok: boolean }>("config_import", { path, mode }),
  statsGetSummary: () => call<StatsSummary>("stats_get_summary"),
  statsReset: () => call<{ ok: boolean }>("stats_reset"),
};

export function subscribeEvents(handlers: {
  onEngineState?: (s: EngineState) => void;
  onGestureEvent?: (e: GestureEvent) => void;
  onActionFired?: (e: Record<string, unknown>) => void;
  onHudUpdate?: (e: Record<string, unknown>) => void;
  onDeviceChanged?: (e: Record<string, unknown>) => void;
}): () => void {
  if (!isTauri()) return () => {};
  const unlistens: UnlistenFn[] = [];
  let closed = false;
  function register(unlisten: UnlistenFn) {
    if (closed) unlisten();
    else unlistens.push(unlisten);
  }
  void (async () => {
    if (handlers.onEngineState)
      register(await listen<EngineState>("noctyl://engine-state", (e) => handlers.onEngineState!(e.payload)));
    if (handlers.onGestureEvent)
      register(await listen<GestureEvent>("noctyl://gesture-event", (e) => handlers.onGestureEvent!(e.payload)));
    if (handlers.onActionFired)
      register(await listen<Record<string, unknown>>("noctyl://action-fired", (e) => handlers.onActionFired!(e.payload)));
    if (handlers.onHudUpdate)
      register(await listen<Record<string, unknown>>("noctyl://hud-update", (e) => handlers.onHudUpdate!(e.payload)));
    if (handlers.onDeviceChanged)
      register(await listen<Record<string, unknown>>("noctyl://device-changed", (e) => handlers.onDeviceChanged!(e.payload)));
  })();
  return () => { closed = true; unlistens.forEach(u => u()); };
}
