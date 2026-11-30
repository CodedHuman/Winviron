use std::{
    io,
    mem::size_of,
    ptr::{null, null_mut},
};

use windows::{
    Win32::{
        Foundation::{HMODULE, HWND as WinHwnd, S_OK},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::*,
            DirectComposition::*,
            Dxgi::{Common::*, *},
        },
    },
    core::Interface,
};
use windows_sys::Win32::{
    Foundation::{HWND, RECT, SIZE},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow},
};
use winviron::art::{Canvas, Viewport, WIDTH};

use super::{blit, window_error};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Backend {
    DirectComposition,
    LayeredWindow,
}

pub(super) enum Presenter {
    Composition(Composition),
    Layered(Layered),
}

impl Presenter {
    pub(super) fn new(
        backend: Backend,
        window: HWND,
        client: RECT,
        view: Viewport,
    ) -> io::Result<Self> {
        if client.right <= 0 || client.bottom <= 0 {
            return Err(io::Error::other(
                "The wallpaper window has no drawable area",
            ));
        }
        match backend {
            Backend::DirectComposition => Composition::new(window, client, view)
                .map(Self::Composition)
                .map_err(|error| {
                    io::Error::other(format!("Initialize DirectComposition: {error}"))
                }),
            Backend::LayeredWindow => Layered::new(client).map(Self::Layered),
        }
    }

    pub(super) fn present(
        &mut self,
        window: HWND,
        canvas: &Canvas,
        view: Viewport,
    ) -> io::Result<bool> {
        match self {
            Self::Composition(composition) => composition.present(canvas, view).map_err(|error| {
                io::Error::other(format!("Present DirectComposition frame: {error}"))
            }),
            Self::Layered(layered) => layered.present(window, canvas, view).map(|()| true),
        }
    }
}

pub(super) struct Composition {
    // Keep the visual tree alive for as long as the window is mounted.
    _target: IDCompositionTarget,
    _device: IDCompositionDevice,
    context: ID3D11DeviceContext,
    swap_chain: IDXGISwapChain1,
    opaque_pixels: Vec<u32>,
}

impl Composition {
    fn new(window: HWND, client: RECT, view: Viewport) -> windows::core::Result<Self> {
        unsafe {
            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                None::<&IDXGIAdapter>,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let device = device.ok_or_else(windows::core::Error::empty)?;
            let context = context.ok_or_else(windows::core::Error::empty)?;
            let dxgi: IDXGIDevice = device.cast()?;
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let swap_chain = factory.CreateSwapChainForComposition(
                &device,
                &DXGI_SWAP_CHAIN_DESC1 {
                    Width: view.w as u32,
                    Height: view.h as u32,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 2,
                    Scaling: DXGI_SCALING_STRETCH,
                    SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                    AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                    ..DXGI_SWAP_CHAIN_DESC1::default()
                },
                None::<&IDXGIOutput>,
            )?;
            let device: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let target = device.CreateTargetForHwnd(WinHwnd(window), false)?;
            let visual = device.CreateVisual()?;
            let scale = device.CreateScaleTransform()?;
            scale.SetScaleX2(client.right as f32 / view.w as f32)?;
            scale.SetScaleY2(client.bottom as f32 / view.h as f32)?;
            visual.SetTransform(&scale)?;
            visual.SetBitmapInterpolationMode(
                DCOMPOSITION_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            )?;
            visual.SetContent(&swap_chain)?;
            target.SetRoot(&visual)?;
            device.Commit()?;
            Ok(Self {
                _target: target,
                _device: device,
                context,
                swap_chain,
                opaque_pixels: vec![0; (view.w * view.h) as usize],
            })
        }
    }

    fn present(&mut self, canvas: &Canvas, view: Viewport) -> windows::core::Result<bool> {
        let width = view.w as usize;
        for (row, pixels) in self.opaque_pixels.chunks_exact_mut(width).enumerate() {
            let start = (view.y as usize + row) * WIDTH as usize + view.x as usize;
            for (pixel, &color) in pixels.iter_mut().zip(&canvas.pixels[start..start + width]) {
                *pixel = 0xff00_0000 | color;
            }
        }
        unsafe {
            let texture: ID3D11Texture2D = self.swap_chain.GetBuffer(0)?;
            self.context.UpdateSubresource(
                &texture,
                0,
                None,
                self.opaque_pixels.as_ptr().cast(),
                (width * size_of::<u32>()) as u32,
                0,
            );
            let result = self.swap_chain.Present(0, DXGI_PRESENT_DO_NOT_WAIT);
            if result == DXGI_ERROR_WAS_STILL_DRAWING {
                return Ok(false);
            }
            result.ok()?;
            Ok(result == S_OK)
        }
    }
}

pub(super) struct Layered {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    client: RECT,
}

impl Layered {
    fn new(client: RECT) -> io::Result<Self> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(window_error("Create wallpaper drawing context"));
            }
            let mut image = Self {
                dc,
                bitmap: null_mut(),
                previous: null_mut(),
                client,
            };
            let mut bits = null_mut();
            image.bitmap = CreateDIBSection(
                dc,
                &BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: client.right,
                        biHeight: -client.bottom,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB,
                        ..BITMAPINFOHEADER::default()
                    },
                    ..BITMAPINFO::default()
                },
                DIB_RGB_COLORS,
                &mut bits,
                null_mut(),
                0,
            );
            if image.bitmap.is_null() {
                return Err(window_error("Allocate wallpaper frame"));
            }
            image.previous = SelectObject(dc, image.bitmap);
            if image.previous.is_null() {
                return Err(window_error("Select wallpaper frame"));
            }
            Ok(image)
        }
    }

    fn present(&self, window: HWND, canvas: &Canvas, view: Viewport) -> io::Result<()> {
        if !blit(self.dc, canvas, self.client, view) {
            return Err(window_error("Draw wallpaper frame"));
        }
        let size = SIZE {
            cx: self.client.right,
            cy: self.client.bottom,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            ..BLENDFUNCTION::default()
        };
        unsafe {
            if UpdateLayeredWindow(
                window,
                null_mut(),
                null(),
                &size,
                self.dc,
                &Default::default(),
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(window_error("Submit layered wallpaper frame"));
            }
        }
        Ok(())
    }
}

impl Drop for Layered {
    fn drop(&mut self) {
        unsafe {
            if !self.previous.is_null() {
                SelectObject(self.dc, self.previous);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            DeleteDC(self.dc);
        }
    }
}
