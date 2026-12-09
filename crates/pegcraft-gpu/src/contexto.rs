//! Dispositivo wgpu, renderizador vello y lectura de la textura de salida (compartidos por el modo `scene_ir` y el modo heredado).

use vello::wgpu;

/// Opciones de creacion del contexto.
#[derive(Debug, Clone, Copy, Default)]
pub struct Opciones {
    /// Pide el adaptador de reserva del sistema (en Windows, el rasterizador por software de DirectX) en vez del de alto rendimiento.
    pub adaptador_reserva: bool,
    /// Ejecuta en CPU las etapas de vello anteriores al rasterizado fino (`RendererOptions::use_cpu`; solo depuracion y pruebas).
    pub etapas_cpu: bool,
}

/// Dispositivo, cola y renderizador de vello ya creados.
pub struct Contexto {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub renderer: vello::Renderer,
    /// Nombre del adaptador elegido.
    pub adaptador: String,
    /// Textura de salida reutilizada entre escenas del mismo tamano.
    pub blanco: Option<Blanco>,
    /// Las etapas de vello anteriores al rasterizado fino corren en CPU. En ese modo vello no deja descargar sus contadores de memoria
    /// (`Buffer 'vello.bump_buf' is not available`), asi que no se puede detectar que agote sus buffers: solo para depuracion y pruebas.
    pub etapas_cpu: bool,
}

impl Contexto {
    /// Crea el contexto o explica por que no hay GPU utilizable.
    pub fn nuevo(op: Opciones) -> Result<Self, String> {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: op.adaptador_reserva,
            compatible_surface: None,
        }))
        .map_err(|e| format!("sin adaptador wgpu: {e}"))?;
        let adaptador = adapter.get_info().name.clone();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: adapter.limits(), ..Default::default() }))
            .map_err(|e| format!("no se pudo abrir el dispositivo: {e}"))?;
        device.on_uncaptured_error(std::sync::Arc::new(|e| eprintln!("wgpu error: {e}")));
        let renderer = vello::Renderer::new(
            &device,
            vello::RendererOptions {
                use_cpu: op.etapas_cpu,
                antialiasing_support: vello::AaSupport::area_only(),
                num_init_threads: std::num::NonZeroUsize::new(1),
                pipeline_cache: None,
            },
        )
        .map_err(|e| format!("no se pudo crear el renderizador vello: {e}"))?;
        Ok(Self { device, queue, renderer, adaptador, blanco: None, etapas_cpu: op.etapas_cpu })
    }
}

/// Textura de salida de `w x h` (RGBA8) con su vista y un buffer de lectura.
pub struct Blanco {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub buffer: wgpu::Buffer,
    pub w: u32,
    pub h: u32,
}

impl Blanco {
    pub fn nuevo(device: &wgpu::Device, w: u32, h: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pegcraft-gpu"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let padded = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lectura"),
            size: (padded * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self { texture, view, buffer, w, h }
    }

    /// Lee la textura de vuelta a la CPU (RGBA8, filas de arriba hacia abajo, sin relleno).
    pub fn leer(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
        leer_textura(device, queue, &self.texture, &self.buffer, self.w, self.h)
    }
}

pub fn leer_textura(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture, buffer: &wgpu::Buffer, w: u32, h: u32) -> Vec<u8> {
    let unpadded = w * 4;
    let padded = unpadded.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    enc.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: None } },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit(Some(enc.finish()));
    let slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        tx.send(r).unwrap();
    });
    device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    rx.recv().unwrap().expect("map");
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    {
        let data = slice.get_mapped_range();
        for row in 0..h {
            let s = (row * padded) as usize;
            px.extend_from_slice(&data[s..s + unpadded as usize]);
        }
    }
    buffer.unmap();
    px
}
