import { useEffect, useState } from "react";
import { isTauri, subscribeEvents } from "./api";

interface HudPayload {
  label: string;
  seq: number;
  value?: number;
}

export default function Hud() {
  const [payload, setPayload] = useState<HudPayload>({ label: "Noctyl Touch", seq: 0 });

  useEffect(() => {
    if (!isTauri()) return;
    return subscribeEvents({
      onHudUpdate: (event) => {
        if (typeof event.label === "string") {
          setPayload({ label: event.label, seq: Number(event.seq ?? Date.now()), value: typeof event.value === "number" ? event.value : undefined });
        }
      },
    });
  }, []);

  return (
    <div className="hudWindow">
      <span className="signalDot" />
      <span className="hudWindowLabel">{payload.label}</span>
      {payload.value !== undefined && <strong>{Math.round(payload.value * 100)}%</strong>}
    </div>
  );
}
