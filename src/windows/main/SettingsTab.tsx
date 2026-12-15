import { type FormEvent, useEffect, useState } from "react";
import { api, errorMessage } from "../../lib/api";
import type { Settings } from "../../lib/types";

const IS_DEBUG_BUILD = import.meta.env.DEV || import.meta.env.TAURI_ENV_DEBUG === "true";

interface Field {
  key: "desired_retention" | "max_interval_days" | "daily_limit" | "day_start_hour" | "debug_day_offset";
  label: string;
  help: string;
  unit: string;
  min: number;
  max: number;
  /** The input shows the stored value times this. */
  scale?: number;
}

const FIELDS: Field[] = [
  {
    key: "daily_limit",
    label: "1 日の上限",
    help: "超えた分は翌日に回ります。",
    unit: "枚",
    min: 1,
    max: 500,
  },
  {
    key: "desired_retention",
    label: "目標保持率",
    help: "高くすると忘れにくくなりますが、復習の回数が増えます。",
    unit: "%",
    min: 80,
    max: 95,
    scale: 100,
  },
  {
    key: "max_interval_days",
    label: "復習間隔の上限",
    help: "どれだけ覚えていても、この日数以内に一度は出題します。",
    unit: "日",
    min: 30,
    max: 3650,
  },
  {
    key: "day_start_hour",
    label: "1 日の区切り",
    help: "この時刻より前は前日として扱います。",
    unit: "時",
    min: 0,
    max: 23,
  },
];

if (IS_DEBUG_BUILD) {
  FIELDS.push({
    key: "debug_day_offset",
    label: "学習日を進める(開発用)",
    help: "翌日以降の出題を試すための設定です。リリース版には出ません。",
    unit: "日",
    min: 0,
    max: 3650,
  });
}

export function SettingsTab() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [notice, setNotice] = useState<{ text: string; isError: boolean } | null>(null);

  useEffect(() => {
    api.getSettings().then(setSettings, (error) =>
      setNotice({ text: errorMessage(error), isError: true }),
    );
  }, []);

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!settings) return;
    const form = new FormData(event.currentTarget);
    const changed = { ...settings };
    for (const { key, scale = 1 } of FIELDS) changed[key] = Number(form.get(key)) / scale;
    try {
      await api.setSettings(changed);
      setSettings(changed);
      setNotice({ text: "保存しました。", isError: false });
    } catch (error) {
      setNotice({ text: errorMessage(error), isError: true });
    }
  }

  return (
    <>
      {settings && (
        <form
          className="settings"
          onSubmit={(event) => void save(event)}
          onChange={() => setNotice(null)}
        >
          {FIELDS.map(({ key, label, help, unit, min, max, scale = 1 }) => (
            <div key={key} className="setting">
              <label htmlFor={key}>{label}</label>
              <span>
                <input
                  id={key}
                  name={key}
                  type="number"
                  required
                  min={min}
                  max={max}
                  defaultValue={Math.round(settings[key] * scale)}
                  aria-describedby={`${key}-help`}
                />{" "}
                {unit}
              </span>
              <small id={`${key}-help`}>
                {help}({min}–{max})
              </small>
            </div>
          ))}
          <div className="actions">
            <button type="submit" className="primary">
              保存
            </button>
          </div>
        </form>
      )}
      {notice && (
        <p
          className={notice.isError ? "notice error" : "notice"}
          role={notice.isError ? "alert" : "status"}
        >
          {notice.text}
        </p>
      )}
    </>
  );
}
