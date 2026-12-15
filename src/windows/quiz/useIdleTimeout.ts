import { useEffect, useEffectEvent } from "react";

const INPUT_EVENTS = ["pointermove", "pointerdown", "keydown", "wheel"];

/** Calls back once the user has not touched the window for the given time. */
export function useIdleTimeout(onIdle: () => void, ms: number) {
  const idle = useEffectEvent(onIdle);

  useEffect(() => {
    let timer = setTimeout(idle, ms);
    const restart = () => {
      clearTimeout(timer);
      timer = setTimeout(idle, ms);
    };
    for (const type of INPUT_EVENTS) window.addEventListener(type, restart);
    return () => {
      clearTimeout(timer);
      for (const type of INPUT_EVENTS) window.removeEventListener(type, restart);
    };
  }, [ms]);
}
