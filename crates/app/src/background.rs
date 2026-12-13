//! The background: the picture behind everything, which the work canvas floats over,
//! and a frosted copy of it for glass to show. A theme names the picture
//! (`picture-background`) and how soft the frost is (`glass-blur`); the store
//! keeps the picture's bytes in the theme's folder, and this decodes them once,
//! when the look asks for another picture or blur.
//!
//! Both copies are cover-fitted to the whole window, from its top-left
//! corner, so a piece of the frosted copy lies exactly over the same piece
//! of the picture: glass shows the picture behind it, never what else is
//! on the page.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::sync::Arc;

use gpui::{App, Bounds, DevicePixels, Global, ObjectFit, Pixels, RenderImage, Size};
use image::imageops::FilterType;
use image::{Frame, ImageFormat, ImageReader, Limits, RgbaImage};
use skeleton_core::{PictureName, id};

use crate::bridge::CurrentLook;
use crate::state::Picture;

/// The frosted copy's widest: it is drawn blurred, so a small copy looks
/// the same and blurs fast (the browser too).
const FROSTED_WIDTH: u32 = 640;

/// The most a picture may be on each side. 8192 px is the largest texture side
/// GPU back ends promise by default, the browser's WebGPU and WebGL included,
/// and a 5K or 8K wallpaper fits. A wider one could not be drawn, and a huge
/// one would take hundreds of megabytes to decode at every start.
pub const MOST_PICTURE_SIDE: u32 = 8192;

/// Whether `bytes` are a picture this app can draw: a JPEG or a PNG, no more
/// than `MOST_PICTURE_SIDE` on each side. Only the header is read, so a
/// picture that is too large is refused without being decoded.
pub fn check(bytes: &[u8]) -> Result<(), String> {
    let unreadable = || "not a picture this app can read (.jpg or .png)".to_string();
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|_| unreadable())?;
    if !matches!(reader.format(), Some(ImageFormat::Jpeg | ImageFormat::Png)) {
        return Err(unreadable());
    }
    let (width, height) = reader.into_dimensions().map_err(|_| unreadable())?;
    if width > MOST_PICTURE_SIDE || height > MOST_PICTURE_SIDE {
        return Err(format!("{width} × {height}; a picture is at most {MOST_PICTURE_SIDE} on each side"));
    }
    Ok(())
}

/// The picture behind everything, and its frosted copy, ready to draw.
#[derive(Clone, Debug)]
pub struct Background {
    pub picture: PictureName,
    /// A hash of the picture's bytes, for this run only (never kept): the same
    /// name with other bytes is another picture, as when a theme's file is
    /// replaced.
    pub hash: u64,
    pub blur: f32,
    /// The picture's size: both layers are cover-fitted with it, so they line up.
    pub size: Size<DevicePixels>,
    pub sharp: Arc<RenderImage>,
    pub frosted: Arc<RenderImage>,
}

/// The background every view draws, as one GPUI global; `None` when the look
/// has no picture.
pub struct CurrentBackground(pub Option<Background>);

impl Global for CurrentBackground {}

/// What `apply` does with the background.
pub enum Next {
    /// The look wants what is shown: nothing to do.
    Keep,
    /// The look wants no picture.
    Clear,
    /// The look wants this picture, or this blur, which is not shown yet.
    Make,
}

/// A hash of a picture's bytes, to tell one picture from another.
fn hash_of(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

impl Background {
    /// Decode `picture`'s bytes; the frosted copy is at most `FROSTED_WIDTH` wide,
    /// blurred by `blur` hundredths of its width, at most its whole width
    /// (`sigma`). Both in BGRA, as GPUI draws them.
    pub fn make(picture: &Picture, blur: f32) -> Result<Background, String> {
        let name = picture.name;
        let unreadable = |problem: &dyn std::fmt::Display| format!("{name}: cannot be read: {problem}");
        // A file placed by hand is bounded as a saved one is: too large fails here, as a note.
        let mut reader = ImageReader::new(Cursor::new(&picture.bytes)).with_guessed_format().map_err(|e| unreadable(&e))?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(MOST_PICTURE_SIDE);
        limits.max_image_height = Some(MOST_PICTURE_SIDE);
        reader.limits(limits);
        let decoded = reader.decode().map_err(|e| unreadable(&e))?;
        let (width, height) = (decoded.width(), decoded.height());
        if width == 0 || height == 0 {
            return Err(format!("{name}: cannot be read: it has no pixels"));
        }
        // The aspect is kept: a 1920 × 1200 picture is frosted at 640 × 400.
        let frosted_width = width.min(FROSTED_WIDTH);
        let frosted_height = (u64::from(height) * u64::from(frosted_width) / u64::from(width)).max(1) as u32;
        // `DynamicImage`'s own methods, not `imageops`' generic ones: generic
        // code is compiled in the crate that calls it, and this crate is not
        // optimised in a debug build. Measured in the browser, for one shipped
        // picture: 700 ms that way, 60 ms this way.
        let frosted =
            decoded.resize_exact(frosted_width, frosted_height, FilterType::Triangle).fast_blur(sigma(blur, frosted_width)).into_rgba8();

        let sharp = drawable(decoded.into_rgba8());
        Ok(Background { picture: name, hash: hash_of(&picture.bytes), blur, size: sharp.size(0), sharp, frosted: drawable(frosted) })
    }

    /// Where the picture lies: cover-fitted to the whole window, from its
    /// top-left corner, whatever is drawn over it.
    pub fn bounds(&self, viewport: Size<Pixels>) -> Bounds<Pixels> {
        ObjectFit::Cover.get_bounds(Bounds { origin: Default::default(), size: viewport }, self.size)
    }
}

/// The blur's sigma in pixels for a frosted copy `width` px wide: `blur`
/// hundredths of the width, and never more than the width. A sigma that
/// wide already spreads each pixel over the whole copy, which is then close
/// to one flat colour (half black, half white gives 112 to 143 of 255); a
/// wider one barely changes it. But the blur's time grows with the sigma
/// (640 px at a blur of 1e6 took 38 s), and a theme may set any size, so
/// without this stop a start could hang.
fn sigma(blur: f32, width: u32) -> f32 {
    (blur / 100.0 * width as f32).min(width as f32)
}

/// A picture as GPUI draws one: blue, green, red, alpha (GPUI's own
/// decoder swaps the same two bytes), in one frame.
fn drawable(mut picture: RgbaImage) -> Arc<RenderImage> {
    // Four bytes at a time, not `pixels_mut`: this loop runs unoptimised in
    // a debug build, and the plainer loop takes 74 ms, not 120, for a
    // 1920 × 1200 picture in the browser.
    for pixel in picture.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(picture)]))
}

/// What to do with the background, given the one shown and what the look
/// wants: the picture and the blur, or no picture. A picture is decoded
/// again only when its bytes or the blur change.
pub fn next(current: Option<&Background>, wanted: Option<(&Picture, f32)>) -> Next {
    match (current, wanted) {
        (None, None) => Next::Keep,
        (Some(_), None) => Next::Clear,
        (Some(background), Some((picture, blur))) if background.hash == hash_of(&picture.bytes) && background.blur == blur => Next::Keep,
        (_, Some(_)) => Next::Make,
    }
}

/// Make, keep or clear the background for the picture the look shows
/// (`wanted`, read with the state). A picture that cannot be made is
/// reported, and the page shows none. The old pictures leave every window's
/// GPU memory, so switching themes does not grow it.
pub fn apply(cx: &mut App, wanted: Option<Picture>) {
    let blur = cx.global::<CurrentLook>().0.size(id::GLASS_BLUR);
    let current = cx.try_global::<CurrentBackground>().and_then(|current| current.0.clone());

    let made = match (next(current.as_ref(), wanted.as_ref().map(|picture| (picture, blur))), wanted) {
        (Next::Keep, _) => return,
        (Next::Make, Some(picture)) => match Background::make(&picture, blur) {
            Ok(background) => Some(background),
            // One that will not decode is not a reason to stop the app.
            Err(problem) => {
                crate::report(&format!("picture {}: {problem}", picture.theme));
                None
            }
        },
        _ => None,
    };

    if let Some(old) = current {
        for window in cx.windows() {
            // A window that has closed holds nothing to drop.
            let _ = window.update(cx, |_, window, _| {
                let _ = window.drop_image(old.sharp.clone());
                let _ = window.drop_image(old.frosted.clone());
            });
        }
    }
    cx.set_global(CurrentBackground(made));
}

// They decode pictures on the desktop; the browser's own test is below.
#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use gpui::{DevicePixels, size};
    use image::{ImageFormat, Rgba, RgbaImage};
    use std::io::Cursor;

    /// A picture's name, for tests.
    fn name(text: &str) -> PictureName {
        PictureName::new(text).unwrap()
    }

    /// A theme's picture, for tests.
    fn picture(text: &str, bytes: Vec<u8>) -> Picture {
        Picture { theme: "Test".to_string(), name: name(text), bytes: bytes.into() }
    }

    /// A picture as a file's bytes: `image` drawn, then written as a PNG.
    fn png(image: RgbaImage) -> Vec<u8> {
        let mut bytes = Vec::new();
        image.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png).unwrap();
        bytes
    }

    /// The left half black, the right half white.
    fn half_black_png(width: u32, height: u32) -> Vec<u8> {
        png(RgbaImage::from_fn(width, height, |x, _| match x < width / 2 {
            true => Rgba([0, 0, 0, 255]),
            false => Rgba([255, 255, 255, 255]),
        }))
    }

    fn one_colour_png(width: u32, height: u32, colour: [u8; 4]) -> Vec<u8> {
        png(RgbaImage::from_pixel(width, height, Rgba(colour)))
    }

    /// One pixel's four bytes, as the image keeps them.
    fn pixel(image: &RenderImage, x: usize, y: usize) -> [u8; 4] {
        let width = image.size(0).width.0 as usize;
        let at = (y * width + x) * 4;
        image.as_bytes(0).unwrap()[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn a_picture_gives_a_sharp_and_a_frosted_copy() {
        let background = Background::make(&picture("test", half_black_png(64, 32)), 10.0).unwrap();
        assert_eq!(background.size, size(DevicePixels(64), DevicePixels(32)));
        assert_eq!(background.frosted.size(0), size(DevicePixels(64), DevicePixels(32)));
        // At the edge the frosted copy is grey: the blur crossed it.
        let [b, ..] = pixel(&background.frosted, 32, 16);
        assert!(b > 0 && b < 255, "{b}");
    }

    #[test]
    fn a_wide_picture_is_frosted_at_640_px() {
        let background = Background::make(&picture("wide", half_black_png(1280, 20)), 2.5).unwrap();
        assert_eq!(background.frosted.size(0), size(DevicePixels(640), DevicePixels(10)));
    }

    /// Any size a theme may set is a blur a background can be made with,
    /// and quickly: none, far more than the picture is wide, and the
    /// largest number there is.
    #[test]
    fn any_blur_a_theme_may_set_makes_a_background() {
        for blur in [0.0, 1000.0, 1e9, f32::MAX] {
            let start = std::time::Instant::now();
            Background::make(&picture("soft", half_black_png(640, 400)), blur).unwrap();
            assert!(start.elapsed().as_secs() < 2, "blur {blur}: {:?}", start.elapsed());
        }
    }

    /// The blur's cost grows with its sigma, so the sigma stops at the
    /// copy's width, however large the blur a theme sets.
    #[test]
    fn the_blur_is_never_wider_than_the_frosted_copy() {
        assert_eq!(sigma(2.5, 640), 16.0);
        assert_eq!(sigma(100.0, 640), 640.0);
        assert_eq!(sigma(1000.0, 640), 640.0);
        assert_eq!(sigma(f32::MAX, 640), 640.0);
    }

    #[test]
    fn pixels_are_kept_blue_green_red_alpha_as_gpui_draws_them() {
        let background = Background::make(&picture("red", one_colour_png(1, 1, [255, 0, 0, 255])), 2.5).unwrap();
        assert_eq!(pixel(&background.sharp, 0, 0), [0, 0, 255, 255]);
    }

    #[test]
    fn a_picture_wider_than_the_most_is_refused_not_decoded() {
        let wide = png(RgbaImage::new(MOST_PICTURE_SIDE + 1, 1));
        assert_eq!(check(&wide), Err("8193 × 1; a picture is at most 8192 on each side".to_string()));
        assert!(Background::make(&picture("wide", wide), 2.5).is_err());
        assert_eq!(check(&half_black_png(2, 2)), Ok(()));
        assert_eq!(check(b"hello"), Err("not a picture this app can read (.jpg or .png)".to_string()));
    }

    #[test]
    fn bytes_that_are_not_a_picture_are_refused() {
        let problem = Background::make(&picture("broken", b"not a picture".to_vec()), 2.5).unwrap_err();
        assert!(problem.starts_with("broken: cannot be read"), "{problem}");
    }

    #[test]
    fn every_shipped_picture_can_be_read() {
        for shipped in skeleton_core::SHIPPED {
            for &(file, bytes) in shipped.pictures {
                Background::make(
                    &Picture { theme: shipped.name.to_string(), name: PictureName::from_file(file).unwrap(), bytes: bytes.into() },
                    2.5,
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn the_background_is_made_again_only_when_its_bytes_or_blur_change() {
        let one = picture("a", half_black_png(8, 8));
        let made = Background::make(&one, 2.5).unwrap();
        assert!(matches!(next(None, None), Next::Keep));
        assert!(matches!(next(Some(&made), Some((&one, 2.5))), Next::Keep));
        // The same name with other bytes is another picture.
        let replaced = picture("a", one_colour_png(8, 8, [9, 9, 9, 255]));
        assert!(matches!(next(Some(&made), Some((&replaced, 2.5))), Next::Make));
        assert!(matches!(next(Some(&made), Some((&one, 3.0))), Next::Make));
        assert!(matches!(next(Some(&made), None), Next::Clear));
        assert!(matches!(next(None, Some((&one, 2.5))), Next::Make));
    }
}

#[cfg(all(test, target_family = "wasm"))]
mod browser_tests {
    use super::*;
    use wasm_bindgen_test::wasm_bindgen_test;

    #[wasm_bindgen_test]
    fn every_shipped_picture_is_made_in_the_browser() {
        // js_sys through wasm_bindgen_futures' re-export, as the app already does.
        use wasm_bindgen_futures::js_sys::Date;
        for shipped in skeleton_core::SHIPPED {
            for &(file, bytes) in shipped.pictures {
                let start = Date::now();
                Background::make(
                    &Picture { theme: shipped.name.to_string(), name: PictureName::from_file(file).unwrap(), bytes: bytes.into() },
                    2.5,
                )
                .unwrap();
                // The slow case the spec asks to measure: decoding and blurring in wasm.
                wasm_bindgen_test::console_log!("{file}: made in {} ms", Date::now() - start);
            }
        }
    }
}
