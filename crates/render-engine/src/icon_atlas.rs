use std::collections::HashMap;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_SHADER_RESOURCE, D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_IMMUTABLE, ID3D11Device, ID3D11ShaderResourceView,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};

pub struct IconGpuCache {
    max_entries: usize,
    access_tick: u64,
    entries: HashMap<String, (ID3D11ShaderResourceView, u64)>,
}

impl IconGpuCache {
    #[must_use]
    pub fn new(max_entries: usize) -> Self {
        Self {
            max_entries: max_entries.max(32),
            access_tick: 0,
            entries: HashMap::new(),
        }
    }

    pub fn get_or_upload(
        &mut self,
        device: &ID3D11Device,
        key: &str,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Option<&ID3D11ShaderResourceView> {
        self.access_tick = self.access_tick.wrapping_add(1);
        let tick = self.access_tick;
        if let Some((_, last_used)) = self.entries.get_mut(key) {
            *last_used = tick;
            return self.entries.get(key).map(|(srv, _)| srv);
        }
        self.evict_if_full();
        let srv = upload_rgba_srv(device, width, height, rgba)?;
        self.entries.insert(key.to_owned(), (srv, tick));
        self.entries.get(key).map(|(s, _)| s)
    }

    pub fn insert_or_replace(
        &mut self,
        device: &ID3D11Device,
        key: &str,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Option<&ID3D11ShaderResourceView> {
        self.access_tick = self.access_tick.wrapping_add(1);
        let tick = self.access_tick;
        if !self.entries.contains_key(key) {
            self.evict_if_full();
        }
        let srv = upload_rgba_srv(device, width, height, rgba)?;
        self.entries.insert(key.to_owned(), (srv, tick));
        self.entries.get(key).map(|(s, _)| s)
    }

    fn evict_if_full(&mut self) {
        if self.entries.len() < self.max_entries {
            return;
        }
        if let Some(lru_key) = self
            .entries
            .iter()
            .min_by_key(|(_, (_, tick))| *tick)
            .map(|(k, _)| k.clone())
        {
            self.entries.remove(&lru_key);
        }
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&ID3D11ShaderResourceView> {
        self.entries.get(key).map(|(srv, _)| srv)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn upload_rgba_srv(
    device: &ID3D11Device,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Option<ID3D11ShaderResourceView> {
    if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
        return None;
    }
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        ..Default::default()
    };
    let init = D3D11_SUBRESOURCE_DATA {
        pSysMem: rgba.as_ptr().cast(),
        SysMemPitch: width * 4,
        SysMemSlicePitch: 0,
    };
    let mut tex = None;
    // SAFETY: Uploading immutable 2D RGBA icon texture and creating SRV.
    unsafe {
        device
            .CreateTexture2D(&desc, Some(&init), Some(&mut tex))
            .ok()?;
        let tex = tex?;
        let mut srv = None;
        device
            .CreateShaderResourceView(&tex, None, Some(&mut srv))
            .ok()?;
        srv
    }
}
