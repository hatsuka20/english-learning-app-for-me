import { AddTab } from "./AddTab";
import { EditCard } from "./EditCard";
import { ListTab } from "./ListTab";
import { SettingsTab } from "./SettingsTab";

const TABS = [
  { route: "add", label: "登録" },
  { route: "list", label: "一覧" },
  { route: "settings", label: "設定" },
];

export function MainWindow({ route }: { route: string }) {
  const [screen, param] = route.split("/");
  const tab = screen === "edit" ? "list" : screen || "add";
  return (
    <>
      <nav className="tabs">
        {TABS.map(({ route, label }) => (
          <a key={route} href={`#${route}`} aria-current={route === tab ? "page" : undefined}>
            {label}
          </a>
        ))}
      </nav>
      <main className="page">
        {screen === "edit" ? (
          <EditCard key={param} id={Number(param)} />
        ) : tab === "list" ? (
          <ListTab />
        ) : tab === "settings" ? (
          <SettingsTab />
        ) : (
          // `#add/<text>` comes from the shortcut, with the copied text.
          <AddTab key={param} prefill={decode(param)} />
        )}
      </main>
    </>
  );
}

function decode(param: string | undefined): string {
  try {
    return param ? decodeURIComponent(param) : "";
  } catch {
    return "";
  }
}
