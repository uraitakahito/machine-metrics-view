//! 光のグラフィックの光る物（[`Glow`]）を GPU で描く（ブラウザの時だけ）。egui-wgpu の paint callback で、egui と同じ描く先と pass に描く。
//!
//! pipeline は 1 つ: 物ごとの値（instance）から 4 隅の三角の帯を作り、`glow.wgsl` が形ごとの光の落ち方を描いて、足し算で
//! 重ねる。WebGL2 で動く物だけを使う（storage の buffer・compute・bind group を使わない。頂点の buffer と instance だけ）。
use eframe::egui_wgpu::{self, wgpu};

use crate::glow::{Glow, MOST, STRIDE};

/// eframe の描き手に、光のグラフィックの描き手を置く（起こす時に 1 度）。
pub fn install(state: &egui_wgpu::RenderState) {
    let pipeline = pipeline(&state.device, state.target_format);
    state.renderer.write().callback_resources.insert(Held {
        pipeline,
        buffer: None,
        capacity: 0,
        count: 0,
    });
}

/// 枠 `rect` に `glows` を描く、egui の形。
pub fn callback(rect: egui::Rect, glows: Vec<Glow>) -> egui::PaintCallback {
    egui_wgpu::Callback::new_paint_callback(rect, Frame { glows })
}

struct Held {
    pipeline: wgpu::RenderPipeline,
    buffer: Option<wgpu::Buffer>,
    /// buffer の大きさ（bytes）。
    capacity: u64,
    /// 今の物の数。
    count: u32,
}

struct Frame {
    glows: Vec<Glow>,
}

impl egui_wgpu::CallbackTrait for Frame {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(held) = resources.get_mut::<Held>() else {
            return Vec::new();
        };
        let bytes: Vec<u8> = self
            .glows
            .iter()
            .flat_map(|glow| glow.a.into_iter().chain(glow.b).chain(glow.color))
            .flat_map(f32::to_le_bytes)
            .collect();
        let size = bytes.len() as u64;
        if held.buffer.is_none() || size > held.capacity {
            // 物の数は MOST を越えないので、初めに MOST ぶん取れば取り直さない。
            let capacity = size.next_power_of_two().max(MOST as u64 * STRIDE);
            held.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("光のグラフィック"),
                size: capacity,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            held.capacity = capacity;
        }
        if let Some(buffer) = &held.buffer
            && size > 0
        {
            queue.write_buffer(buffer, 0, &bytes);
        }
        held.count = u32::try_from(self.glows.len()).unwrap_or(0);
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        let Some(held) = resources.get::<Held>() else {
            return;
        };
        let Some(buffer) = &held.buffer else {
            return;
        };
        if held.count == 0 {
            return;
        }
        pass.set_pipeline(&held.pipeline);
        pass.set_vertex_buffer(0, buffer.slice(..u64::from(held.count) * STRIDE));
        pass.draw(0..4, 0..held.count);
    }
}

fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("光のグラフィック"),
        source: wgpu::ShaderSource::Wgsl(include_str!("glow.wgsl").into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("光のグラフィック"),
        bind_group_layouts: &[],
        immediate_size: 0,
    });
    let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
    // 色は足し算で重ね、描く先の透明さは変えない。
    let add = wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("光のグラフィック"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: STRIDE,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(add),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        // egui の pass は、深さも MSAA も持たない（eframe の既定）。
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
