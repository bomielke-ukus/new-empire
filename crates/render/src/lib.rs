//! The wgpu renderer.
//!
//! Three pipelines, in draw order: terrain (Gouraud diamonds, chunked and
//! culled, each vertex in the fog light of its corner; or with the ground's
//! textures uploaded, the same diamonds painted from them by the ground
//! pipeline, `docs/look/ground.md`), sprites (one
//! instanced draw, palette-indexed or full colour, depth-sorted on the CPU by
//! `view::Scene`, each in its own light), and UI quads (the minimap). With
//! the ground's textures and the atmosphere on (`docs/look/atmosphere.md`),
//! a backdrop pass first paints the haze and the ground past the map's
//! edge, and the ground and world sprites are toned, shadowed by the
//! clouds and graded in their own shaders, so the UI is never graded. All
//! coordinate maths comes from `view`, so what this draws is what
//! `view::raster` draws.

use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use view::detail::Detail;
use view::ground::{GroundArt, TypeMap};
use view::minimap::{Minimap, MinimapRect};
use view::{Atlas, Camera, ChunkMesh, FogLights, Scene, TerrainVertex};
use wgpu::util::DeviceExt;

const COMMON: &str = include_str!("shaders/common.wgsl");
const TERRAIN: &str = include_str!("shaders/terrain.wgsl");
const GROUND: &str = include_str!("shaders/ground.wgsl");
const SPRITES: &str = include_str!("shaders/sprites.wgsl");
const UI: &str = include_str!("shaders/ui.wgsl");

/// Full WGSL source for each pipeline, with the shared prelude.
pub fn shader_sources() -> [(&'static str, String); 4] {
    [
        ("terrain", format!("{COMMON}\n{TERRAIN}")),
        ("ground", format!("{COMMON}\n{GROUND}")),
        ("sprites", format!("{COMMON}\n{SPRITES}")),
        ("ui", format!("{COMMON}\n{UI}")),
    ]
}

/// One sprite instance as the GPU sees it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SpriteGpu {
    rect: [f32; 4],
    uv: [f32; 4],
    misc: [u32; 4],
    /// In the atmosphere, the fog on a world sprite
    /// (`view::atmosphere::SpriteFog::pack`).
    fog: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct UiVertex {
    pos: [f32; 2],
    uv: [f32; 2],
}

/// The ground's textures on the GPU (`docs/look/ground.md`).
struct GroundGpu {
    /// A layer per ground type, with its mips.
    textures: wgpu::TextureView,
    /// The noise.
    noise: wgpu::TextureView,
    /// Linear, mipmapped, repeating.
    sampler: wgpu::Sampler,
    /// The textures, the noise and the map's types.
    bind_group: wgpu::BindGroup,
}

struct ChunkGpu {
    bounds: (f32, f32, f32, f32),
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
}

/// Everything needed to draw frames.
pub struct Renderer {
    camera_buf: wgpu::Buffer,
    camera_bg: wgpu::BindGroup,
    terrain_pipeline: wgpu::RenderPipeline,
    sprite_pipeline: wgpu::RenderPipeline,
    sprite_bg: wgpu::BindGroup,
    /// The sprites' bind group's layout and the palette in it, kept so a
    /// new atlas can be bound ([`Renderer::upload_atlas`]).
    sprite_bgl: wgpu::BindGroupLayout,
    palette_view: wgpu::TextureView,
    ui_pipeline: wgpu::RenderPipeline,
    ui_bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    chunks: HashMap<(i32, i32), ChunkGpu>,
    instances: wgpu::Buffer,
    instance_capacity: usize,
    ui_vertices: wgpu::Buffer,
    minimap: Option<(wgpu::Texture, wgpu::BindGroup, u32, u32)>,
    fog_bgl: wgpu::BindGroupLayout,
    /// The fog light per tile corner (`view::fog`): a single lit texel
    /// until a map's lights are uploaded.
    fog: (wgpu::Texture, wgpu::BindGroup, u32, u32),
    grain_bgl: wgpu::BindGroupLayout,
    /// The ground's grain (`view::detail`): a single neutral texel until a
    /// sheet is uploaded.
    grain: wgpu::BindGroup,
    ground_pipeline: wgpu::RenderPipeline,
    /// The atmosphere's backdrop: a full-window triangle under the ground.
    backdrop_pipeline: wgpu::RenderPipeline,
    ground_bgl: wgpu::BindGroupLayout,
    /// The ground's noise and its sampler, which the sprites read to fade
    /// by the ground under each pixel (`view::atmosphere::ground_known`):
    /// a single texel until the ground's textures are uploaded.
    noise_bgl: wgpu::BindGroupLayout,
    noise_bg: wgpu::BindGroup,
    /// The ground's textures, once uploaded: the terrain is then drawn by
    /// the ground pipeline.
    ground: Option<GroundGpu>,
    /// The ground's clock, seconds (`view::ground::wrap_time`).
    time: f32,
    /// Whether the atmosphere is wanted (`Renderer::set_atmosphere`); it
    /// is drawn only with the ground's textures.
    atmosphere: bool,
    /// The ground's noise, kept on the CPU for the clouds on the sprites.
    noise: Vec<u8>,
    /// The map's size in tiles, for the backdrop.
    map_size: (f32, f32),
    /// The fog's lights as last uploaded, kept on the CPU for the fog on
    /// the sprites (`view::atmosphere::sprite_fog`).
    fog_lights: Option<FogLights>,
    /// Clear colour.
    pub clear: wgpu::Color,
}

impl Renderer {
    /// Creates pipelines and uploads the atlas and palette.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        atlas: &Atlas,
    ) -> Renderer {
        let [terrain_src, ground_src, sprites_src, ui_src] = shader_sources();
        let module = |label: &str, src: &str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            })
        };
        let terrain_mod = module("terrain", &terrain_src.1);
        let ground_mod = module("ground", &ground_src.1);
        let sprites_mod = module("sprites", &sprites_src.1);
        let ui_mod = module("ui", &ui_src.1);

        // Camera uniform: group 0 everywhere. The ground's fragments read
        // its clock from it too.
        let camera_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("camera"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let camera_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera"),
            layout: &camera_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buf.as_entire_binding(),
            }],
        });

        // The palette (RGBA8) and the atlas's pages for sprites: group 1.
        let pal = view::palette::texture();
        let pal_bytes: Vec<u8> = pal.iter().flatten().copied().collect();
        let palette_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("palette"),
            size: wgpu::Extent3d {
                width: 256,
                height: view::palette::ROWS as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        write_texture(
            queue,
            &palette_tex,
            &pal_bytes,
            256,
            view::palette::ROWS as u32,
            4,
        );
        let sprite_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprites"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // The colour pages and their mask.
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let palette_view = palette_tex.create_view(&Default::default());
        let sprite_bg = sprite_bind_group(device, queue, &sprite_bgl, &palette_view, atlas);

        // UI textures: group 1 for the ui pipeline.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nearest"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let ui_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                    count: None,
                },
            ],
        });

        // Fog lights (R8Unorm, one texel per tile corner): group 1 for the
        // terrain pipeline, read in the vertex shader (and by the
        // atmosphere's backdrop in its fragments).
        let fog_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fog"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let fog = fog_texture(device, queue, &fog_bgl, &FogLights::lit(0, 0));

        // The ground's grain (R8Unorm, a layer per ground type): group 2
        // for the terrain pipeline, read in the fragment shader.
        let grain_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grain"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let grain = grain_texture(device, queue, &grain_bgl, &Detail::flat());

        // The ground's types, noise and textures, and the sampler that
        // reads the last two: group 2 for the ground pipeline.
        let frag = wgpu::ShaderStages::FRAGMENT;
        let ground_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: frag,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: frag,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: frag,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: frag,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // The map's relief (`view::terrain::Relief`), for the
                // backdrop past its edge.
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: frag,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });

        // The ground's noise and its sampler, read by the sprites: group 3
        // of the sprite pipeline.
        let noise_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprite noise"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: frag,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: frag,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let noise_bg = {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("sprite noise, empty"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            write_texture(queue, &tex, &[128], 1, 1, 1);
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            });
            sprite_noise_group(
                device,
                &noise_bgl,
                &tex.create_view(&Default::default()),
                &sampler,
            )
        };

        let blend = Some(wgpu::BlendState::ALPHA_BLENDING);
        let target = |blend| {
            [Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })]
        };
        let primitive = wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        };

        let terrain_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("terrain"),
            bind_group_layouts: &[&camera_bgl, &fog_bgl, &grain_bgl],
            push_constant_ranges: &[],
        });
        let terrain_targets = target(None);
        let terrain_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("terrain"),
            layout: Some(&terrain_layout),
            vertex: wgpu::VertexState {
                module: &terrain_mod,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<TerrainVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2,
                        1 => Unorm8x4,
                        2 => Uint16x2,
                        3 => Uint16x2
                    ],
                }],
                compilation_options: Default::default(),
            },
            primitive,
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &terrain_mod,
                entry_point: Some("fs_main"),
                targets: &terrain_targets,
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });

        // The textured ground: the terrain's vertices, its own shader.
        let ground_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ground"),
            bind_group_layouts: &[&camera_bgl, &fog_bgl, &ground_bgl],
            push_constant_ranges: &[],
        });
        let ground_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ground"),
            layout: Some(&ground_layout),
            vertex: wgpu::VertexState {
                module: &ground_mod,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<TerrainVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2,
                        1 => Unorm8x4,
                        2 => Uint16x2,
                        3 => Uint16x2
                    ],
                }],
                compilation_options: Default::default(),
            },
            primitive,
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &ground_mod,
                entry_point: Some("fs_main"),
                targets: &terrain_targets,
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });

        // The atmosphere's backdrop: the ground's bind groups, no vertices.
        let backdrop_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("backdrop"),
            layout: Some(&ground_layout),
            vertex: wgpu::VertexState {
                module: &ground_mod,
                entry_point: Some("vs_backdrop"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive,
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &ground_mod,
                entry_point: Some("fs_backdrop"),
                targets: &terrain_targets,
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });

        let sprite_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprites"),
            bind_group_layouts: &[&camera_bgl, &sprite_bgl, &fog_bgl, &noise_bgl],
            push_constant_ranges: &[],
        });
        let sprite_targets = target(blend);
        let sprite_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprites"),
            layout: Some(&sprite_layout),
            vertex: wgpu::VertexState {
                module: &sprites_mod,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<SpriteGpu>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Uint32x4, 3 => Uint32],
                }],
                compilation_options: Default::default(),
            },
            primitive,
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sprites_mod,
                entry_point: Some("fs_main"),
                targets: &sprite_targets,
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });

        let ui_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[&camera_bgl, &ui_bgl],
            push_constant_ranges: &[],
        });
        let ui_targets = target(blend);
        let ui_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(&ui_layout),
            vertex: wgpu::VertexState {
                module: &ui_mod,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<UiVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2],
                }],
                compilation_options: Default::default(),
            },
            primitive,
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &ui_mod,
                entry_point: Some("fs_main"),
                targets: &ui_targets,
                compilation_options: Default::default(),
            }),
            multiview: None,
            cache: None,
        });

        let instance_capacity = 4096;
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sprite instances"),
            size: (instance_capacity * std::mem::size_of::<SpriteGpu>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ui_vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui vertices"),
            size: (6 * std::mem::size_of::<UiVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Renderer {
            camera_buf,
            camera_bg,
            terrain_pipeline,
            sprite_pipeline,
            sprite_bg,
            sprite_bgl,
            palette_view,
            ui_pipeline,
            ui_bgl,
            sampler,
            chunks: HashMap::new(),
            instances,
            instance_capacity,
            ui_vertices,
            minimap: None,
            fog_bgl,
            fog,
            grain_bgl,
            grain,
            ground_pipeline,
            backdrop_pipeline,
            ground_bgl,
            noise_bgl,
            noise_bg,
            ground: None,
            time: 0.0,
            atmosphere: false,
            fog_lights: None,
            noise: Vec::new(),
            map_size: (1.0, 1.0),
            clear: wgpu::Color {
                r: 0.05,
                g: 0.04,
                b: 0.06,
                a: 1.0,
            },
        }
    }

    /// Replaces the atlas the sprites are drawn from with `atlas`, as when
    /// a match brings other architectures' buildings
    /// (`docs/look/buildings.md`, "Memory"): its pages go up as new
    /// textures and the sprites are bound to them from the next frame on;
    /// the old ones are freed once nothing draws with them.
    pub fn upload_atlas(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, atlas: &Atlas) {
        self.sprite_bg =
            sprite_bind_group(device, queue, &self.sprite_bgl, &self.palette_view, atlas);
    }

    /// Begins putting `atlas` on the GPU a slice at a time, while the
    /// sprites are still drawn from the atlas they are bound to: its
    /// textures are made and its indexed pages written now, its colour
    /// pages by [`Renderer::continue_atlas_upload`], frame by frame, and
    /// [`Renderer::finish_atlas_upload`] binds the sprites to it. An atlas
    /// built in the background is swapped in so (`docs/look/buildings.md`,
    /// "Only the tiers in use"), no frame paying for all of its pages.
    pub fn begin_atlas_upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &Atlas,
    ) -> AtlasUpload {
        AtlasUpload::new(device, queue, atlas)
    }

    /// Writes about `budget` bytes more of `up`'s colour pages from
    /// `atlas`, the atlas it was begun with; whether all are written.
    pub fn continue_atlas_upload(
        &self,
        queue: &wgpu::Queue,
        up: &mut AtlasUpload,
        atlas: &Atlas,
        budget: usize,
    ) -> bool {
        up.write(queue, atlas, budget)
    }

    /// Draws the sprites from the atlas `up` has put on the GPU, all of
    /// it written, from the next frame on.
    pub fn finish_atlas_upload(&mut self, device: &wgpu::Device, up: AtlasUpload) {
        self.sprite_bg = up.bind(device, &self.sprite_bgl, &self.palette_view);
    }

    /// Uploads terrain chunk geometry, replacing whatever map was there:
    /// a smaller map must not leave the old one's edges standing.
    pub fn upload_terrain(&mut self, device: &wgpu::Device, chunks: &[ChunkMesh]) {
        self.chunks.clear();
        for c in chunks {
            let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("terrain vertices"),
                contents: bytemuck::cast_slice(&c.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("terrain indices"),
                contents: bytemuck::cast_slice(&c.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
            self.chunks.insert(
                (c.cx, c.cy),
                ChunkGpu {
                    bounds: c.bounds,
                    vertices,
                    indices,
                    index_count: c.indices.len() as u32,
                },
            );
        }
    }

    /// Uploads the ground's textures (`docs/look/ground.md`): from now on
    /// the terrain is drawn from them, and the chunks uploaded should be
    /// [`view::terrain::build_all_textured`]'s, as [`Renderer::upload_map`]
    /// builds them. The map's types follow with the map.
    pub fn upload_ground_art(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        art: &GroundArt,
    ) {
        let size = view::ground::TEX_SIZE;
        let layers = art.textures.len() as u32;
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ground"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: layers,
            },
            mip_level_count: view::ground::LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (layer, levels) in art.textures.iter().enumerate() {
            for (level, texels) in levels.iter().enumerate() {
                let n = size >> level;
                queue.write_texture(
                    wgpu::ImageCopyTexture {
                        texture: &tex,
                        mip_level: level as u32,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: layer as u32,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(texels),
                    wgpu::ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(n * 4),
                        rows_per_image: Some(n),
                    },
                    wgpu::Extent3d {
                        width: n,
                        height: n,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        let n = view::ground::NOISE_SIZE;
        let noise = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ground noise"),
            size: wgpu::Extent3d {
                width: n,
                height: n,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        write_texture(queue, &noise, &art.noise, n, n, 1);
        self.noise = art.noise.clone();
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ground"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let textures = tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let noise = noise.create_view(&Default::default());
        // Every tile grass until the map's types come.
        let types = TypeMap {
            width: 1,
            height: 1,
            types: vec![0],
        };
        let relief = view::terrain::Relief {
            width: 1,
            height: 1,
            corners: vec![[0, view::terrain::SHADE_ONE as u8]],
        };
        let bind_group =
            self.ground_bind_group(device, queue, &textures, &noise, &sampler, &types, &relief);
        self.noise_bg = sprite_noise_group(device, &self.noise_bgl, &noise, &sampler);
        self.ground = Some(GroundGpu {
            textures,
            noise,
            sampler,
            bind_group,
        });
    }

    /// The ground's bind group for a map's types and relief.
    #[allow(clippy::too_many_arguments)]
    fn ground_bind_group(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        textures: &wgpu::TextureView,
        noise: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        types: &TypeMap,
        relief: &view::terrain::Relief,
    ) -> wgpu::BindGroup {
        let relief_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ground relief"),
            size: wgpu::Extent3d {
                width: relief.width,
                height: relief.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        write_texture(
            queue,
            &relief_tex,
            relief.corners.as_flattened(),
            relief.width,
            relief.height,
            2,
        );
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ground types"),
            size: wgpu::Extent3d {
                width: types.width,
                height: types.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        write_texture(queue, &tex, &types.types, types.width, types.height, 1);
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ground"),
            layout: &self.ground_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &tex.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(noise),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(textures),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(
                        &relief_tex.create_view(&Default::default()),
                    ),
                },
            ],
        })
    }

    /// Whether the ground's textures are uploaded, and the terrain drawn
    /// from them.
    pub fn textured_ground(&self) -> bool {
        self.ground.is_some()
    }

    /// Uploads a map's ground, replacing whatever map was there: its
    /// chunks, built for the ground's textures if they are uploaded (and
    /// then its types too), else for the flat colours as before.
    pub fn upload_map(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, map: &sim::TileMap) {
        self.map_size = (map.width().max(1) as f32, map.height().max(1) as f32);
        if self.ground.is_some() {
            self.upload_terrain(device, &view::terrain::build_all_textured(map));
            let types = TypeMap::from_map(map);
            let relief = view::terrain::Relief::from_map(map);
            if let Some(g) = &self.ground {
                let bg = self.ground_bind_group(
                    device,
                    queue,
                    &g.textures,
                    &g.noise,
                    &g.sampler,
                    &types,
                    &relief,
                );
                if let Some(g) = &mut self.ground {
                    g.bind_group = bg;
                }
            }
        } else {
            self.upload_terrain(device, &view::terrain::build_all(map));
        }
    }

    /// Sets the ground's clock for the frames that follow: seconds,
    /// wrapped by [`view::ground::wrap_time`] so the water keeps moving
    /// smoothly however long the game runs.
    pub fn set_ground_time(&mut self, secs: f32) {
        self.time = secs;
    }

    /// Whether the frames that follow are drawn in the atmosphere
    /// (`docs/look/atmosphere.md`): the fog's haze and memory, the ground
    /// past the map's edge, the cloud shadows, the glints and the grade.
    /// Only with the ground's textures uploaded; without them, or off,
    /// frames are drawn exactly as before.
    pub fn set_atmosphere(&mut self, on: bool) {
        self.atmosphere = on;
    }

    /// Whether frames are drawn in the atmosphere now.
    pub fn atmosphere(&self) -> bool {
        self.atmosphere && self.ground.is_some()
    }

    /// Uploads the ground's grain for the frames that follow.
    pub fn upload_detail(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, detail: &Detail) {
        self.grain = grain_texture(device, queue, &self.grain_bgl, detail);
    }

    /// Uploads the fog light per tile corner for the frames that follow.
    pub fn upload_fog(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, lights: &FogLights) {
        match &mut self.fog_lights {
            Some(kept) => kept.clone_from(lights),
            None => self.fog_lights = Some(lights.clone()),
        }
        if self.fog.2 != lights.width || self.fog.3 != lights.height {
            self.fog = fog_texture(device, queue, &self.fog_bgl, lights);
        } else {
            write_texture(
                queue,
                &self.fog.0,
                &lights.lights,
                lights.width,
                lights.height,
                1,
            );
        }
    }

    /// Uploads a fresh minimap image.
    pub fn upload_minimap(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, m: &Minimap) {
        let bytes: Vec<u8> = m.pixels.iter().flatten().copied().collect();
        let needs_new =
            !matches!(&self.minimap, Some((_, _, w, h)) if *w == m.width && *h == m.height);
        if needs_new {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("minimap"),
                size: wgpu::Extent3d {
                    width: m.width,
                    height: m.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("minimap"),
                layout: &self.ui_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(
                            &tex.create_view(&Default::default()),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            self.minimap = Some((tex, bg, m.width, m.height));
        }
        if let Some((tex, _, _, _)) = &self.minimap {
            write_texture(queue, tex, &bytes, m.width, m.height, 4);
        }
    }

    /// Draws one frame: terrain, sprites, then the minimap.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        camera: &Camera,
        scene: &Scene,
        minimap_rect: Option<MinimapRect>,
    ) {
        let u = camera.uniform();
        let atmo = self.atmosphere();
        let (mw, mh) = self.map_size;
        let cam = [
            u[0],
            u[1],
            u[2],
            self.time,
            u[3],
            u[4],
            camera.zoom_level(),
            0.0,
            if atmo { 1.0 } else { 0.0 },
            mw,
            mh,
            0.0,
        ];
        queue.write_buffer(&self.camera_buf, 0, bytemuck::cast_slice(&cam));

        // Sprites: cull to the view, then upload.
        let visible = camera.visible_rect();
        let (noise, time, lights) = (&self.noise, self.time, self.fog_lights.as_ref());
        let world_atmo = |s: &view::SpriteInstance| atmo && !s.screen;
        let to_gpu = |s: &view::SpriteInstance| SpriteGpu {
            rect: [s.x, s.y, s.w, s.h],
            uv: [s.u as f32, s.v as f32, s.uw as f32, s.vh as f32],
            // The page rides above the flip bit, the colour bit
            // (`view::sprites::COLOUR_PAGE`) with it; the cloud on a world
            // sprite above the screen bit, the same as the rasteriser's.
            misc: [
                s.row as u32,
                s.flip as u32 | (s.page as u32) << 1,
                if world_atmo(s) {
                    let rect = (s.x, s.y, s.w, s.h);
                    u32::from(view::atmosphere::sprite_cloud(noise, rect, s.light, time)) << 8
                } else {
                    s.screen as u32
                },
                s.light as u32,
            ],
            fog: if world_atmo(s) {
                let rect = (s.x, s.y, s.w, s.h);
                view::atmosphere::sprite_fog(noise, lights, rect, s.stand, camera.zoom_level())
                    .pack()
            } else {
                0
            },
        };
        let gpu: Vec<SpriteGpu> = scene
            .sprites
            .iter()
            .filter(|s| {
                s.screen
                    || !(s.x + s.w < visible.0
                        || s.x > visible.2
                        || s.y + s.h < visible.1
                        || s.y > visible.3)
            })
            .map(to_gpu)
            .chain(scene.ui.iter().map(to_gpu))
            .collect();
        // What is drawn over the minimap goes on the end, after it.
        let under = gpu.len();
        let gpu: Vec<SpriteGpu> = gpu
            .into_iter()
            .chain(scene.over.iter().map(to_gpu))
            .collect();
        if gpu.len() > self.instance_capacity {
            self.instance_capacity = gpu.len().next_power_of_two();
            self.instances = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sprite instances"),
                size: (self.instance_capacity * std::mem::size_of::<SpriteGpu>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !gpu.is_empty() {
            queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&gpu));
        }

        // Minimap quad.
        let draw_minimap = match (minimap_rect, &self.minimap) {
            (Some(rect), Some(_)) => {
                let c = rect.corners();
                let v = |i: usize| UiVertex {
                    pos: [c[i].0 .0, c[i].0 .1],
                    uv: [c[i].1 .0, c[i].1 .1],
                };
                let quad = [v(0), v(1), v(2), v(0), v(2), v(3)];
                queue.write_buffer(&self.ui_vertices, 0, bytemuck::cast_slice(&quad));
                true
            }
            _ => false,
        };

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("frame"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("world"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_bind_group(0, &self.camera_bg, &[]);

            // The atmosphere's backdrop, under everything.
            if let (true, Some(g)) = (atmo, &self.ground) {
                pass.set_pipeline(&self.backdrop_pipeline);
                pass.set_bind_group(1, &self.fog.1, &[]);
                pass.set_bind_group(2, &g.bind_group, &[]);
                pass.draw(0..3, 0..1);
            }

            match &self.ground {
                Some(g) => {
                    pass.set_pipeline(&self.ground_pipeline);
                    pass.set_bind_group(2, &g.bind_group, &[]);
                }
                None => {
                    pass.set_pipeline(&self.terrain_pipeline);
                    pass.set_bind_group(2, &self.grain, &[]);
                }
            }
            pass.set_bind_group(1, &self.fog.1, &[]);
            for chunk in self.chunks.values() {
                let (l, t, r, b) = chunk.bounds;
                if r < visible.0 || l > visible.2 || b < visible.1 || t > visible.3 {
                    continue;
                }
                pass.set_vertex_buffer(0, chunk.vertices.slice(..));
                pass.set_index_buffer(chunk.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..chunk.index_count, 0, 0..1);
            }

            if under > 0 {
                pass.set_pipeline(&self.sprite_pipeline);
                pass.set_bind_group(1, &self.sprite_bg, &[]);
                pass.set_bind_group(2, &self.fog.1, &[]);
                pass.set_bind_group(3, &self.noise_bg, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                pass.draw(0..6, 0..under as u32);
            }

            if draw_minimap {
                if let Some((_, bg, _, _)) = &self.minimap {
                    pass.set_pipeline(&self.ui_pipeline);
                    pass.set_bind_group(1, bg, &[]);
                    pass.set_vertex_buffer(0, self.ui_vertices.slice(..));
                    pass.draw(0..6, 0..1);
                }
            }

            // Over the minimap: the camera's view box.
            if gpu.len() > under {
                pass.set_pipeline(&self.sprite_pipeline);
                pass.set_bind_group(1, &self.sprite_bg, &[]);
                pass.set_bind_group(2, &self.fog.1, &[]);
                pass.set_bind_group(3, &self.noise_bg, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                pass.draw(0..6, under as u32..gpu.len() as u32);
            }
        }
        queue.submit(Some(encoder.finish()));
    }
}

/// The bind group of the ground's noise and its sampler for the sprites.
fn sprite_noise_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    noise: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("sprite noise"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(noise),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

/// A fog light texture the size of `lights`, filled from it, with its
/// bind group.
fn fog_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    lights: &FogLights,
) -> (wgpu::Texture, wgpu::BindGroup, u32, u32) {
    let (w, h) = (lights.width.max(1), lights.height.max(1));
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("fog"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    if lights.lights.len() == (w * h) as usize {
        write_texture(queue, &tex, &lights.lights, w, h, 1);
    }
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("fog"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&tex.create_view(&Default::default())),
        }],
    });
    (tex, bg, w, h)
}

fn grain_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    detail: &Detail,
) -> wgpu::BindGroup {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("grain"),
        size: wgpu::Extent3d {
            width: detail.width,
            height: detail.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    write_texture(queue, &tex, &detail.texels, detail.width, detail.height, 1);
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("grain"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&tex.create_view(&Default::default())),
        }],
    })
}

fn write_texture(
    queue: &wgpu::Queue,
    tex: &wgpu::Texture,
    data: &[u8],
    width: u32,
    height: u32,
    bpp: u32,
) {
    queue.write_texture(
        wgpu::ImageCopyTexture {
            texture: tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::ImageDataLayout {
            offset: 0,
            bytes_per_row: Some(width * bpp),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
}

/// A texture array of `layers` layers, each `width` × `height`, to be
/// read with `textureLoad`.
/// The atlas's pages as textures, written, and bound beside the palette
/// for the sprites (group 1): the indexed pages (R8Uint, a layer a page)
/// and the colour pages with their mask.
fn sprite_bind_group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    palette: &wgpu::TextureView,
    atlas: &Atlas,
) -> wgpu::BindGroup {
    let mut up = AtlasUpload::new(device, queue, atlas);
    up.write(queue, atlas, usize::MAX);
    up.bind(device, layout, palette)
}

/// An atlas going up to the GPU: its textures, made at once, and the
/// colour pages' rows written so far ([`Renderer::begin_atlas_upload`]).
pub struct AtlasUpload {
    atlas_tex: wgpu::Texture,
    colour_tex: wgpu::Texture,
    mask_tex: wgpu::Texture,
    /// The colour pages' size, and the next of their rows to write,
    /// counted page after page; `rows` when all are written.
    size: (u32, u32, u32),
    next: u32,
}

impl AtlasUpload {
    /// The atlas's textures, its indexed pages written (the UI's, about a
    /// MiB with the new art on), its colour pages not yet.
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, atlas: &Atlas) -> AtlasUpload {
        let atlas_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas"),
            size: wgpu::Extent3d {
                width: atlas.width,
                height: atlas.height,
                depth_or_array_layers: atlas.pages,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        write_layers(
            queue,
            &atlas_tex,
            &atlas.indices,
            (atlas.width, atlas.height, atlas.pages),
            1,
        );
        // The colour pages (`docs/look/colour-sets.md`): RGBA8 and an R8
        // mask, a layer a page, of their own size. Without colour sets, a
        // single clear texel each, so the bind group is the same.
        let size = if atlas.colour_pages > 0 {
            (atlas.colour_width, atlas.colour_height, atlas.colour_pages)
        } else {
            (1, 1, 1)
        };
        let colour_tex = layers_texture(
            device,
            "colour atlas",
            size,
            wgpu::TextureFormat::Rgba8Unorm,
        );
        let mask_tex = layers_texture(device, "colour mask", size, wgpu::TextureFormat::R8Unorm);
        let mut next = 0;
        if atlas.colour_pages == 0 {
            write_layers(queue, &colour_tex, &[0; 4], (1, 1, 1), 4);
            write_layers(queue, &mask_tex, &[0], (1, 1, 1), 1);
            next = 1;
        }
        AtlasUpload {
            atlas_tex,
            colour_tex,
            mask_tex,
            size,
            next,
        }
    }

    /// Writes the next rows of the colour pages, about `budget` bytes of
    /// them (at least a row), never across a page; whether all are written.
    fn write(&mut self, queue: &wgpu::Queue, atlas: &Atlas, budget: usize) -> bool {
        let (width, height, pages) = self.size;
        let rows = height * pages;
        let row_bytes = width as usize * 5;
        while self.next < rows {
            let page = self.next / height;
            let y = self.next % height;
            let n = (budget / row_bytes).clamp(1, (height - y) as usize) as u32;
            for (tex, data, bpp) in [
                (&self.colour_tex, &atlas.colour, 4u32),
                (&self.mask_tex, &atlas.mask, 1),
            ] {
                let from = (page * height + y) as usize * width as usize * bpp as usize;
                let to = from + n as usize * width as usize * bpp as usize;
                queue.write_texture(
                    wgpu::ImageCopyTexture {
                        texture: tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x: 0, y, z: page },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &data[from..to],
                    wgpu::ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(width * bpp),
                        rows_per_image: Some(n),
                    },
                    wgpu::Extent3d {
                        width,
                        height: n,
                        depth_or_array_layers: 1,
                    },
                );
            }
            self.next += n;
            if budget != usize::MAX {
                break;
            }
        }
        self.next >= rows
    }

    /// The sprites' bind group over the textures, once written.
    fn bind(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        palette: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let array_view = |tex: &wgpu::Texture| {
            tex.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        };
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sprites"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&array_view(&self.atlas_tex)),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(palette),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&array_view(&self.colour_tex)),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&array_view(&self.mask_tex)),
                },
            ],
        })
    }
}

fn layers_texture(
    device: &wgpu::Device,
    label: &str,
    (width, height, layers): (u32, u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Uploads `layers` layers of a `bpp`-bytes-a-pixel texture array, laid
/// one after another in `data`.
fn write_layers(
    queue: &wgpu::Queue,
    tex: &wgpu::Texture,
    data: &[u8],
    (width, height, layers): (u32, u32, u32),
    bpp: u32,
) {
    queue.write_texture(
        wgpu::ImageCopyTexture {
            texture: tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::ImageDataLayout {
            offset: 0,
            bytes_per_row: Some(width * bpp),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: layers,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shaders must parse and validate without a GPU. This is the only
    /// check the renderer gets in CI, so it is strict: every pipeline's
    /// source, entry points included.
    #[test]
    fn shaders_validate() {
        for (name, src) in shader_sources() {
            let module = naga::front::wgsl::parse_str(&src)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            let mut validator = naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::default(),
            );
            validator
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let entries: Vec<_> = module
                .entry_points
                .iter()
                .map(|e| e.name.as_str())
                .collect();
            assert!(
                entries.contains(&"vs_main") && entries.contains(&"fs_main"),
                "{name}: {entries:?}"
            );
            if name == "ground" {
                assert!(
                    entries.contains(&"vs_backdrop") && entries.contains(&"fs_backdrop"),
                    "{name}: {entries:?}"
                );
            }
            if name == "sprites" {
                // The colour pages and their mask sit beside the indexed
                // pages and the palette (`docs/look/colour-sets.md`).
                let globals: Vec<_> = module
                    .global_variables
                    .iter()
                    .filter_map(|(_, g)| Some((g.name.as_deref()?, g.binding.as_ref()?.binding)))
                    .collect();
                for want in [("atlas", 0), ("palette", 1), ("colour", 2), ("mask", 3)] {
                    assert!(globals.contains(&want), "sprites: {globals:?}");
                }
            }
        }
    }

    /// The atmosphere's numbers in the shaders are `view::atmosphere`'s,
    /// which the software rasteriser draws with.
    #[test]
    fn the_shaders_atmosphere_is_the_views() {
        use view::atmosphere as a;
        let src = format!("{COMMON}\n{GROUND}\n{SPRITES}");
        let scalar = |name: &str| -> f32 {
            let line = src
                .lines()
                .find(|l| l.starts_with(&format!("const {name}: f32 = ")))
                .unwrap_or_else(|| panic!("no {name}"));
            line.split('=')
                .nth(1)
                .unwrap()
                .trim()
                .trim_end_matches(';')
                .parse()
                .unwrap()
        };
        let vec3 = |name: &str| -> [f32; 3] {
            let line = src
                .lines()
                .find(|l| l.starts_with(&format!("const {name}: vec3<f32> = ")))
                .unwrap_or_else(|| panic!("no {name}"));
            let inner = line.split('(').nth(1).unwrap().split(')').next().unwrap();
            let v: Vec<f32> = inner
                .split(',')
                .map(|x| x.trim().parse().unwrap())
                .collect();
            [v[0], v[1], v[2]]
        };
        assert_eq!(vec3("HAZE_DARK"), a::HAZE_DARK);
        assert_eq!(vec3("HAZE_LIGHT"), a::HAZE_LIGHT);
        assert_eq!(vec3("MEMORY_TINT"), a::MEMORY_TINT);
        assert_eq!(vec3("GRADE_WARM"), a::GRADE_WARM);
        assert_eq!(vec3("GRADE_COOL"), a::GRADE_COOL);
        for (name, want) in [
            ("HAZE_SCALE_A", a::HAZE_SCALES[0]),
            ("HAZE_SCALE_B", a::HAZE_SCALES[1]),
            ("FEATHER", a::FEATHER),
            ("FEATHER_SCALE_A", a::FEATHER_SCALES[0]),
            ("FEATHER_SCALE_B", a::FEATHER_SCALES[1]),
            ("KNOWN_RAMP", a::KNOWN_RAMP),
            ("MEMORY_SATURATION", a::MEMORY_SATURATION),
            ("CLOUD_SCALE_A", a::CLOUD_SCALES[0]),
            ("CLOUD_SCALE_B", a::CLOUD_SCALES[1]),
            ("CLOUD_DRIFT", a::CLOUD_DRIFT),
            ("CLOUD_DEPTH", a::CLOUD_DEPTH),
            ("CLOUD_LO", a::CLOUD_EDGES[0]),
            ("CLOUD_HI", a::CLOUD_EDGES[1]),
            ("GLINT_SCALE_A", a::GLINT_SCALES[0]),
            ("GLINT_SCALE_B", a::GLINT_SCALES[1]),
            ("GLINT_MAX", a::GLINT_MAX),
            ("GRADE_SATURATION", a::GRADE_SATURATION),
            ("VIGNETTE", a::VIGNETTE),
            ("EDGE_FADE", a::EDGE_FADE),
            ("SPRITE_VEIL_MIN", a::SPRITE_VEIL_MIN),
            ("SPRITE_STAND", a::SPRITE_STAND),
            ("SPRITE_RISE", a::SPRITE_RISE),
            ("SHADOW_BLACK", f32::from(a::SHADOW_BLACK)),
            ("HAZE_CALM", a::HAZE_CALM),
            ("MAX_LIFT", f32::from(sim::MAX_ELEVATION)),
        ] {
            assert_eq!(scalar(name), want, "{name}");
        }
        assert!(src.contains(&format!(
            "const GLINT_DRIFT: vec2<f32> = vec2<f32>({:?}, {:?});",
            a::GLINT_DRIFT[0],
            a::GLINT_DRIFT[1]
        )));
    }

    #[test]
    fn gpu_structs_match_vertex_layouts() {
        assert_eq!(std::mem::size_of::<SpriteGpu>(), 52);
        assert_eq!(std::mem::size_of::<UiVertex>(), 16);
        assert_eq!(std::mem::size_of::<TerrainVertex>(), 20);
    }
}
