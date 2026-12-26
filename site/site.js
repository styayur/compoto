const root = document.documentElement;
const selectLanguage = (language) => {
  root.lang = language;
  document.title = language === "zh" ? "Compoto · 本地优先的安全计算与证据推理" : "Compoto · Local-first security computation";
};
if (navigator.language.startsWith("zh")) selectLanguage("zh");
document.querySelector("#language").addEventListener("click", () => selectLanguage(root.lang === "en" ? "zh" : "en"));

const buttons = document.querySelectorAll(".steps button");
const explanations = document.querySelectorAll(".detail p");
buttons.forEach((button, index) => button.addEventListener("click", () => {
  buttons.forEach((other) => other.setAttribute("aria-pressed", String(other === button)));
  explanations.forEach((item, i) => { item.hidden = index !== i; });
}));
