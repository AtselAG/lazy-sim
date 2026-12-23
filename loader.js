// Starts the WebAssembly app. The module travels inside app.js, so any static host can serve it.
import './host.js';
import { boot } from './app.js';

// The app has its own texts; these are for when it cannot show them.
const STOPPED = {
  en: ['Lazy Sim stopped: ', 'Your circuit is saved. Reload the page to go on.'],
  es: ['Lazy Sim se detuvo: ', 'Tu circuito está guardado. Recarga la página para seguir.'],
  de: ['Lazy Sim wurde angehalten: ', 'Deine Schaltung ist gespeichert. Lade die Seite neu, um weiterzumachen.'],
  fr: ['Lazy Sim s’est arrêté : ', 'Ton circuit est enregistré. Recharge la page pour continuer.'],
  ru: ['Lazy Sim остановился: ', 'Схема сохранена. Перезагрузите страницу, чтобы продолжить.'],
  zh: ['Lazy Sim 已停止：', '你的电路已保存。请重新加载页面以继续。'],
};
const said = () => STOPPED[document.documentElement.lang] || STOPPED[(navigator.language || 'en').slice(0, 2)] || STOPPED.en;

const hide = () => { const b = document.getElementById('boot'); if (b) b.remove(); };
window.csFatal = (s) => {
  const f = document.getElementById('fatal');
  f.hidden = false;
  const [a, b] = said();
  f.textContent = a + s + '\n' + b;
  hide();
};
document.fonts.load('12px "JetBrains Mono"').catch(() => {});
document.fonts.load('600 12px "JetBrains Mono"').catch(() => {});
boot().then(() => { hide(); document.getElementById('fatal').hidden = true; }).catch((e) => window.csFatal(String((e && e.message) || e)));
