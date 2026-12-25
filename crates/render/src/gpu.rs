use std::fmt;

/// Why the renderer could not start or take a model.
#[derive(Debug)]
#[non_exhaustive]
pub enum RenderError {
    /// No graphics adapter could be found.
    NoAdapter(String),
    /// The adapter refused to create a device.
    NoDevice(String),
    /// A model uses more than the renderer supports.
    Unsupported(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoAdapter(reason) => write!(f, "no graphics adapter: {reason}"),
            Self::NoDevice(reason) => write!(f, "the graphics device could not start: {reason}"),
            Self::Unsupported(reason) => write!(f, "{reason}"),
        }
    }
}

impl std::error::Error for RenderError {}

/// The limits the renderer asks for: WebGL2's, raised to what the adapter
/// offers for texture sizes, so that the same code runs in browsers.
#[must_use]
pub fn limits(adapter: &wgpu::Adapter) -> wgpu::Limits {
    wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits())
}

/// Finds an adapter that can draw to `surface` (or anywhere, when `None`)
/// and opens a device with [`limits`].
pub async fn request_device(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), RenderError> {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: surface,
            apply_limit_buckets: false,
        })
        .await
        .map_err(|e| RenderError::NoAdapter(e.to_string()))?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("render"),
            required_features: wgpu::Features::empty(),
            required_limits: limits(&adapter),
            ..wgpu::DeviceDescriptor::default()
        })
        .await
        .map_err(|e| RenderError::NoDevice(e.to_string()))?;
    Ok((adapter, device, queue))
}
