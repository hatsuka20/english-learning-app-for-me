import { type FormEvent, useEffect, useState } from "react";
import { api, errorMessage } from "../../lib/api";
import type { Settings } from "../../lib/types";
import { ClaudeSection } from "./ClaudeSection";

const IS_DEBUG_BUILD = import.meta.env.DEV || import.meta.env.TAURI_ENV_DEBUG === "true";

interface Field {
  key: keyof Settings & (
    | "popup_interval_min"
    | "session_size"
    | "daily_limit"
    | "desired_retention"
    | "max_interval_days"
    | "day_start_hour"
    | "debug_day_offset"
  );
  label: string;
  help: string;
  unit: string;
  min: number;
  max: number;
  /** The input shows the stored value times this. */
  scale?: number;
}

const POPUP_FIELDS: Field[] = [
  {
    key: "popup_interval_min",
    label: "ポップアップの間隔",
    help: "前回のクイズを閉じてから、次に出すまでの時間です。",
    unit: "分",
    min: 1,
    max: 1440,
  },
  {
    key: "session_size",
    label: "1 回の問題数",
    help: "1 回のポップアップで続けて出す数の上限です。",
    unit: "問",
    min: 1,
    max: 50,
  },
];

const REVIEW_FIELDS: Field[] = [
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
  REVIEW_FIELDS.push({
    key: "debug_day_offset",
    label: "学習日を進める(開発用)",
    help: "翌日以降の出題を試すための設定です。リリース版には出ません。",
    unit: "日",
    min: 0,
    max: 3650,
  });
}

const DEFAULT_QUIET_HOURS = { start: "23:00", end: "07:00" };

export function SettingsTab() {
  const [settings, setSettings] = useState<Settings | null>(null);
  /** Null if this build cannot start with Windows. */
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [quietHoursEnabled, setQuietHoursEnabled] = useState(false);
  const [notice, setNotice] = useState<{ text: string; isError: boolean } | null>(null);

  useEffect(() => {
    Promise.all([api.getSettings(), api.getAutostart()]).then(
      ([settings, autostart]) => {
        setSettings(settings);
        setAutostart(autostart);
        setQuietHoursEnabled(settings.quiet_hours !== null);
      },
      (error) => setNotice({ text: errorMessage(error), isError: true }),
    );
  }, []);

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    try {
      // Read again: the app itself may have changed a setting that this form does not show.
      const changed = { ...(await api.getSettings()) };
      for (const { key, scale = 1 } of [...POPUP_FIELDS, ...REVIEW_FIELDS]) {
        changed[key] = Number(form.get(key)) / scale;
      }
      changed.pause_in_fullscreen = form.has("pause_in_fullscreen");
      changed.quiet_hours = quietHoursEnabled
        ? { start: `${form.get("quiet_start")}:00`, end: `${form.get("quiet_end")}:00` }
        : null;
      await api.setSettings(changed);
      if (autostart !== null) await api.setAutostart(form.has("autostart"));
      setNotice({ text: "保存しました。", isError: false });
    } catch (error) {
      setNotice({ text: errorMessage(error), isError: true });
    }
  }

  const message = notice && (
    <p
      className={notice.isError ? "notice error" : "notice"}
      role={notice.isError ? "alert" : "status"}
    >
      {notice.text}
    </p>
  );
  // Without settings there is no form to put the message into.
  if (!settings) return message;

  const quietHours = settings.quiet_hours ?? DEFAULT_QUIET_HOURS;
  return (
    <>
      <form
        className="settings"
        onSubmit={(event) => void save(event)}
        onChange={() => setNotice(null)}
      >
        <h2>常駐とポップアップ</h2>
        {autostart !== null && (
          <label className="check">
            <input type="checkbox" name="autostart" defaultChecked={autostart} />
            Windows の起動時に常駐する
          </label>
        )}
        {POPUP_FIELDS.map((field) => (
          <NumberSetting key={field.key} field={field} value={settings[field.key]} />
        ))}
        <label className="check">
          <input
            type="checkbox"
            name="pause_in_fullscreen"
            defaultChecked={settings.pause_in_fullscreen}
          />
          全画面のアプリやゲームの使用中は出さない
        </label>
        <div className="quiet-hours">
          <label className="check">
            <input
              type="checkbox"
              checked={quietHoursEnabled}
              onChange={(event) => setQuietHoursEnabled(event.target.checked)}
            />
            静音時間帯
          </label>
          {quietHoursEnabled && (
            <>
              <input
                type="time"
                name="quiet_start"
                aria-label="開始"
                required
                defaultValue={quietHours.start.slice(0, 5)}
              />
              から
              <input
                type="time"
                name="quiet_end"
                aria-label="終了"
                required
                defaultValue={quietHours.end.slice(0, 5)}
              />
              まで出さない
            </>
          )}
        </div>

        <h2>復習</h2>
        {REVIEW_FIELDS.map((field) => (
          <NumberSetting key={field.key} field={field} value={settings[field.key]} />
        ))}
        <div className="actions">
          <button type="submit" className="primary">
            保存
          </button>
          {message}
        </div>
      </form>
      <ClaudeSection />
    </>
  );
}

function NumberSetting({ field, value }: { field: Field; value: number }) {
  const { key, label, help, unit, min, max, scale = 1 } = field;
  return (
    <div className="setting">
      <label htmlFor={key}>{label}</label>
      <span>
        <input
          id={key}
          name={key}
          type="number"
          required
          min={min}
          max={max}
          defaultValue={Math.round(value * scale)}
          aria-describedby={`${key}-help`}
        />{" "}
        {unit}
      </span>
      <small id={`${key}-help`}>
        {help}({min}–{max})
      </small>
    </div>
  );
}
