//! Pictures from the outer camera, one after the other.
//!
//! `take_picture` of ctru-rs turns the camera off after each one, so the light would
//! never be right, and it waits. Here the camera stays on, and pictures arrive while
//! the interface goes on.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use conchiglia_3ds::qr::{self, BYTES, HEIGHT, WIDTH};
use ctru::services::cam::{Cam, Camera as _, OutputFormat, ViewSize, WhiteBalance};

use super::draw::run_when_idle;
use super::system::Awake;

// From the headers of libctru.
const PORT: u32 = 1;
const OUTER_RIGHT: u32 = 1;
const NO_CAMERA: u32 = 0;
/// A picture that takes longer has lost some of its data on the way.
const TIMEOUT: Duration = Duration::from_millis(700);

unsafe extern "C" {
    fn CAMU_GetMaxBytes(bytes: *mut u32, width: i16, height: i16) -> i32;
    fn CAMU_SetTransferBytes(port: u32, bytes: u32, width: i16, height: i16) -> i32;
    fn CAMU_Activate(cameras: u32) -> i32;
    fn CAMU_ClearBuffer(port: u32) -> i32;
    fn CAMU_SetReceiving(event: *mut u32, to: *mut u8, port: u32, size: u32, unit: i16) -> i32;
    fn CAMU_StartCapture(port: u32) -> i32;
    fn CAMU_StopCapture(port: u32) -> i32;
    fn CAMU_IsBusy(busy: *mut bool, port: u32) -> i32;
    fn svcWaitSynchronization(handle: u32, nanoseconds: i64) -> i32;
    fn svcCloseHandle(handle: u32) -> i32;
}

pub struct Camera {
    /// The console writes here while `coming` is there.
    photo: Vec<u8>,
    /// Bytes that arrive at a time.
    unit: i16,
    coming: Option<Coming>,
    // Closed after `drop`, in this order.
    _service: Cam,
    /// Nothing else may use the camera or stop the console meanwhile.
    _awake: Awake,
}

/// A picture on its way.
struct Coming {
    event: u32,
    since: Instant,
}

impl Camera {
    pub fn new() -> Result<Self, String> {
        let awake = Awake::new();
        let mut service = Cam::new().map_err(|e| e.to_string())?;
        let camera = &mut service.outer_right_cam;
        camera
            .set_view_size(ViewSize::Vga)
            .and_then(|()| camera.set_output_format(OutputFormat::Rgb565))
            .and_then(|()| camera.set_auto_exposure(true))
            .and_then(|()| camera.set_white_balance(WhiteBalance::Auto))
            .map_err(|e| e.to_string())?;
        let (width, height) = (WIDTH as i16, HEIGHT as i16);
        let mut unit = 0;
        // SAFETY: the service is open, and `unit` lives long enough.
        unsafe {
            check(CAMU_GetMaxBytes(&mut unit, width, height))?;
            check(CAMU_SetTransferBytes(PORT, unit, width, height))?;
        }
        let mut camera = Self {
            photo: vec![0; BYTES],
            unit: unit as i16,
            coming: None,
            _service: service,
            _awake: awake,
        };
        // SAFETY: the service is open. From here on `drop` turns the camera off.
        check(unsafe { CAMU_Activate(OUTER_RIGHT) })?;
        camera.start()?;
        Ok(camera)
    }

    /// The next picture, if it is there. Call it again and again.
    pub fn look(&mut self) -> Result<Option<&[u8]>, String> {
        let Some(coming) = &self.coming else {
            self.start()?;
            return Ok(None);
        };
        // SAFETY: the handle is open. Zero does not wait, and another result than
        // zero means that nothing has happened yet.
        if unsafe { svcWaitSynchronization(coming.event, 0) } == 0 {
            self.stop();
            return Ok(Some(&self.photo));
        }
        if coming.since.elapsed() > TIMEOUT {
            self.stop();
        }
        Ok(None)
    }

    fn start(&mut self) -> Result<(), String> {
        let mut event = 0;
        let photo = self.photo.as_mut_ptr();
        // SAFETY: the service is open. `photo` has room for a picture, and neither
        // moves nor is read or freed before `stop`.
        unsafe {
            check(CAMU_ClearBuffer(PORT))?;
            let size = BYTES as u32;
            check(CAMU_SetReceiving(&mut event, photo, PORT, size, self.unit))?;
            self.coming = Some(Coming {
                event,
                since: Instant::now(),
            });
            check(CAMU_StartCapture(PORT))
        }
    }

    /// Afterwards the console no longer writes in `photo`.
    fn stop(&mut self) {
        let Some(coming) = self.coming.take() else {
            return;
        };
        // SAFETY: the service and the handle are open, and `busy` lives long enough.
        unsafe {
            CAMU_StopCapture(PORT);
            let since = Instant::now();
            let mut busy = true;
            while busy && since.elapsed() < Duration::from_millis(100) {
                if CAMU_IsBusy(&mut busy, PORT) < 0 {
                    break;
                }
            }
            CAMU_ClearBuffer(PORT);
            svcCloseHandle(coming.event);
        }
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.stop();
        // SAFETY: the service is still open.
        unsafe { CAMU_Activate(NO_CAMERA) };
    }
}

/// Looks for QR codes in the background. That can take a while, above all in pictures
/// that look like one and are not.
pub struct CodeReader {
    /// `None` once it is no longer needed.
    photos: Option<Sender<Vec<u8>>>,
    texts: Receiver<Option<String>>,
    thread: Option<JoinHandle<()>>,
    busy: bool,
}

impl CodeReader {
    pub fn new() -> Self {
        let (photos, requests) = mpsc::channel::<Vec<u8>>();
        let (answers, texts) = mpsc::channel();
        let thread = thread::spawn(move || {
            run_when_idle();
            for photo in requests {
                if answers.send(qr::read(&photo)).is_err() {
                    break;
                }
            }
        });
        Self {
            photos: Some(photos),
            texts,
            thread: Some(thread),
            busy: false,
        }
    }

    /// Skips the photo while another one is being read.
    pub fn ask(&mut self, photo: &[u8]) {
        if let Some(photos) = self.photos.as_ref().filter(|_| !self.busy) {
            self.busy = photos.send(photo.to_vec()).is_ok();
        }
    }

    /// The text of the last code, once.
    pub fn answer(&mut self) -> Option<String> {
        let answer = self.texts.try_recv().ok()?;
        self.busy = false;
        answer
    }
}

impl Drop for CodeReader {
    fn drop(&mut self) {
        self.photos = None;
        let Some(thread) = self.thread.take() else {
            return;
        };
        // It should not go on when the launcher ends, but it only uses memory of its
        // own, so it is not worth waiting forever.
        let since = Instant::now();
        while !thread.is_finished() && since.elapsed() < Duration::from_secs(2) {
            thread::sleep(Duration::from_millis(5));
        }
    }
}

fn check(result: i32) -> Result<(), String> {
    if result < 0 {
        Err(format!("0x{result:08X}"))
    } else {
        Ok(())
    }
}
