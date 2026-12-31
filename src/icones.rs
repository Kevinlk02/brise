//! Donne la même forme à toutes les icônes. Styles : tuiles, verre, mono (« origine » : rien).
use image::{imageops, Rgba, RgbaImage};
const N: u32 = 128;

/// Bord d'un carré très arrondi : 1 dedans, 0 dehors, adouci entre les deux.
fn forme(x: u32, y: u32) -> f32 { forme_reduite(x, y, 0.) }
fn forme_reduite(x: u32, y: u32, marge: f32) -> f32 {
    let r = N as f32 / 2. - 4. - marge;
    let f = |v: u32| ((v as f32 + 0.5 - N as f32 / 2.).abs() / r).powi(5);
    ((1. - (f(x) + f(y)).powf(0.2)) * r + 0.5).clamp(0., 1.)
}
fn lum(p: &Rgba<u8>) -> f32 { (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255. }
fn mel(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
fn rogner(i: &RgbaImage) -> Option<RgbaImage> {
    let (mut a, mut b, mut c, mut d) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, p) in i.enumerate_pixels() { if p[3] > 24 { a = a.min(x); b = b.min(y); c = c.max(x); d = d.max(y); } }
    (a <= c && b <= d).then(|| imageops::crop_imm(i, a, b, c - a + 1, d - b + 1).to_image())
}
/// Centre l'icône dans une toile, sans trop agrandir les très petites.
fn poser(i: &RgbaImage, taille: f32) -> RgbaImage {
    let k = (taille / i.width().max(i.height()) as f32).min(2.4);
    let (l, h) = (((i.width() as f32 * k) as u32).max(1), ((i.height() as f32 * k) as u32).max(1));
    let r = imageops::resize(i, l, h, imageops::FilterType::Lanczos3);
    let mut t = RgbaImage::new(N, N);
    imageops::overlay(&mut t, &r, (N as i64 - l as i64) / 2, (N as i64 - h as i64) / 2);
    t
}
/// Windows encadre d'un trait les icônes qui n'existent qu'en petit : on ne garde que le centre.
fn sans_cadre(i: RgbaImage) -> RgbaImage {
    if i.dimensions() != (N, N) { return i; }
    let (mut centre, mut anneau) = (0u32, 0u32);
    for (x, y, p) in i.enumerate_pixels() {
        let d = (x as i32 * 2 - 127).abs().max((y as i32 * 2 - 127).abs()) / 2;
        if p[3] > 24 { if d < 26 { centre += 1 } else if (30..48).contains(&d) { anneau += 1 } }
    }
    if centre > 200 && anneau < 60 { imageops::crop_imm(&i, 36, 36, 56, 56).to_image() } else { i }
}
pub fn styliser(i: RgbaImage, style: &str, teinte: [u8; 3]) -> RgbaImage {
    if !matches!(style, "tuiles" | "verre" | "mono") { return i; }
    let i = sans_cadre(i);
    let Some(c) = rogner(&i) else { return i };
    let ratio = c.width() as f32 / c.height() as f32;
    let couvre = c.pixels().map(|p| p[3] as f32 / 255.).sum::<f32>() / (c.width() * c.height()) as f32;
    // Déjà une tuile (Photoshop, Canva…) : elle remplit la forme au lieu d'être mise dans un cadre.
    let pleine = couvre > 0.86 && (0.9..1.12).contains(&ratio);
    // Couleur du pourtour, pour combler les coins et isoler le dessin.
    let (mut s, mut n) = ([0f32; 3], 0f32);
    for (x, y, p) in c.enumerate_pixels() {
        let (u, v) = (x as f32 / c.width() as f32, y as f32 / c.height() as f32);
        if p[3] > 200 && (!(0.1..0.9).contains(&u) || !(0.1..0.9).contains(&v)) { for k in 0..3 { s[k] += p[k] as f32; } n += 1.; }
    }
    let bord = s.map(|v| v / n.max(1.));
    let opaques: Vec<f32> = c.pixels().filter(|p| p[3] > 128).map(lum).collect();
    let moyenne = opaques.iter().sum::<f32>() / opaques.len().max(1) as f32;
    let (mini, maxi) = opaques.iter().fold((1f32, 0f32), |(a, b), v| (a.min(*v), b.max(*v)));
    let ecart = |p: &Rgba<u8>| (0..3).map(|k| (p[k] as f32 - bord[k]).powi(2)).sum::<f32>().sqrt();
    let ecart_max = c.pixels().filter(|p| p[3] > 128).map(ecart).fold(1f32, f32::max);
    let dessin = poser(&c, match (style, pleine) { ("verre", true) => 78., ("verre", false) => 80., ("tuiles" | "mono", true) => 124., _ => 84. });
    let t = teinte.map(|v| v as f32);
    // La couleur du logiciel, pour teinter légèrement son cadre (les gris comptent peu).
    let (mut s, mut n) = ([0f32; 3], 1e-3f32);
    for p in c.pixels().filter(|p| p[3] > 128) {
        let (a, b) = (p.0[..3].iter().max().unwrap(), p.0[..3].iter().min().unwrap());
        let w = ((a - b) as f32 / 255.).powi(2) + 0.002;
        for k in 0..3 { s[k] += p[k] as f32 * w; }
        n += w;
    }
    let ton = mel(s.map(|v| v / n), [255.; 3], 0.45);
    RgbaImage::from_fn(N, N, |x, y| {
        let f = forme(x, y);
        if f == 0. { return Rgba([0; 4]); }
        let p = dessin.get_pixel(x, y);
        let a = p[3] as f32 / 255.;
        let col = [p[0] as f32, p[1] as f32, p[2] as f32];
        let v = y as f32 / N as f32;
        // Un filet de lumière sur le bord haut, comme sur le verre du dock.
        let filet = (1. - (f - forme(x, y.saturating_sub(2))).abs().min(1.)).min(1.);
        let reflet = if style == "verre" { 0. } else { (1. - filet) * (1. - v) * 0.55 };
        let (c, alpha) = match style {
            "mono" => {
                let force = if pleine { (ecart(p) / ecart_max).powf(0.8) * a } else { a * (0.42 + 0.58 * if maxi - mini > 0.08 { (lum(p) - mini) / (maxi - mini) } else { 1. }).clamp(0., 1.) };
                (mel(mel([50., 53., 62.], [20., 22., 28.], v), t, force), 1.)
            }
            "verre" => {
                // Presque rien au centre, un anneau lumineux au bord : on voit le fond à travers.
                let bord = 1. - forme_reduite(x, y, 4.5);
                let fond = 0.15 + bord * (0.52 - 0.26 * v);
                let al = a + fond * (1. - a);
                (mel(mel(ton, [255.; 3], bord * 0.5), col, if al > 0. { a / al } else { 0. }), al)
            }
            _ if pleine => (mel(bord, col, a), 1.),
            _ => {
                let fond = if moyenne > 0.82 { mel([64., 68., 80.], [30., 33., 40.], v) } else { mel([255.; 3], [230., 233., 240.], v) };
                (mel(fond, col, a), 1.)
            }
        };
        let c = mel(c, [255.; 3], reflet);
        Rgba([c[0] as u8, c[1] as u8, c[2] as u8, (alpha.max(reflet) * f * 255.) as u8])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formes() {
        let rond = RgbaImage::from_fn(128, 128, |x, y| if (x as f32 - 64.).hypot(y as f32 - 64.) < 60. { Rgba([200, 30, 30, 255]) } else { Rgba([0; 4]) });
        for s in ["tuiles", "verre", "mono"] {
            let r = styliser(rond.clone(), s, [120, 180, 255]);
            assert_eq!(r.get_pixel(0, 0)[3], 0, "{s} : coin transparent");
            assert!(r.get_pixel(64, 64)[3] > 240, "{s} : centre opaque");
        }
        // Le cadre laisse voir le fond entre son bord et l'image.
        assert!((20..90).contains(&styliser(rond.clone(), "verre", [0; 3]).get_pixel(64, 14)[3]));
        // Une petite icône entourée d'un trait est agrandie, le trait disparaît.
        let petite = RgbaImage::from_fn(128, 128, |x, y| if (44..84).contains(&x) && (44..84).contains(&y) || x == 4 || y == 4 || x == 123 || y == 123 { Rgba([20, 90, 200, 255]) } else { Rgba([0; 4]) });
        assert_eq!(sans_cadre(petite).dimensions(), (56, 56));
        assert_eq!(sans_cadre(rond.clone()).dimensions(), (128, 128));
        assert_eq!(styliser(rond.clone(), "origine", [0; 3]), rond);
        let vide = RgbaImage::new(128, 128);
        assert_eq!(styliser(vide.clone(), "tuiles", [0; 3]), vide);
    }
}
