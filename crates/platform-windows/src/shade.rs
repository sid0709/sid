//! The shadows that cards cast on the pages of a window. A page is a window of its own inside the
//! app's and covers what the app draws there, the shadow of a card that stands over it among it: a
//! white card on a white page had nothing to tell it by. What falls on the pages is drawn over them
//! instead, in the layer the system's compositor keeps above the windows inside a window. That layer
//! takes no presses, and moves with the window.
//!
//! The shadows are worked out here (`picture`), once for each place a card is given. Lengths are
//! physical pixels, from the top left of the window's client area.

mod picture;

use std::time::Duration;

use crate::{
    Error, Result,
    region::{self, Curve, Rounded},
};
use picture::{Cast, Scene};

/// A soft shadow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    /// How far below its card it lies.
    pub down: f32,
    /// The deviation of the Gaussian it is blurred with: half of what CSS calls its blur.
    pub sigma: f32,
    /// How far it is grown past its card on every side.
    pub spread: f32,
    /// Red, green, blue and alpha, from 0 to 1.
    pub color: [f32; 4],
}

/// A card that casts shadows.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub place: Rounded,
    pub shadows: Vec<Shadow>,
    pub drawn: Drawn,
}

/// What a card is made of, which says who draws its shadow where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawn {
    /// The app draws it, and its shadow too where no page covers that.
    ByApp,
    /// It is a window of its own inside the app's, and nothing draws its shadow.
    AsWindow,
}

/// The shadows over the pages of one window.
#[derive(Default)]
pub struct Shade {
    scene: Scene,
    layer: Option<imp::Layer>,
}

impl Shade {
    /// Has `cards`, the one behind first, cast their shadows on the pages of `window` (an `HWND`),
    /// in place of those that did. The first to come do so over `arrival`. Said again of the same
    /// cards on the same pages, it does nothing.
    pub fn cast(&mut self, window: isize, cards: &[Card], arrival: Duration) -> Result<()> {
        if window == 0 {
            return Err(Error::invalid("There is no window to cast a shadow in."));
        }
        let scene = if cards.is_empty() {
            Scene::default()
        } else {
            scene(cards, region::covered(window)?, imp::room(window)?)
        };
        if scene == self.scene {
            return Ok(());
        }
        let arrival = self.scene.casts.is_empty().then_some(arrival);
        let picture = scene.draw();
        self.scene = scene;
        let Some(picture) = picture else {
            return self.layer.as_mut().map_or(Ok(()), imp::Layer::clear);
        };
        if let Some(layer) = &mut self.layer
            && layer.show(&picture, arrival).is_ok()
        {
            return Ok(());
        }
        // There is no layer yet, or it is lost, as when the system's compositor starts again.
        self.layer = None;
        let mut layer = imp::Layer::new(window)?;
        layer.show(&picture, arrival)?;
        self.layer = Some(layer);
        Ok(())
    }
}

/// `cards` over pages that are seen in `pages`, in a window that is `room` wide and tall.
fn scene(cards: &[Card], pages: Vec<region::Edges>, room: (i32, i32)) -> Scene {
    Scene {
        casts: cards
            .iter()
            .map(|card| Cast {
                card: card.place,
                shadows: card.shadows.clone(),
                on: (card.drawn == Drawn::ByApp).then(|| pages.clone()),
            })
            .collect(),
        // A page is open wherever a card the app draws touches it. A window has no blended edge.
        cards: cards
            .iter()
            .flat_map(|card| {
                let curve = match card.drawn {
                    Drawn::ByApp => Curve::Touched,
                    Drawn::AsWindow => Curve::Middle,
                };
                card.place.rects(curve, &[])
            })
            .collect(),
        room,
    }
}

#[cfg(windows)]
mod imp {
    use std::time::Duration;

    use windows::{
        Win32::{
            Foundation::{HMODULE, RECT},
            Graphics::{
                Direct3D::D3D_DRIVER_TYPE_WARP,
                Direct3D11::{
                    D3D11_CREATE_DEVICE_SINGLETHREADED, D3D11_SDK_VERSION, D3D11CreateDevice,
                    ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
                },
                DirectComposition::{
                    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget,
                    IDCompositionVisual,
                },
                Dxgi::{
                    Common::{
                        DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
                    },
                    CreateDXGIFactory1, DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC1,
                    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice,
                    IDXGIFactory2,
                },
            },
            UI::WindowsAndMessaging::GetClientRect,
        },
        core::Result as Outcome,
    };

    use super::picture::Picture;
    use crate::{Result, native};

    pub(super) fn room(window: isize) -> Result<(i32, i32)> {
        let mut rect = RECT::default();
        // SAFETY: the call writes the RECT it is given; a stale handle is refused.
        unsafe { GetClientRect(native::hwnd(window), &mut rect) }
            .map_err(|error| native::os("GetClientRect", &error))?;
        Ok((rect.right, rect.bottom))
    }

    /// The layer over the windows inside a window, with one picture in it. The processor does the
    /// drawing: a picture is only copied, and the graphics card's driver takes some 30 MB for each
    /// device made with it. Chromium shows what it draws without the card in the same way
    /// (`software_output_device_win_swapchain.cc`).
    pub(super) struct Layer {
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        factory: IDXGIFactory2,
        composition: IDCompositionDevice,
        visual: IDCompositionVisual,
        /// Holds the layer on the window.
        _target: IDCompositionTarget,
    }

    impl Layer {
        pub(super) fn new(window: isize) -> Result<Self> {
            Self::on(window)
                .map_err(|error| native::os("IDCompositionDevice::CreateTargetForHwnd", &error))
        }

        fn on(window: isize) -> Outcome<Self> {
            let (mut device, mut context) = (None, None);
            // SAFETY: the calls write the places they are given, and refuse a stale window. What
            // they make is used on this thread alone.
            unsafe {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_WARP,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_SINGLETHREADED,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut context),
                )?;
                let composition: IDCompositionDevice =
                    DCompositionCreateDevice(None::<&IDXGIDevice>)?;
                let target = composition.CreateTargetForHwnd(native::hwnd(window), true)?;
                let visual = composition.CreateVisual()?;
                target.SetRoot(&visual)?;
                Ok(Self {
                    device: device.ok_or_else(windows::core::Error::empty)?,
                    context: context.ok_or_else(windows::core::Error::empty)?,
                    factory: CreateDXGIFactory1()?,
                    composition,
                    visual,
                    _target: target,
                })
            }
        }

        /// Shows `picture`, coming in over `arrival` where there is one.
        pub(super) fn show(&mut self, picture: &Picture, arrival: Option<Duration>) -> Result<()> {
            self.draw(picture, arrival)
                .map_err(|error| native::os("IDXGIFactory2::CreateSwapChainForComposition", &error))
        }

        fn draw(&self, picture: &Picture, arrival: Option<Duration>) -> Outcome<()> {
            let (width, height) = (picture.width as u32, picture.height as u32);
            let form = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            // SAFETY: COM calls on live objects. The picture has `height` rows of `width` pixels of
            // four bytes, as the buffer has.
            unsafe {
                let shown =
                    self.factory
                        .CreateSwapChainForComposition(&self.device, &form, None)?;
                let buffer: ID3D11Texture2D = shown.GetBuffer(0)?;
                let pixels = picture.pixels.as_ptr().cast();
                self.context
                    .UpdateSubresource(&buffer, 0, None, pixels, width * 4, 0);
                shown.Present(0, DXGI_PRESENT(0)).ok()?;
                // The picture and its place change at once, with the commit.
                self.visual.SetContent(&shown)?;
                self.visual.SetOffsetX2(picture.left as f32)?;
                self.visual.SetOffsetY2(picture.top as f32)?;
                if let Some(arrival) = arrival {
                    self.arrive(arrival)?;
                }
                self.composition.Commit()
            }
        }

        /// Has the picture come in out of nothing, fast at first, as the app's own cards do.
        fn arrive(&self, over: Duration) -> Outcome<()> {
            let time = over.as_secs_f32();
            // SAFETY: COM calls on live objects.
            unsafe {
                if time <= 0. {
                    return self.visual.SetEffect(None);
                }
                let opacity = self.composition.CreateAnimation()?;
                // One less the cube of what is left of the time.
                let (once, twice) = (3. / time, -3. / time.powi(2));
                opacity.AddCubic(0., 0., once, twice, time.powi(3).recip())?;
                opacity.End(over.as_secs_f64(), 1.)?;
                let effect = self.composition.CreateEffectGroup()?;
                effect.SetOpacity(&opacity)?;
                self.visual.SetEffect(&effect)
            }
        }

        /// Takes the picture away.
        pub(super) fn clear(&mut self) -> Result<()> {
            // SAFETY: COM calls on live objects.
            unsafe {
                self.visual
                    .SetContent(None)
                    .and_then(|()| self.composition.Commit())
            }
            .map_err(|error| native::os("IDCompositionDevice::Commit", &error))
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::time::Duration;

    use super::picture::Picture;
    use crate::{Error, Result};

    pub(super) fn room(_: isize) -> Result<(i32, i32)> {
        Err(Error::Unsupported)
    }

    pub(super) struct Layer;

    impl Layer {
        pub(super) fn new(_: isize) -> Result<Self> {
            Err(Error::Unsupported)
        }

        pub(super) fn show(&mut self, _: &Picture, _: Option<Duration>) -> Result<()> {
            Err(Error::Unsupported)
        }

        pub(super) fn clear(&mut self) -> Result<()> {
            Err(Error::Unsupported)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(drawn: Drawn) -> Card {
        Card {
            place: Rounded {
                edges: [40, 30, 240, 180],
                radius: 17.5,
            },
            shadows: vec![Shadow {
                down: 15.,
                sigma: 20.,
                spread: 0.,
                color: [0., 0., 0., 0.18],
            }],
            drawn,
        }
    }

    #[test]
    fn no_window_is_refused() {
        let cast = Shade::default().cast(0, &[card(Drawn::ByApp)], Duration::ZERO);
        assert!(matches!(cast, Err(Error::Invalid(_))));
    }

    /// The app draws the shadow of its own card beside the page. That of a window is drawn here,
    /// beside the page as well.
    #[test]
    fn a_card_of_the_apps_shades_the_page_alone_and_a_window_all_round_it() {
        let page = vec![[0, 100, 400, 300]];
        let of = |drawn| scene(&[card(drawn)], page.clone(), (400, 300));
        assert_eq!(of(Drawn::ByApp).casts[0].on, Some(page.clone()));
        assert_eq!(of(Drawn::AsWindow).casts[0].on, None);
        for drawn in [Drawn::ByApp, Drawn::AsWindow] {
            assert!(of(drawn).draw().is_some(), "{drawn:?}");
        }
    }

    /// The compositor takes the picture. The window it is in is never shown.
    #[cfg(windows)]
    #[test]
    fn a_window_is_given_its_shade_and_rid_of_it() {
        let window = crate::native::testing::Hidden::window();
        window.child([0, 60, 400, 300]);
        let mut shade = Shade::default();
        let arrival = Duration::from_millis(140);
        shade
            .cast(window.handle(), &[], arrival)
            .expect("nothing to do");
        assert!(shade.layer.is_none());
        for drawn in [Drawn::ByApp, Drawn::AsWindow] {
            for _ in 0..2 {
                shade
                    .cast(window.handle(), &[card(drawn)], arrival)
                    .expect("a shadow");
                assert_eq!(shade.scene.casts.len(), 1);
            }
        }
        assert!(shade.layer.is_some());
        shade.cast(window.handle(), &[], arrival).expect("no more");
        assert!(shade.scene.casts.is_empty());
    }
}
