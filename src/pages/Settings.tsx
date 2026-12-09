import "./Settings.css";
import { useStore } from "../StoreContext";
import { useEffect, useState } from "react";
import { LogLevel, useLogs } from "../LogContext";
import { Modal } from "../components/Modal";
import { Dropdown } from "../components/Dropdown";
import { toast } from "sonner";
import { invoke } from "@tauri-apps/api/core";
import { Virtuoso } from "react-virtuoso";
import { useTranslation } from "react-i18next";
import { DeviceInfo } from "../Device";

type SettingsProps = {
  ensureSelectedDevice: () => boolean;
  setSelectedDevice: (device: DeviceInfo | null) => void;
  platform: string;
  shortcutLabel: (mac: string, windows: string, linux?: string) => string;
  checkKeyring: () => Promise<void>;
};

// TODO: Fetch anisette list from server
// Old android servers
// let anisetteServers = [
//   ["ani.sidestore.io", "SideStore (.io)"],
//   ["ani.stikstore.app", "StikStore"],
//   ["ani.sidestore.app", "SideStore (.app)"],
//   ["ani.sidestore.zip", "SideStore (.zip)"],
//   ["ani.846969.xyz", "SideStore (.xyz)"],
//   ["ani.neoarz.xyz", "neoarz"],
//   ["ani.xu30.top", "SteX"],
//   ["anisette.wedotstud.io", "WE. Studio"],
// ];
// new mac/windows servers
let anisetteServers = [
  ["mac-ani.jkcoxson.com", "Jkcoxson"],
  ["ani.iloader.app", "iloader"],
  ["new.ani.sidestore.io", "SideStore (.io)"],
  ["ani3.stikstore.app", "StikStore"],
  ["ani2.iloader.app", "iloader (secondary)"], // fun fact: this is running on a dell optiplex sitting in my room
  // works ~50% of the time, and doesn't work with SMS 2FA
  // ["ani.jkcoxson.com", "Jkcoxson (Windows)"],
  // ["ani2.stikstore.app", "StikStore (Windows)"],
];

export const Settings = ({
  platform,
  shortcutLabel,
  checkKeyring,
}: SettingsProps) => {
  const { t } = useTranslation();
  const [anisetteServer, setAnisetteServer] = useStore<string>(
    "anisetteServer3-1",
    "mac-ani.jkcoxson.com",
  );

  const [overrideKeyring, setOverrideKeyring] = useStore<boolean>(
    "overrideKeyring",
    false,
  );
  // const [appIdDeletion, setAppIdDeletion] = useStore<boolean>(
  //   "appIdDeletion",
  //   false,
  // );
  const [logsOpen, setLogsOpen] = useState(false);
  const [logLevelFilter, setLogLevelFilter] = useState("3");
  const logs = useLogs();

  const anisetteOptions = anisetteServers.map(([value, label]) => ({
    value,
    label,
  }));
  const logLevelOptions = [
    // { value: String(LogLevel.Trace), label: "Trace" },
    { value: String(LogLevel.Debug), label: t("settings.debug") },
    { value: String(LogLevel.Info), label: t("settings.info") },
    { value: String(LogLevel.Warn), label: t("settings.warn") },
    { value: String(LogLevel.Error), label: t("settings.error") },
  ];
  const filteredLogs = logs.filter((log) => {
    return log.level >= Number(logLevelFilter);
  });


  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (event.key === undefined) return;
      const key = event.key.toLowerCase();
      const primaryPressed = platform === "mac" ? event.metaKey : event.ctrlKey;
      if (!primaryPressed) return;

      if (!event.shiftKey && key === "l") {
        event.preventDefault();
        setLogsOpen(true);
      }
    };

    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [platform]);

  useEffect(() => {
    (async () => {
      await invoke("force_disable_keyring", { force: overrideKeyring });
      checkKeyring();
    })();
  }, [overrideKeyring]);

  return (
    <>
      <div className="settings-container">
        <Dropdown
          label={t("settings.anisette_server")}
          labelId="anisette-label"
          options={anisetteOptions}
          value={anisetteServer}
          onChange={setAnisetteServer}
        />
        <div className="settings-buttons">
          <button onClick={() => setLogsOpen(true)}>
            {t("settings.view_logs")}
            <span
              aria-hidden="true"
              className="text-muted"
            >{` (${shortcutLabel("⌘L", "Ctrl+L")})`}</span>
          </button>
        </div>
        <Modal
          isOpen={logsOpen}
          close={() => setLogsOpen(false)}
          zIndex={9999999999}
        >
          <div className="log-outer">
            <div className="log-header">
              <h2>{t("settings.logs")}</h2>
              <button
                onClick={() => {
                  const logText = filteredLogs
                    .map(
                      (log) =>
                        `[${log.timestamp}] [${LogLevel[log.level]}] ${log.target ? `<${log.target}>` : ""} ${log.message}`,
                    )
                    .join("\n");
                  navigator.clipboard.writeText("```\n" + logText + "\n```");
                  toast.success(t("common.copied_success"));
                }}
              >
                {t("common.copy_to_clipboard")}
              </button>
            </div>
            <Dropdown
              label={t("settings.log_level")}
              labelId="log-level-label"
              options={logLevelOptions}
              value={logLevelFilter}
              onChange={setLogLevelFilter}
            />
            {filteredLogs.length > 0 ? (
              <Virtuoso
                className="log-inner"
                data={filteredLogs}
                followOutput="smooth"
                initialTopMostItemIndex={filteredLogs.length - 1}
                itemContent={(_index, log) => (
                  <div className="log-entry">
                    <span style={{ color: "gray" }}>[{log.timestamp}]</span>{" "}
                    {getHtmlForLevel(log.level)}{" "}
                    {log.target ? (
                      <span style={{ color: "#aaa" }}>{log.target}</span>
                    ) : (
                      ""
                    )}{" "}
                    {log.message}
                  </div>
                )}
              />
            ) : (
              <pre className="log-inner">
                <div className="log-entry">{t("settings.no_logs_yet")}</div>
              </pre>
            )}
          </div>
        </Modal>
        <div>
          <label className="settings-label">
            {t("settings.dont_use_keyring")}
            <input
              type="checkbox"
              checked={overrideKeyring}
              onChange={(e) => {
                setOverrideKeyring(e.target.checked);
              }}
            />
          </label>
          <span className="settings-hint">
            {t("settings.dont_use_keyring_message")}
          </span>
        </div>
        {/* <div>
          <label className="settings-label">
            Allow App ID deletion:
            <input
              type="checkbox"
              checked={appIdDeletion}
              onChange={(e) => {
                setAppIdDeletion(e.target.checked);
              }}
            />
          </label>
          <span className="settings-hint">
            Not recommended for free dev accounts, this just hides them from the
            list. You still need to wait for them to expire to free up space.
          </span>
        </div> */}
      </div>
    </>
  );
};

// convert level to a properly colored html string
function getHtmlForLevel(level: LogLevel) {
  switch (level) {
    case LogLevel.Trace:
      return <span style={{ color: "purple" }}>[TRACE]</span>;
    case LogLevel.Debug:
      return <span style={{ color: "blue" }}>[DEBUG]</span>;
    case LogLevel.Info:
      return <span style={{ color: "green" }}>[INFO]</span>;
    case LogLevel.Warn:
      return <span style={{ color: "orange" }}>[WARN]</span>;
    case LogLevel.Error:
      return <span style={{ color: "red" }}>[ERROR]</span>;
    default:
      return <span>[UNKNOWN]</span>;
  }
}
