//! Tubos con uniones organicas a partir de las curvas Voronoi.
//!
//! - Campo de distancia con signo a los SEGMENTOS de las curvas (capsulas de
//!   radio r). Dentro de una curva: minimo exacto (sin bultos en los codos).
//!   Entre curvas distintas: minimo suave (smooth-min) de ancho `blend`, que
//!   redondea las axilas de las uniones (ver `Blend`).
//! - Rejilla dispersa: solo se evaluan bloques de 8^3 voxels que tienen algun
//!   segmento cerca. Cada punto de la rejilla se evalua con la lista de
//!   segmentos de SU bloque, asi el valor es identico desde cualquier bloque
//!   vecino y la malla no tiene grietas.
//! - Extraccion con marching tetrahedra (6 tetraedros de Kuhn por cubo): sin
//!   casos ambiguos, la malla sale siempre cerrada y manifold.
//!
//! Ver HISTORY.md (metodos 3 y 5) para por que esto no es lo mismo que fallo.

use crate::mesh::{Mesh, Vec3, add, cross, dot, norm, scale, sub};
use rayon::prelude::*;
use std::collections::HashMap;

/// Lado del bloque en voxels.
const B: i64 = 8;

#[derive(Debug, Clone, Copy)]
pub struct TubeParams {
    /// Radio del tubo.
    pub radius: f64,
    /// Lado del voxel.
    pub voxel: f64,
    /// Ancho del redondeo en las uniones entre curvas.
    pub blend: f64,
    pub mode: Blend,
}

impl TubeParams {
    pub fn for_radius(radius: f64) -> Self {
        TubeParams {
            radius,
            // 0.3: acabado liso (3.75M caras en el cilindro antes de reducir;
            // con 0.4 queda una textura fina de triangulos).
            // El tamano del fichero se controla con la reduccion (RefineOpts).
            voxel: radius * 0.3,
            // 2.0: agujeros redondeados. Con 1.0 quedan poligonales; con 3.0
            // salen membranas y bultos.
            blend: radius * 2.0,
            mode: Blend::Angle,
        }
    }
}

struct Seg {
    a: Vec3,
    d: Vec3,
    inv_len2: f64,
    curve: u32,
}

impl Seg {
    /// Vector desde el punto mas cercano del eje hasta `p`. Su longitud es
    /// la distancia al eje; su direccion, la normal de la capsula.
    #[inline]
    fn offset(&self, p: Vec3) -> Vec3 {
        let ap = sub(p, self.a);
        let t = if self.inv_len2 > 0.0 {
            (dot(ap, self.d) * self.inv_len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        sub(ap, scale(self.d, t))
    }
}

/// Como se unen los tubos de curvas distintas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blend {
    /// Union dura (minimo). Uniones con arista viva; el suavizado las redondea
    /// un poco.
    Hard,
    /// Smooth-min clasico. Redondea las axilas pero HINCHA donde las
    /// superficies coinciden: deja una bola en cada union (los extremos de las
    /// 3 curvas son esferas superpuestas).
    Smooth,
    /// Smooth-min solo donde las superficies se cruzan con angulo (normales
    /// distintas). Donde son paralelas o coinciden, union dura: redondea las
    /// axilas sin bola en el centro.
    Angle,
}

impl std::str::FromStr for Blend {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "hard" => Ok(Blend::Hard),
            "smooth" => Ok(Blend::Smooth),
            "angle" => Ok(Blend::Angle),
            _ => Err(format!(
                "modo de union desconocido: {s} (hard|smooth|angle)"
            )),
        }
    }
}

/// Une dos valores de campo (con su normal). `a` puede ser infinito.
#[inline]
fn blend(a: f64, ga: Vec3, b: f64, gb: Vec3, k: f64, mode: Blend) -> (f64, Vec3) {
    if !a.is_finite() {
        return (b, gb);
    }
    let k = match mode {
        Blend::Hard => 0.0,
        Blend::Smooth => k,
        Blend::Angle => {
            // 0 con normales paralelas, 1 a partir de 60 grados entre ellas.
            let s = ((1.0 - dot(ga, gb)) * 0.5 / 0.25).clamp(0.0, 1.0);
            k * s * s * (3.0 - 2.0 * s)
        }
    };
    if k <= 0.0 {
        return if a <= b { (a, ga) } else { (b, gb) };
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    let v = a.min(b) - h * h * k * 0.25;
    // Normal mezclada con el mismo peso que el valor.
    let w = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    let g = add(scale(ga, w), scale(gb, 1.0 - w));
    let l = norm(g);
    (v, if l > 0.0 { scale(g, 1.0 / l) } else { g })
}

struct Field {
    segs: Vec<Seg>,
    /// Bloque -> segmentos (ordenados por id, agrupados por curva).
    cells: HashMap<[i64; 3], Vec<u32>>,
    origin: Vec3,
    h: f64,
    r: f64,
    k: f64,
    mode: Blend,
    /// Valor para puntos lejos de todo (siempre positivo = fuera).
    far: f64,
}

#[inline]
fn cell_of(i: [i64; 3]) -> [i64; 3] {
    i.map(|x| x.div_euclid(B))
}

impl Field {
    fn new(paths: &[Vec<Vec3>], p: &TubeParams) -> Field {
        let h = p.voxel;
        let r = p.radius;
        let k = p.blend;
        // Margen: todo segmento que pueda influir cerca de la superficie.
        let reach = r + k + 3.0 * h;

        let mut segs = Vec::new();
        let mut lo = [f64::INFINITY; 3];
        for (ci, path) in paths.iter().enumerate() {
            for w in path.windows(2) {
                let d = sub(w[1], w[0]);
                let l2 = dot(d, d);
                segs.push(Seg {
                    a: w[0],
                    d,
                    inv_len2: if l2 > 0.0 { 1.0 / l2 } else { 0.0 },
                    curve: ci as u32,
                });
                for q in [w[0], w[1]] {
                    for ax in 0..3 {
                        lo[ax] = lo[ax].min(q[ax]);
                    }
                }
            }
        }
        // Origen alineado a la rejilla, con holgura para que no haya indices negativos.
        let origin = lo.map(|x| x - reach - 2.0 * h * B as f64);
        let block = h * B as f64;
        let mut cells: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
        for (si, s) in segs.iter().enumerate() {
            let b = add(s.a, s.d);
            let mut c0 = [0i64; 3];
            let mut c1 = [0i64; 3];
            for ax in 0..3 {
                let mn = s.a[ax].min(b[ax]) - reach - h;
                let mx = s.a[ax].max(b[ax]) + reach + h;
                c0[ax] = ((mn - origin[ax]) / block).floor() as i64;
                c1[ax] = ((mx - origin[ax]) / block).floor() as i64;
            }
            for x in c0[0]..=c1[0] {
                for y in c0[1]..=c1[1] {
                    for z in c0[2]..=c1[2] {
                        cells.entry([x, y, z]).or_default().push(si as u32);
                    }
                }
            }
        }
        Field {
            segs,
            cells,
            origin,
            h,
            r,
            k,
            mode: p.mode,
            far: reach,
        }
    }

    #[inline]
    fn point(&self, i: [i64; 3]) -> Vec3 {
        [
            self.origin[0] + i[0] as f64 * self.h,
            self.origin[1] + i[1] as f64 * self.h,
            self.origin[2] + i[2] as f64 * self.h,
        ]
    }

    /// Valor del campo en el punto de rejilla `i`. Funcion pura: mismo
    /// resultado desde cualquier bloque.
    fn value(&self, i: [i64; 3]) -> f64 {
        let Some(list) = self.cells.get(&cell_of(i)) else {
            return self.far;
        };
        let v = self.eval(self.point(i), list).0;
        // Nunca exactamente 0: evita vertices duplicados y triangulos nulos.
        let eps = 1e-7 * self.h;
        if v.abs() < eps { eps } else { v }
    }

    /// Valor y normal del campo en un punto cualquiera (no de rejilla).
    fn eval_at(&self, p: Vec3) -> (f64, Vec3) {
        let c = [0, 1, 2].map(|ax| ((p[ax] - self.origin[ax]) / self.h).floor() as i64);
        match self.cells.get(&cell_of(c)) {
            Some(list) => self.eval(p, list),
            None => (self.far, [0.0; 3]),
        }
    }

    /// Lleva un vertice a la superficie exacta (valor 0) con pasos de Newton
    /// a lo largo de la normal. Quita el error de la interpolacion lineal.
    fn project(&self, mut p: Vec3) -> Vec3 {
        for _ in 0..4 {
            let (f, g) = self.eval_at(p);
            if f.abs() < 1e-6 * self.h || dot(g, g) < 0.5 {
                break;
            }
            let step = f.clamp(-self.h, self.h);
            p = sub(p, scale(g, step));
        }
        p
    }

    fn eval(&self, p: Vec3, list: &[u32]) -> (f64, Vec3) {
        let (mut acc, mut acc_g) = (f64::INFINITY, [0.0; 3]);
        let mut cur_curve = u32::MAX;
        // Dentro de una curva: minimo exacto (distancia^2 y vector al eje).
        let (mut cur_d2, mut cur_off) = (f64::INFINITY, [0.0; 3]);
        let fold = |acc: &mut f64, acc_g: &mut Vec3, d2: f64, off: Vec3| {
            let d = d2.sqrt();
            let g = if d > 0.0 { scale(off, 1.0 / d) } else { off };
            (*acc, *acc_g) = blend(*acc, *acc_g, d - self.r, g, self.k, self.mode);
        };
        for &si in list {
            let s = &self.segs[si as usize];
            if s.curve != cur_curve {
                if cur_d2.is_finite() {
                    fold(&mut acc, &mut acc_g, cur_d2, cur_off);
                }
                cur_curve = s.curve;
                cur_d2 = f64::INFINITY;
            }
            let off = s.offset(p);
            let d2 = dot(off, off);
            if d2 < cur_d2 {
                (cur_d2, cur_off) = (d2, off);
            }
        }
        if cur_d2.is_finite() {
            fold(&mut acc, &mut acc_g, cur_d2, cur_off);
        }
        if acc >= self.far {
            (self.far, [0.0; 3])
        } else {
            (acc, acc_g)
        }
    }
}

/// Esquinas del cubo: bit 0 = x, bit 1 = y, bit 2 = z.
const CORNER: [[i64; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [0, 1, 0],
    [1, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [0, 1, 1],
    [1, 1, 1],
];

/// 6 tetraedros de Kuhn: 0 -> eje a -> ejes a+b -> 7. Consistentes entre
/// cubos vecinos (las diagonales de las caras coinciden).
const TETS: [[usize; 4]; 6] = [
    [0, 1, 3, 7],
    [0, 1, 5, 7],
    [0, 2, 3, 7],
    [0, 2, 6, 7],
    [0, 4, 5, 7],
    [0, 4, 6, 7],
];

#[inline]
fn pack(i: [i64; 3]) -> u64 {
    ((i[0] as u64) << 42) | ((i[1] as u64) << 21) | (i[2] as u64)
}

/// Resultado de un bloque: vertices locales (clave de arista global +
/// posicion) y triangulos con indices locales.
#[derive(Default)]
struct BlockMesh {
    keys: Vec<(u64, u64)>,
    pos: Vec<Vec3>,
    tris: Vec<[u32; 3]>,
}

fn extract_block(field: &Field, c: [i64; 3]) -> BlockMesh {
    let n = (B + 1) as usize;
    let base = c.map(|x| x * B);
    let mut vals = vec![0.0f64; n * n * n];
    let idx = |x: usize, y: usize, z: usize| (z * n + y) * n + x;
    let mut any_in = false;
    let mut any_out = false;
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let v = field.value([base[0] + x as i64, base[1] + y as i64, base[2] + z as i64]);
                any_in |= v < 0.0;
                any_out |= v >= 0.0;
                vals[idx(x, y, z)] = v;
            }
        }
    }
    let mut out = BlockMesh::default();
    if !(any_in && any_out) {
        return out;
    }
    let mut local: HashMap<(u64, u64), u32> = HashMap::new();
    let mut vertex = |out: &mut BlockMesh, ga: [i64; 3], va: f64, gb: [i64; 3], vb: f64| -> u32 {
        let (ka, kb) = (pack(ga), pack(gb));
        let key = if ka < kb { (ka, kb) } else { (kb, ka) };
        *local.entry(key).or_insert_with(|| {
            // Interpolar siempre desde el extremo menor: resultado identico
            // en todos los bloques que comparten la arista.
            let (pa, a, pb, b) = if ka < kb {
                (ga, va, gb, vb)
            } else {
                (gb, vb, ga, va)
            };
            let t = a / (a - b);
            let (qa, qb) = (field.point(pa), field.point(pb));
            out.keys.push(key);
            out.pos.push(add(qa, scale(sub(qb, qa), t)));
            (out.pos.len() - 1) as u32
        })
    };
    for z in 0..B as usize {
        for y in 0..B as usize {
            for x in 0..B as usize {
                let mut cv = [0.0; 8];
                let mut cg = [[0i64; 3]; 8];
                let mut inside = 0u8;
                for (k, o) in CORNER.iter().enumerate() {
                    cv[k] = vals[idx(x + o[0] as usize, y + o[1] as usize, z + o[2] as usize)];
                    cg[k] = [
                        base[0] + x as i64 + o[0],
                        base[1] + y as i64 + o[1],
                        base[2] + z as i64 + o[2],
                    ];
                    if cv[k] < 0.0 {
                        inside |= 1 << k;
                    }
                }
                if inside == 0 || inside == 0xFF {
                    continue;
                }
                for t in TETS {
                    let ins: Vec<usize> = t.iter().copied().filter(|&k| cv[k] < 0.0).collect();
                    let outs: Vec<usize> = t.iter().copied().filter(|&k| cv[k] >= 0.0).collect();
                    if ins.is_empty() || outs.is_empty() {
                        continue;
                    }
                    let mut e = |a: usize, b: usize, out: &mut BlockMesh| {
                        vertex(out, cg[a], cv[a], cg[b], cv[b])
                    };
                    // Direccion "hacia fuera" para orientar los triangulos.
                    let centroid = |s: &[usize]| {
                        let mut c = [0.0; 3];
                        for &k in s {
                            c = add(c, field.point(cg[k]));
                        }
                        scale(c, 1.0 / s.len() as f64)
                    };
                    let g = sub(centroid(&outs), centroid(&ins));
                    let emit = |tri: [u32; 3], out: &mut BlockMesh| {
                        let [a, b, c] = tri.map(|i| out.pos[i as usize]);
                        let nrm = cross(sub(b, a), sub(c, a));
                        out.tris.push(if dot(nrm, g) < 0.0 {
                            [tri[0], tri[2], tri[1]]
                        } else {
                            tri
                        });
                    };
                    match (ins.len(), outs.len()) {
                        (1, 3) => {
                            let i = ins[0];
                            let tri = [
                                e(i, outs[0], &mut out),
                                e(i, outs[1], &mut out),
                                e(i, outs[2], &mut out),
                            ];
                            emit(tri, &mut out);
                        }
                        (3, 1) => {
                            let o = outs[0];
                            let tri = [
                                e(ins[0], o, &mut out),
                                e(ins[1], o, &mut out),
                                e(ins[2], o, &mut out),
                            ];
                            emit(tri, &mut out);
                        }
                        (2, 2) => {
                            let (p, q, s, u) = (ins[0], ins[1], outs[0], outs[1]);
                            // Cuadrilatero ps-pu-qu-qs (ciclico), en 2 triangulos.
                            let ps = e(p, s, &mut out);
                            let pu = e(p, u, &mut out);
                            let qu = e(q, u, &mut out);
                            let qs = e(q, s, &mut out);
                            emit([ps, pu, qu], &mut out);
                            emit([ps, qu, qs], &mut out);
                        }
                        _ => unreachable!(),
                    }
                }
            }
        }
    }
    out
}

/// Genera la malla de tubos. La malla sale cerrada; puede tener trozos
/// sueltos pequenos (quitar con `Mesh::keep_largest_component`).
pub fn build_tubes(paths: &[Vec<Vec3>], params: &TubeParams) -> Mesh {
    extract(&Field::new(paths, params))
}

/// Pipeline completo de tubos: extraer, quedarse con la pieza mayor y
/// alternar `rounds` veces [proyectar a la superficie exacta + Taubin].
/// Termina proyectando, asi los vertices quedan sobre el tubo ideal (sin la
/// faceta de la interpolacion) y Taubin solo reparte los triangulos.
/// Devuelve la malla y cuantas piezas sueltas se quitaron.
/// Cuanto se reduce la malla al final.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reduction {
    /// Sin reducir.
    None,
    /// Quitar este porcentaje de caras (50 = la mitad).
    Percent(f64),
    /// Reducir hasta (como mucho) este numero de caras: el fichero sale de
    /// tamano parecido sea cual sea el grosor o la densidad (por defecto).
    Faces(usize),
}

/// Objetivo de caras por defecto: ~100 MB en STL. Al 75% de reduccion la
/// malla aun se veia igual de lisa (fase 4).
pub const DEFAULT_TARGET_FACES: usize = 2_000_000;

impl Reduction {
    /// Caras objetivo para una malla de `faces` caras (None = no reducir).
    pub fn target(&self, faces: usize) -> Option<usize> {
        let t = match *self {
            Reduction::None => return None,
            Reduction::Percent(p) => (faces as f64 * (1.0 - p / 100.0).clamp(0.0, 1.0)) as usize,
            Reduction::Faces(n) => n,
        };
        (t < faces).then_some(t)
    }
}

impl std::fmt::Display for Reduction {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Reduction::None => write!(f, "sin reducir"),
            Reduction::Percent(p) => write!(f, "quitar {p}%"),
            Reduction::Faces(n) => write!(f, "hasta {n} caras"),
        }
    }
}

/// Opciones del acabado de los tubos.
#[derive(Debug, Clone, Copy)]
pub struct RefineOpts {
    /// Rondas de [Taubin + proyeccion].
    pub rounds: usize,
    /// Pasadas de Taubin por ronda.
    pub smooth_iters: usize,
    /// Reduccion final de caras.
    pub reduction: Reduction,
    /// Pasadas de suavizado organico (Laplaciano 0,8) antes de
    /// reducir. Redondea codos y uniones; adelgaza los tubos. 0 = geometria
    /// exacta de las capsulas.
    pub organic_iters: usize,
}

impl Default for RefineOpts {
    fn default() -> Self {
        RefineOpts {
            rounds: 3,
            smooth_iters: 10,
            reduction: Reduction::Faces(DEFAULT_TARGET_FACES),
            // 40: uniones y codos bien redondeados (adelgaza los tubos: el
            // radio por defecto ya lo tiene en cuenta).
            organic_iters: 40,
        }
    }
}

pub fn build_tubes_refined(
    paths: &[Vec<Vec3>],
    params: &TubeParams,
    opts: &RefineOpts,
) -> (Mesh, usize) {
    let field = Field::new(paths, params);
    let mut mesh = extract(&field);
    let removed = mesh.keep_largest_component();
    let project = |m: &mut Mesh| {
        m.vertices
            .par_iter_mut()
            .for_each(|p| *p = field.project(*p));
    };
    project(&mut mesh);
    // La conectividad no cambia hasta la reduccion: calcularla una vez.
    let adj = crate::smooth::Adjacency::new(&mesh);
    for _ in 0..opts.rounds {
        adj.taubin(&mut mesh.vertices, opts.smooth_iters, 0.5, -0.53);
        project(&mut mesh);
    }
    adj.laplacian(&mut mesh.vertices, opts.organic_iters, 0.8);
    drop(adj);
    if let Some(target) = opts.reduction.target(mesh.faces.len()) {
        mesh = crate::decimate::decimate(&mesh, target);
        // Los vertices colapsados quedan cerca de la superficie, no encima.
        // Con suavizado organico no se proyecta: desharia el redondeo.
        if opts.organic_iters == 0 {
            project(&mut mesh);
        }
    }
    (mesh, removed)
}

fn extract(field: &Field) -> Mesh {
    let mut blocks: Vec<[i64; 3]> = field.cells.keys().copied().collect();
    blocks.sort_unstable(); // orden estable = malla reproducible
    let parts: Vec<BlockMesh> = blocks
        .par_iter()
        .map(|&c| extract_block(field, c))
        .collect();

    let total_v: usize = parts.iter().map(|p| p.pos.len()).sum();
    let total_t: usize = parts.iter().map(|p| p.tris.len()).sum();
    let mut global: HashMap<(u64, u64), u32> = HashMap::with_capacity(total_v);
    let mut mesh = Mesh::default();
    mesh.vertices.reserve(total_v);
    mesh.faces.reserve(total_t);
    for part in parts {
        let remap: Vec<u32> = part
            .keys
            .iter()
            .zip(&part.pos)
            .map(|(k, p)| {
                *global.entry(*k).or_insert_with(|| {
                    mesh.vertices.push(*p);
                    (mesh.vertices.len() - 1) as u32
                })
            })
            .collect();
        mesh.faces
            .extend(part.tris.iter().map(|t| t.map(|i| remap[i as usize])));
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn single_capsule_is_closed_with_right_volume() {
        let r = 1.0;
        let paths = vec![vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]]];
        let m = build_tubes(&paths, &TubeParams::for_radius(r));
        assert!(m.is_watertight());
        let expected = PI * r * r * 10.0 + 4.0 / 3.0 * PI * r.powi(3);
        let v = m.volume();
        // Con voxel = 0.4 r la interpolacion lineal pierde ~3% de volumen (cuerdas
        // en una superficie curva, ~1.6% de radio): por eso el 5%.
        assert!(
            (v - expected).abs() / expected < 0.05,
            "volumen {v} vs {expected}"
        );
    }

    #[test]
    fn refined_capsule_has_exact_volume() {
        // La proyeccion recupera el ~3% que pierde la interpolacion lineal.
        let r = 1.0;
        let paths = vec![vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]]];
        // Sin suavizado organico (que adelgaza a proposito) ni reduccion.
        let opts = RefineOpts {
            organic_iters: 0,
            reduction: Reduction::None,
            ..RefineOpts::default()
        };
        let (m, removed) = build_tubes_refined(&paths, &TubeParams::for_radius(r), &opts);
        assert_eq!(removed, 0);
        assert!(m.is_watertight());
        let expected = PI * r * r * 10.0 + 4.0 / 3.0 * PI * r.powi(3);
        let v = m.volume();
        assert!(
            (v - expected).abs() / expected < 0.01,
            "volumen {v} vs {expected}"
        );
    }

    #[test]
    fn default_pipeline_keeps_junction_closed() {
        // Con los valores por defecto (organico + reduccion 50%).
        let c = [0.0, 0.0, 0.0];
        let paths = vec![
            vec![c, [5.0, 0.0, 0.0]],
            vec![c, [-2.5, 4.3, 0.0], [-3.0, 8.0, 0.5]],
            vec![c, [-2.5, -4.3, 0.0]],
        ];
        let p = TubeParams::for_radius(0.7);
        let (m, removed) = build_tubes_refined(&paths, &p, &RefineOpts::default());
        assert_eq!(removed, 0);
        assert!(m.is_watertight());
        assert!(m.volume() > 0.0);
    }

    #[test]
    fn junction_of_three_curves_is_one_closed_piece() {
        let c = [0.0, 0.0, 0.0];
        let paths = vec![
            vec![c, [5.0, 0.0, 0.0]],
            vec![c, [-2.5, 4.3, 0.0]],
            vec![c, [-2.5, -4.3, 0.0], [-2.5, -8.0, 1.0]],
        ];
        let mut m = build_tubes(&paths, &TubeParams::for_radius(0.7));
        assert!(m.is_watertight());
        let before = m.faces.len();
        m.keep_largest_component();
        assert_eq!(m.faces.len(), before, "deberia ser una sola pieza");
    }
}
