//! Drawing with citro2d, the 2D graphics library of devkitPro.

use std::cell::{Cell, RefCell};
use std::ffi::{CString, c_void};
use std::marker::PhantomData;

use conchiglia_3ds::picture::{Picture, swizzle};
use conchiglia_3ds::text::is_in_font;
use ctru::services::gfx::Gfx;

/// Only what we use of citro2d and citro3d. The headers of the functions that
/// take structures were checked against the C compiler.
mod ffi {
    use std::ffi::{c_char, c_void};

    #[repr(C)]
    pub struct Tex {
        pub data: *mut u8,
        pub format_and_size: u32,
        pub height: u16,
        pub width: u16,
        pub param: u32,
        pub border: u32,
        pub lod: u32,
    }

    #[repr(C)]
    pub struct SubTexture {
        pub width: u16,
        pub height: u16,
        pub left: f32,
        pub top: f32,
        pub right: f32,
        pub bottom: f32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Image {
        pub tex: *mut Tex,
        pub subtex: *const SubTexture,
    }

    #[repr(C)]
    pub struct DrawParams {
        pub position: [f32; 2],
        pub size: [f32; 2],
        pub center: [f32; 2],
        pub depth: f32,
        pub angle: f32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Tint {
        pub color: u32,
        pub blend: f32,
    }

    impl Tint {
        /// Nothing but this color, as opaque as the texture is.
        pub fn full(color: super::Color) -> Self {
            Self {
                color: color.0,
                blend: 1.0,
            }
        }
    }

    #[repr(C)]
    pub struct Text {
        pub buffer: *mut c_void,
        pub begin: usize,
        pub end: usize,
        pub width: f32,
        pub lines: u32,
        pub words: u32,
        pub font: *mut c_void,
    }

    pub type Target = *mut c_void;
    pub type Font = *mut c_void;

    pub const COMMAND_BUFFER: usize = 0x40000;
    pub const FRAME_SYNC: u8 = 1;
    pub const LINEAR: u32 = 6;
    pub const NEAREST: u32 = 0;
    pub const TEXT_WITH_COLOR: u32 = 2;

    unsafe extern "C" {
        pub fn C3D_Init(command_buffer: usize) -> bool;
        pub fn C3D_Fini();
        pub fn C3D_FrameBegin(flags: u8) -> bool;
        pub fn C3D_FrameDrawOn(target: Target) -> bool;
        pub fn C3D_FrameEnd(flags: u8);
        /// The last argument is a structure of 8 bytes: width, height, and
        /// options that are zero for a plain RGBA texture.
        pub fn C3D_TexInitWithParams(tex: *mut Tex, cube: *mut c_void, params: u64) -> bool;
        pub fn C3D_TexFlush(tex: *mut Tex);
        pub fn C3D_TexDelete(tex: *mut Tex);

        pub fn C2D_Init(max_objects: usize) -> bool;
        pub fn C2D_Fini();
        pub fn C2D_Prepare();
        pub fn C2D_Flush();
        pub fn C2D_SceneSize(width: u32, height: u32, tilt: bool);
        pub fn C2D_CreateScreenTarget(screen: u32, side: u32) -> Target;
        pub fn C2D_TargetClear(target: Target, color: u32);
        pub fn C2D_DrawImage(image: Image, params: *const DrawParams, tint: *const Tint) -> bool;
        pub fn C2D_DrawRectangle(
            x: f32,
            y: f32,
            z: f32,
            w: f32,
            h: f32,
            top_left: u32,
            top_right: u32,
            bottom_left: u32,
            bottom_right: u32,
        ) -> bool;

        pub fn gspHasGpuRight() -> bool;
        pub fn svcSetThreadPriority(thread: u32, priority: i32) -> i32;
        pub fn osSetSpeedupEnable(enable: bool);
        pub fn C2D_FontLoadFromMem(data: *const c_void, size: usize) -> Font;
        pub fn C2D_FontFree(font: Font);
        pub fn C2D_TextBufNew(max_glyphs: usize) -> *mut c_void;
        pub fn C2D_TextBufDelete(buffer: *mut c_void);
        pub fn C2D_TextBufClear(buffer: *mut c_void);
        pub fn C2D_TextFontParse(
            text: *mut Text,
            font: Font,
            buffer: *mut c_void,
            string: *const c_char,
        ) -> *const c_char;
        pub fn C2D_TextGetDimensions(
            text: *const Text,
            scale_x: f32,
            scale_y: f32,
            width: *mut f32,
            height: *mut f32,
        );
        pub fn C2D_DrawText(
            text: *const Text,
            flags: u32,
            x: f32,
            y: f32,
            z: f32,
            scale_x: f32,
            scale_y: f32,
            ...
        );
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Color(u32);

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self(u32::from_le_bytes([r, g, b, a]))
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::rgba(r, g, b, 255)
    }

    /// Between two colors, from 0 to 1.
    fn between([from, to]: [Self; 2], at: f32) -> Self {
        let (from, to) = (from.0.to_le_bytes(), to.0.to_le_bytes());
        let [r, g, b, a] = std::array::from_fn(|i| {
            let (from, to) = (f32::from(from[i]), f32::from(to[i]));
            (from + (to - from) * at.clamp(0.0, 1.0)).round() as u8
        });
        Self::rgba(r, g, b, a)
    }

    /// Multiplies the opacity.
    pub fn fade(self, by: f32) -> Self {
        let [r, g, b, a] = self.0.to_le_bytes();
        Self::rgba(r, g, b, (f32::from(a) * by.clamp(0.0, 1.0)) as u8)
    }
}

pub const WHITE: Color = Color::rgb(255, 255, 255);
/// Behind everything.
pub const PAPER: Color = Color::rgb(239, 239, 239);
pub const TEXT: Color = Color::rgb(44, 45, 50);
pub const MUTED: Color = Color::rgb(108, 110, 120);
/// What cannot be used now, and the pages that are not shown.
pub const FAINT: Color = Color::rgb(176, 177, 184);
/// What can be changed, or stands out.
pub const ACCENT: Color = Color::rgb(24, 112, 232);
pub const GOOD: Color = Color::rgb(22, 142, 70);
pub const WARN: Color = Color::rgb(222, 56, 44);
/// What is done of something, from the left to the right.
pub const DONE: [Color; 2] = [Color::rgb(84, 190, 255), ACCENT];
/// Around what is selected, from the top to the bottom.
pub const RING: [Color; 2] = [Color::rgb(56, 176, 255), Color::rgb(20, 112, 240)];
/// The same where a button would act on it, but something else is selected.
pub const RESTING_RING: [Color; 2] = [Color::rgb(176, 184, 198), Color::rgb(140, 148, 166)];
/// Something that is being pressed.
pub const PRESSED: Color = Color::rgb(214, 230, 252);

/// A place on a screen.
#[derive(Clone, Copy)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The same with this much more on every side.
    pub fn grown(self, by: f32) -> Self {
        Self::new(
            self.x - by,
            self.y - by,
            self.width + 2.0 * by,
            self.height + 2.0 * by,
        )
    }

    pub fn middle(self) -> (f32, f32) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    pub fn contains(self, (x, y): (f32, f32)) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    Small,
    Body,
    Title,
    /// Only the buttons A, B, X and Y, from U+E0A0 on.
    Keys,
}

impl Font {
    /// Distance between two lines.
    pub fn line(self) -> f32 {
        match self {
            Self::Small => 15.0,
            Self::Body => 18.0,
            Self::Title => 26.0,
            Self::Keys => 17.0,
        }
    }

    /// From the top of a line to where its letters stand.
    fn baseline(self) -> f32 {
        match self {
            Self::Small => 12.0,
            Self::Body => 16.0,
            Self::Title => 21.0,
            Self::Keys => 18.0,
        }
    }

    /// From the top of a line to the middle of its capital letters, or of the symbols.
    pub fn middle(self) -> f32 {
        let height = match self {
            Self::Small => 8.0,
            Self::Body => 11.0,
            Self::Title => 15.0,
            Self::Keys => 17.0,
        };
        self.baseline() - height / 2.0
    }
}

/// The size the letters of a .bcfnt have in its textures.
fn cell_height(bcfnt: &[u8]) -> f32 {
    let sheets = bcfnt.windows(4).position(|w| w == b"TGLP");
    f32::from(bcfnt[sheets.expect("a font") + 9])
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Screen {
    Top,
    Bottom,
}

impl Screen {
    pub fn width(self) -> f32 {
        match self {
            Self::Top => 400.0,
            Self::Bottom => 320.0,
        }
    }
}

pub const HEIGHT: f32 = 240.0;

/// Lets every other thread go before this one. Threads of the same priority would
/// wait for each other, since the console does not alternate between them.
pub fn run_when_idle() {
    const THIS_THREAD: u32 = 0xFFFF_8000;
    const LOWEST: i32 = 0x3F;
    // SAFETY: plain values. If it fails, the priority stays as it was.
    unsafe { ffi::svcSetThreadPriority(THIS_THREAD, LOWEST) };
}

/// A picture in the memory of the GPU.
///
/// The GPU may still be reading it while the next frame is prepared, so give it
/// to [`Canvas::retire`] instead of dropping it.
pub struct Texture {
    tex: Box<ffi::Tex>,
    /// That of the picture. Beyond it, its edges are repeated.
    size: (f32, f32),
}

impl Texture {
    /// A texture that stays smooth when it is enlarged. `None` when there is no
    /// memory left.
    pub fn new(picture: &Picture) -> Option<Self> {
        Self::with_filter(picture, ffi::LINEAR)
    }

    /// A texture that keeps its pixels square, for the icons of the games.
    pub fn pixelated(picture: &Picture) -> Option<Self> {
        Self::with_filter(picture, ffi::NEAREST)
    }

    fn with_filter(picture: &Picture, filter: u32) -> Option<Self> {
        let side = |n: usize| n.next_power_of_two().max(8);
        let (width, height) = (side(picture.width), side(picture.height));
        let mut tex = Box::new(ffi::Tex {
            data: std::ptr::null_mut(),
            format_and_size: 0,
            height: 0,
            width: 0,
            param: 0,
            border: 0,
            lod: 0,
        });
        let params = width as u64 | (height as u64) << 16;
        // SAFETY: `tex` is a valid place for the texture, and the sides are powers
        // of two up to 1024, as the GPU wants.
        if !unsafe { ffi::C3D_TexInitWithParams(&mut *tex, std::ptr::null_mut(), params) } {
            return None;
        }
        // SAFETY: the call above allocated 4 bytes for each pixel.
        let data = unsafe { std::slice::from_raw_parts_mut(tex.data, width * height * 4) };
        // Repeating the last row and column keeps the border clean when the
        // picture is enlarged.
        for y in 0..height {
            let from_y = y.min(picture.height - 1);
            for x in 0..width {
                let from = (from_y * picture.width + x.min(picture.width - 1)) * 4;
                let to = swizzle(x, y, width) * 4;
                let pixel = &picture.rgba[from..from + 4];
                data[to..to + 4].copy_from_slice(&[pixel[3], pixel[2], pixel[1], pixel[0]]);
            }
        }
        tex.param = tex.param & !ffi::LINEAR | filter;
        // SAFETY: the texture was initialized above.
        unsafe { ffi::C3D_TexFlush(&mut *tex) };
        Some(Self {
            size: (picture.width as f32, picture.height as f32),
            tex,
        })
    }

    pub fn size(&self) -> (f32, f32) {
        self.size
    }
}

impl Drop for Texture {
    fn drop(&mut self) {
        // SAFETY: initialized in `new` and deleted only here.
        unsafe { ffi::C3D_TexDelete(&mut *self.tex) };
    }
}

pub struct Canvas<'gfx> {
    top: ffi::Target,
    bottom: ffi::Target,
    /// The letters drawn in this frame.
    letters: *mut c_void,
    /// The letters being measured.
    ruler: *mut c_void,
    fonts: [ffi::Font; 4],
    retired: RefCell<Vec<Texture>>,
    drawing: Cell<bool>,
    _gfx: PhantomData<&'gfx Gfx>,
}

/// The fonts, which the GPU reads from where they are loaded.
static FONTS: [&[u8]; 4] = [
    include_bytes!("../../assets/small.bcfnt"),
    include_bytes!("../../assets/body.bcfnt"),
    include_bytes!("../../assets/title.bcfnt"),
    include_bytes!("../../assets/keys.bcfnt"),
];

impl<'gfx> Canvas<'gfx> {
    /// There must be only one.
    pub fn new(_gfx: &'gfx Gfx) -> Self {
        // SAFETY: `gfx` proves that the screens are ready. Failures are checked
        // before anything is drawn.
        unsafe {
            // Newer consoles run at a third of their speed unless asked. Older ones
            // ignore it.
            ffi::osSetSpeedupEnable(true);
            assert!(ffi::C3D_Init(ffi::COMMAND_BUFFER), "citro3d");
            assert!(ffi::C2D_Init(4096), "citro2d");
            ffi::C2D_Prepare();
            let canvas = Self {
                top: ffi::C2D_CreateScreenTarget(0, 0),
                bottom: ffi::C2D_CreateScreenTarget(1, 0),
                letters: ffi::C2D_TextBufNew(4096),
                ruler: ffi::C2D_TextBufNew(1024),
                fonts: FONTS.map(|f| ffi::C2D_FontLoadFromMem(f.as_ptr().cast(), f.len())),
                retired: RefCell::default(),
                drawing: Cell::new(false),
                _gfx: PhantomData,
            };
            assert!(!canvas.top.is_null() && !canvas.bottom.is_null(), "screens");
            assert!(canvas.fonts.iter().all(|f| !f.is_null()), "fonts");
            canvas
        }
    }

    /// Draws a frame, after waiting for the previous one to be shown.
    pub fn frame(&self, draw: impl FnOnce()) {
        // Closing the launcher from the HOME menu does not give the screens back, and
        // waiting for them would never end. The GPU had finished before they were lost.
        // SAFETY: it only reads whether they are ours.
        if !unsafe { ffi::gspHasGpuRight() } {
            self.retired.borrow_mut().clear();
            return;
        }
        // SAFETY: `new` initialized everything, and frames do not nest because
        // `drawing` is checked.
        unsafe {
            assert!(!self.drawing.replace(true), "nested frame");
            ffi::C3D_FrameBegin(ffi::FRAME_SYNC);
            // The GPU has finished with the previous frame.
            self.retired.borrow_mut().clear();
            ffi::C2D_TextBufClear(self.letters);
            draw();
            ffi::C3D_FrameEnd(0);
            self.drawing.set(false);
        }
    }

    /// Frees a texture as soon as the GPU no longer needs it.
    pub fn retire(&self, texture: Texture) {
        self.retired.borrow_mut().push(texture);
    }

    pub fn retire_all(&self, textures: impl IntoIterator<Item = Texture>) {
        self.retired.borrow_mut().extend(textures);
    }

    /// What follows is drawn on this screen, which starts black.
    pub fn select(&self, screen: Screen) {
        let target = match screen {
            Screen::Top => self.top,
            Screen::Bottom => self.bottom,
        };
        // SAFETY: the targets are valid as long as `self`. The screens are
        // mounted sideways, hence the swapped sides.
        unsafe {
            ffi::C2D_Flush();
            ffi::C2D_TargetClear(target, Color::rgb(0, 0, 0).0);
            ffi::C3D_FrameDrawOn(target);
            ffi::C2D_SceneSize(HEIGHT as u32, screen.width() as u32, true);
        }
    }

    pub fn image(&self, texture: &Texture, x: f32, y: f32) {
        self.image_in(texture, x, y, texture.size(), 1.0);
    }

    pub fn image_in(&self, texture: &Texture, x: f32, y: f32, size: (f32, f32), alpha: f32) {
        // Without blending, only the opacity of the tint counts.
        let tint = ffi::Tint {
            color: WHITE.fade(alpha).0,
            blend: 0.0,
        };
        self.draw_image(texture, x, y, size, [tint; 4]);
    }

    /// Uses the texture as a stencil. The colors go from left to right.
    pub fn stencil(
        &self,
        texture: &Texture,
        x: f32,
        y: f32,
        size: (f32, f32),
        [left, right]: [Color; 2],
    ) {
        let tints = [left, right, left, right].map(ffi::Tint::full);
        self.draw_image(texture, x, y, size, tints);
    }

    /// The same, but the colors go from the top to the bottom.
    pub fn fill(&self, texture: &Texture, area: Area, [top, bottom]: [Color; 2]) {
        let tints = [top, top, bottom, bottom].map(ffi::Tint::full);
        self.draw_image(texture, area.x, area.y, (area.width, area.height), tints);
    }

    /// The same with something square whose `corner`s keep their size, while the rest becomes
    /// as large as it has to.
    pub fn patch(&self, texture: &Texture, corner: f32, area: Area, colors: [Color; 2]) {
        let side = texture.size().0;
        // Where each part begins in the texture, and in the area along one of its sides.
        let from = [0.0, corner, side - corner, side];
        let to = |start: f32, length: f32| {
            [
                start,
                start + corner,
                start + length - corner,
                start + length,
            ]
        };
        let (columns, rows) = (to(area.x, area.width), to(area.y, area.height));
        for row in 0..3 {
            let [top, bottom] = [rows[row], rows[row + 1]].map(|y| {
                let color = Color::between(colors, (y - area.y) / area.height);
                ffi::Tint::full(color)
            });
            for column in 0..3 {
                let size = (
                    columns[column + 1] - columns[column],
                    rows[row + 1] - rows[row],
                );
                if size.0 <= 0.0 || size.1 <= 0.0 {
                    continue;
                }
                let part = Area::new(
                    from[column],
                    from[row],
                    from[column + 1] - from[column],
                    from[row + 1] - from[row],
                );
                let at = (columns[column], rows[row]);
                self.draw_part(texture, part, at, size, [top, top, bottom, bottom]);
            }
        }
    }

    /// Covers the screen with a pattern, from `top` down.
    pub fn pattern(&self, texture: &Texture, screen: Screen, top: f32) {
        let (width, height) = texture.size();
        let plain = ffi::Tint {
            color: WHITE.0,
            blend: 0.0,
        };
        let mut y = top;
        while y < HEIGHT {
            let from = y % height;
            let tall = (height - from).min(HEIGHT - y);
            let mut x = 0.0;
            while x < screen.width() {
                let wide = width.min(screen.width() - x);
                let part = Area::new(0.0, from, wide, tall);
                self.draw_part(texture, part, (x, y), (wide, tall), [plain; 4]);
                x += wide;
            }
            y += tall;
        }
    }

    fn draw_image(
        &self,
        texture: &Texture,
        x: f32,
        y: f32,
        size: (f32, f32),
        tints: [ffi::Tint; 4],
    ) {
        let (width, height) = texture.size();
        let whole = Area::new(0.0, 0.0, width, height);
        self.draw_part(texture, whole, (x, y), size, tints);
    }

    /// Draws what is at `part` of a texture.
    fn draw_part(
        &self,
        texture: &Texture,
        part: Area,
        (x, y): (f32, f32),
        size: (f32, f32),
        tints: [ffi::Tint; 4],
    ) {
        let (width, height) = (f32::from(texture.tex.width), f32::from(texture.tex.height));
        let part = ffi::SubTexture {
            width: part.width as u16,
            height: part.height as u16,
            left: part.x / width,
            top: 1.0 - part.y / height,
            right: (part.x + part.width) / width,
            bottom: 1.0 - (part.y + part.height) / height,
        };
        let image = ffi::Image {
            tex: std::ptr::from_ref(&*texture.tex).cast_mut(),
            subtex: &part,
        };
        let params = ffi::DrawParams {
            position: [x, y],
            size: [size.0, size.1],
            center: [0.0; 2],
            depth: 0.0,
            angle: 0.0,
        };
        // SAFETY: citro2d only reads the texture, and copies the rest. `retire`
        // keeps the texture until the frame is done.
        unsafe { ffi::C2D_DrawImage(image, &params, tints.as_ptr()) };
    }

    /// Colors: upper left, upper right, lower left, lower right.
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32, [a, b, c, d]: [Color; 4]) {
        // SAFETY: plain values.
        unsafe { ffi::C2D_DrawRectangle(x, y, 0.0, w, h, a.0, b.0, c.0, d.0) };
    }

    pub fn text(&self, font: Font, x: f32, y: f32, color: Color, align: Align, text: &str) {
        let (parsed, scale) = self.parse(font, text, self.letters);
        let width = match align {
            Align::Left => 0.0,
            _ => Self::measure(&parsed, scale),
        };
        // Whole pixels keep the letters sharp.
        let x = match align {
            Align::Left => x,
            Align::Center => x - width / 2.0,
            Align::Right => x - width,
        };
        // SAFETY: with this flag, the color is the only extra argument.
        unsafe {
            ffi::C2D_DrawText(
                &parsed,
                ffi::TEXT_WITH_COLOR,
                x.round(),
                y.round(),
                0.0,
                scale,
                scale,
                color.0,
            );
        }
    }

    /// Writes beside other things. `middle` is where the capital letters of [`Font::Body`]
    /// have their middle, and smaller ones stand on the same line.
    pub fn label(&self, font: Font, x: f32, middle: f32, color: Color, align: Align, text: &str) {
        let line = middle - Font::Body.middle() + Font::Body.baseline();
        self.text(font, x, line - font.baseline(), color, align, text);
    }

    pub fn width(&self, font: Font, text: &str) -> f32 {
        // SAFETY: nothing refers to what was measured before.
        unsafe { ffi::C2D_TextBufClear(self.ruler) };
        let (parsed, scale) = self.parse(font, text, self.ruler);
        Self::measure(&parsed, scale)
    }

    fn measure(parsed: &ffi::Text, scale: f32) -> f32 {
        let mut width = 0.0;
        // SAFETY: `parsed` comes from `parse`. A height is not required.
        unsafe {
            ffi::C2D_TextGetDimensions(parsed, scale, scale, &mut width, std::ptr::null_mut());
        }
        width
    }

    /// Also returns the scale to draw it at.
    fn parse(&self, font: Font, text: &str, buffer: *mut c_void) -> (ffi::Text, f32) {
        // The Japanese one is not in every font.
        let text = &text.replace('\0', "").replace('～', "~");
        let ours = font == Font::Keys || is_in_font(text);
        let mut parsed = ffi::Text {
            buffer,
            begin: 0,
            end: 0,
            width: 0.0,
            lines: 0,
            words: 0,
            // Null is the font of the console.
            font: std::ptr::null_mut(),
        };
        let handle = if ours {
            self.fonts[font as usize]
        } else {
            std::ptr::null_mut()
        };
        // citro2d makes the cells of any font 30 pixels tall.
        let height = if ours {
            cell_height(FONTS[font as usize])
        } else {
            font.line()
        };
        let scale = height / 30.0;
        let string = CString::new(text.as_str()).unwrap_or_default();
        // SAFETY: the string ends with a zero, and is not used after the call.
        unsafe { ffi::C2D_TextFontParse(&mut parsed, handle, buffer, string.as_ptr()) };
        (parsed, scale)
    }
}

impl Drop for Canvas<'_> {
    fn drop(&mut self) {
        // An empty frame waits for the GPU, which may be using our memory.
        if !self.drawing.get() {
            self.frame(|| {});
        }
        // SAFETY: each of these was created in `new`.
        unsafe {
            for font in self.fonts {
                ffi::C2D_FontFree(font);
            }
            ffi::C2D_TextBufDelete(self.letters);
            ffi::C2D_TextBufDelete(self.ruler);
            ffi::C2D_Fini();
            ffi::C3D_Fini();
        }
    }
}
