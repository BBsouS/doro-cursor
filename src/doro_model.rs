use crate::config::{CharacterPreset, OutlineStyle, PixelStyle};
use crate::math::{lerp, morph, smoothstep, Camera25D, Vec2, Vec3};
use crate::outline::{over, Outline, Pixel, INK, WHITE};
use std::f32::consts::{PI, TAU};
use tiny_skia::Pixmap;

const PINK: Pixel = [255,157,194,255];
const ROSE: Pixel = [90,39,68,255];
const SHADE: Pixel = [232,116,159,255];
const GLOSS: Pixel = [255,203,224,255];
const COOL: Pixel = [233,230,244,255];
const CREASE: Pixel = [142,134,168,255];
const BOW: Pixel = [123,86,189,255];
const BOW_FOLD: Pixel = [68,43,102,255];
const FRILL: Pixel = [108,95,136,255];
const PLUM: Pixel = [105,73,160,255];
const VIOLET: Pixel = [127,104,181,255];
const LILAC: Pixel = [200,183,240,255];
const BLUSH: Pixel = [255,200,214,255];
const KB_TOP: Pixel = [242,238,250,255];
const KB_BEVEL: Pixel = [152,140,182,255];
const KB_WELL: Pixel = [212,202,232,255];
const KB_KEY_WHITE: Pixel = [255,252,255,255];
const KB_KEY_PINK: Pixel = [255,212,230,255];
const KB_KEY_LIT: Pixel = [255,152,198,255];

#[derive(Clone, Copy, Debug)]
pub struct DoroPose {
    pub head_yaw: f32,
    pub body_yaw: f32,
    pub walk_phase: f32,
    pub speed_norm: f32,
    pub walk_bounce: f32,
    pub blink: f32,
    pub ribbon_sway: f32,
    pub pitch_lean: f32,
    pub paw_punch_left: f32,
    pub paw_punch_right: f32,
    pub hop_y: f32,
    pub roll_tilt: f32,
    pub paddle: f32,
    pub happy_eyes: f32,
    pub squash: f32,
    pub dizzy: f32,
    pub dizzy_phase: f32,
    pub sleep: f32,
    pub sleep_z_phase: f32,
    pub drag: f32,
    pub typing: f32,
    pub typing_left: f32,
    pub typing_right: f32,
    #[allow(dead_code)]
    pub typing_fast: f32,
}

impl Default for DoroPose {
    fn default() -> Self {
        Self {
            head_yaw: 0.,
            body_yaw: 0.,
            walk_phase: 0.,
            speed_norm: 0.,
            walk_bounce: 1.,
            blink: 0.,
            ribbon_sway: 0.,
            pitch_lean: 0.,
            paw_punch_left: 0.,
            paw_punch_right: 0.,
            hop_y: 0.,
            roll_tilt: 0.,
            paddle: 0.,
            happy_eyes: 0.,
            squash: 0.,
            dizzy: 0.,
            dizzy_phase: 0.,
            sleep: 0.,
            sleep_z_phase: 0.,
            drag: 0.,
            typing: 0.,
            typing_left: 0.,
            typing_right: 0.,
            typing_fast: 0.,
        }
    }
}

pub fn canvas_size_for_scale(s: f32) -> u32 {
    (136. * s).ceil() as u32
}

pub fn canvas_size_for(character: CharacterPreset, s: f32) -> u32 {
    let _ = character;
    canvas_size_for_scale(s)
}

#[derive(Copy, Clone)]
pub(crate) struct Map {
    pub(crate) origin: Vec2,
    pub(crate) x: Vec2,
    pub(crate) y: Vec2,
}

impl Map {
    pub(crate) fn new(x: f32, y: f32, sx: f32, sy: f32, angle: f32) -> Self {
        let (s,c) = angle.sin_cos();
        Self { origin: Vec2::new(x,y), x: Vec2::new(c*sx,s*sx), y: Vec2::new(s*sy,-c*sy) }
    }

    pub(crate) fn at(self, x: f32, y: f32) -> Vec2 {
        self.origin.add(self.x.scale(x)).add(self.y.scale(y))
    }

    pub(crate) fn local(self, x: f32, y: f32, sx: f32, sy: f32) -> Self {
        Self { origin: self.at(x,y), x: self.x.scale(sx), y: self.y.scale(sy) }
    }

    pub(crate) fn rotated(self, s: f32, c: f32) -> Self {
        Self { origin: self.origin, x: self.x.scale(c).add(self.y.scale(s)),
            y: self.y.scale(c).sub(self.x.scale(s)) }
    }

    pub(crate) fn path(self, x: f32, y: f32) -> Path {
        let mut path = Path { map: self, pts: [Vec2::default(); 512], len: 0 };
        path.l(x,y);
        path
    }

    pub(crate) fn oval(self, x: f32, y: f32, w: f32, h: f32) -> Path {
        let mut path = self.local(x,y,w,h).path(0.,1.);
        let k = 0.552285;
        path.c(k,1.,1.,k,1.,0.).c(1.,-k,k,-1.,0.,-1.)
            .c(-k,-1.,-1.,-k,-1.,0.).c(-1.,k,-k,1.,0.,1.);
        path
    }

    pub(crate) fn contour<const N: usize>(self, pts: &[Vec2; N]) -> Path {
        let mut p = self.path(pts[0].x,pts[0].y);
        for i in 0..N {
            let a = pts[i];
            let b = pts[(i+1)%N];
            let c = a.add(b.sub(pts[(i+N-1)%N]).scale(1./6.));
            let d = b.sub(pts[(i+2)%N].sub(a).scale(1./6.));
            p.c(c.x,c.y,d.x,d.y,b.x,b.y);
        }
        p
    }
}

// Flatten cubics in device space into bounded stack storage. The curvature
// bound sets the sampling rate independently of scale, squash and rotation.
pub(crate) struct Path {
    pub(crate) map: Map,
    pub(crate) pts: [Vec2; 512],
    pub(crate) len: usize,
}

impl Path {
    pub(crate) fn push(&mut self, v: Vec2) {
        debug_assert!(self.len < self.pts.len(), "Path buffer overflow");
        if self.len < self.pts.len() {
            self.pts[self.len] = v;
            self.len += 1;
        }
    }

    pub(crate) fn l(&mut self, x: f32, y: f32) -> &mut Self {
        self.push(self.map.at(x,y));
        self
    }

    pub(crate) fn c(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) -> &mut Self {
        let a = self.pts[self.len-1];
        let b = self.map.at(x1,y1);
        let c = self.map.at(x2,y2);
        let d = self.map.at(x,y);
        let curve = a.add(c).sub(b.scale(2.)).length().max(b.add(d).sub(c.scale(2.)).length());
        let count = (curve * 6.).sqrt().ceil().clamp(3.,20.) as usize;
        for i in 1..=count {
            let t = i as f32 / count as f32;
            let s = 1. - t;
            self.push(a.scale(s*s*s).add(b.scale(3.*s*s*t))
                .add(c.scale(3.*s*t*t)).add(d.scale(t*t*t)));
        }
        self
    }
}

pub(crate) struct Canvas<'a> {
    pub(crate) n: usize,
    pub(crate) dst: &'a mut [Pixel],
    pub(crate) clip: &'a mut [u8],
    pub(crate) row: &'a mut [f32],
    pub(crate) clipped: bool,
    pub(crate) opacity: f32,
    pub(crate) unit: f32,
}

impl Canvas<'_> {
    pub(crate) fn mask(&mut self, p: &Path, color: Pixel) {
        self.clip.fill(0);
        self.paint(p, color, true);
        self.clipped = true;
    }

    pub(crate) fn fill(&mut self, p: &Path, color: Pixel) {
        self.paint(p, color, false);
    }

    // Two analytic horizontal coverage samples per supersampled row.
    // Only the span touched by the current path needs clearing.
    fn paint(&mut self, path: &Path, color: Pixel, mask: bool) {
        if self.opacity <= 0. || path.len < 2 { return; }
        let pts = &path.pts[..path.len];
        let n = self.n;
        let mut top = n as f32;
        let mut bottom = 0f32;
        for p in pts {
            top = top.min(p.y);
            bottom = bottom.max(p.y);
        }
        let mut hits = [0f32; 384];
        let y_start = top.floor().max(0.) as usize;
        let y_end = (bottom.ceil().max(0.) as usize).min(n);
        for y in y_start..y_end {
            let (mut left, mut right) = (n,0);
            for offset in [0.25,0.75] {
                let h = y as f32 + offset;
                let mut a = pts[pts.len()-1];
                let mut count = 0;
                for &b in pts {
                    if (a.y > h) != (b.y > h) && count < hits.len() {
                        let x = a.x + (b.x-a.x)*((h-a.y)/(b.y-a.y));
                        let mut j = count;
                        while j > 0 && hits[j-1] > x {
                            hits[j] = hits[j-1];
                            j -= 1;
                        }
                        hits[j] = x;
                        count += 1;
                    }
                    a = b;
                }
                for span in hits[..count].chunks_exact(2) {
                    let lo = span[0].max(0.);
                    let hi = span[1].min(n as f32);
                    if hi <= lo { continue; }
                    left = left.min(lo as usize);
                    right = right.max(hi.ceil() as usize);
                    for x in lo as usize..hi.ceil() as usize {
                        self.row[x] += (hi.min(x as f32+1.) - lo.max(x as f32))*0.5;
                    }
                }
            }
            for x in left..right {
                let i = y*n+x;
                let mut a = self.row[x]*self.opacity;
                self.row[x] = 0.;
                if self.clipped { a *= self.clip[i] as f32 / 255.; }
                if mask { self.clip[i] = (a*255.+0.5) as u8; }
                over(&mut self.dst[i],color,a);
            }
        }
    }

    // Expand the open centreline after transforming its controls.
    pub(crate) fn stroke(&mut self, path: &Path, color: Pixel, width: f32, taper: bool) {
        if path.len < 2 || self.opacity <= 0. { return; }
        let r = 0.5*width*self.unit;
        let pts = &path.pts[..path.len];
        let mut band = path.map.path(0.,0.);
        band.len = 0;
        let end = path.len-1;
        let stride = if path.len > 250 { 2 } else { 1 };
        let count = (path.len + stride - 1) / stride;
        let last_idx = (count - 1) * stride;
        for j in 0..count*2 {
            let k_idx = j.min(2*count-1-j);
            let i = (k_idx * stride).min(end);
            let prev_i = i.saturating_sub(stride);
            let next_i = (i + stride).min(end);
            let d = pts[next_i].sub(pts[prev_i]);
            let mut k = if j >= count { -r } else { r };
            if taper { k *= (PI*i as f32/last_idx.max(1) as f32).sin().max(0.).sqrt(); }
            band.push(pts[i].add(Vec2::new(-d.y,d.x).scale(k/d.length().max(0.0001))));
        }
        self.fill(&band,color);
        if !taper {
            for v in [pts[0],pts[end]] {
                self.fill(&Map::new(v.x,v.y,r,r,0.).oval(0.,0.,1.,1.),color);
            }
        }
    }

    // Rose/crease lines taper to zero at both tips, facial strokes have round terminals.
    pub(crate) fn line(&mut self, path: &Path, color: Pixel, width: f32) {
        self.stroke(path, color, width, matches!(color, ROSE | CREASE | BOW_FOLD | FRILL));
    }
}

pub struct Renderer {
    pub(crate) ornament: Vec<Pixel>,
    pub(crate) hood: Vec<u8>,
    pub(crate) row: Vec<f32>,
    pub(crate) outline: Outline,
}

impl Renderer {
    pub fn new(size: u32) -> Self {
        let n = size as usize;
        Self {
            ornament: vec![[0;4];4*n*n],
            hood: vec![0;4*n*n],
            row: vec![0.;2*n], outline: Outline::new(n),
        }
    }

    fn draw_subject_hi(&mut self, width: usize, anchor: Vec2, s: f32, pose: DoroPose) -> f32 {
        let unit = s*2.;
        let speed = pose.speed_norm.min(1.5);
        let beat = pose.walk_phase*2.;
        let wb = pose.walk_bounce.clamp(0., 1.5);
        let squash_scale = 0.45 * wb + 0.55 * wb * wb;
        // Keep `sy`, `center`, and `head_map` 100% invariant during `pose.typing`
        // so pixel-art quantization grids NEVER shimmer across the head, eyes, or mouth!
        let sy = 1. + pose.squash + 0.04*pose.drag
            + 0.035*speed*beat.sin()*squash_scale - 0.24*pose.sleep - 0.12*pose.dizzy;
        let center = anchor.y - s*(28.*sy + pose.hop_y);
        let map = Map::new(anchor.x*2., center*2., unit/sy, unit*sy, pose.roll_tilt);
        let (sin,cos) = pose.body_yaw.sin_cos();
        let (hi, clip, _) = self.outline.layers();
        let mut g = Canvas { n: width * 2, dst: hi, clip,
            row: &mut self.row, clipped: false, opacity: 1., unit };
        g.dst.fill([0;4]);
        body(&mut g, map, pose);
        let lean = pose.pitch_lean * wb;
        let head_bob = speed*(1.1 + (beat-0.65).sin()) * wb;
        let head_map = map.local((13.5+lean*12.)*sin,
            2.3*(1.-cos) + head_bob - lean*8. - 6.*pose.sleep, 1.,1.);
        head(&mut g, head_map, pose, &mut self.ornament, &mut self.hood);
        // Post-head Bongo typing overlay: NEVER calls g.mask and NEVER emits INK so R1 face clip stays intact!
        if pose.typing >= 0.35 && pose.drag < 0.2 {
            doro_bongo_overlay(&mut g, map, pose);
        }
        sin
    }

    pub fn render(&mut self, pm: &mut Pixmap, anchor: Vec2, s: f32, pose: DoroPose,
                  style: OutlineStyle, pixel_style: PixelStyle) {
        let n = pm.width() as usize;
        let sin = self.draw_subject_hi(n, anchor, s, pose);
        let shadow = [(anchor.x, anchor.y-s*2., s*(23.+8.*sin.abs()+4.*pose.sleep))];
        let shadows: &[(f32, f32, f32)] = if pose.drag > 0.75 { &[] } else { &shadow };
        let dark_cap = if pixel_style == PixelStyle::Retro { 260 } else { 115 };
        self.outline.finish(pm, s, style, pixel_style, shadows, dark_cap);
        let mut effects = Canvas { n, dst: pm.data_mut().as_chunks_mut::<4>().0,
            clip: &mut self.hood, row: &mut self.row, clipped: false, opacity: 1., unit: s };
        emotes(&mut effects, Map::new(anchor.x,anchor.y,s,s,0.),pose);
    }

    #[allow(dead_code)] // Called by build.rs, sharing the exact same face and outline.
    pub fn icon(&mut self, pm: &mut Pixmap) {
        let n = pm.width() as usize * 2;
        let s = n as f32 / 80.;
        {
            let (hi, clip, _) = self.outline.layers();
            let mut g = Canvas { n, dst: hi, clip,
                row: &mut self.row, clipped: false, opacity: 1., unit: s };
            g.dst.fill([0;4]);
            let m = Map::new(n as f32*0.5-1.5*s, n as f32*0.5+8.*s,s,s,0.);
            head(&mut g,m,DoroPose::default(),&mut self.ornament,&mut self.hood);
        }
        self.outline.finish(pm,s*0.5,OutlineStyle::WhiteSticker,PixelStyle::Off,&[],115);
    }
}

// Clockwise Y-up landmarks from the crown, every 45 degrees around +Y.
// Shoulders, temple, bob ends and nape stay registered through the turn.
const HOOD: [[[f32;2];12];8] = [
    [[0.,33.],[13.,31.],[22.,21.],[25.,7.],[23.,-6.],[17.,-13.],[0.,-7.],[-17.,-13.],[-23.,-6.],[-25.,7.],[-22.,21.],[-13.,31.]],
    [[1.,33.],[15.,30.],[23.,20.],[25.,7.],[23.,-5.],[19.,-10.],[1.,-10.],[-17.,-12.],[-24.,-5.],[-26.,8.],[-22.,22.],[-12.,31.]],
    [[2.,32.],[15.,29.],[22.,19.],[23.,7.],[20.,-5.],[11.,-10.],[-2.,-10.],[-15.,-7.],[-23.,-1.],[-25.,10.],[-21.,22.],[-12.,30.]],
    [[1.,32.],[14.,29.],[22.,20.],[25.,6.],[22.,-7.],[14.,-12.],[0.,-13.],[-15.,-12.],[-23.,-6.],[-25.,7.],[-21.,21.],[-12.,30.]],
    [[0.,32.],[13.,30.],[22.,21.],[25.,7.],[22.,-7.],[14.,-12.],[0.,-13.],[-14.,-12.],[-23.,-7.],[-25.,7.],[-22.,21.],[-13.,30.]],
    [[-1.,32.],[12.,30.],[21.,21.],[25.,7.],[23.,-6.],[15.,-12.],[0.,-13.],[-14.,-12.],[-22.,-7.],[-25.,6.],[-22.,20.],[-14.,29.]],
    [[-2.,32.],[12.,30.],[21.,22.],[25.,10.],[23.,-1.],[15.,-7.],[2.,-10.],[-11.,-10.],[-20.,-5.],[-23.,7.],[-22.,19.],[-15.,29.]],
    [[-1.,33.],[12.,31.],[22.,22.],[26.,8.],[24.,-5.],[17.,-12.],[0.,-10.],[-19.,-10.],[-23.,-5.],[-25.,7.],[-23.,20.],[-15.,30.]],
];

// Upper hairline, temples, cheeks, chin. The far cheek recedes behind
// the hood at profile. Hidden keys still carry tangent information.
const FACE: [[[f32;2];10];8] = [
    [[0.,19.],[13.,15.],[19.,6.],[21.5,-3.],[15.,-9.5],[0.,-11.5],[-15.,-9.5],[-21.5,-3.],[-19.,6.],[-13.,15.]],
    [[11.,18.],[20.,13.],[24.,5.],[25.,-4.],[19.,-9.5],[8.,-11.5],[-7.,-10.],[-14.5,-5.],[-12.,6.],[-4.,14.]],
    [[18.,16.],[21.,12.],[23.,5.],[25.,-3.],[21.,-8.],[15.,-10.],[9.,-9.],[7.,-4.],[9.,6.],[13.,13.]],
    [[22.,14.],[23.,11.],[24.,5.],[23.,-2.],[22.,-6.],[21.,-7.],[20.,-6.],[19.,-3.],[20.,5.],[21.,11.]],
    [[0.,12.],[1.,10.],[2.,5.],[2.,0.],[1.,-4.],[0.,-5.],[-1.,-4.],[-2.,0.],[-2.,5.],[-1.,10.]],
    [[-22.,14.],[-21.,11.],[-20.,5.],[-19.,-3.],[-20.,-6.],[-21.,-7.],[-22.,-6.],[-23.,-2.],[-24.,5.],[-23.,11.]],
    [[-18.,16.],[-13.,13.],[-9.,6.],[-7.,-4.],[-9.,-9.],[-15.,-10.],[-21.,-8.],[-25.,-3.],[-23.,5.],[-21.,12.]],
    [[-11.,18.],[4.,14.],[12.,6.],[14.5,-5.],[7.,-10.],[-8.,-11.5],[-19.,-9.5],[-25.,-4.],[-24.,5.],[-20.,13.]],
];

// Broad chest to high, round haunch. Each key is in the body frame.
const TORSO: [[[f32;2];10];8] = [
    [[0.,-7.],[11.,-7.],[16.,-11.],[16.,-17.],[11.,-21.],[0.,-22.],[-11.,-21.],[-16.,-17.],[-16.,-11.],[-11.,-7.]],
    [[-10.,4.],[7.,-2.],[16.,-9.],[16.,-17.],[11.,-22.],[-3.,-23.],[-18.,-20.],[-24.,-13.],[-23.,-3.],[-18.,3.]],
    [[-9.,5.],[11.,3.],[23.,-5.],[23.,-14.],[14.,-20.],[-1.,-22.],[-19.,-20.],[-26.,-13.],[-25.,-3.],[-20.,3.]],
    [[-5.,3.],[11.,5.],[17.,0.],[16.,-12.],[8.,-19.],[-6.,-23.],[-18.,-22.],[-24.,-17.],[-24.,-8.],[-18.,-1.]],
    [[0.,2.],[12.,1.],[17.,-6.],[17.,-16.],[12.,-21.],[0.,-23.],[-12.,-21.],[-17.,-16.],[-17.,-6.],[-12.,1.]],
    [[5.,3.],[18.,-1.],[24.,-8.],[24.,-17.],[18.,-22.],[6.,-23.],[-8.,-19.],[-16.,-12.],[-17.,0.],[-11.,5.]],
    [[9.,5.],[20.,3.],[25.,-3.],[26.,-13.],[19.,-20.],[1.,-22.],[-14.,-20.],[-23.,-14.],[-23.,-5.],[-11.,3.]],
    [[10.,4.],[18.,3.],[23.,-3.],[24.,-13.],[18.,-20.],[3.,-23.],[-11.,-22.],[-16.,-17.],[-16.,-9.],[-7.,-2.]],
];

fn body(g: &mut Canvas, m: Map, p: DoroPose) {
    let run = p.speed_norm.min(1.5);
    let wb = p.walk_bounce.clamp(0., 1.5);
    let bob = run*(1. + (2.*p.walk_phase).sin()) * wb;
    let camera = Camera25D::new(0.,0.,1.,p.body_yaw);
    let spread = (2.*p.body_yaw).sin();
    // Reference all four projected pad heights to the nearest resting paw.
    // This keeps the soles on the same ground plane as the stance turns.
    let (s,c) = p.body_yaw.sin_cos();
    let nearest = 11.4*s.abs() + 15.*c.abs() - 3.*spread.abs()*c;
    let ground = -28. + nearest*camera.sin_p*0.58;
    // The haunch is visible beyond the cheek even in the shallow -22°
    // reference. Offset only the rear half, preserving the chest overlap.
    let haunch = -11.5*spread*p.body_yaw.cos().powi(4);
    let torso = m.local(-2.3*spread,bob - 4.*p.sleep,1.05+0.1*spread.abs(),0.86);
    let mut landmarks = morph(&TORSO,p.body_yaw);
    for v in &mut landmarks {
        let rear = smoothstep(-10.,12.,-v.x*spread);
        v.x += haunch*rear;
        v.y += 0.28*haunch.abs()*rear;
    }
    let contour = torso.contour(&landmarks);

    // Lay in the complete foot silhouettes first. The foreground pass
    // gradually restores near roots across the belly, without a depth sort.
    for foreground in [false,true] {
        for front in [-1f32,1.] {
            if front > 0. && p.typing > 0.35 {
                continue;
            }
            for side in [-1f32,1.] {
                let phase = p.walk_phase + if front == side { 0. } else { PI };
                let punch = if front < 0. { 0. } else if side > 0. {
                    p.paw_punch_left
                } else { p.paw_punch_right };
                let mut root = camera.project(Vec3::new(10.8*side,0.,14.*front-3.*spread.abs()));
                let paddle = p.paddle.max(0.65 * p.drag);
                let kick = paddle * phase.sin();
                let step = 6.2*run*phase.sin() + punch*10. + 6.*kick;
                let mut pad = camera.project(Vec3::new((11.4+4.*p.sleep+10.*punch+3.*paddle)*side,0.,
                    (15.+4.*p.sleep)*front+step-3.*spread.abs()));
                if front < 0. {
                    root.x += haunch;
                    pad.x += haunch;
                }
                let near = smoothstep(-9.,9.,root.depth);
                g.opacity = if foreground { near } else { 1. };
                let y = -11. - root.y*0.36 + bob - 4.*p.sleep;
                let brace = if front < 0. { p.paw_punch_left.max(p.paw_punch_right) } else { 0. };
                let bottom = ground - pad.y*0.58 + 3.5*run*phase.cos().max(0.)
                    + 11.5*punch + p.paddle*(1.6+2.4*phase.cos())
                    + p.drag*(-3.2 + 2.8*phase.cos()) - 2.8*brace;
                // Swing the cone around the shoulder toward the projected pad.
                // A vertical cone alone collapses to a sliver as the paw lifts.
                let dx = pad.x-root.x;
                let drop = (y-bottom-4.5).max(0.5);
                let angle = dx.atan2(drop)*smoothstep(0.,0.7,punch+paddle);
                let (s,c) = angle.sin_cos();
                let foot = m.local(root.x,y,1.,1.).rotated(s,c);
                let x = dx*c-drop*s;
                let h = dx*s+drop*c+4.5;
                let leg = |u: Map| {
                    let mut a = u.path(-6.6,0.);
                    a.c(-6.8,-h*0.42,x-5.9,-h,x,-h)
                     .c(x+5.9,-h,6.8,-h*0.42,6.6,0.)
                     .c(4.5,3.5,-4.5,3.5,-6.6,0.);
                    a
                };
                let shape = leg(foot);
                let tint = std::array::from_fn(|i| lerp(COOL[i] as f32,255.,near).round() as u8);
                g.mask(&shape,tint);
                let opacity = g.opacity;
                g.opacity = 0.85;
                g.fill(foot.path(-7.,1.).c(-4.,-h*0.7,x-2.6,-h+0.8,x+2.,-h+0.8)
                    .l(x+6.,-h-3.).l(x-7.,-h-3.),COOL);
                g.clipped = false;
                g.opacity = opacity;
                if foreground {
                    let d = if root.x < 0. { 1. } else { -1. };
                    g.opacity *= 0.74;
                    g.line(foot.path(6.5*d,-1.).c(6.4*d,-2.,x*0.35+6.*d,-h*0.4,
                        x*0.5+5.6*d,-h*0.54),CREASE,0.82);
                }
            }
        }
        if !foreground {
            g.opacity = 1.;
            g.mask(&contour,WHITE);
            g.fill(torso.path(-28.,-4.).c(-24.,-23.,16.,-24.,27.,-9.)
                .l(28.,-26.).l(-28.,-26.),COOL);
            g.clipped = false;
        }
    }
    g.opacity = 1.;
}

/// Crisp, zero-jitter Bongo Doro pastel 2.5D mini keyboard + discrete 2-state front-paw slaps (`pose.typing >= 0.35`).
/// Keeps keyboard scale fixed at 1.0, uses `ROSE` outlines so white paws stay super clear over white chest
/// even at `0.68x` Retro pixel mode, and emits zero floating sparks or `INK`!
fn doro_bongo_overlay(g: &mut Canvas, m: Map, p: DoroPose) {
    let kb = m.local(0.0, -26.2, 1.0, 1.0);
    g.opacity = 1.0;

    // 1. Fixed-grid 2.5D pastel keyboard chassis & crisp plum-grey front bevel
    g.fill(
        kb.path(-21.2, -1.6)
            .l(21.2, -1.6)
            .l(20.4, -4.6)
            .l(-20.4, -4.6),
        KB_BEVEL,
    );
    g.fill(
        kb.path(-19.0, 5.0)
            .l(19.0, 5.0)
            .l(21.2, -1.6)
            .l(-21.2, -1.6),
        KB_TOP,
    );
    g.line(kb.path(-18.8, 4.9).l(18.8, 4.9), KB_BEVEL, 0.95);
    g.fill(
        kb.path(-17.4, 4.0)
            .l(17.4, 4.0)
            .l(19.0, -1.0)
            .l(-19.0, -1.0),
        KB_WELL,
    );

    let left_down = p.typing_left >= 0.5;
    let right_down = p.typing_right >= 0.5;

    // Row 1: 6 vivid pastel keycap tiles
    for i in 0..6 {
        let lit = if i < 3 { left_down } else { right_down };
        let col = if lit {
            KB_KEY_LIT
        } else if i % 2 == 0 {
            KB_KEY_PINK
        } else {
            KB_KEY_WHITE
        };
        let x0 = -16.2 + i as f32 * 5.5;
        let x1 = x0 + 4.65;
        g.fill(
            kb.path(x0, 3.45)
                .l(x1, 3.45)
                .l(x1 + 0.3, 1.75)
                .l(x0 + 0.3, 1.75),
            col,
        );
    }

    // Row 2: left 2 keys + wide center spacebar + right 2 keys
    let row2: [(f32, f32, bool, bool); 5] = [
        (-16.9, -12.0, left_down, true),
        (-11.1, -6.3, left_down, false),
        (-5.4, 5.4, left_down || right_down, true),
        (6.3, 11.1, right_down, false),
        (12.0, 16.9, right_down, true),
    ];
    for &(x0, x1, lit, pink_base) in &row2 {
        let col = if lit {
            KB_KEY_LIT
        } else if pink_base {
            KB_KEY_PINK
        } else {
            KB_KEY_WHITE
        };
        g.fill(
            kb.path(x0, 1.15)
                .l(x1, 1.15)
                .l(x1 + 0.3, -0.55)
                .l(x0 + 0.3, -0.55),
            col,
        );
    }

    // 2. Classic Bongo-Cat 2-state discrete snap paws:
    // - Ready state (`down == false`): paw raised out beside lower cheek (`±18.6, -15.0`) so silhouette pops cleanly!
    // - Strike state (`down == true`): paw slaps firmly down onto the keycaps (`±9.6, -24.4`)!
    for side in [-1.0f32, 1.0] {
        let down = if side < 0.0 { left_down } else { right_down };
        let (sh_x, sh_y, tip_x, tip_y) = if down {
            (side * 13.5, -14.2, side * 9.6, -24.4)
        } else {
            (side * 14.5, -13.4, side * 19.2, -16.8)
        };
        let dx = tip_x - sh_x;
        let dy = tip_y - sh_y;
        let len = (dx * dx + dy * dy).sqrt().max(5.0);
        let angle = dx.atan2(-dy);
        let (sa, ca) = angle.sin_cos();
        let pm = m.local(sh_x, sh_y, 1.0, 1.0).rotated(sa, ca);

        g.fill(
            pm.path(-4.9, 1.0)
                .c(-5.4, -len * 0.45, -4.9, -len - 2.4, 0.0, -len - 2.6)
                .c(4.9, -len - 2.4, 5.4, -len * 0.45, 4.9, 1.0)
                .c(3.0, 2.8, -3.0, 2.8, -4.9, 1.0),
            WHITE,
        );
        g.fill(
            pm.path(-4.4, -len * 0.48)
                .c(-3.2, -len - 2.0, 3.2, -len - 2.0, 4.4, -len * 0.48)
                .c(2.2, -len - 2.8, -2.2, -len - 2.8, -4.4, -len * 0.48),
            COOL,
        );
        // Dark-plum `ROSE` contour (`lum=197 <= 260`, `!= INK`) survives Retro & Soft pixel modes crisply!
        g.line(
            pm.path(-4.8, -len * 0.18)
                .c(-5.0, -len * 0.72, -3.3, -len - 2.5, 0.0, -len - 2.6)
                .c(3.3, -len - 2.5, 5.0, -len * 0.72, 4.8, -len * 0.18),
            ROSE,
            1.25,
        );
    }
}

fn head(g: &mut Canvas, m: Map, p: DoroPose, ornament: &mut [Pixel], hood: &mut [u8]) {
    let yaw = p.head_yaw;
    let (sin,cos) = yaw.sin_cos();
    let hair = m.contour(&morph(&HOOD,yaw));
    g.mask(&hair,PINK);
    hood.copy_from_slice(g.clip);
    // The lower cape turns under towards the nape. Long curved panels
    // diverge from the part and gather again along the lower silhouette.
    g.fill(m.path(-26.,15.).c(-23.,-16.,-13.,-6.,-4.,-9.)
        .c(2.,-11.,7.,-7.,13.,-9.).c(20.,-10.,24.,1.,26.,12.)
        .l(28.,-18.).l(-28.,-18.),SHADE);
    for side in [-1.,1.] {
        let u = m.local(0.,0.,side,1.);
        g.fill(u.path(11.,30.).c(26.,18.,24.,-6.,14.,-13.)
            .l(26.,-12.).l(28.,26.),SHADE);
        for (x,y) in [(7.,-11.8),(16.,-10.6)] {
            let dx = sin*3.*side;
            let a = x+dx;
            g.opacity = 0.65*smoothstep(0.85,-0.6,cos);
            g.fill(u.path(dx,30.).c(a,27.,a+5.,-6.,a-2.,y)
                .c(a+3.,-5.,a-1.,26.,dx,30.),SHADE);
            g.line(u.path(dx,30.).c(a-0.5,26.,a+3.,-5.,a-2.,y),ROSE,0.72);
        }
        g.opacity = 1.;
        g.fill(u.path(2.,29.).c(6.,32.,15.,28.,17.,23.)
            .c(12.,26.,7.,27.,2.,27.8),GLOSS);
    }
    let back = smoothstep(0.4,-0.8,cos);
    for side in [-1.,1.] {
        let u = m.local(0.,0.,side,1.);
        g.opacity = back;
        g.fill(u.path(16.,12.).c(18.,1.,16.,-7.,12.,-11.)
            .c(18.,-11.,22.,1.,16.,12.),SHADE);

        g.line(u.path(17.,9.).c(18.,0.,16.,-8.,12.,-11.),ROSE,0.85);
    }
    g.fill(m.path(-1.,18.).c(2.,5.,-1.,-6.,-4.,-10.)
        .c(1.,-9.,4.,6.,-1.,18.),SHADE);
    g.line(m.path(-1.,16.).c(2.,4.,-1.,-6.,-4.,-10.),ROSE,0.7);
    g.clipped = false;

    let visible = smoothstep(-0.48,-0.08,cos);
    let mut face = morph(&FACE,yaw);
    for point in &mut face {
        point.x -= sin*4.*smoothstep(0.2,-0.5,cos);
    }
    g.opacity = visible;
    g.mask(&m.contour(&face),WHITE);
    g.opacity = 1.;
    g.fill(m.path(-27.,-2.).c(-17.,-12.6,15.,-12.6,26.,-3.)
        .l(27.,-16.).l(-27.,-16.),COOL);
    features(g,m,p,&face);
    g.clipped = false;
    locks(g,m,p,&face);
    g.opacity = 1.;

    // Render the whole accessory once. Sweep its occlusion across the
    // hood mask while the attachment normal traverses the tangent plane.
    let z = -sin + 0.25; // raised attachment on the pitched crown
    let bx = 20.8*cos - 3.1*sin;
    let by = 21.5 - 2.3*z;
    ornament.fill([0;4]);
    let mut flower = Canvas { n:g.n, dst:ornament, clip:g.clip, row:g.row,
        clipped:false, opacity:1., unit:g.unit };
    rose(&mut flower,m.local(bx,by,1.15,1.15),p.ribbon_sway,bx/21.4);
    for (i, &color) in ornament.iter().enumerate() {
        if color[3] == 0 { continue; }
        let y = i/g.n;
        let sweep = ((y as f32 - m.at(bx,by).y)/g.unit * 0.008).clamp(-0.12,0.12);
        let front = smoothstep(-0.28,0.28,z - sweep*(1.-(z/0.28).abs()).max(0.));
        over(&mut g.dst[i],color,1.-(1.-front)*hood[i] as f32/255.);
    }
}

// Project a surface longitude on the head. Carry the projected tangent
// into the local basis so the far eye narrows continuously at the limb.
fn surface(m: Map, yaw: f32, x: f32, y: f32) -> (Map, f32) {
    let lon = (x/22.).asin();
    let a = yaw + lon;
    let normal = a.cos();
    let scale = (normal / lon.cos()).clamp(0.,1.1);
    let u = m.local(a.sin()*22.,y + 0.19*x*yaw.sin(),scale,1.);
    (u,smoothstep(0.12,0.295,normal))
}

fn features(g: &mut Canvas, m: Map, p: DoroPose, face: &[Vec2;10]) {
    let yaw = p.head_yaw;
    let close = p.sleep.max(p.blink);
    let blush_boost: f32 = if p.typing >= 0.35 { 1.22 } else { 1.0 };
    for side in [-1.,1.] {
        let (cheek, v) = surface(m,yaw,side*14.2,-5.1);
        for (rx,ry,a) in [(5.,3.2,0.36),(4.,2.45,0.48),(2.9,1.7,0.65)] {
            g.opacity = (a * blush_boost).min(0.90) * v;
            g.fill(&cheek.oval(0.,0.,rx,ry),BLUSH);
        }
        let (eye, alpha) = surface(m,yaw,side*10.15,1.1);
        let open = 1.-smoothstep(0.5,0.98,close.max(p.happy_eyes));
        g.opacity = alpha*open*(1.-p.dizzy);
        let e = eye.local(0.,0.,1.,1.-0.8*close.max(p.happy_eyes));
        g.fill(&e.oval(0.,0.,5.23,6.45),INK);
        g.fill(&e.oval(0.,0.,4.16,5.4),VIOLET);
        g.fill(e.path(-4.16,0.).c(-4.16,-2.98,-2.3,-5.4,0.,-5.4)
            .c(2.3,-5.4,4.16,-2.98,4.16,0.),LILAC);
        g.fill(&e.oval(-1.02,3.1,1.4,1.38),WHITE);
        let lash = e.local(0.,0.,side,1.);
        g.line(lash.path(-4.75,5.0).c(-2.,6.7,2.65,6.9,5.4,4.95),INK,1.95);
        g.opacity = alpha*(1.-open)*(1.-p.dizzy);
        let arc = lerp(-1.,1.35,p.happy_eyes);
        g.line(eye.path(-4.55,-0.8*arc).c(-2.,2.6*arc,2.,2.6*arc,4.55,-0.8*arc),INK,1.7);
        if p.dizzy > 0. {
            g.opacity = alpha*p.dizzy;
            let mut spiral = eye.path(0.,0.);
            for i in 1..=48 {
                let t = i as f32/48.;
                let (s,c) = (t*TAU*1.75+p.dizzy_phase).sin_cos();
                spiral.l(4.4*t*c,4.9*t*s);
            }
            g.line(&spiral,INK,1.3);
        }
    }
    let (mouth,alpha) = surface(m,yaw,0.,-5.1);
    g.opacity = alpha;
    g.line(mouth.path(-4.1,0.75).c(-4.55,-1.9,-1.85,-2.45,0.,0.)
        .c(0.8,-2.15,3.,-2.35,4.22,-0.6),INK,1.24);
    g.opacity = 1.;
    fringe(g,m,yaw,face);
}

// Forehead wisps use the same projected frame and face clip as the eyes.
fn fringe(g: &mut Canvas, m: Map, yaw: f32, face: &[Vec2;10]) {
    let (s,c) = yaw.sin_cos();
    let center = (19.5 + 3.5*smoothstep(0.77,0.08,c))*s;
    let visibility = smoothstep(-0.53,0.1,c);
    for sign in [-1.,1.] {
        let u = m.local(center,0.,sign,1.);
        let edge = ((face[if sign > 0. {2} else {8}].x-center)*sign + 8.).max(7.);
        let peak = (9.8*c-3.4*s*sign*smoothstep(0.8,0.,c)).max(1.);
        let y = 10.65 + 1.95*s*sign;
        g.opacity = visibility;
        g.fill(u.path(-1.,24.).l(edge,24.).l(edge,1.4)
            .c(edge*0.54,3.4,peak+2.4,y-0.55,peak,y)
            .c(peak-0.7,y-1.1,peak-2.,y-2.,peak-4.,y-2.8)
            .l(-1.,12.),PINK);
        g.line(u.path(edge,1.4).c(edge*0.54,3.4,peak+2.4,y-0.55,peak,y)
            .c(peak-0.7,y-1.1,peak-2.,y-2.,peak-4.,y-2.8),ROSE,0.97);
    }
    let part = m.local(center,0.,c.max(0.15),1.);
    g.opacity = smoothstep(0.03,0.62,c);
    let mut bang = part.path(0.,23.);
    bang.c(-6.2,21.,-8.,5.,-0.9,0.5)
        .c(0.9,-0.6,4.3,4.2,4.3,10.5)
        .c(5.1,7.,4.75,3.1,3.65,0.65)
        .c(8.8,5.,9.,18.,0.,23.);
    g.fill(&bang,PINK);
    g.fill(part.path(-0.9,0.5).c(4.,4.,4.,11.,3.4,16.)
        .c(5.,10.,5.,4.,0.,0.45),SHADE);
    g.line(part.path(-5.5,15.).c(-6.4,8.,-4.1,2.45,-0.9,0.5)
        .c(0.9,-0.6,4.3,4.2,4.3,10.5),ROSE,1.04);
    g.line(part.path(4.3,10.5).c(5.1,7.,4.75,3.1,3.65,0.65)
        .c(6.6,3.,8.,9.,6.55,15.),ROSE,0.92);
}

fn locks(g: &mut Canvas, m: Map, p: DoroPose, face: &[Vec2;10]) {
    let (s,c) = p.head_yaw.sin_cos();
    let visible = smoothstep(-0.64,0.05,c);
    let part = 12.8*s;
    for side in [-1.,1.] {
        let f = face[if side > 0. { 3 } else { 7 }].x*side;
        let width = (5.4-3.8*s*side).clamp(1.,9.);
        let x = (f-1.3 + 1.2*smoothstep(0.3,0.64,s*side)).min(24.-width*0.36);
        let a = part*side;
        // Retract the far tip under the temple before fading the strand.
        let reach = smoothstep(-0.66,-0.34,-s*side)*smoothstep(-0.47,0.,c);
        let u = m.local(0.,5.*(1.-reach),side,0.7+0.3*reach);
        g.opacity = smoothstep(0.04,0.68,reach);
        let profile = smoothstep(0.55,1.,-s*side);
        let tip = x-2.-5.3*reach-1.5*profile;
        let length = 16.5-1.1*profile;
        g.fill(u.path(a,27.).c(x+1.,28.,x+width,15.,x+width*0.83,2.)
            .c(x+width*0.7,-10.,x-0.8,-15.4,tip,-length)
            .c(tip+3.,-14.,x-0.6,-10.,x-0.5,-7.4)
            .c(x-1.7,-10.8,tip+2.,-13.,tip-1.5,-12.8)
            .c(x+1.5,-7.2,x-0.4,4.,x-2.,13.)
            .c(x-4.,22.,a+5.,27.,a,27.),PINK);
        g.fill(u.path(x+width*0.83,2.).c(x+width*0.7,-10.,x-0.8,-15.4,tip,-length)
            .c(tip+3.,-14.,x-0.6,-10.,x-0.5,-7.4)
            .c(x-1.7,-10.8,tip+2.,-13.,tip-1.5,-12.8)
            .c(x+1.,-10.,x+width*0.65,-3.,x+width*0.83,2.),SHADE);
        g.line(u.path(a,27.).c(x-4.,26.,x+0.5,7.,x-1.4,-3.)
            .c(x-2.1,-8.7,tip+1.8,-11.5,tip-1.5,-12.8),ROSE,1.06);
        g.line(u.path(tip-1.5,-12.8).c(tip+2.,-13.,x-1.7,-10.8,x-0.5,-7.4)
            .c(x-0.6,-10.,tip+3.,-14.,tip,-length),ROSE,0.93);
        g.line(u.path(tip,-length).c(x-0.8,-15.4,x+width*0.7,-10.,x+width*0.83,2.),ROSE,0.88);
        g.opacity = visible;
        let u = m.local(0.,0.,side,1.);
        g.opacity *= smoothstep(-0.97,-0.5,-s*side);
        g.fill(u.path(a,26.5).c(a+4.,28.,a+8.,25.,a+10.,20.)
            .c(a+6.,26.,a+3.,26.,a,26.5),SHADE);
        g.line(u.path(a,26.5).c(a+4.,27.,a+7.,25.,a+9.,21.),ROSE,0.73);
        g.line(u.path(a,26.5).c(a+2.,25.,a+2.,24.,a+2.8,22.),ROSE,0.72);
        g.opacity *= smoothstep(0.34,0.82,c);
        g.fill(u.path(a+0.5,25.5).c(a+3.,24.,a+4.2,19.,a+4.,15.)
            .c(a+5.6,17.,a+5.,23.,a+0.5,25.5),GLOSS);
        g.fill(u.path(a+5.,25.).c(a+9.5,21.,a+8.5,14.,a+8.9,10.)
            .c(a+10.1,14.,a+11.,22.,a+5.,25.),SHADE);
    }
    // The asymmetric flick foreshortens into the left temple.
    let flick = smoothstep(-0.32,0.75,c-0.4*s);
    let u = m.local(-22.,10.,flick,1.);
    g.opacity = smoothstep(0.,0.34,flick);
    g.fill(u.path(6.,15.).c(-1.,11.,-3.,1.2,-10.2,0.4)
        .c(-7.5,-2.8,-1.,-1.7,2.3,2.2),PINK);
    g.fill(u.path(-10.2,0.4).c(-7.5,-2.8,-1.,-1.7,2.3,2.2)
        .c(-2.,0.1,-6.,-0.3,-10.2,0.4),SHADE);
    g.line(u.path(-10.2,0.4).c(-7.5,-2.8,-1.,-1.7,2.3,2.2),ROSE,1.05);
}

fn rose(g: &mut Canvas, m: Map, sway: f32, side: f32) {
    // Folded wing, with cool shadow between the three overlapping pleats.
    let wing = m.local(0.,-4.5,side + 0.55*(1.-side.abs()),1.);
    for i in (0..3).rev() {
        let t = i as f32;
        let u = wing.local(0.,-4.8*t,1.,1.);
        let edge = [11.7,13.,11.9][i] + 0.4*sway*t;
        let point = 7.1 + sway - 0.8*t;
        g.fill(u.path(-2.,2.).l(5.,3.).c(8.,3.8,edge,3.6,edge,2.6)
            .c(edge-0.3,0.8,point+0.6,-3.5,point,-7.8)
            .c(4.,-6.,0.,-4.,-2.,-4.),WHITE);
        g.fill(u.path(1.,0.).l(point,-7.8).l(-2.,-4.),COOL);
        g.line(u.path(4.,2.8).c(8.,3.8,edge,3.6,edge,2.6)
            .c(edge-0.3,0.8,point+0.6,-3.5,point,-7.8).l(2.,-2.),FRILL,1.06);
        g.line(u.path(4.,-1.).c(6.,-0.7,8.,0.,9.2,1.5),FRILL,0.85);
    }
    let knot = m.local(1.1*side,-9.6,1.,1.);
    for d in [-1.,1.] {
        let u = knot.local(0.,0.,d,1.);
        let dx = (sway*2.+side*1.45)*d;
        g.fill(u.path(-0.65,0.).l(1.9,1.).l(5.8+dx,-7.3)
            .l(2.3+dx,-9.2).l(0.,-2.),BOW_FOLD);
        g.fill(u.path(0.3,-1.).l(1.55,0.).l(5.+dx,-7.1)
            .l(2.9+dx,-8.1),BOW);
        g.fill(u.path(0.,1.).c(6.8,6.3,8.7,1.1,5.7,-1.7)
            .c(3.2,-3.3,1.,-2.1,0.,-1.),BOW_FOLD);
        g.fill(u.path(0.,0.).c(5.6,5.,7.4,1.,5.2,-1.)
            .c(3.1,-2.,2.,-1.,0.,0.),BOW);
        g.line(u.path(1.,0.).c(2.2,0.,4.4,0.3,5.1,1.4),BOW_FOLD,0.84);
    }
    g.fill(&knot.oval(0.,0.,1.9,1.94),BOW_FOLD);
    g.fill(&knot.oval(-0.25,0.1,1.15,1.2),BOW);

    let mut flower = m.path(-8.5,1.);
    flower.c(-8.4,6.,-4.,9.,0.,8.6).c(6.,9.,9.,4.,8.6,-1.)
        .c(8.5,-6.,3.,-9.,0.,-8.6).c(-5.,-8.6,-9.,-5.,-8.5,1.);
    g.fill(&flower,SHADE);
    g.fill(m.path(-8.,1.).c(-8.,6.,-2.,10.,3.,7.5)
        .c(8.5,6.,10.,-2.,5.,-5.).c(0.,-9.,-7.,-7.,-8.,1.),PINK);
    g.fill(m.path(-6.,2.).c(-6.,6.,-1.,8.,2.,6.)
        .c(-2.,6.,-4.,4.,-6.,2.),GLOSS);
    g.fill(m.path(-3.,-3.).c(-4.,2.,2.,6.,6.,1.)
        .c(1.,3.,-1.,1.,-3.,-3.),SHADE);
    g.line(m.path(3.,8.3).c(-3.8,10.2,-9.,5.5,-8.5,0.)
        .c(-8.,-8.6,3.4,-12.,8.,-3.4),ROSE,1.08);
    g.line(m.path(-5.,-6.6).c(-7.7,1.,0.,10.5,7.2,4.),ROSE,1.04);
    g.line(m.path(-3.,-4.3).c(-4.1,2.8,2.6,6.2,7.7,0.4),ROSE,1.07);
    g.line(m.path(-2.,1.7).c(2.6,3.2,5.5,-0.6,5.7,-4.1),ROSE,1.04);
    g.line(m.path(6.7,1.7).c(7.7,-4.7,1.2,-6.7,-5.8,-2.65),ROSE,1.14);
    g.line(m.path(1.,-4.8).c(-0.85,-2.,1.,0.4,4.7,0.),ROSE,0.98);
}

fn emotes(g: &mut Canvas, m: Map, p: DoroPose) {
    if p.sleep > 0. {
        g.opacity = p.sleep;
        let lift = (p.sleep_z_phase*TAU).sin()*1.5;
        let z = m.local(18.,54.+lift,1.,1.);
        for (x,y,k) in [(0.,0.,1.),(10.,7.,0.66)] {
            let u = z.local(x,y,k,k);
            for (color,width) in [(WHITE,3.7),(PLUM,1.95)] {
                g.line(u.path(-3.6,4.).l(3.6,4.),color,width*k);
                g.line(u.path(3.6,4.).l(-3.6,-4.),color,width*k);
                g.line(u.path(-3.6,-4.).l(3.6,-4.),color,width*k);
            }
        }
    }
    if p.dizzy > 0. {
        g.opacity = p.dizzy;
        for i in 0..3 {
            let (s,c) = (p.dizzy_phase + TAU*i as f32/3.).sin_cos();
            let u = m.local(20.*c,66.+4.*s,1.,1.);
            for (k,color) in [(4.8,WHITE),(3.6,[255,185,54,255])] {
                let mut star = u.path(0.,k);
                for j in 1..10 {
                    let (x,y) = (j as f32*PI/5.).sin_cos();
                    let r = if j%2==0 { k } else { k*0.5 };
                    star.l(x*r,y*r);
                }
                g.fill(&star,color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_outline_buffer_has_white_ring_black_ink_and_pink_hair() {
        let size = canvas_size_for_scale(1.16);
        let mut pm = Pixmap::new(size, size).unwrap();
        render_doro(
            &mut pm,
            size as f32 * 0.5,
            size as f32 * 0.74,
            1.16,
            DoroPose::default(),
            OutlineStyle::WhiteSticker,
        );

        let mut opaque_pixels = 0usize;
        let mut pure_white_pixels = 0usize;
        let mut dark_ink_pixels = 0usize;
        let mut pink_hair_pixels = 0usize;
        let mut purple_pixels = 0usize;

        for px in pm.pixels() {
            if px.alpha() > 200 {
                opaque_pixels += 1;
                if px.red() > 245 && px.green() > 245 && px.blue() > 245 {
                    pure_white_pixels += 1;
                } else if px.red() < 45 && px.green() < 45 && px.blue() < 55 {
                    dark_ink_pixels += 1;
                } else if px.red() > 220 && px.green() > 110 && px.green() < 215 && px.blue() > 150 {
                    pink_hair_pixels += 1;
                } else if px.blue() > 140 && px.red() > 95 && px.red() < 215 && px.green() < 195 {
                    purple_pixels += 1;
                }
            }
        }

        assert!(opaque_pixels > 2000, "Doro silhouette too small: {opaque_pixels}");
        assert!(pure_white_pixels > 400, "Missing white body/ring: {pure_white_pixels}");
        assert!(dark_ink_pixels > 200, "Missing comic ink outline: {dark_ink_pixels}");
        assert!(pink_hair_pixels > 300, "Missing signature pink hair: {pink_hair_pixels}");
        assert!(purple_pixels > 60, "Missing purple eyes/ribbon: {purple_pixels}");
    }

    #[test]
    fn test_all_8_directions_and_outline_styles_render_cleanly() {
        let size = canvas_size_for_scale(1.0);
        for &style in &[
            OutlineStyle::WhiteSticker,
            OutlineStyle::InkOnly,
            OutlineStyle::PinkSticker,
        ] {
            for i in 0..8 {
                let yaw = (i as f32) * std::f32::consts::FRAC_PI_4;
                let mut pm = Pixmap::new(size, size).unwrap();
                render_doro(
                    &mut pm,
                    size as f32 * 0.5,
                    size as f32 * 0.74,
                    1.0,
                    DoroPose {
                        body_yaw: yaw,
                        head_yaw: yaw,
                        walk_phase: 1.1,
                        speed_norm: 1.0,
                        ..DoroPose::default()
                    },
                    style,
                );
                assert!(pm.pixels().iter().any(|p| p.alpha() > 200));
            }
        }
    }

    #[test]
    fn test_reaction_motions_render_without_panic() {
        let size = canvas_size_for_scale(1.16);
        let special_poses = [
            DoroPose { paw_punch_left: 1.0, hop_y: 4.0, ..Default::default() },
            DoroPose { roll_tilt: 1.9, hop_y: 8.0, ..Default::default() },
            DoroPose { dizzy: 1.0, dizzy_phase: 3.1, roll_tilt: 0.62, ..Default::default() },
            DoroPose { sleep: 1.0, sleep_z_phase: 0.7, ..Default::default() },
        ];
        for pose in special_poses {
            let mut pm = Pixmap::new(size, size).unwrap();
            render_doro(
                &mut pm,
                size as f32 * 0.5,
                size as f32 * 0.74,
                1.16,
                pose,
                OutlineStyle::WhiteSticker,
            );
            assert!(pm.pixels().iter().any(|p| p.alpha() > 200));
        }
    }

    fn render_doro(pm: &mut Pixmap, x: f32, y: f32, scale: f32, pose: DoroPose, style: OutlineStyle) {
        Renderer::new(pm.width()).render(pm, Vec2::new(x,y),scale,pose,style,PixelStyle::Off);
    }

    fn facing(degrees: f32) -> DoroPose {
        let yaw = degrees.to_radians();
        DoroPose { head_yaw:yaw, body_yaw:yaw, ..Default::default() }
    }

    #[test]
    fn r1_no_interior_ink_outside_face() {
        let n = canvas_size_for_scale(2.);
        let mut r = Renderer::new(n);
        for angle in [180.,90.,-90.,-22.] {
            r.draw_subject_hi(n as usize,Vec2::new(136.,200.),2.,facing(angle));
            // hi precedes the entire exterior band. clip retains the actual
            // morphed face mask, including the profile's occluding edge.
            let (hi, clip, _) = r.outline.layers();
            let stray = hi.iter().zip(clip.iter())
                .filter(|(px,mask)| **px == INK && **mask == 0).count();
            assert_eq!(stray,0,"angle {angle}");
            let facial = hi.iter().filter(|&&px| px == INK).count();
            if angle == 180. { assert_eq!(facial,0); } else { assert!(facial > 0); }
        }
        // v4.1: verify 0 stray INK outside face during Front-Paw Hang Drag and Bongo Typing!
        for (label, pose) in [
            ("front_paw_hang", DoroPose { drag: 1.0, walk_phase: 0.9, ..Default::default() }),
            ("bongo_typing", DoroPose { typing: 1.0, typing_left: 1.0, typing_fast: 0.9, ..Default::default() }),
        ] {
            r.draw_subject_hi(n as usize, Vec2::new(136., 200.), 2., pose);
            let (hi, clip, _) = r.outline.layers();
            let stray = hi.iter().zip(clip.iter())
                .filter(|(px, mask)| **px == INK && **mask == 0).count();
            assert_eq!(stray, 0, "{label} emitted stray INK outside face");
            assert!(hi.iter().any(|&px| px == INK), "{label} missing facial INK");
        }
    }

    #[test]
    fn v41_doro_pure_drag_and_jitter_free_pixel_typing() {
        // 1. Pure quadruped drag: crown stays normal (no weird overhead tentacles) while paws dangle below -28.0
        let mut r = Renderer::new(272);
        let pose = DoroPose { drag: 1.0, walk_phase: PI, ..Default::default() };
        r.draw_subject_hi(272, Vec2::new(136., 192.), 2., pose);
        let (hi, _, _) = r.outline.layers();
        let mut top = f32::NEG_INFINITY;
        let mut bottom = f32::INFINITY;
        for (i, px) in hi.iter().enumerate() {
            if px[3] < 128 { continue; }
            let y_rest = 68. - ((i / 544) as f32 + 0.5) / 4.;
            top = top.max(y_rest);
            bottom = bottom.min(y_rest);
        }
        assert!(top < 35.5, "Pure quadruped drag must NOT grow tall tentacles above crown: got {top:.2}");
        assert!(bottom < -28.5, "Dangling paws should extend below resting -28.0: got {bottom:.2}");

        // 2. Zero-jitter pixel typing at Master's 0.68x Retro & Soft scales:
        // Upper-half pixels (crown, hair, rose, eyes, mouth) MUST remain 100% bit-identical across strikes!
        let s = 0.68;
        let n = canvas_size_for_scale(s);
        let anchor = Vec2::new(n as f32 * 0.5, n as f32 * 0.74);
        let upper_rows_bytes = ((anchor.y - 22.0 * s).floor() as usize) * (n as usize) * 4;
        for px_mode in [PixelStyle::Retro, PixelStyle::Soft] {
            let mut rr = Renderer::new(n);
            let mut pm_neutral = Pixmap::new(n, n).unwrap();
            let mut pm_left = Pixmap::new(n, n).unwrap();
            let mut pm_right = Pixmap::new(n, n).unwrap();
            rr.render(&mut pm_neutral, anchor, s, DoroPose { typing: 1.0, ..Default::default() }, OutlineStyle::InkOnly, px_mode);
            rr.render(&mut pm_left, anchor, s, DoroPose { typing: 1.0, typing_left: 1.0, typing_fast: 1.0, ..Default::default() }, OutlineStyle::InkOnly, px_mode);
            rr.render(&mut pm_right, anchor, s, DoroPose { typing: 1.0, typing_right: 1.0, typing_fast: 1.0, ..Default::default() }, OutlineStyle::InkOnly, px_mode);
            assert_eq!(&pm_neutral.data()[..upper_rows_bytes], &pm_left.data()[..upper_rows_bytes], "Head/face pixel jitter on left strike in {px_mode:?}");
            assert_eq!(&pm_neutral.data()[..upper_rows_bytes], &pm_right.data()[..upper_rows_bytes], "Head/face pixel jitter on right strike in {px_mode:?}");
            // Meanwhile, lower keyboard/paw region MUST visibly change between left and right strikes!
            assert_ne!(&pm_left.data()[upper_rows_bytes..], &pm_right.data()[upper_rows_bytes..], "Paws/keys should visibly alternate in {px_mode:?}");
        }
    }

    #[test]
    fn measured_three_quarter_landmarks() {
        let p = facing(-22.);
        let mut r = Renderer::new(272);
        r.draw_subject_hi(272,Vec2::new(136.,192.),2.,p);
        let (hi, _, _) = r.outline.layers();
        // At 2x output, hi has four samples per logical unit. Measure
        // subject extent before the outlines and locate the two iris centers.
        let mut top = f32::NEG_INFINITY;
        let mut bottom = f32::INFINITY;
        let mut eyes = [(0.,0u32);2];
        for (i,px) in hi.iter().enumerate() {
            if px[3] < 128 { continue; }
            let x = ((i%544) as f32+0.5)/4.-68.;
            let y = 68.-((i/544) as f32+0.5)/4.;
            top = top.max(y);
            bottom = bottom.min(y);
            if *px == VIOLET || *px == LILAC {
                let eye = &mut eyes[usize::from(x > -13.)];
                eye.0 += x;
                eye.1 += 1;
            }
        }
        let [left,right] = eyes.map(|(sum,n)| sum/n as f32);
        let separation = right-left;
        eprintln!("Landmarks crown {top:.2}, paws {bottom:.2}, iris spacing {separation:.2}");
        assert!((top-33.).abs() < 1. && (-28.5..=-27.5).contains(&bottom));
        assert!((separation-19.).abs() < 1.);
        assert!((morph(&FACE,p.head_yaw)[5].y+11.5).abs() < 0.5);
    }

    #[test]
    fn resting_paws_stay_grounded_through_turnaround() {
        let mut renderer = Renderer::new(272);
        for angle in (-180..180).step_by(15) {
            renderer.draw_subject_hi(272,Vec2::new(136.,192.),2.,facing(angle as f32));
            let (hi,_,_) = renderer.outline.layers();
            let last = hi.iter().rposition(|p| p[3] >= 128).unwrap();
            let bottom = 68.-((last/544) as f32+0.5)/4.;
            assert!((-28.5..=-27.5).contains(&bottom),"yaw {angle}°, paw {bottom}");
        }
    }

    #[test]
    fn r2_every_degree_including_seam() {
        let n = canvas_size_for_scale(1.);
        let mut pm = Pixmap::new(n,n).unwrap();
        let mut prev = pm.clone();
        let mut r = Renderer::new(n);
        let mut deltas = Vec::with_capacity(360);
        for angle in 0..=360 {
            let pose = DoroPose { walk_phase:0.9, speed_norm:0.75, ..facing(angle as f32) };
            r.render(&mut pm,Vec2::new(68.,100.),1.,pose,OutlineStyle::WhiteSticker,PixelStyle::Off);
            if angle != 0 {
                let sum: u32 = pm.data().iter().zip(prev.data())
                    .map(|(&a,&b)| a.abs_diff(b) as u32).sum();
                deltas.push((sum as f64/pm.data().len() as f64,angle));
            }
            std::mem::swap(&mut pm,&mut prev);
        }
        deltas.sort_by(|a,b| a.0.total_cmp(&b.0));
        let median = (deltas[179].0+deltas[180].0)*0.5;
        let (peak, angle) = deltas[359];
        eprintln!("R2 mean RGBA delta {peak:.4} at {angle}°, median {median:.4}, ratio {:.3}",peak/median);
        assert!(median > 0. && peak <= 3.5*median);
    }

    #[test]
    fn r4_fractional_anchor_moves_color_centroid() {
        let mut r = Renderer::new(136);
        let mut centroid = |x| {
            r.draw_subject_hi(136,Vec2::new(x,100.),1.,facing(-22.));
            let (hi, _, _) = r.outline.layers();
            let mut mass = 0.;
            let mut moment = 0.;
            for (i,px) in hi.iter().enumerate() {
                mass += px[3] as f64;
                moment += (i%272) as f64*px[3] as f64;
            }
            moment/mass*0.5
        };
        let x = centroid(68.);
        let y = centroid(68.25);
        assert!((y-x-0.25).abs() < 0.025,"delta {}",y-x);
    }

    #[test]
    fn r5_sleep_z_has_horizontal_caps_and_rising_diagonal() {
        let mut pm = Pixmap::new(256,256).unwrap();
        let mut r = Renderer::new(256);
        let pose = DoroPose { sleep:1.,roll_tilt:0.74,..Default::default() };
        r.render(&mut pm,Vec2::new(128.,196.),2.,pose,OutlineStyle::WhiteSticker,PixelStyle::Off);
        let purple = |x: usize,y: usize| {
            let i = (y*256+x)*4;
            let p = &pm.data()[i..i+4];
            p[3] > 200 && p[2] > p[0] && p[1] < 125
        };
        for x in 159..169 {
            assert!(purple(x,80) && purple(x,96),"missing Z cap at {x}");
        }
        assert!(purple(161,91) && purple(167,84));
        assert!(!purple(161,84) && !purple(167,91));
    }

    #[test]
    fn walk_bounce_off_keeps_crown_steady_while_legs_step() {
        let mut r = Renderer::new(272);
        let crown_at = |r: &mut Renderer, phase: f32| -> f32 {
            let p = DoroPose {
                head_yaw: -0.4,
                body_yaw: -0.4,
                walk_phase: phase,
                speed_norm: 1.5,
                walk_bounce: 0.0,
                pitch_lean: 0.2,
                ..Default::default()
            };
            r.draw_subject_hi(272, Vec2::new(136., 202.), 2., p);
            let (hi, _, _) = r.outline.layers();
            let mut top = f32::NEG_INFINITY;
            for (i, px) in hi.iter().enumerate() {
                if px[3] >= 128 {
                    let y = 68. - ((i / 544) as f32 + 0.5) / 4.;
                    top = top.max(y);
                }
            }
            top
        };
        let t0 = crown_at(&mut r, 0.0);
        let t1 = crown_at(&mut r, PI * 0.25);
        let t2 = crown_at(&mut r, PI * 0.75);
        assert!((t1 - t0).abs() <= 0.26 && (t2 - t0).abs() <= 0.26, "t0={t0}, t1={t1}, t2={t2}");
    }

    #[test]
    fn all_scale_presets_and_bounce_tiers_render_cleanly() {
        for &s in &[0.50f32, 0.68, 0.85, 1.00, 1.16, 1.40, 1.75, 2.20] {
            let n = canvas_size_for_scale(s);
            let mut r = Renderer::new(n);
            let mut pm = Pixmap::new(n, n).unwrap();
            let pose = DoroPose {
                head_yaw: -0.38,
                body_yaw: -0.38,
                walk_phase: PI * 0.25,
                speed_norm: 1.2,
                walk_bounce: 0.50,
                ..Default::default()
            };
            for pixel_style in [PixelStyle::Off, PixelStyle::Soft, PixelStyle::Retro] {
                r.render(&mut pm, Vec2::new(n as f32 * 0.5, n as f32 * 0.74), s, pose, OutlineStyle::WhiteSticker, pixel_style);
                assert!(pm.pixels().iter().any(|p| p.alpha() > 200), "empty render at scale={s}, pixel={pixel_style:?}");
            }
        }
    }
}

#[cfg(test)]
mod render_budget {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    // Count only this thread while rendering. Parallel test cases and the
    // test harness have independent counters.
    thread_local! {
        static ALLOCS: Cell<usize> = const { Cell::new(0) };
    }
    struct Counting;
    #[global_allocator]
    static HEAP: Counting = Counting;

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            ALLOCS.with(|n| n.set(n.get()+1));
            System.alloc(layout)
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            System.dealloc(ptr,layout);
        }
    }

    #[test]
    fn r3_reuse_buffers_at_largest_preset() {
        let s = 2.20;
        let n = canvas_size_for_scale(s);
        let mut renderer = Renderer::new(n);
        let mut pm = Pixmap::new(n,n).unwrap();
        let start = std::time::Instant::now();
        let before = ALLOCS.with(Cell::get);
        for i in 0..24 {
            let yaw = i as f32*TAU/24.;
            let pose = DoroPose {
                body_yaw:yaw, head_yaw:yaw+0.35, walk_phase:yaw,
                speed_norm:1.5, roll_tilt:yaw, hop_y:10., ..Default::default()
            };
            renderer.render(&mut pm,Vec2::new(150.,222.),s,pose,OutlineStyle::WhiteSticker,PixelStyle::Off);
            std::hint::black_box(pm.data());
        }
        assert_eq!(ALLOCS.with(Cell::get)-before,0);
        // Verify Soft & Retro pixel modes for Doro (including drag=1.0 & typing=1.0) stay strictly 0-alloc at 2.20x!
        for pixel_style in [PixelStyle::Off, PixelStyle::Soft, PixelStyle::Retro] {
            let before_px = ALLOCS.with(Cell::get);
            let test_poses = [
                DoroPose { body_yaw: 0.4, head_yaw: 0.65, walk_phase: 0.8, speed_norm: 1.0, ..Default::default() },
                DoroPose { drag: 1.0, walk_phase: 1.2, roll_tilt: 0.25, ..Default::default() },
                DoroPose { typing: 1.0, typing_left: 1.0, typing_fast: 0.8, ..Default::default() },
                DoroPose { typing: 1.0, typing_right: 0.9, typing_fast: 0.9, ..Default::default() },
            ];
            for pose in test_poses {
                renderer.render(&mut pm,Vec2::new(150.,222.),s,pose,OutlineStyle::WhiteSticker,pixel_style);
                std::hint::black_box(pm.data());
            }
            assert_eq!(ALLOCS.with(Cell::get)-before_px, 0, "solo alloc in {pixel_style:?}");
        }
        eprintln!("2.20x render CPU elapsed per frame {:?}",start.elapsed()/24);
    }
}
