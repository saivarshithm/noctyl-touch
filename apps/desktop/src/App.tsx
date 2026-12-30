import { useMemo, useState } from "react";

type NavKey = "overview" | "map" | "gestures" | "profiles" | "actions" | "settings";

const NAV: { key: NavKey; label: string; hint: string }[] = [
  { key: "overview", label: "Overview", hint: "Dashboard" },
  { key: "map", label: "Touchpad Map", hint: "Bindings" },
  { key: "gestures", label: "Gestures", hint: "Draw & train" },
  { key: "profiles", label: "Profiles", hint: "Per app" },
  { key: "actions", label: "Actions", hint: "Windows shortcuts" },
  { key: "settings", label: "Settings", hint: "Speed & privacy" }
];

const PRESETS = [
  { name: "Default", desc: "Balanced daily control", active: true },
  { name: "Productivity", desc: "Workspaces & snapping", active: false },
  { name: "Media", desc: "Volume, playback, scrub", active: false },
  { name: "Browser", desc: "Tabs, refresh, zoom", active: false },
  { name: "Coding", desc: "Editor shortcuts & panes", active: false }
];

const ACTIONS = [
  ["Right edge slide", "Volume", "media.volume"],
  ["Left edge slide", "Brightness", "system.brightness"],
  ["Top zone 2", "Play / Pause", "media.play_pause"],
  ["Top-right corner", "Screenshot", "WIN+SHIFT+S"],
  ["Draw O", "Task View", "WIN+TAB"]
];

export default function App() {
  const [nav, setNav] = useState<NavKey>("overview");
  const [enabled, setEnabled] = useState(true);
  const [profile, setProfile] = useState("Global Default");
  const [modifier] = useState("Right Ctrl (hold)");

  const statusColor = enabled ? "var(--lime)" : "rgba(242,245,247,0.35)";
  const pageTitle = useMemo(() => NAV.find((n) => n.key === nav)?.label ?? "Overview", [nav]);

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand">
          <div className="brandMark" aria-hidden="true">
            <span />
          </div>
          <div>
            <div className="brandName">NOCTYL</div>
            <div className="brandSub">TOUCH</div>
          </div>
        </div>

        <nav className="nav">
          {NAV.map((item) => (
            <button
              key={item.key}
              className={`navItem ${nav === item.key ? "active" : ""}`}
              onClick={() => setNav(item.key)}
            >
              <span className="navDot" aria-hidden="true" />
              <span className="navLabelWrap">
                <span className="navLabel">{item.label}</span>
                <span className="navHint">{item.hint}</span>
              </span>
            </button>
          ))}
        </nav>

        <div className="sidebarFoot">
          <div className="pillFree">Free Edition</div>
          <div className="muted small">v0.1.0 foundation</div>
          <div className="muted small">No subscription · Local-first</div>
        </div>
      </aside>

      <main className="main">
        <header className="topbar">
          <div>
            <div className="eyebrow">Windows-first touchpad control</div>
            <h1 className="pageTitle">{pageTitle}</h1>
          </div>
          <div className="topbarRight">
            <div className="search">
              <span className="searchIcon">/</span>
              <input placeholder="Find action or setting..." aria-label="Search" />
            </div>
            <select className="profileSelect" value={profile} onChange={(e) => setProfile(e.target.value)}>
              <option>Global Default</option>
              <option>Chrome</option>
              <option>VS Code</option>
              <option>Explorer</option>
            </select>
            <button className="ghostBtn">Pause 10 min</button>
            <button className={`toggle ${enabled ? "on" : ""}`} onClick={() => setEnabled((v) => !v)}>
              <span className="toggleDot" style={{ background: statusColor }} />
              {enabled ? "Enabled" : "Paused"}
            </button>
          </div>
        </header>

        <section className="heroGrid">
          <div className="card heroCard">
            <div className="heroGlow" aria-hidden="true" />
            <div className="cardHead">
              <div>
                <div className="eyebrow">Noctyl Touch</div>
                <h2 className="heroTitle">Your touchpad, reforged.</h2>
                <p className="heroText">
                  Hold <span className="keycap">{modifier}</span> to turn your touchpad into a fast control
                  surface. Release to return to normal instantly.
                </p>
              </div>
              <div className="statusPills">
                <span className="statusPill"><span className="limeDot" />Precision touchpad ready</span>
                <span className="statusPill">Low-latency engine</span>
                <span className="statusPill">No account</span>
              </div>
            </div>

            <div className="heroMeta">
              <div className="metaBlock">
                <div className="metaLabel">Activation</div>
                <div className="metaValue">{modifier}</div>
              </div>
              <div className="metaBlock">
                <div className="metaLabel">Active profile</div>
                <div className="metaValue">{profile}</div>
              </div>
              <div className="metaBlock">
                <div className="metaLabel">Mode</div>
                <div className="metaValue">{enabled ? "Armed & listening" : "Paused"}</div>
              </div>
              <div className="metaBlock">
                <div className="metaLabel">Platform</div>
                <div className="metaValue">Windows first (Mac/Linux next)</div>
              </div>
            </div>
          </div>

          <div className="statsCol">
            <div className="card statCard">
              <div className="statLabel">Gestures today</div>
              <div className="statValue">128</div>
              <div className="statDelta">+24% vs yesterday</div>
            </div>
            <div className="card statCard">
              <div className="statLabel">Most used action</div>
              <div className="statValue small">Volume</div>
              <div className="statDelta">Right edge slide · 43 uses</div>
            </div>
            <div className="card statCard">
              <div className="statLabel">Performance</div>
              <div className="statValue small">&lt;1% CPU</div>
              <div className="statDelta">Event-driven · local-only</div>
            </div>
          </div>
        </section>

        <section className="contentGrid">
          <div className="card mapCard">
            <div className="sectionHead">
              <div>
                <div className="eyebrow">Live preview</div>
                <h3>Touchpad map</h3>
              </div>
              <div className="muted small">Hold modifier to activate · Release to return</div>
            </div>

            <div className="touchpadWrap">
              <div className="touchpad">
                <div className="edge edgeTop">top zones</div>
                <div className="edge edgeLeft"><span>brightness</span></div>
                <div className="edge edgeRight"><span>volume</span></div>
                <div className="edge edgeBottom">optional edge</div>
                <div className="corner tl" title="Task View" />
                <div className="corner tr" title="Screenshot" />
                <div className="corner bl" title="Show Desktop" />
                <div className="corner br" title="Lock" />
                <div className="padCenter">
                  <div className="padGrid">
                    {["Prev", "Play/Pause", "Next", "Mute"].map((b) => (
                      <div key={b} className="padZone">{b}</div>
                    ))}
                  </div>
                  <div className="drawArea">
                    <svg viewBox="0 0 220 120" className="gestureSvg" aria-hidden="true">
                      <path d="M25 85 C 45 20, 95 20, 120 60 S 185 105, 195 35" />
                    </svg>
                    <div className="drawLabel">Draw gesture area</div>
                    <div className="drawSub">1-stroke · train 3x · trigger action</div>
                  </div>
                </div>
              </div>
              <div className="mapLegend">
                <span><i className="dot lime" /> Active / mapped</span>
                <span><i className="dot cloud" /> Available</span>
                <span><i className="dot dim" /> Disabled</span>
              </div>
            </div>
          </div>

          <div className="card actionsCard">
            <div className="sectionHead">
              <div>
                <div className="eyebrow">Quick mappings</div>
                <h3>Active actions</h3>
              </div>
              <button className="ghostBtn smallBtn">Open map editor</button>
            </div>
            <div className="actionList">
              {ACTIONS.map(([trigger, label, payload]) => (
                <div className="actionRow" key={trigger}>
                  <div>
                    <div className="actionTrigger">{trigger}</div>
                    <div className="actionLabel">{label}</div>
                  </div>
                  <code className="keycap mono">{payload}</code>
                </div>
              ))}
            </div>
            <div className="hudPreview">
              <div className="hudLabel">HUD preview</div>
              <div className="hudPill">
                <span className="limeDot" />
                <span>Volume</span>
                <div className="hudBar"><div className="hudFill" style={{ width: "62%" }} /></div>
                <span className="mono">62%</span>
              </div>
            </div>
          </div>
        </section>

        <section className="card presetsCard">
          <div className="sectionHead">
            <div>
              <div className="eyebrow">Profiles</div>
              <h3>Presets built for speed</h3>
            </div>
            <div className="muted small">Per-app overrides supported · import/export JSON</div>
          </div>
          <div className="presetGrid">
            {PRESETS.map((p) => (
              <button className={`preset ${p.active ? "active" : ""}`} key={p.name}>
                <div className="presetTop">
                  <span className="presetName">{p.name}</span>
                  {p.active && <span className="presetBadge">Active</span>}
                </div>
                <div className="presetDesc">{p.desc}</div>
              </button>
            ))}
          </div>
        </section>
      </main>
    </div>
  );
}
