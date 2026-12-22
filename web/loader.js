// Starts the WebAssembly app. The module travels inside app.js, so any static host can serve it.
import './host.js';
import { boot } from './app.js';

const hide = () => { const b = document.getElementById('boot'); if (b) b.remove(); };
window.csFatal = (s) => {
  const f = document.getElementById('fatal');
  f.hidden = false;
  f.textContent = 'Circuit Sim se detuvo: ' + s + '\nTu circuito está guardado. Recarga la página para seguir.';
  hide();
};
document.fonts.load('12px "JetBrains Mono"').catch(() => {});
document.fonts.load('600 12px "JetBrains Mono"').catch(() => {});
boot().then(hide).catch((e) => window.csFatal(String((e && e.message) || e)));
