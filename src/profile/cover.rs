use super::*;

#[derive(Clone, Copy, PartialEq)]
struct Key {
    width: u32,
    height: u32,
    scale: f32,
    reserve: f32,
    center: u32,
    edge: u32,
}
fn pixels(key: Key) -> image::RgbaImage {
    let cx = key.width as f32 / 2.;
    let cy = key.height as f32 / 2. - (st::PROFILE_BACKGROUND_SHIFT + key.reserve / 2.) * key.scale;
    let radius = key.height as f32 / 2.;
    image::RgbaImage::from_fn(key.width, key.height, |x, y| {
        let distance = ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) / radius).min(1.);
        let channel = |shift: u32| {
            let a = ((key.center >> shift) & 255) as f32;
            let b = ((key.edge >> shift) & 255) as f32;
            (a + (b - a) * distance).round() as u8
        };
        image::Rgba([channel(0), channel(8), channel(16), 255])
    })
}
pub(super) struct Backdrop {
    desired: Key,
    rendered: Option<Key>,
    pending: bool,
    frame: Option<Arc<gpui::RenderImage>>,
}
impl Backdrop {
    fn new(key: Key, cx: &mut Context<Self>) -> Self {
        cx.on_release(|view: &mut Self, cx| {
            if let Some(frame) = view.frame.take() {
                cx.drop_image(frame, None);
            }
        })
        .detach();
        Self {
            desired: key,
            rendered: None,
            pending: false,
            frame: None,
        }
    }
}
impl gpui::Render for Backdrop {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.pending && self.rendered != Some(self.desired) {
            self.pending = true;
            let key = self.desired;
            cx.spawn(async move |entity, cx| {
                let pixels = cx
                    .background_executor()
                    .spawn(async move { pixels(key) })
                    .await;
                let _ = entity.update(cx, |view, cx| {
                    view.pending = false;
                    if view.desired == key {
                        if let Some(old) = view.frame.replace(Arc::new(gpui::RenderImage::new([
                            image::Frame::new(pixels),
                        ]))) {
                            cx.drop_image(old, None);
                        }
                        view.rendered = Some(key);
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        let mut body = div().absolute().left_0().top_0().w_full().h_full();
        if let Some(frame) = &self.frame {
            body = body.child(
                gpui::img(frame.clone())
                    .rounded_t(px(st::CHOICE_RADIUS))
                    .absolute()
                    .left_0()
                    .top_0()
                    .w(px(self.desired.width as f32 / self.desired.scale))
                    .h(px(self.desired.height as f32 / self.desired.scale)),
            );
        }
        body
    }
}
impl Welcome {
    pub(super) fn profile_background(&self, profile: &Profile, cx: &mut Context<Self>) -> Div {
        let colors = profile.text("colors");
        let Some((center, edge)) = colors
            .split_once('|')
            .and_then(|(center, edge)| {
                Some((
                    u32::from_str_radix(center, 16).ok()?,
                    u32::from_str_radix(edge, 16).ok()?,
                ))
            })
            .filter(|(center, edge)| center != edge)
        else {
            return div();
        };
        let scale = self.display_scale.max(1.);
        let reserve = self.profile.music.target_reserve();
        let key = Key {
            width: (self.profile_width() * scale).round().clamp(1., 2048.) as u32,
            height: ((st::PROFILE_COVER_HEIGHT + reserve) * scale)
                .round()
                .clamp(1., 2048.) as u32,
            scale,
            reserve,
            center,
            edge,
        };
        let mut backdrop = self.profile.backdrop.borrow_mut();
        let view = backdrop
            .get_or_insert_with(|| cx.new(|cx| Backdrop::new(key, cx)))
            .clone();
        view.update(cx, |view, cx| {
            if view.desired != key {
                view.desired = key;
                cx.notify();
            }
        });
        div().absolute().inset_0().child(view)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_gradient_uses_the_source_radial_center_and_constant_outer_color() {
        let key = Key {
            width: 392,
            height: 236,
            scale: 1.,
            reserve: 0.,
            center: 0xff0000,
            edge: 0x0000ff,
        };
        let image = pixels(key);
        assert!(image.get_pixel(195, 62)[2] > 250);
        assert_eq!(image.get_pixel(0, 235).0, [255, 0, 0, 255]);
        assert_eq!(image.get_pixel(0, 100), image.get_pixel(391, 100));
        let extended = pixels(Key {
            height: 256,
            reserve: 20.,
            ..key
        });
        assert!(extended.get_pixel(195, 62)[2] > 250);
    }
}
