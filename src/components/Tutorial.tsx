import { useTranslation } from "react-i18next";
import { useStore } from "../StoreContext";
import { GlassCard } from "./GlassCard";

/** Short "before you start" guide: what to have on the iPhone and which settings to turn on. */
export const Tutorial = () => {
  const { t } = useTranslation();
  const [open, setOpen] = useStore<boolean>("tutorialOpen", true);
  const before = [1, 2, 3, 4];
  const after = [5, 6, 7];

  return (
    <section className="workspace-section">
      <div className="section-header">
        <p className="section-label">{t("tutorial.label")}</p>
        <button className="link-button" onClick={() => setOpen(!open)}>
          {open ? t("tutorial.hide") : t("tutorial.show")}
        </button>
      </div>
      {open && (
        <GlassCard className="panel tutorial">
          <div className="tutorial-columns">
            <div>
              <h3>{t("tutorial.before_title")}</h3>
              <ol className="tutorial-steps">
                {before.map((n) => (
                  <li key={n}>
                    <strong>{t(`tutorial.step${n}_title`)}</strong>
                    <span>{t(`tutorial.step${n}_text`)}</span>
                  </li>
                ))}
              </ol>
            </div>
            <div>
              <h3>{t("tutorial.after_title")}</h3>
              <ol className="tutorial-steps" start={5}>
                {after.map((n) => (
                  <li key={n}>
                    <strong>{t(`tutorial.step${n}_title`)}</strong>
                    <span>{t(`tutorial.step${n}_text`)}</span>
                  </li>
                ))}
              </ol>
            </div>
          </div>
          <p className="tutorial-note">{t("tutorial.note")}</p>
        </GlassCard>
      )}
    </section>
  );
};
