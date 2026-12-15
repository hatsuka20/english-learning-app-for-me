import { useSyncExternalStore } from "react";
import { MainWindow } from "./windows/main/MainWindow";
import { QuizWindow } from "./windows/quiz/QuizWindow";

function subscribe(onChange: () => void) {
  window.addEventListener("hashchange", onChange);
  return () => window.removeEventListener("hashchange", onChange);
}

/** Both windows load this page. The URL hash, set by src-tauri/src/windows.rs, picks the screen. */
export default function App() {
  const route = useSyncExternalStore(subscribe, () => location.hash.slice(1));
  return route === "quiz" ? <QuizWindow /> : <MainWindow route={route} />;
}
