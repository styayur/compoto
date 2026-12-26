import { create } from "zustand";

type Language = "en" | "zh";
type Locale = { language: Language; setLanguage: (language: Language) => void };

const language = localStorage.getItem("compoto.language") === "zh" ? "zh" : "en";
document.documentElement.lang = language === "zh" ? "zh-CN" : "en";
const useLocale = create<Locale>((set) => ({
  language,
  setLanguage: (next) => {
    localStorage.setItem("compoto.language", next);
    document.documentElement.lang = next === "zh" ? "zh-CN" : "en";
    set({ language: next });
  },
}));

export function useText() {
  const language = useLocale((state) => state.language);
  return (english: string, chinese: string) => language === "zh" ? chinese : english;
}

export function LanguageSwitch() {
  const { language, setLanguage } = useLocale();
  return <button className="language-switch" lang={language === "en" ? "zh-CN" : "en"}
    onClick={() => setLanguage(language === "en" ? "zh" : "en")}>
    {language === "en" ? "简体中文" : "English"}
  </button>;
}
