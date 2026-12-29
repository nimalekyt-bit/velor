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
    sizes: HashMap<String, u32>,
    colors: HashMap<String, [f32; 3]>,
}

impl IconGpuCache {
    #[must_use]
    pub fn new(max_entries: usize) -> Self {
        Self {
            max_entries: max_entries.max(32),
            access_tick: 0,
            entries: HashMap::new(),
            sizes: HashMap::new(),
            colors: HashMap::new(),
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
        if let Some(c) = extract_vibrant_color(rgba) {
            self.colors.insert(key.to_owned(), c);
        }
        self.sizes.insert(key.to_owned(), width.min(height));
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
        if let Some(c) = extract_vibrant_color(rgba) {
            self.colors.insert(key.to_owned(), c);
        } else {
            self.colors.remove(key);
        }
        self.sizes.insert(key.to_owned(), width.min(height));
        self.entries.insert(key.to_owned(), (srv, tick));
        self.entries.get(key).map(|(s, _)| s)
    }

    /// Smaller search thumbnails can share full-size dock images, never the reverse.
    pub fn touch_at_least(&mut self, key: &str, side: u32) -> bool {
        if self.sizes.get(key).copied().unwrap_or(0) < side {
            return false;
        }
        let Some((_, used)) = self.entries.get_mut(key) else {
            return false;
        };
        self.access_tick = self.access_tick.wrapping_add(1);
        *used = self.access_tick;
        true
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
            self.sizes.remove(&lru_key);
            self.colors.remove(&lru_key);
        }
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&ID3D11ShaderResourceView> {
        self.entries.get(key).map(|(srv, _)| srv)
    }

    #[must_use]
    pub fn dominant_color(&self, key: &str) -> Option<[f32; 3]> {
        self.colors.get(key).copied()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.sizes.clear();
        self.colors.clear();
    }
}

fn extract_vibrant_color(rgba: &[u8]) -> Option<[f32; 3]> {
    let mut sum = [0.0_f32; 3];
    let mut sum_w = 0.0_f32;
    for chunk in rgba.as_chunks::<8>().0 {
        let a = f32::from(chunk[3]) / 255.0;
        if a < 0.47 {
            continue;
        }
        let rgb = [
            f32::from(chunk[0]) / 255.0,
            f32::from(chunk[1]) / 255.0,
            f32::from(chunk[2]) / 255.0,
        ];
        let mx = rgb[0].max(rgb[1]).max(rgb[2]);
        let mn = rgb[0].min(rgb[1]).min(rgb[2]);
        let sat = if mx > 0.001 { (mx - mn) / mx } else { 0.0 };
        let w = sat.powf(1.8) * (1.0 - (mx - 0.68).abs()).max(0.15) * a;
        sum[0] += rgb[0] * w;
        sum[1] += rgb[1] * w;
        sum[2] += rgb[2] * w;
        sum_w += w;
    }
    if sum_w < 1.5 {
        return None;
    }
    let mut c = [sum[0] / sum_w, sum[1] / sum_w, sum[2] / sum_w];
    let luma = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    for ch in &mut c {
        *ch = (luma + (*ch - luma) * 1.35).clamp(0.0, 1.0);
    }
    let peak = c[0].max(c[1]).max(c[2]).max(0.001);
    if peak < 0.88 {
        let gain = 0.88 / peak;
        for ch in &mut c {
            *ch = (*ch * gain).clamp(0.0, 1.0);
        }
    }
    Some(c)
}

fn build_mip_chain(width: u32, height: u32, rgba: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let mut levels = vec![(width, height, rgba.to_vec())];
    let (mut cur_w, mut cur_h) = (width, height);
    while cur_w > 1 || cur_h > 1 {
        let next_w = (cur_w / 2).max(1);
        let next_h = (cur_h / 2).max(1);
        let prev = &levels[levels.len() - 1].2;
        let mut next = vec![0_u8; (next_w * next_h * 4) as usize];
        for y in 0..next_h {
            let sy0 = (y * 2).min(cur_h - 1);
            let sy1 = (sy0 + 1).min(cur_h - 1);
            for x in 0..next_w {
                let sx0 = (x * 2).min(cur_w - 1);
                let sx1 = (sx0 + 1).min(cur_w - 1);
                let pts = [(sx0, sy0), (sx1, sy0), (sx0, sy1), (sx1, sy1)];
                let dst = ((y * next_w + x) * 4) as usize;
                for c in 0..4 {
                    let sum: u32 = pts
                        .iter()
                        .map(|&(px, py)| u32::from(prev[((py * cur_w + px) * 4) as usize + c]))
                        .sum();
                    next[dst + c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        levels.push((next_w, next_h, next));
        cur_w = next_w;
        cur_h = next_h;
    }
    levels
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
    let levels = build_mip_chain(width, height, &rgba[..(width * height * 4) as usize]);
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: levels.len() as u32,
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
    let inits: Vec<D3D11_SUBRESOURCE_DATA> = levels
        .iter()
        .map(|(lw, _, data)| D3D11_SUBRESOURCE_DATA {
            pSysMem: data.as_ptr().cast(),
            SysMemPitch: lw * 4,
            SysMemSlicePitch: 0,
        })
        .collect();
    let mut tex = None;
    // SAFETY: Uploading immutable mipmapped 2D RGBA icon texture and creating SRV.
    unsafe {
        device
            .CreateTexture2D(&desc, Some(inits.as_ptr()), Some(&mut tex))
            .ok()?;
        let tex = tex?;
        let mut srv = None;
        device
            .CreateShaderResourceView(&tex, None, Some(&mut srv))
            .ok()?;
        srv
    }
}

#[cfg(test)]
mod tests {
    use super::build_mip_chain;

    #[test]
    fn dock_promotes_search_thumbnail_and_reuses_large_texture() {
        let gpu = crate::GpuDevice::create_warp(false).unwrap();
        let mut cache = super::IconGpuCache::new(32);
        cache
            .get_or_upload(&gpu.device, "app", 64, 64, &vec![255; 64 * 64 * 4])
            .unwrap();
        assert!(!cache.touch_at_least("app", 128));
        cache
            .insert_or_replace(&gpu.device, "app", 256, 256, &vec![255; 256 * 256 * 4])
            .unwrap();
        assert!(cache.touch_at_least("app", 256));
        assert!(cache.touch_at_least("app", 64));
        cache.clear();
        assert!(!cache.touch_at_least("app", 64));
    }
    #[test]
    fn builds_full_mipmap_pyramid_down_to_1x1() {
        let rgba = vec![200_u8; 16 * 16 * 4];
        let chain = build_mip_chain(16, 16, &rgba);
        assert_eq!(chain.len(), 5);
        assert_eq!(chain[0].0, 16);
        assert_eq!(chain[4].0, 1);
        assert_eq!(chain[4].2[0], 200);
    }
}
