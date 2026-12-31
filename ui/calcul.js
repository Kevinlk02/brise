/** Calculatrice : + - * / ^ % et parenthèses. Rend null si ce n'est pas un calcul. */
export function calculer(brut) {
  let t = brut.toLowerCase().replace(/[\s\u202f\u00a0]/g, '').replace(/,/g, '.').replace(/[x×]/g, '*').replace(/÷/g, '/').replace(/%de/g, '%*').replace(/=$/, '');
  if (!/^[\d.+\-*/^%()]+$/.test(t) || !/\d/.test(t) || !/\d[%)]*[+\-*/^%]/.test(t) || /^[\d.]+-[\d.]+-[\d.]+$/.test(t)) return null;
  let i = 0;
  const somme = () => { let a = produit(); while (t[i] === '+' || t[i] === '-') { const o = t[i++], pc = /^(\d+\.?\d*)%(?![\d.(*/^%])/.exec(t.slice(i)); let b; if (pc) { i += pc[0].length; b = a * pc[1] / 100; } else b = produit(); a = o === '+' ? a + b : a - b; } return a; };
  const produit = () => { let a = signe(); while (t[i] === '*' || t[i] === '/') { const o = t[i++], b = signe(); a = o === '*' ? a * b : a / b; } return a; };
  const signe = () => t[i] === '-' ? (i++, -signe()) : t[i] === '+' ? (i++, signe()) : puissance();
  const puissance = () => { const a = atome(); return t[i] === '^' ? (i++, a ** signe()) : a; };
  const atome = () => {
    let a;
    if (t[i] === '(') { i++; a = somme(); if (t[i++] !== ')') throw 0; }
    else { const m = /^(\d+\.?\d*|\.\d+)/.exec(t.slice(i)); if (!m) throw 0; i += m[0].length; a = +m[0]; }
    while (t[i] === '%') { i++; a /= 100; }
    return a;
  };
  try { const r = somme(); if (i !== t.length || !Number.isFinite(r)) return null; return new Intl.NumberFormat('fr-FR', { maximumSignificantDigits: 12 }).format(r); } catch { return null; }
}
/** « minuteur 10 », « timer 1h30 », « minuteur 45 s ». Sans unité : des minutes. */
export function duree(m) {
  const r = /^(?:minuteur|timer|chrono)\s*(?:de\s+)?(.*)$/.exec(m); if (!r) return null;
  const p = r[1].trim(); let s = 0, x;
  if (!p) s = 300;
  else if (/^\d+$/.test(p)) s = +p * 60;
  else if (x = /^(\d+)\s*h(?:eures?)?\s*(\d+)?(?:\s*m\w*)?$/.exec(p)) s = +x[1] * 3600 + +(x[2] ?? 0) * 60;
  else if (x = /^(\d+)\s*m(?:in(?:utes?)?)?\s*(\d+)?(?:\s*s\w*)?$/.exec(p)) s = +x[1] * 60 + +(x[2] ?? 0);
  else if (x = /^(\d+)\s*s(?:ec(?:ondes?)?)?$/.exec(p)) s = +x[1];
  if (!s || s > 86400) return null;
  const h = Math.floor(s / 3600), n = Math.floor(s % 3600 / 60), c = s % 60;
  return { s, texte: [h && `${h} h`, n && `${n} min`, c && `${c} s`].filter(Boolean).join(' ') };
}
