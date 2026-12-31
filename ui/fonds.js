/** Les fonds animés de Brise : une image calculée par la carte graphique, sans vidéo ni fichier à charger. */
const COMMUN = `#version 300 es
precision highp float; uniform vec2 R; uniform float T; out vec4 S;
float h(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float n(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
float fbm(vec2 p){float s=0.,a=.5;for(int i=0;i<5;i++){s+=a*n(p);p=mat2(1.6,1.2,-1.2,1.6)*p;a*=.5;}return s;}
float s3(float a,float b,float x){return smoothstep(a,b,x);}
vec3 rvb(int c){return pow(vec3((c>>16)&255,(c>>8)&255,c&255)/255.,vec3(2.2));}
vec3 image(vec2 u,vec2 p);
void main(){vec2 u=gl_FragCoord.xy/R,p=vec2(u.x*R.x/R.y,u.y);vec3 c=pow(max(image(u,p),0.),vec3(1./2.2));S=vec4(c+(h(gl_FragCoord.xy+fract(T))-.5)/200.,1);}
`;
const FONDS = {
  sahel: `
float dune(float x,float i){return .10*sin(x*(1.3+i*.35)+i*2.1)+.045*sin(x*(3.1-i*.3)+i*4.7)+.012*sin(x*7.+i);}
vec3 image(vec2 u,vec2 p){float as=R.x/R.y;
 vec3 c=mix(rvb(0xf6cf9f),rvb(0x6fa3c8),s3(.45,.78,u.y));c=mix(c,rvb(0x1d4a80),s3(.66,1.08,u.y));
 vec2 so=vec2(as*.735,.615);float d=length(p-so);c+=rvb(0xffd9a0)*.55*exp(-d*5.5);c+=rvb(0xffb870)*.18*exp(-d*1.7);
 c=mix(c,rvb(0xfff1d6),s3(.0575,.0545,d));
 float nu=fbm(vec2(p.x*1.5-T*.012,p.y*8.+T*.004));c=mix(c,rvb(0xffe6c8),s3(.52,.85,nu)*.34*s3(.5,.66,u.y)*s3(1.,.72,u.y));
 for(int k=0;k<4;k++){float i=float(k),b=.50-i*.125,H=b+dune(p.x+i*3.3,i),e=H-u.y;
  // Le sable qui s'envole des crêtes
  float v=n(vec2(p.x*7.-T*(1.1+i*.35),(u.y-H)*70.+i*9.))*n(vec2(p.x*2.2-T*.45+i*5.,T*.12));
  float vol=s3(.30,.75,v)*exp(-max(-e,0.)*(58.-i*7.))*step(e,0.);c=mix(c,rvb(0xffe2b8),vol*.62);
  if(e>0.){float x=p.x+i*3.3+e*(1.2-.2*i),q=.004,pe=(dune(x+q,i)-dune(x-q,i))/(2.*q);
   float l=s3(-.13,.12,pe+.03*(n(vec2(x*6.,e*9.))-.5));
   vec3 o=mix(rvb(0xb9683c),rvb(0x4a1c14),i/3.),cl=mix(rvb(0xe9ae7c),rvb(0xb35e35),i/3.);
   vec3 s=mix(o,cl,l);float g=2.+i*1.4;
   s*=1.+.055*sin((e*150./g+n(vec2(x*3.,e*7.))*5.+x*5.)-T*.16)*s3(0.,.03,e)*l;
   s+=rvb(0xffd9a8)*.30*exp(-e*170.)*l;s=mix(s,rvb(0xf0bd90),(1.-i/3.)*.34);s*=1.-.45*s3(.05,.42,e)*(i/3.);
   c=mix(c,s,s3(0.,1.6/R.y,e));}}
 for(int k=0;k<2;k++){float i=float(k);vec2 g=vec2(p.x*(7.+i*5.)-T*(1.5+i*.8),u.y*(30.+i*20.)+sin(T*.5+p.x*3.)*.35),z=floor(g);float r=h(z+i*7.);vec2 f=fract(g)-.5-(vec2(h(z+3.),h(z+5.))-.5)*.6;
  c+=rvb(0xffe3bd)*step(.93,r)*s3(.09,.0,length(f*vec2(.22,1.)))*.06*s3(.62,.15,u.y);}
 return c;}`,
  minuit: `
float dune(float x){return .115+.05*sin(x*1.4+.6)+.02*sin(x*3.3+2.);}
float ell(vec2 p,vec2 r){return length(p/r)-1.;}
vec3 image(vec2 u,vec2 p){float as=R.x/R.y;
 vec3 c=mix(rvb(0x1c2c52),rvb(0x070b18),s3(.08,.75,u.y));c=mix(c,rvb(0x4a3a5e),.55*exp(-max(u.y-.12,0.)*9.));
 vec2 o=vec2(as*.62,-.25),q=p-o;float a=T*.0045;q=mat2(cos(a),-sin(a),sin(a),cos(a))*q;
 float ax=dot(q,normalize(vec2(-.52,.85))),tr=dot(q,normalize(vec2(.85,.52)))-.02;
 float br=exp(-tr*tr*13.),f=fbm(q*3.2+3.),po=fbm(q*6.5+9.);
 c+=br*(rvb(0x6f7fc4)*.42*f*f*2.+rvb(0xc79ac0)*.22*s3(.45,.8,f))*s3(.75,.3,po*br);
 for(int k=0;k<3;k++){float i=float(k),z=26.+i*30.;vec2 g=q*z,id=floor(g);float r=h(id+i*31.);vec2 w=fract(g)-.5-(vec2(h(id+1.7),h(id+8.1))-.5)*.7;
  float s=step(.86-br*.13,r),sc=.6+.4*sin(T*(.7+r*2.6)+r*60.),t=(.045+.075*pow(h(id+4.4),7.));
  c+=s*sc*mix(rvb(0xffd9b8),rvb(0xc4d6ff),h(id+2.2))*(s3(t,0.,length(w))+.22*s3(t*4.,0.,length(w))*step(.075,t))*(1.05-i*.24);}
 // Une étoile filante toutes les onze secondes
 float cy=T/11.,m=floor(cy),x=fract(cy)*11.;vec2 de=vec2(as*(.25+.6*h(vec2(m,2.))),.72+.22*h(vec2(m,5.))),di=normalize(vec2(-1.,-.42));vec2 w=p-de-di*x*1.15;float lo=dot(w,-di),la=abs(dot(w,vec2(-di.y,di.x)));
 c+=step(x,.75)*s3(0.,.12,x)*s3(.75,.4,x)*step(0.,lo)*exp(-lo*9.)*s3(.0028,0.,la)*vec3(1.1,1.2,1.4);
 // Un acacia sur la dune
 float H=dune(p.x);vec2 b=vec2(as*.215,dune(as*.215)-.006),t=p-b;t.x-=.004*sin(T*.55)*t.y*9.;
 float br1=abs(t.x-.018*sin(t.y*13.))-mix(.0065,.0032,s3(0.,.16,t.y));float tronc=max(br1,max(-t.y,t.y-.17));
 for(int k=0;k<4;k++){float s=float(k)*.034-.051;vec2 v=t-vec2(.004,.095);float l=clamp(v.y/.085,0.,1.);tronc=min(tronc,max(abs(v.x-s*1.7*l)-.0024,max(-v.y,v.y-.085)));}
 float bo=.32*(n(t*85.)-.5)+.22*(n(t*190.)-.5);float fe=min(min(ell(t-vec2(-.045,.182),vec2(.085,.017))+bo,ell(t-vec2(.055,.192),vec2(.092,.019))+bo),ell(t-vec2(.004,.208),vec2(.075,.016))+bo);
 vec3 no=rvb(0x03050b);c=mix(c,no,s3(.0012,-.0008,tronc));c=mix(c,no,s3(.06,-.06,fe));
 float e=H-u.y;c=mix(c,mix(rvb(0x0a0f1f),rvb(0x03050b),s3(0.,.12,e))+rvb(0x5b6aa8)*.16*exp(-max(e,0.)*160.),s3(-.5/R.y,1./R.y,e));
 return c;}`,
  lagune: `
float ca(vec2 p,float t){p=mod(p*6.2832,6.2832)-250.;vec2 i=p;float c=1.;for(int k=0;k<5;k++){float v=t*(1.-3.5/float(k+1));i=p+vec2(cos(v-i.x)+sin(v+i.y),sin(v-i.y)+cos(v+i.x));c+=1./length(vec2(p.x/(sin(i.x+v)/.005),p.y/(cos(i.y+v)/.005)));}c/=5.;c=1.17-pow(c,1.4);return pow(abs(c),8.);}
vec3 image(vec2 u,vec2 p){float t=T*.32;
 float fo=fbm(p*1.15+vec2(3.,8.)+.04*vec2(sin(t*.5),cos(t*.4)))+.32*(u.x-u.y)-.04;
 vec3 c=mix(rvb(0x04485a),rvb(0x0e8f96),s3(.28,.55,fo));c=mix(c,rvb(0x55cfc0),s3(.5,.74,fo));c=mix(c,rvb(0xd3ecc9),s3(.7,.98,fo));
 vec2 w=p+.018*vec2(n(p*4.+t),n(p*4.-t+7.));float a=ca(w*.95,t*1.5+23.),b=ca(mat2(.8,.6,-.6,.8)*w*.6+.37,t*1.2+51.);
 c+=(min(a,1.8)*.85+min(b,1.8)*.55)*mix(rvb(0x38b9c0),rvb(0xf4ffe6),s3(.35,.85,fo))*mix(.32,1.,s3(.3,.8,fo));
 c*=1.-.10*n(p*2.1+t*.3);
 return c*(1.-.28*length(u-.5));}`,
  brise: `
vec3 image(vec2 u,vec2 p){float t=T*.10;
 vec3 c=mix(rvb(0xcfe5fb),rvb(0x2f6fd6),s3(-.1,1.05,u.y+.18*(u.x-.5)));c=mix(c,rvb(0xffe9d6),.55*exp(-3.2*length(u-vec2(.86,.12))));
 for(int k=0;k<8;k++){float i=float(k),y=.86-i*.118;
  float w=.085*sin(p.x*(1.15+.09*i)+t*(1.5+.13*i)+i*.85)+.040*sin(p.x*2.5-t*1.9+i*1.7)+.05*(n(vec2(p.x*.8+t*.6,i*3.))-.5);
  float d=y+w-u.y,ep=.11+.06*sin(p.x*.9+t+i*1.3);
  float m=s3(0.,1.8/R.y,d),g=clamp(d/ep,0.,1.);
  vec3 cl=mix(rvb(0xffffff),rvb(0x5fa4f2),i/7.),so=mix(rvb(0x9cc8f8),rvb(0x164a9e),i/7.);
  vec3 r=mix(cl,so,pow(g,.62));float al=m*(1.-s3(.72,1.35,d/ep))*.66;
  c*=1.-.13*s3(-.05,0.,d)*(1.-m);c=mix(c,r,al);c+=vec3(.35)*exp(-max(d,0.)*230.)*m*.42;}
 return c;}`,
  clair: `
vec3 image(vec2 u,vec2 p){float as=R.x/R.y,t=T*.018;
 vec3 c=mix(rvb(0xffe3c4),rvb(0xa9d0ee),s3(.42,.80,u.y));c=mix(c,rvb(0x6aa8dc),s3(.75,1.1,u.y));
 vec2 so=vec2(as*.30,.545);float d=length(p-so);c+=rvb(0xffdca8)*.75*exp(-d*3.6);c=max(c,vec3(1.)*s3(.056,.044,d)*vec3(1.35,1.28,1.12));
 float ha=fbm(vec2(p.x*1.1-t*.8,p.y*5.));c=mix(c,rvb(0xffffff),.42*s3(.5,.85,ha)*s3(.6,.8,u.y));
 for(int k=0;k<6;k++){float i=float(k),z=1.+i*.42;vec2 q=vec2(p.x*(2.7-i*.27)+t*(1.4+i*.95)+i*7.3,i*2.7+t*.7);
  float H=.525-i*.088+.135*(fbm(q)-.5)*z+.045*(fbm(vec2(q.x*3.6,q.y+t*2.))-.5)*z,e=H-u.y;
  float vo=fbm(vec2(p.x*(5.-i*.4)+t*(2.+i)+i*4.,u.y*(8.-i*.7)+i*2.));
  vec3 o=mix(rvb(0xc4cfe6),rvb(0x8fa9d0),i/5.),l=mix(rvb(0xffe9d2),rvb(0xffffff),i/5.);
  vec3 s=mix(l,o,s3(-.02,.15,e-.13*(vo-.42)));s+=rvb(0xffd9a8)*.35*exp(-d*3.)*(1.-i/6.);
  c=mix(c,s,s3(-.012-.004*i,.022+.004*i,e+.022*(vo-.5)));}
 return c;}`,
};
/** `finesse` : part des pixels calculés ; l'écran agrandit le reste sans que cela se voie sur ces images douces. */
export function creerFond(toile, { ips = 30, finesse = .75, photo = null } = {}) {
  const g = toile.getContext('webgl2', { alpha: false, antialias: false, depth: false, stencil: false, powerPreference: 'low-power' });
  if (!g) return null;
  const voile = toile.cloneNode(); voile.removeAttribute('id'); voile.className = 'voile'; toile.after(voile);
  let cache = {}, sommet, prog = null, actuel = '', temps = 40, vitesse = 0, but = 0, avant = 0, boucle = 0, prise = 0;
  const nuancer = (t, s) => { const o = g.createShader(t); g.shaderSource(o, s); g.compileShader(o); return o; };
  function programme(id) {
    if (cache[id]) return cache[id];
    sommet ??= nuancer(g.VERTEX_SHADER, '#version 300 es\nvoid main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.-1.,0,1);}');
    const p = g.createProgram(); g.attachShader(p, sommet); g.attachShader(p, nuancer(g.FRAGMENT_SHADER, COMMUN + FONDS[id])); g.linkProgram(p);
    return cache[id] = g.getProgramParameter(p, g.LINK_STATUS) ? { p, R: g.getUniformLocation(p, 'R'), T: g.getUniformLocation(p, 'T') } : null;
  }
  function dessiner() { if (!prog) return; g.viewport(0, 0, toile.width, toile.height); g.uniform2f(prog.R, toile.width, toile.height); g.uniform1f(prog.T, temps); g.drawArrays(g.TRIANGLES, 0, 3); }
  /** Une petite copie floue : c'est elle qu'on voit à travers le verre du dock. */
  function copier() {
    prise = performance.now(); if (!photo || !prog) return; dessiner();
    const c = document.createElement('canvas'); c.width = 384; c.height = Math.round(384 * toile.height / toile.width);
    const x = c.getContext('2d'); x.filter = 'blur(5px)'; x.drawImage(toile, -8, -8, c.width + 16, c.height + 16); photo(c.toDataURL('image/jpeg', .85));
  }
  /** L'ancienne image s'efface sur la nouvelle. */
  function fondu() { dessiner(); voile.width = toile.width >> 1; voile.height = toile.height >> 1; voile.getContext('2d').drawImage(toile, 0, 0, voile.width, voile.height); const a = voile.animate({ opacity: [1, 0] }, { duration: 900, easing: 'ease-in-out' }); a.onfinish = () => { voile.width = voile.height = 1; }; }
  function tour(t) {
    boucle = requestAnimationFrame(tour); if (t - avant < 1000 / ips - 2) return;
    const dt = Math.min(.1, (t - avant) / 1000); avant = t;
    // Le mouvement démarre et ralentit doucement au lieu de se couper net.
    vitesse += Math.sign(but - vitesse) * Math.min(Math.abs(but - vitesse), dt / 1.4);
    temps += dt * vitesse * vitesse * (3 - 2 * vitesse);
    // Après une dizaine d'heures, les nombres deviennent trop grands pour la carte graphique : on repart, sous un fondu.
    if (temps > 36000) { fondu(); temps = 40; }
    dessiner(); if (t - prise > 45000) copier();
    if (!but && !vitesse) { arreter(); copier(); }
  }
  const arreter = () => { cancelAnimationFrame(boucle); boucle = 0; }, partir = () => { if (!boucle && prog && (but || vitesse)) { avant = performance.now(); boucle = requestAnimationFrame(tour); } };
  const tailler = () => { toile.width = Math.max(1, Math.round(innerWidth * devicePixelRatio * finesse)); toile.height = Math.max(1, Math.round(innerHeight * devicePixelRatio * finesse)); dessiner(); };
  let attente = 0; addEventListener('resize', () => { tailler(); clearTimeout(attente); attente = setTimeout(copier, 300); });
  // La carte graphique peut se réinitialiser (pilote mis à jour, sortie de veille) : tout est recréé.
  toile.addEventListener('webglcontextlost', e => { e.preventDefault(); arreter(); prog = null; cache = {}; sommet = null; });
  toile.addEventListener('webglcontextrestored', () => { const id = actuel; actuel = ''; choisir(id); });
  /** Un nom de fond, ou vide pour laisser voir celui de Windows. Rend faux si la carte graphique n'en est pas capable. */
  function choisir(id) {
    if (id === actuel) return true; const avantLui = actuel; actuel = FONDS[id] ? id : '';
    if (!actuel) { arreter(); vitesse = 0; prog = null; toile.classList.remove('la'); return true; }
    if (avantLui && prog) fondu();
    prog = programme(actuel); if (!prog) { actuel = ''; toile.classList.remove('la'); return false; }
    g.useProgram(prog.p); tailler(); copier(); toile.classList.add('la'); partir(); return true;
  }
  return { choisir, animer(oui) { but = oui ? 1 : 0; partir(); }, etat: () => ({ actuel, tourne: !!boucle, temps, vitesse }) };
}
