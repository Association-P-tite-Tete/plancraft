//! Arbre de volumes englobants des triangles : découpe par l'heuristique de surface, parcours du
//! plus proche au plus loin.

use crate::math::{v3, V3};

/// Triangles au plus dans une feuille.
const LEAF: usize = 4;
/// Tranches essayées par axe à chaque découpe.
const BINS: usize = 16;

#[derive(Debug, Clone, Copy)]
pub struct Tri {
    pub a: V3,
    pub e1: V3,
    pub e2: V3,
}

#[derive(Debug, Clone, Copy)]
struct Bounds {
    lo: V3,
    hi: V3,
}

impl Bounds {
    const EMPTY: Bounds = Bounds {
        lo: v3(f32::INFINITY, f32::INFINITY, f32::INFINITY),
        hi: v3(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
    };
    fn grow(&mut self, p: V3) {
        self.lo = self.lo.min(p);
        self.hi = self.hi.max(p);
    }
    fn join(self, o: Bounds) -> Bounds {
        Bounds {
            lo: self.lo.min(o.lo),
            hi: self.hi.max(o.hi),
        }
    }
    fn area(self) -> f32 {
        let d = self.hi - self.lo;
        if d.x < 0.0 {
            return 0.0;
        }
        d.x * d.y + d.y * d.z + d.z * d.x
    }
}

/// Nœud : feuille si `count > 0` (`first` : premier triangle), sinon enfants `first` et
/// `first + 1`.
#[derive(Debug, Clone, Copy)]
struct Node {
    b: Bounds,
    first: u32,
    count: u32,
}

/// Enfants par nœud de parcours.
const WIDE: usize = 4;

/// Nœud de parcours : boîtes de quatre enfants rangées par axe, comparées d'un coup.
#[derive(Debug, Clone, Copy)]
#[repr(align(64))]
struct Wide {
    lo: [[f32; WIDE]; 3],
    hi: [[f32; WIDE]; 3],
    /// Enfant : premier triangle si `count > 0`, sinon rang du nœud.
    first: [u32; WIDE],
    count: [u32; WIDE],
}

#[derive(Debug, Default)]
pub struct Bvh {
    nodes: Vec<Wide>,
    tris: Vec<Tri>,
    /// Rang d'origine de chaque triangle rangé.
    ids: Vec<u32>,
}

/// Point touché : distance, triangle d'origine et coordonnées barycentriques.
#[derive(Debug, Clone, Copy)]
pub struct Hit {
    pub t: f32,
    pub tri: u32,
    pub u: f32,
    pub v: f32,
}

impl Bvh {
    pub fn build(tris: Vec<Tri>) -> Self {
        let n = tris.len();
        if n == 0 {
            return Bvh::default();
        }
        let boxes: Vec<Bounds> = tris
            .iter()
            .map(|t| {
                let mut b = Bounds::EMPTY;
                b.grow(t.a);
                b.grow(t.a + t.e1);
                b.grow(t.a + t.e2);
                b
            })
            .collect();
        let mid: Vec<V3> = boxes.iter().map(|b| (b.lo + b.hi) * 0.5).collect();
        let mut ids: Vec<u32> = (0..n as u32).collect();
        let mut nodes = Vec::with_capacity(2 * n);
        nodes.push(Node {
            b: Bounds::EMPTY,
            first: 0,
            count: n as u32,
        });
        let mut todo = vec![0usize];
        while let Some(at) = todo.pop() {
            let (first, count) = (nodes[at].first as usize, nodes[at].count as usize);
            let span = &mut ids[first..first + count];
            let mut b = Bounds::EMPTY;
            let mut c = Bounds::EMPTY;
            for i in span.iter() {
                b = b.join(boxes[*i as usize]);
                c.grow(mid[*i as usize]);
            }
            nodes[at].b = b;
            if count <= LEAF {
                continue;
            }
            let Some(k) = split(span, &boxes, &mid, b, c) else {
                continue;
            };
            let child = nodes.len() as u32;
            for (f, n) in [(first, k), (first + k, count - k)] {
                nodes.push(Node {
                    b: Bounds::EMPTY,
                    first: f as u32,
                    count: n as u32,
                });
            }
            nodes[at].first = child;
            nodes[at].count = 0;
            todo.extend([child as usize, child as usize + 1]);
        }
        let tris = ids.iter().map(|i| tris[*i as usize]).collect();
        Bvh {
            nodes: widen(&nodes),
            tris,
            ids,
        }
    }

    /// Parcourt les triangles que le rayon `o + t·d` peut toucher avant `far`. `visit` reçoit
    /// chaque point touché et donne la nouvelle distance limite ; négative : arrêt.
    #[inline]
    pub fn walk(&self, o: V3, d: V3, mut far: f32, mut visit: impl FnMut(Hit) -> f32) {
        if self.nodes.is_empty() {
            return;
        }
        let inv = d.map(|x| 1.0 / x);
        let mut stack = [(0u32, 0u32, 0.0f32); 96];
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let (first, count, near) = stack[n];
            if near > far {
                continue;
            }
            if count > 0 {
                for k in first..first + count {
                    if let Some((t, u, v)) = self.tris[k as usize].hit(o, d, far) {
                        far = visit(Hit {
                            t,
                            tri: self.ids[k as usize],
                            u,
                            v,
                        });
                        if far < 0.0 {
                            return;
                        }
                    }
                }
                continue;
            }
            let w = &self.nodes[first as usize];
            let mut near = [0.0f32; WIDE];
            let mut away = [far; WIDE];
            for a in 0..3 {
                let (p, q) = (o[a], inv[a]);
                let (lo, hi) = if q >= 0.0 {
                    (&w.lo[a], &w.hi[a])
                } else {
                    (&w.hi[a], &w.lo[a])
                };
                for k in 0..WIDE {
                    let t = (lo[k] - p) * q;
                    near[k] = if t > near[k] { t } else { near[k] };
                    let t = (hi[k] - p) * q;
                    away[k] = if t < away[k] { t } else { away[k] };
                }
            }
            // Le plus proche en dernier, donc visité en premier.
            let base = n;
            for k in 0..WIDE {
                if near[k] <= away[k] * 1.000_001 && n < stack.len() {
                    let mut at = n;
                    while at > base && stack[at - 1].2 < near[k] {
                        stack[at] = stack[at - 1];
                        at -= 1;
                    }
                    stack[at] = (w.first[k], w.count[k], near[k]);
                    n += 1;
                }
            }
        }
    }
}

/// Regroupe l'arbre à deux branches en nœuds de quatre enfants : l'enfant de plus grande surface
/// s'ouvre d'abord. Une boîte vide n'est jamais touchée.
fn widen(nodes: &[Node]) -> Vec<Wide> {
    let empty = Wide {
        lo: [[f32::INFINITY; WIDE]; 3],
        hi: [[f32::NEG_INFINITY; WIDE]; 3],
        first: [0; WIDE],
        count: [1; WIDE],
    };
    let mut out = vec![empty];
    let mut todo = vec![(0usize, 0usize)];
    while let Some((from, to)) = todo.pop() {
        let mut kids = vec![from];
        while kids.len() < WIDE {
            let open = kids
                .iter()
                .enumerate()
                .filter(|(_, k)| nodes[**k].count == 0)
                .max_by(|a, b| nodes[*a.1].b.area().total_cmp(&nodes[*b.1].b.area()))
                .map(|(i, _)| i);
            let Some(i) = open else { break };
            let k = nodes[kids[i]].first as usize;
            kids[i] = k;
            kids.push(k + 1);
        }
        for (i, k) in kids.into_iter().enumerate() {
            let node = nodes[k];
            for a in 0..3 {
                out[to].lo[a][i] = node.b.lo[a];
                out[to].hi[a][i] = node.b.hi[a];
            }
            out[to].count[i] = node.count;
            out[to].first[i] = if node.count > 0 {
                node.first
            } else {
                out.push(empty);
                todo.push((k, out.len() - 1));
                out.len() as u32 - 1
            };
        }
    }
    out
}

impl Tri {
    fn hit(&self, o: V3, d: V3, far: f32) -> Option<(f32, f32, f32)> {
        let p = d.cross(self.e2);
        let det = self.e1.dot(p);
        if det.abs() < 1e-12 {
            return None;
        }
        let inv = 1.0 / det;
        let s = o - self.a;
        let u = s.dot(p) * inv;
        if !(-1e-6..=1.000_001).contains(&u) {
            return None;
        }
        let q = s.cross(self.e1);
        let v = d.dot(q) * inv;
        if v < -1e-6 || u + v > 1.000_001 {
            return None;
        }
        let t = self.e2.dot(q) * inv;
        (t > 0.0 && t < far).then_some((t, u, v))
    }
}

/// Range les triangles de `span` en deux groupes ; donne la taille du premier.
fn split(span: &mut [u32], boxes: &[Bounds], mid: &[V3], b: Bounds, c: Bounds) -> Option<usize> {
    let mut best: Option<(f32, usize, usize)> = None;
    let size = c.hi - c.lo;
    for axis in 0..3 {
        if size[axis] < 1e-9 {
            continue;
        }
        let k = BINS as f32 / size[axis];
        let mut bins = [(Bounds::EMPTY, 0usize); BINS];
        for i in span.iter() {
            let s = (((mid[*i as usize][axis] - c.lo[axis]) * k) as usize).min(BINS - 1);
            bins[s].0 = bins[s].0.join(boxes[*i as usize]);
            bins[s].1 += 1;
        }
        let mut right = [(Bounds::EMPTY, 0usize); BINS];
        for s in (0..BINS - 1).rev() {
            right[s] = (
                right[s + 1].0.join(bins[s + 1].0),
                right[s + 1].1 + bins[s + 1].1,
            );
        }
        let mut left = (Bounds::EMPTY, 0usize);
        for s in 0..BINS - 1 {
            left = (left.0.join(bins[s].0), left.1 + bins[s].1);
            if left.1 == 0 || right[s].1 == 0 {
                continue;
            }
            let cost = left.0.area() * left.1 as f32 + right[s].0.area() * right[s].1 as f32;
            if best.is_none_or(|x| cost < x.0) {
                best = Some((cost, axis, s));
            }
        }
    }
    let Some((cost, axis, s)) = best else {
        // Centres confondus : moitié-moitié au-delà d'une grosse feuille.
        return (span.len() > 16).then_some(span.len() / 2);
    };
    if span.len() <= 8 && cost >= b.area() * span.len() as f32 {
        return None;
    }
    let k = BINS as f32 / size[axis];
    let mut at = 0;
    for i in 0..span.len() {
        if (((mid[span[i] as usize][axis] - c.lo[axis]) * k) as usize).min(BINS - 1) <= s {
            span.swap(i, at);
            at += 1;
        }
    }
    Some(at)
}
