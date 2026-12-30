// 光のグラフィックの光る物（crates/app/src/glow.rs の Glow）を、1 つの四角（三角の帯の 4 隅）ずつ描く。
// 色は足し算で重ねる（gpu.rs の blend）。WebGL2 で動く物だけを使う（storage・compute を使わない。bind group も無い）。
//
// 1 つの物の値（instance ごと）:
//   a: 線なら両端 (x0, y0, x1, y1)。点・環・地なら中心と半径 (cx, cy, rx, ry)。
//   b: (太さの半分, 種類, 描く枠の幅, 描く枠の高さ)。種類は 0 線・1 点・2 環・3 地。
//   color: (r, g, b, 強さ)。
// 長さは、みな描く枠（egui の枠。左上が 0）の点。egui-wgpu が viewport を枠に合わせるので、枠が -1〜1 になる。

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) p: vec2<f32>,
    // 次の 3 つは、物の中でみな同じ値（flat は WebGL2 の provoking vertex の決まりに依るので使わない）。
    @location(1) a: vec4<f32>,
    @location(2) b: vec4<f32>,
    @location(3) color: vec4<f32>,
};

@vertex
fn vs(
    @builtin(vertex_index) index: u32,
    @location(0) a: vec4<f32>,
    @location(1) b: vec4<f32>,
    @location(2) color: vec4<f32>,
) -> Out {
    // 4 隅: (-1, -1)・(1, -1)・(-1, 1)・(1, 1)。
    let corner = vec2<f32>(f32(index & 1u), f32((index >> 1u) & 1u)) * 2.0 - 1.0;
    let kind = b.y;
    let view = b.zw;
    var p: vec2<f32>;
    if kind < 0.5 {
        let d = a.zw - a.xy;
        let len = max(length(d), 0.001);
        let dir = d / len;
        let normal = vec2<f32>(-dir.y, dir.x);
        p = (a.xy + a.zw) * 0.5 + dir * corner.x * (len * 0.5 + b.x) + normal * corner.y * b.x;
    } else if kind < 2.5 {
        p = a.xy + corner * (a.zw + vec2<f32>(b.x, b.x));
    } else {
        p = (corner * 0.5 + 0.5) * view;
    }
    var out: Out;
    out.position = vec4<f32>(p.x / view.x * 2.0 - 1.0, 1.0 - p.y / view.y * 2.0, 0.0, 1.0);
    out.p = p;
    out.a = a;
    out.b = b;
    out.color = color;
    return out;
}

// 線と環の明るさ。k は、真ん中で 1、縁で 0。
fn band(k: f32) -> f32 {
    let x = clamp(k, 0.0, 1.0);
    return x * x * x + smoothstep(0.75, 1.0, x) * 1.2;
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let kind = in.b.y;
    var v = 0.0;
    if kind < 0.5 {
        // 線分への距離。
        let pa = in.p - in.a.xy;
        let ba = in.a.zw - in.a.xy;
        let h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.000001), 0.0, 1.0);
        v = band(1.0 - length(pa - ba * h) / in.b.x);
    } else if kind < 1.5 {
        // 点: 芯と、まわりの淡い光。真ん中でも 1 を超えないようにする（超えると色が白く飛び、パネルの色と合わなくなる）。
        let d = in.p - in.a.xy;
        let q = dot(d, d) / (in.a.z * in.a.z);
        v = select((1.0 - smoothstep(0.0, 0.18, q)) * 0.6 + exp(-q * 5.0) * 0.4, 0.0, q > 1.0);
    } else if kind < 2.5 {
        // 楕円の環: 楕円への距離を、傾きで割って近づける。
        let q = (in.p - in.a.xy) / in.a.zw;
        let f = length(q);
        let g = max(length(q / in.a.zw), 0.000001);
        let d = abs(f - 1.0) * f / g;
        v = band(1.0 - d / in.b.x);
    } else {
        // 地: 中心の淡い光。
        let d = (in.p - in.a.xy) / in.a.zw;
        v = exp(-dot(d, d) * 2.0);
    }
    return vec4<f32>(in.color.rgb * v * in.color.a, 0.0);
}
