import { GestureTrainer } from "./GestureTrainer";
import { useCallback, useEffect, useMemo, useState } from "react";
import {
  api,
  isTauri,
  subscribeEvents,
  type ActionDefinition,
  type AppConfig,
  type Binding,
  type DeviceStatus,
  type EngineState,
  type GestureEvent,
  type Profile,
  type ProfileSummary,
  type StatsSummary,
  type Trigger,
} from "./api";

type NavKey = "overview" | "map" | "gestures" | "profiles" | "actions" | "settings";

const NAV: { key: NavKey; label: string; hint: string }[] = [
  { key: "overview", label: "Overview", hint: "Dashboard" },
  { key: "map", label: "Touchpad Map", hint: "Bindings" },
  { key: "gestures", label: "Gestures", hint: "Draw & test" },
  { key: "profiles", label: "Profiles", hint: "Per app" },
  { key: "actions", label: "Actions", hint: "Windows shortcuts" },
  { key: "settings", label: "Settings", hint: "Speed & privacy" },
];

const ACTIVATION_KEYS = ["RightCtrl", "RightShift", "RightAlt", "LeftCtrl", "LeftShift", "LeftAlt"];

const FALLBACK_PROFILE: Profile = {
  id: "global-default",
  name: "Global Default",
  is_global: true,
  app_matchers: [],
  enabled: true,
  bindings: [
    {
      id: "edge-left-brightness",
      enabled: true,
      trigger: { type: "edge_slide", edge: "left" },
      action_id: "system.brightness",
      sensitivity: 1,
    },
    {
      id: "edge-right-volume",
      enabled: true,
      trigger: { type: "edge_slide", edge: "right" },
      action_id: "media.volume",
      sensitivity: 1,
    },
  ],
};

const FALLBACK_ACTIONS: ActionDefinition[] = [
  { id: "media.play_pause", label: "Play / Pause", category: "media", payload: "MEDIA_PLAY_PAUSE" },
  { id: "media.next", label: "Next Track", category: "media", payload: "MEDIA_NEXT" },
  { id: "media.prev", label: "Previous Track", category: "media", payload: "MEDIA_PREV" },
  { id: "window.task_view", label: "Task View", category: "windows", payload: "WIN+TAB" },
  { id: "window.show_desktop", label: "Show Desktop", category: "windows", payload: "WIN+D" },
  { id: "screen.snip", label: "Screenshot (Snip)", category: "system", payload: "WIN+SHIFT+S" },
  { id: "system.lock", label: "Lock PC", category: "system", payload: "WIN+L" },
];

const triggerLabel = (t: Trigger): string => {
  switch (t.type) {
    case "edge_slide":
      return `${t.edge} edge slide`;
    case "top_zone_tap":
      return `top zone ${t.zone_index + 1}/${t.zones}`;
    case "corner_tap":
      return `${t.corner.replace("_", " ")} corner`;
    case "draw_stroke":
      return `draw ${t.gesture_id}`;
  }
};

const FALLBACK_DEVICE: DeviceStatus = {
  supported: false,
  name: "Browser preview (Tauri unavailable)",
  notes: "Run the desktop app to connect to your Windows Precision Touchpad.",
};

const FALLBACK_ENGINE: EngineState = {
  enabled: true,
  armed: false,
  mode: "idle",
  paused_until_ms: null,
  device_supported: false,
  device_name: FALLBACK_DEVICE.name,
  active_profile_id: FALLBACK_PROFILE.id,
  activation_key: "RightCtrl",
};

const FALLBACK_STATS: StatsSummary = {
  gestures_today: 0,
  total_events: 0,
  most_used_action: "—",
  top_action_count: 0,
  action_counts: {},
};

export default function App() {
  const [nav, setNav] = useState<NavKey>("overview");
  const [search, setSearch] = useState("");
  const [device, setDevice] = useState<DeviceStatus>(FALLBACK_DEVICE);
  const [engine, setEngine] = useState<EngineState>(FALLBACK_ENGINE);
  const [stats, setStats] = useState<StatsSummary>(FALLBACK_STATS);
  const [profiles, setProfiles] = useState<ProfileSummary[]>([
    { id: FALLBACK_PROFILE.id, name: FALLBACK_PROFILE.name, is_global: true, enabled: true, binding_count: 2 },
  ]);
  const [profile, setProfile] = useState<Profile>(FALLBACK_PROFILE);
  const [actions, setActions] = useState<ActionDefinition[]>(FALLBACK_ACTIONS);
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [lastGesture, setLastGesture] = useState<string>("Waiting for input");
  const [toast, setToast] = useState<string>("");
  const [zones, setZones] = useState(4);
  const [zone, setZone] = useState(1);
  const [testSession, setTestSession] = useState<string | null>(null);

  const notify = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast((cur) => (cur === msg ? "" : cur)), 3200);
  }, []);

  const refreshAll = useCallback(async () => {
    if (!isTauri()) return;
    try {
      const [d, e, s, pl, ac, cfg] = await Promise.all([
        api.deviceGetStatus(),
        api.engineGetState(),
        api.statsGetSummary(),
        api.profilesList(),
        api.actionsCatalog(),
        api.configGet(),
      ]);
      setDevice(d);
      setEngine(e);
      setStats(s);
      setProfiles(pl);
      setActions(ac);
      setConfig(cfg);
      const active = await api.profilesGet(e.active_profile_id);
      setProfile(active);
    } catch (err) {
      notify(`Failed to load state: ${String(err)}`);
    }
  }, [notify]);

  useEffect(() => {
    void refreshAll();
    return subscribeEvents({
      onEngineState: setEngine,
      onGestureEvent: (event: GestureEvent) => {
        if (event.type === "edge_slide" && typeof event.value === "number") {
          setLastGesture(`${String(event.edge ?? "edge")} edge slide · ${Math.round(event.value * 100)}%`);
        } else if (event.type === "tap") {
          setLastGesture(`Tap · ${String(event.action_id ?? "")}`);
        } else if (event.type === "draw_recognized") {
          setLastGesture(`Draw · ${String(event.gesture_id ?? "")} (${Number(event.score ?? 0).toFixed(2)})`);
        }
      },
      onActionFired: () => { void api.statsGetSummary().then(setStats).catch(() => {}); },
      onDeviceChanged: () => void api.deviceGetStatus().then(setDevice).catch(() => {}),
    });
  }, [refreshAll]);

  const pageTitle = useMemo(() => NAV.find((n) => n.key === nav)?.label ?? "Overview", [nav]);
  const statusColor = engine.enabled ? "var(--accent)" : "rgba(255,255,255,0.35)";
  const activationKey = config?.engine.activation_key ?? engine.activation_key ?? "RightCtrl";

  const toggleEnabled = async () => {
    const next = !engine.enabled;
    setEngine((e) => ({ ...e, enabled: next, mode: next ? "idle" : "disabled" }));
    try {
      const result = await api.engineSetEnabled(next);
      setEngine(result);
      if (!result.enabled) setTestSession(null);
    } catch (err) {
      notify(String(err));
    }
  };

  const pauseTenMinutes = async () => {
    try {
      setEngine(await api.enginePause(600_000));
      setTestSession(null);
      notify("Paused for 10 minutes");
    } catch (err) {
      notify(String(err));
    }
  };

  const selectProfile = async (id: string) => {
    try {
      if (testSession) {
        await api.gestureTestStop();
        setTestSession(null);
      }
      await api.profilesSetActive(id);
      setProfile(await api.profilesGet(id));
      setEngine((e) => ({ ...e, active_profile_id: id }));
    } catch (err) {
      notify(String(err));
    }
  };

  const toggleBinding = async (binding: Binding) => {
    const updated = { ...binding, enabled: !binding.enabled };
    setProfile((p) => ({
      ...p,
      bindings: p.bindings.map((b) => (b.id === updated.id ? updated : b)),
    }));
    try {
      await api.bindingsUpsert(profile.id, updated);
    } catch (err) {
      notify(String(err));
    }
  };

  const changeBindingAction = async (binding: Binding, actionId: string) => {
    const updated = { ...binding, action_id: actionId };
    setProfile((p) => ({
      ...p,
      bindings: p.bindings.map((b) => (b.id === updated.id ? updated : b)),
    }));
    try {
      await api.bindingsUpsert(profile.id, updated);
    } catch (err) {
      notify(String(err));
    }
  };

  const deleteBinding = async (binding: Binding) => {
    setProfile((p) => ({ ...p, bindings: p.bindings.filter((b) => b.id !== binding.id) }));
    try {
      await api.bindingsDelete(profile.id, binding.id);
    } catch (err) {
      notify(String(err));
    }
  };

  const bindTrigger = async (trigger: Trigger) => {
    const binding: Binding = {
      id: crypto.randomUUID(), enabled: true, trigger,
      action_id: trigger.type === "edge_slide" ? "media.volume" : actions[0]?.id ?? "media.play_pause", sensitivity: 1,
    };
    try {
      const saved = await api.bindingsUpsert(profile.id, binding);
      setProfile(p => ({...p, bindings: [...p.bindings, saved]}));
      setProfiles(await api.profilesList());
      notify("Binding added. Choose its action in Touchpad Map.");
    } catch (err) {
      notify(String(err));
    }
  };

  const addBinding = async () => {
    if (profile.bindings.some(b => b.trigger.type === "top_zone_tap" && b.trigger.zone_index === zone - 1 && b.trigger.zones === zones)) {
      notify("This zone already has a binding"); return;
    }
    await bindTrigger({ type: "top_zone_tap", zone_index: zone - 1, zones });
  };

  const createProfile = async () => {
    const name = window.prompt("New profile name");
    if (!name?.trim()) return;
    const created: Profile = {
      id: `profile-${Date.now()}`,
      name: name.trim(),
      is_global: false,
      app_matchers: [],
      enabled: true,
      draw_templates: profile.draw_templates,
      bindings: profile.bindings.map((b) => ({ ...b })),
    };
    try {
      await api.profilesUpsert(created);
      setProfiles(await api.profilesList());
      await selectProfile(created.id);
      notify("Profile created");
    } catch (err) {
      notify(String(err));
    }
  };

  const deleteProfile = async (p: ProfileSummary) => {
    if (p.is_global) return;
    try {
      const res = await api.profilesDelete(p.id);
      if (!res.deleted) return;
      setProfiles(await api.profilesList());
      if (engine.active_profile_id === p.id) await selectProfile("global-default");
      notify("Profile deleted");
    } catch (err) {
      notify(String(err));
    }
  };

  const updateConfig = async (patch: Parameters<typeof api.configUpdate>[0]) => {
    try {
      const next = await api.configUpdate(patch);
      setConfig(next);
      if (patch.enabled !== undefined) setEngine(await api.engineSetEnabled(patch.enabled));
      notify("Settings saved");
    } catch (err) {
      notify(String(err));
    }
  };

  const filteredActions = actions.filter((a) =>
    `${a.label} ${a.payload} ${a.category}`.toLowerCase().includes(search.toLowerCase()),
  );
  const filteredBindings = profile.bindings.filter((b) =>
    `${triggerLabel(b.trigger)} ${b.action_id}`.toLowerCase().includes(search.toLowerCase()),
  );

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand">
          <img src="/noctyl.svg" width="36" height="36" alt="" />
          <strong>Noctyl Touch</strong>
        </div>

        <nav className="nav">
          {NAV.map((item) => (
            <button
              key={item.key}
              className={`navItem ${nav === item.key ? "active" : ""}`}
              onClick={() => { setSearch(""); setNav(item.key); }}
            >
              <span className="navDot" aria-hidden="true" />
              <span className="navLabelWrap">
                <span className="navLabel">{item.label}</span>

              </span>
            </button>
          ))}
        </nav>

        <div className="sidebarFoot">
          <span className="deviceLine"><i className={device.supported ? "signalDot" : "navDot"} />{device.supported ? "Touchpad connected" : isTauri() ? "Touchpad offline" : "Preview mode"}</span>
          <span className="mono muted small">{engine.mode}</span>
        </div>
      </aside>

      <main className="main">
        <header className="topbar">
          <div>

            <h1 className="pageTitle">{pageTitle}</h1>
          </div>
          <div className="topbarRight">
            {(nav === "map" || nav === "actions") && <div className="search">
              <span className="searchIcon">/</span>
              <input
                placeholder="Find action or binding..."
                aria-label="Search"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
              />
            </div>}
            <select
              className="profileSelect"
              value={engine.active_profile_id}
              onChange={(e) => void selectProfile(e.target.value)}
            >
              {profiles.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
            </select>
            <button className="ghostBtn" onClick={() => void pauseTenMinutes()}>Pause 10 min</button>
            <button className={`toggle ${engine.enabled ? "on" : ""}`} onClick={() => void toggleEnabled()}>
              <span className="toggleDot" style={{ background: statusColor }} />
              {engine.enabled ? "Enabled" : "Paused"}
            </button>
          </div>
        </header>

        {toast && <div className="statusPill" style={{ marginBottom: 14 }}><span className="signalDot" />{toast}</div>}

        {nav === "overview" && (
          <>
            <section className="workspace">
              <div className="padPanel">
                <div className="sectionHead">
                  <h3>{profiles.find(p => p.id === engine.effective_profile_id)?.name ?? profile.name}</h3>
                  <button className="ghostBtn smallBtn" onClick={() => setNav("map")}>Edit map ↗</button>
                </div>
                <div className={engine.armed ? "surface armed" : "surface"}>
                  {profile.bindings.filter(b => b.enabled && b.trigger.type === "edge_slide").map(b =>
                    b.trigger.type === "edge_slide" && <span className={"rail " + b.trigger.edge} key={b.id}>
                      {actions.find(a => a.id === b.action_id)?.label ?? b.action_id.split(".").pop()}
                    </span>)}
                  <div className="surfacePrompt">
                    <kbd>{activationKey.replace(/(Left|Right)/,"$1 ")}</kbd>
                    <span>{engine.armed ? "Listening for gestures" : engine.enabled ? "Hold to activate" : "Controls paused"}</span>
                  </div>
                </div>
                <div className="readout" aria-live="polite">{lastGesture}</div>
              </div>
              <aside className="mappingList">
                <h3>Bindings</h3>
                {profile.bindings.map(b => <button className="mapping" key={b.id} onClick={() => setNav("map")}>
                  <span>{triggerLabel(b.trigger)}</span>
                  <strong>{b.enabled ? actions.find(a => a.id === b.action_id)?.label ?? b.action_id.split(".").pop() : "Off"}</strong>
                </button>)}
                <button className="ghostBtn smallBtn" onClick={() => setNav("gestures")}>Train a gesture</button>
              </aside>
            </section>
            <section className="summary">
              <div>Actions today<strong>{stats.gestures_today}</strong></div>
              <div>Most used<strong>{stats.most_used_action || "—"}</strong></div>
              <div>All actions<strong>{stats.total_events}</strong></div>
            </section>
          </>
        )}

        {nav === "map" && (
          <section className="card mapCard">
            <div className="sectionHead">
              <div>
                <div className="eyebrow">{profile.name}</div>
                <h3>Binding editor</h3>
              </div>
              <div>
                <label>Zones <select value={zones} onChange={e => {const n = Number(e.target.value); setZones(n); setZone(Math.min(zone, n));}}>
                  {Array.from({length: 8}, (_, i) => <option key={i} value={i+1}>{i+1}</option>)}
                </select></label>
                <label> Zone <select value={zone} onChange={e => setZone(Number(e.target.value))}>
                  {Array.from({length: zones}, (_, i) => <option key={i} value={i+1}>{i+1}</option>)}
                </select></label>
                <button className="ghostBtn smallBtn" onClick={() => void addBinding()}>+ Add top zone</button>
              </div>
            </div>
            <div style={{display: "flex", flexWrap: "wrap", gap: 8}}>
              {(["top_left", "top_right", "bottom_left", "bottom_right"] as const).map(corner =>
                !profile.bindings.some(b => b.trigger.type === "corner_tap" && b.trigger.corner === corner) &&
                <button key={corner} className="ghostBtn smallBtn" onClick={() => void bindTrigger({type: "corner_tap", corner})}>+ {corner.replace("_", " ")} tap</button>)}
              {(["left", "right", "top", "bottom"] as const).map(edge =>
                !profile.bindings.some(b => b.trigger.type === "edge_slide" && b.trigger.edge === edge) &&
                <button key={edge} className="ghostBtn smallBtn" onClick={() => void bindTrigger({type: "edge_slide", edge})}>+ {edge} slide</button>)}
            </div>
            <div className="actionList">
              {filteredBindings.map((b) => (
                <div className="actionRow" key={b.id}>
                  <div>
                    <div className="actionTrigger">{triggerLabel(b.trigger)}</div>
                    <div className="actionLabel mono">{b.id}</div>
                  </div>
                  <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                    <select
                      className="profileSelect"
                      value={b.action_id}
                      onChange={(e) => void changeBindingAction(b, e.target.value)}
                    >
                      {b.trigger.type === "edge_slide" && <>
                        <option value="media.volume">Volume</option>
                        <option value="system.brightness">Brightness</option>
                      </>}
                      {!["media.volume","system.brightness"].includes(b.action_id) && !actions.some((a) => a.id === b.action_id) && <option value={b.action_id}>{b.action_id}</option>}
                      {actions.map((a) => <option key={a.id} value={a.id}>{a.label}</option>)}
                    </select>
                    <button className={`toggle ${b.enabled ? "on" : ""}`} onClick={() => void toggleBinding(b)}>
                      <span className="toggleDot" style={{ background: b.enabled ? "var(--accent)" : "rgba(255,255,255,0.35)" }} />
                      {b.enabled ? "On" : "Off"}
                    </button>
                    <button className="ghostBtn smallBtn" onClick={() => void deleteBinding(b)}>Delete</button>
                  </div>
                </div>
              ))}
              {filteredBindings.length === 0 && <div className="muted small">No bindings match your search.</div>}
            </div>
          </section>
        )}

        {nav === "gestures" && (
          <section className="card mapCard">
            <div className="sectionHead">
              <div>
                <div className="eyebrow">1-stroke recognition</div>
                <h3>Draw gestures</h3>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                {testSession ? (
                  <button className="ghostBtn smallBtn" onClick={async () => { await api.gestureTestStop(); setTestSession(null); notify("Test session stopped"); }}>
                    Stop test ({testSession.slice(-4)})
                  </button>
                ) : (
                  <button className="ghostBtn smallBtn" onClick={async () => {
                    try {
                      const res = await api.gestureTestStart(profile.id);
                      setTestSession(res.session_id);
                      notify("Test session active — hold your activation key");
                    } catch (err) { notify(String(err)); }
                  }}>Start test session</button>
                )}
              </div>
            </div>
            <GestureTrainer key={profile.id} profile={profile} actions={actions} save={async updated => {
              const saved = await api.profilesUpsert(updated);
              setProfile(saved); notify("Gesture saved");
            }} />
            <p className="muted" aria-live="polite">{lastGesture}</p>
            <p className="heroText">Hold your activation key, draw a single stroke on the touchpad, and release. Built-in templates: <span className="keycap">v</span> <span className="keycap">z</span> <span className="keycap">circle</span>.</p>
            <div className="actionList" style={{ marginTop: 20 }}>
              {["v", "z", "circle", ...Object.keys(profile.draw_templates ?? {})].map((id) => (
                <div className="actionRow" key={id}>
                  <div>
                    <div className="actionTrigger">Draw {id}</div>
                    <div className="actionLabel">1-stroke template · normalized path similarity ≥ 0.72</div>
                  </div>
                  {profile.bindings.some(b => b.trigger.type === "draw_stroke" && b.trigger.gesture_id === id)
                    ? <span className="keycap mono">Mapped</span>
                    : <button className="ghostBtn smallBtn" onClick={() => void bindTrigger({type: "draw_stroke", gesture_id: id})}>Add binding</button>}
                </div>
              ))}
            </div>
          </section>
        )}

        {nav === "profiles" && (
          <section className="card mapCard">
            <div className="sectionHead">
              <div>
                <div className="eyebrow">Local JSON persistence</div>
                <h3>Profiles</h3>
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <button className="ghostBtn smallBtn" onClick={() => void createProfile()}>+ New profile</button>
                <button className="ghostBtn smallBtn" onClick={async () => {
                  try { const res = await api.configExport(); notify(`Exported to ${res.path}`); }
                  catch (err) { notify(String(err)); }
                }}>Export JSON</button>
                <button className="ghostBtn smallBtn" onClick={async () => {
                  const path = window.prompt("Path to config JSON to import");
                  if (!path) return;
                  try { await api.configImport(path, "merge"); await refreshAll(); notify("Config imported"); }
                  catch (err) { notify(String(err)); }
                }}>Import JSON</button>
              </div>
            </div>
            <div className="actionList">
              {profiles.map((p) => (
                <div className="actionRow" key={p.id}>
                  <div>
                    <div className="actionTrigger">{p.name} {p.is_global && <span className="presetBadge">Global</span>}</div>
                    <div className="actionLabel mono">{p.id} · {p.binding_count} bindings</div>
                  </div>
                  <div style={{ display: "flex", gap: 8 }}>
                    {!p.is_global && <button className="ghostBtn smallBtn" onClick={async () => {
                      try {
                        const current = await api.profilesGet(p.id);
                        const text = window.prompt("Foreground executable names, separated by commas", current.app_matchers.join(", "));
                        if (text === null) return;
                        const saved = await api.profilesUpsert({...current, app_matchers: text.split(",").map(v => v.trim()).filter(Boolean)});
                        if (profile.id === saved.id) setProfile(saved);
                        notify("Application matches saved");
                      } catch (err) { notify(String(err)); }
                    }}>Match apps</button>}
                    <button className="ghostBtn smallBtn" onClick={() => void selectProfile(p.id)}>Activate</button>
                    {!p.is_global && <button className="ghostBtn smallBtn" onClick={() => void deleteProfile(p)}>Delete</button>}
                  </div>
                </div>
              ))}
            </div>
          </section>
        )}

        {nav === "actions" && (
          <section className="card mapCard">
            <div className="sectionHead">
              <div>
                <div className="eyebrow">Windows shortcut library</div>
                <h3>Actions catalog</h3>
              </div>
              <div className="muted small">SendInput · local execution</div>
            </div>
            <div className="actionList">
              {filteredActions.map((a) => (
                <div className="actionRow" key={a.id}>
                  <div>
                    <div className="actionTrigger">{a.label}</div>
                    <div className="actionLabel">{a.category} · <span className="mono">{a.id}</span></div>
                  </div>
                  <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                    <code className="keycap mono">{a.payload}</code>
                    <button className="ghostBtn smallBtn" onClick={async () => {
                      try { const res = await api.actionsTestExecute(a); notify(res.ok ? `Executed ${a.label}` : `Unable to execute ${a.label}`); }
                      catch (err) { notify(String(err)); }
                    }}>Test</button>
                  </div>
                </div>
              ))}
            </div>
          </section>
        )}

        {nav === "settings" && (
          <section className="card mapCard">
            <div className="sectionHead">
              <div>
                <div className="eyebrow">Runtime & privacy</div>
                <h3>Settings</h3>
              </div>
              <button className="ghostBtn smallBtn" onClick={async () => { await api.statsReset(); setStats(FALLBACK_STATS); notify("Stats reset"); }}>
                Reset stats
              </button>
            </div>
            <div className="actionList">
              <div className="actionRow">
                <div>
                  <div className="actionTrigger">Activation key</div>
                  <div className="actionLabel">Hold this key to arm gestures; release restores normal touchpad</div>
                </div>
                <select
                  className="profileSelect"
                  value={activationKey}
                  onChange={(e) => void updateConfig({ activation_key: e.target.value })}
                >
                  {ACTIVATION_KEYS.map((k) => <option key={k} value={k}>{k}</option>)}
                </select>
              </div>
              <div className="actionRow">
                <div>
                  <div className="actionTrigger">HUD overlay</div>
                  <div className="actionLabel">Show a minimal feedback pill when sliders move</div>
                </div>
                <label>Position <select value={config?.overlay.position ?? "bottom_center"} onChange={e => void updateConfig({overlay_position: e.target.value})}>
                  {["top_left","top_center","top_right","bottom_left","bottom_center","bottom_right"].map(v =>
                    <option key={v} value={v}>{v.replace("_"," ")}</option>)}
                </select></label>
                <label>Duration <select value={config?.overlay.duration_ms ?? 300} onChange={e => void updateConfig({overlay_duration_ms: Number(e.target.value)})}>
                  {[...new Set([300, 600, 1000, config?.overlay.duration_ms ?? 300])].map(v => <option key={v} value={v}>{v} ms</option>)}
                </select></label>
                <button className={`toggle ${config?.overlay.enabled ?? true ? "on" : ""}`} onClick={() => void updateConfig({ overlay_enabled: !(config?.overlay.enabled ?? true) })}>
                  <span className="toggleDot" style={{ background: (config?.overlay.enabled ?? true) ? "var(--accent)" : "rgba(255,255,255,0.35)" }} />
                  {(config?.overlay.enabled ?? true) ? "On" : "Off"}
                </button>
              </div>
              <div className="actionRow">
                <div>
                  <div className="actionTrigger">Low resource mode</div>
                  <div className="actionLabel">Event-driven Raw Input with no polling loop</div>
                </div>
                <button className={`toggle ${config?.engine.low_resource_mode ?? true ? "on" : ""}`} onClick={() => void updateConfig({ low_resource_mode: !(config?.engine.low_resource_mode ?? true) })}>
                  <span className="toggleDot" style={{ background: (config?.engine.low_resource_mode ?? true) ? "var(--accent)" : "rgba(255,255,255,0.35)" }} />
                  {(config?.engine.low_resource_mode ?? true) ? "On" : "Off"}
                </button>
              </div>
              <div className="actionRow">
                <div>
                  <div className="actionTrigger">Telemetry</div>
                  <div className="actionLabel">Disabled permanently · no touch/upload data</div>
                </div>
                <code className="keycap mono">OFF</code>
              </div>
              <div className="actionRow">
                <div>
                  <div className="actionTrigger">Local developer API</div>
                  <div className="actionLabel">Planned optional integration</div>
                </div>
                <code className="keycap mono">OFF</code>
              </div>
              <div className="actionRow">
                <div>
                  <div className="actionTrigger">Device</div>
                  <div className="actionLabel">{device.name} — {device.notes}</div>
                </div>
                <code className="keycap mono">{device.supported ? "PTP" : "NONE"}</code>
              </div>
            </div>
          </section>
        )}
      </main>
    </div>
  );
}
