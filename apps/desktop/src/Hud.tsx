import { useEffect, useState } from "react";
import { isTauri, subscribeEvents } from "./api";

interface HudPayload {
  label: string;
  seq: number;
}

export default function Hud() {
  const [payload, setPayload] = useState<HudPayload>({ label: "Noctyl Touch", seq: 0 });

  useEffect(() => {
    if (!isTauri()) return;
    return subscribeEvents({
      onHudUpdate: (event) => {
        if (typeof event.label === "string") {
          setPayload({ label: event.label, seq: Number(event.seq ?? Date.now()) });
        }
      },
    });
  }, []);

  return (
    <div className="hudWindow">
      <span className="limeDot" />
      <span className="hudWindowLabel">{payload.label}</span>
    </div>
  );
}
