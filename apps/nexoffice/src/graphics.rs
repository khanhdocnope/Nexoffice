//! Cấu hình đồ họa khởi động cho NexOffice (`eframe::NativeOptions`, DX12/GL, fallback Glow).
//! Tham khảo từ `gridcraft/src/graphics.rs` và `pdfcraft/src/main.rs` để tránh màn hình trống /
//! mất tiêu đề trên GPU Windows yếu hoặc driver Vulkan/DXC lỗi.

use std::future::Future;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};

use eframe::{
    NativeOptions, Renderer,
    egui_wgpu::WgpuSetup,
    wgpu::{
        Backend, Backends, DeviceType, Dx12Compiler, Dx12SwapchainKind, Instance,
        InstanceDescriptor, InstanceFlags, Limits, PowerPreference,
    },
};

const APP_ICON_PNG: &[u8] =
    include_bytes!("../../../assets/app-icon/hicolor/128x128/apps/nexoffice.png");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RendererChoice {
    Auto,
    Wgpu,
    Glow,
}

pub fn renderer_choice(env_val: Option<&str>) -> RendererChoice {
    match env_val.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("gl" | "glow" | "opengl") => RendererChoice::Glow,
        Some("wgpu") => RendererChoice::Wgpu,
        _ => RendererChoice::Auto,
    }
}

pub fn initial_renderer(choice: RendererChoice) -> Renderer {
    match choice {
        RendererChoice::Glow => Renderer::Glow,
        RendererChoice::Auto | RendererChoice::Wgpu => Renderer::Wgpu,
    }
}

pub fn should_retry_with_glow(choice: RendererChoice, app_started: bool) -> bool {
    choice == RendererChoice::Auto && !app_started
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dx12Adapter {
    pub device_type: DeviceType,
    pub meets_limits: bool,
}

/// Chọn backend wgpu trên Windows:
/// - Giữ nguyên override từ `WGPU_BACKEND` nếu có.
/// - Nếu có GPU phần cứng DX12 đạt chuẩn limits: dùng `Backends::DX12`.
/// - Nếu DX12 chỉ có WARP (CPU): cho phép `DX12 | GL` để ưu tiên GPU OpenGL nếu có.
/// - Ngược lại: dùng `Backends::GL`. Không tự động bật Vulkan (tránh crash driver Intel `igvk64.dll`).
pub fn choose_backends(
    backend_override: Option<Backends>,
    dx12_adapters: &[Dx12Adapter],
) -> Backends {
    if let Some(backends) = backend_override {
        return backends;
    }
    let is_hw = |a: &&Dx12Adapter| a.device_type != DeviceType::Cpu;
    if dx12_adapters.iter().filter(is_hw).any(|a| a.meets_limits) {
        Backends::DX12
    } else if !dx12_adapters.is_empty() && !dx12_adapters.iter().any(|a| is_hw(&a)) {
        Backends::DX12 | Backends::GL
    } else {
        Backends::GL
    }
}

pub fn dx12_compiler(env_choice: Option<Dx12Compiler>) -> Dx12Compiler {
    env_choice.unwrap_or(Dx12Compiler::Fxc)
}

pub fn dx12_presentation(asked: Option<Dx12SwapchainKind>) -> Dx12SwapchainKind {
    asked.unwrap_or(Dx12SwapchainKind::DxgiFromVisual)
}

pub fn wgpu_draws_with(backend: Backend, windows: bool, backend_chosen: bool) -> bool {
    !(windows && backend == Backend::Gl && !backend_chosen)
}

fn surface_texture_limits(mut required: Limits, supported: &Limits) -> Limits {
    required = required.or_worse_values_from(supported);
    required.max_texture_dimension_2d = supported.max_texture_dimension_2d;
    required
}

pub fn load_app_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(APP_ICON_PNG).ok()
}

pub fn native_options(renderer: Renderer, choice: RendererChoice) -> NativeOptions {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("NexOffice")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([800.0, 520.0])
        .with_decorations(false)
        .with_drag_and_drop(true);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let mut options = NativeOptions {
        viewport,
        renderer,
        ..Default::default()
    };

    if renderer == Renderer::Wgpu {
        configure_wgpu(&mut options, choice);
    }
    options
}

fn configure_wgpu(options: &mut NativeOptions, choice: RendererChoice) {
    let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup else {
        return;
    };
    setup.instance_descriptor.flags = setup
        .instance_descriptor
        .flags
        .difference(InstanceFlags::VALIDATION_INDIRECT_CALL)
        .with_env();

    if std::env::var_os("WGPU_POWER_PREF").is_none() {
        setup.power_preference = PowerPreference::LowPower;
    }

    #[cfg(target_os = "windows")]
    {
        let explicit_backend = Backends::from_env();
        let backend_chosen = choice == RendererChoice::Wgpu || explicit_backend.is_some();

        setup
            .instance_descriptor
            .backend_options
            .dx12
            .shader_compiler = dx12_compiler(Dx12Compiler::from_env());
        setup
            .instance_descriptor
            .backend_options
            .dx12
            .presentation_system = dx12_presentation(Dx12SwapchainKind::from_env());

        // Thăm dò adapter DX12 trước khi bọc `device_descriptor` bằng `surface_texture_limits`.
        let backends = match explicit_backend {
            Some(b) => b,
            None => {
                let adapters = probe_dx12(setup);
                choose_backends(None, &adapters)
            }
        };
        setup.instance_descriptor.backends = backends;

        if !backend_chosen {
            // Trên Windows, nếu wgpu chỉ chọn được backend OpenGL thì từ chối để tầng khởi chạy
            // tự chuyển sang `Renderer::Glow` gốc của eframe (tránh lỗi Surface::configure muộn).
            setup.native_adapter_selector = Some(Arc::new(move |adapters, surface| {
                let usable: Vec<&eframe::wgpu::Adapter> = adapters
                    .iter()
                    .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
                    .collect();
                let picked = usable
                    .iter()
                    .find(|a| a.get_info().device_type != DeviceType::Cpu)
                    .or_else(|| usable.first())
                    .copied()
                    .cloned();
                if let Some(ref adapter) = picked
                    && !wgpu_draws_with(adapter.get_info().backend, true, false)
                {
                    return Err("wgpu chỉ có OpenGL backend; chuyển sang eframe Glow".to_string());
                }
                picked.ok_or_else(|| "Không tìm thấy GPU phù hợp cho cửa sổ".to_string())
            }));
        }
    }

    let device_descriptor = Arc::clone(&setup.device_descriptor);
    setup.device_descriptor = Arc::new(move |adapter| {
        let mut descriptor = device_descriptor(adapter);
        descriptor.required_limits =
            surface_texture_limits(descriptor.required_limits, &adapter.limits());
        descriptor
    });
    #[cfg(not(target_os = "windows"))]
    let _ = choice;
}

#[cfg(target_os = "windows")]
fn probe_dx12(create: &eframe::egui_wgpu::WgpuSetupCreateNew) -> Vec<Dx12Adapter> {
    if !Instance::enabled_backend_features().contains(Backends::DX12) {
        return Vec::new();
    }
    let instance = Instance::new(InstanceDescriptor {
        backends: Backends::DX12,
        ..InstanceDescriptor::new_without_display_handle()
    });
    let adapters = block_on(instance.enumerate_adapters(Backends::DX12));
    adapters
        .iter()
        .map(|adapter| {
            let info = adapter.get_info();
            let required = (create.device_descriptor)(adapter).required_limits;
            let meets_limits = required.check_limits(&adapter.limits());
            Dx12Adapter {
                device_type: info.device_type,
                meets_limits,
            }
        })
        .collect()
}

#[cfg(target_os = "windows")]
struct ThreadWaker(std::thread::Thread);

#[cfg(target_os = "windows")]
impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

#[cfg(target_os = "windows")]
fn block_on<F: Future>(fut: F) -> F::Output {
    let waker = Waker::from(Arc::new(ThreadWaker(std::thread::current())));
    let mut fut = std::pin::pin!(fut);
    let mut cx = Context::from_waker(&waker);
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(out) => return out,
            Poll::Pending => std::thread::park(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_icon_decodes_cleanly() {
        let icon = load_app_icon();
        assert!(icon.is_some());
    }

    #[test]
    fn viewport_defaults_match_nexoffice_spec() {
        let opts = native_options(Renderer::Glow, RendererChoice::Glow);
        assert_eq!(opts.viewport.title.as_deref(), Some("NexOffice"));
        assert_eq!(opts.viewport.inner_size, Some(egui::vec2(1280.0, 800.0)));
        assert_eq!(opts.viewport.decorations, Some(false));
        assert!(opts.viewport.icon.is_some());
    }

    #[test]
    fn renderer_choice_and_retry_behave_as_expected() {
        assert_eq!(renderer_choice(None), RendererChoice::Auto);
        assert_eq!(renderer_choice(Some("gl")), RendererChoice::Glow);
        assert_eq!(renderer_choice(Some("wgpu")), RendererChoice::Wgpu);
        assert!(should_retry_with_glow(RendererChoice::Auto, false));
        assert!(!should_retry_with_glow(RendererChoice::Auto, true));
        assert!(!should_retry_with_glow(RendererChoice::Wgpu, false));
    }

    #[test]
    fn dx12_options_default_to_fxc_and_dxgi_visual() {
        assert!(matches!(dx12_compiler(None), Dx12Compiler::Fxc));
        assert_eq!(dx12_presentation(None), Dx12SwapchainKind::DxgiFromVisual);
    }

    #[test]
    fn windows_backends_avoid_vulkan_by_default() {
        let gpu = [Dx12Adapter {
            device_type: DeviceType::IntegratedGpu,
            meets_limits: true,
        }];
        assert_eq!(choose_backends(None, &gpu), Backends::DX12);
        let warp = [Dx12Adapter {
            device_type: DeviceType::Cpu,
            meets_limits: true,
        }];
        assert_eq!(choose_backends(None, &warp), Backends::DX12 | Backends::GL);
        assert_eq!(choose_backends(None, &[]), Backends::GL);
        assert!(!wgpu_draws_with(Backend::Gl, true, false));
        assert!(wgpu_draws_with(Backend::Gl, true, true));
    }
}
