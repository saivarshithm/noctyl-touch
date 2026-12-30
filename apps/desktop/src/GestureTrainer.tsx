import { useRef, useState, type PointerEvent } from "react";
import type { ActionDefinition, Profile } from "./api";

type Point = [number, number];

export function GestureTrainer({ profile, actions, save }: {
  profile: Profile;
  actions: ActionDefinition[];
  save: (profile: Profile) => Promise<void>;
}) {
  const [name, setName] = useState("");
  const [action, setAction] = useState(actions[0]?.id ?? "");
  const [points, setPoints] = useState<Point[]>([]);
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const pointer = useRef<number | null>(null);

  function point(e: PointerEvent<SVGSVGElement>): Point {
    const r = e.currentTarget.getBoundingClientRect();
    const clamp = (n: number) => Math.min(1, Math.max(0, n));
    return [clamp((e.clientX-r.left)/r.width), clamp((e.clientY-r.top)/r.height)];
  }

  async function store() {
    const id = name.trim();
    if (!id || !action || points.length < 4 ||
        !points.some(([x,y]) => Math.max(Math.abs(x-points[0][0]), Math.abs(y-points[0][1])) >= 0.04)) {
      setError("Name the gesture, draw a stroke, and select its action.");
      return;
    }
    const key = "custom/" + id;
    const binding = { id: crypto.randomUUID(), enabled: true, sensitivity: 1,
      trigger: { type: "draw_stroke" as const, gesture_id: key }, action_id: action };
    const existing = profile.bindings.find(b => b.trigger.type === "draw_stroke" && b.trigger.gesture_id === key);
    setSaving(true);
    try {
      await save({ ...profile, draw_templates: { ...profile.draw_templates, [key]: points },
        bindings: existing ? profile.bindings.map(b => b === existing ? { ...b, action_id: action } : b)
                           : [...profile.bindings, binding] });
      setName(""); setPoints([]); setError("");
    } catch (err) { setError(String(err)); }
    finally { setSaving(false); }
  }

  return <div className="trainer">
    <label>Gesture name <input value={name} maxLength={64} onChange={e => setName(e.target.value)} /></label>
    <svg className="strokeSurface" viewBox="0 0 100 100" preserveAspectRatio="none" aria-label="Draw a single stroke"
      onPointerDown={e => {
        if (pointer.current !== null || e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId); pointer.current = e.pointerId; setPoints([point(e)]);
      }}
      onPointerMove={e => {
        if (pointer.current !== e.pointerId) return;
        const p = point(e);
        setPoints(old => old.length < 512 ? [...old, p] : old);
      }}
      onPointerCancel={() => { pointer.current = null; setPoints([]); }}
      onPointerUp={e => { if (pointer.current === e.pointerId) pointer.current = null; }}>
      <polyline points={points.map(([x,y]) => `${x*100},${y*100}`).join(" ")} fill="none"
        stroke="var(--accent)" strokeWidth="3" vectorEffect="non-scaling-stroke" />
    </svg>
    <label>Action <select value={action} onChange={e => setAction(e.target.value)}>
      {actions.map(a => <option key={a.id} value={a.id}>{a.label}</option>)}
    </select></label>
    <button className="ghostBtn smallBtn" disabled={saving} onClick={() => void store()}>Save trained gesture</button>
    {error && <span role="alert">{error}</span>}
  </div>;
}
