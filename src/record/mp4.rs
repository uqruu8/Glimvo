use super::Config;
use std::{io, os::windows::ffi::OsStrExt, path::Path, ptr, sync::OnceLock};
use windows::{
    Win32::{Media::MediaFoundation::*, System::Com::*},
    core::{Error, GUID, PCWSTR, Result},
};
use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};

pub(super) const MIN_SIDE: u16 = 34;
static HEVC: OnceLock<bool> = OnceLock::new();
static MEDIA: OnceLock<bool> = OnceLock::new();

struct Session;

impl Session {
    fn new() -> std::result::Result<Self, String> {
        unsafe {
            if !MEDIA.get_or_init(|| {
                [
                    windows_sys::w!("mfplat.dll"),
                    windows_sys::w!("mfreadwrite.dll"),
                ]
                .iter()
                .all(|&name| {
                    !LoadLibraryExW(name, ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32).is_null()
                })
            }) {
                return Err(tr!(MediaMissing).into());
            }
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(|e| tr!(RecordError, e))?;
            if let Err(e) = MFStartup(MF_VERSION, MFSTARTUP_LITE) {
                CoUninitialize();
                return Err(tr!(RecordError, e));
            }
        }
        Ok(Self)
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

pub fn hevc_available() -> bool {
    HEVC.get().copied().unwrap_or(false)
}
pub fn probed() -> bool {
    HEVC.get().is_some()
}
pub fn probe() {
    HEVC.get_or_init(|| {
        let Ok(_session) = Session::new() else {
            return false;
        };
        let output = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_HEVC,
        };
        let mut list = ptr::null_mut();
        let mut count = 0;
        unsafe {
            if MFTEnumEx(
                MFT_CATEGORY_VIDEO_ENCODER,
                MFT_ENUM_FLAG_ALL | MFT_ENUM_FLAG_SORTANDFILTER,
                None,
                Some(&output),
                &mut list,
                &mut count,
            )
            .is_err()
            {
                return false;
            }
            if !list.is_null() {
                ptr::drop_in_place(ptr::slice_from_raw_parts_mut(list, count as usize));
                CoTaskMemFree(Some(list.cast()));
            }
        }
        count != 0
    });
}

fn create_file(path: &Path) -> io::Result<IMFByteStream> {
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        MFCreateFile(
            MF_ACCESSMODE_READWRITE,
            MF_OPENMODE_FAIL_IF_EXIST,
            MF_FILEFLAGS_NONE,
            PCWSTR(wide.as_ptr()),
        )
    }
    .map_err(|e| match e.code().0 as u32 {
        code if code >> 16 == 0x8007 => io::Error::from_raw_os_error((code & 0xffff) as i32),
        _ => io::Error::other(e.to_string()),
    })
}

#[derive(Clone, Copy)]
struct Format {
    width: u32,
    height: u32,
    fps: u32,
}

impl Format {
    unsafe fn media_type(self, subtype: &GUID) -> Result<IMFMediaType> {
        let ty = MFCreateMediaType()?;
        ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        ty.SetGUID(&MF_MT_SUBTYPE, subtype)?;
        ty.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        let pair = |a: u32, b: u32| (u64::from(a) << 32) | u64::from(b);
        ty.SetUINT64(&MF_MT_FRAME_SIZE, pair(self.width, self.height))?;
        ty.SetUINT64(&MF_MT_FRAME_RATE, pair(self.fps, 1))?;
        ty.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
        if *subtype == MFVideoFormat_RGB32 {
            ty.SetUINT32(&MF_MT_DEFAULT_STRIDE, self.width * 4)?;
        } else {
            let bitrate = self.width * self.height * (self.fps + 30) / 24;
            ty.SetUINT32(&MF_MT_AVG_BITRATE, bitrate.clamp(240_000, 8_000_000))?;
        }
        Ok(ty)
    }
    unsafe fn writer(
        self,
        file: &IMFByteStream,
        codec: &GUID,
        hardware: bool,
    ) -> Result<(IMFSinkWriter, u32)> {
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 2)?;
        let attrs = attrs.ok_or_else(|| Error::from(MF_E_INVALIDMEDIATYPE))?;
        attrs.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
        attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, hardware as u32)?;
        let writer = MFCreateSinkWriterFromURL(PCWSTR::null(), file, &attrs)?;
        let stream = writer.AddStream(&self.media_type(codec)?)?;
        writer.SetInputMediaType(stream, &self.media_type(&MFVideoFormat_RGB32)?, None)?;
        writer.BeginWriting()?;
        Ok((writer, stream))
    }
}

pub struct Video {
    writer: IMFSinkWriter,
    stream: u32,
    format: Format,
    _session: Session,
}

impl Video {
    pub fn new(c: &Config, w: u16, h: u16) -> std::result::Result<Self, String> {
        if w < MIN_SIDE
            || h < MIN_SIDE
            || w > 1920
            || h > 1080
            || (w | h) & 1 != 0
            || !matches!(c.fps, 30 | 60)
        {
            return Err(tr!(Canvas).into());
        }
        if c.hevc {
            probe();
        }
        let session = Session::new()?;
        let format = Format {
            width: w.into(),
            height: h.into(),
            fps: c.fps,
        };
        let (file, path) = c
            .create_with("mp4", "mp4", create_file)
            .map_err(|e| tr!(RecordError, e))?;
        let writer = unsafe {
            let attempt = |codec: &GUID, hardware| {
                let _ = file.SetCurrentPosition(0);
                let _ = file.SetLength(0);
                format.writer(&file, codec, hardware)
            };
            let first = if c.hevc && hevc_available() {
                attempt(&MFVideoFormat_HEVC, true).or_else(|_| attempt(&MFVideoFormat_H264, true))
            } else {
                attempt(&MFVideoFormat_H264, true)
            };
            first.or_else(|_| attempt(&MFVideoFormat_H264, false))
        };
        let (writer, stream) = match writer {
            Ok(pair) => pair,
            Err(e) => {
                drop(file);
                let _ = std::fs::remove_file(&path);
                return Err(tr!(RecordError, e));
            }
        };
        Ok(Self {
            writer,
            stream,
            format,
            _session: session,
        })
    }
    pub fn write(&self, data: &[u8], index: u64) -> Result<()> {
        let size = self.format.width * self.format.height * 4;
        if data.len() != size as usize {
            return Err(MF_E_INVALIDMEDIATYPE.into());
        }
        unsafe {
            let buffer = MFCreateMemoryBuffer(size)?;
            let mut dest = ptr::null_mut();
            buffer.Lock(&mut dest, None, None)?;
            ptr::copy_nonoverlapping(data.as_ptr(), dest, data.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(size)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            let tick = |frame: u64| (frame * 10_000_000 / u64::from(self.format.fps)) as i64;
            sample.SetSampleTime(tick(index))?;
            sample.SetSampleDuration(tick(index + 1) - tick(index))?;
            self.writer.WriteSample(self.stream, &sample)
        }
    }
    pub fn finish(self) -> Result<()> {
        unsafe { self.writer.Finalize() }
    }
}

#[cfg(test)]
pub struct DecodedMp4 {
    pub width: u32,
    pub height: u32,
    pub frames: usize,
    pub last_ts: i64,
    pub pixels: Vec<[u8; 3]>,
}

#[cfg(test)]
pub fn verify_mp4(path: &Path) -> std::result::Result<DecodedMp4, String> {
    let _session = Session::new()?;
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 1).map_err(|e| e.to_string())?;
        let attrs = attrs.unwrap();
        attrs
            .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
            .map_err(|e| e.to_string())?;
        let reader: IMFSourceReader = MFCreateSourceReaderFromURL(PCWSTR(wide.as_ptr()), &attrs)
            .map_err(|e| e.to_string())?;
        let target = MFCreateMediaType().map_err(|e| e.to_string())?;
        target
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(|e| e.to_string())?;
        target
            .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
            .map_err(|e| e.to_string())?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        reader
            .SetCurrentMediaType(stream, None, &target)
            .map_err(|e| e.to_string())?;
        let mut samples = Vec::new();
        let mut last_ts = 0i64;
        loop {
            let mut flags = 0u32;
            let mut ts = 0i64;
            let mut sample = None;
            reader
                .ReadSample(
                    stream,
                    0,
                    None,
                    Some(&mut flags),
                    Some(&mut ts),
                    Some(&mut sample),
                )
                .map_err(|e| e.to_string())?;
            if let Some(sample) = sample {
                last_ts = ts;
                let buf = sample
                    .ConvertToContiguousBuffer()
                    .map_err(|e| e.to_string())?;
                let mut ptr = ptr::null_mut();
                let mut len = 0u32;
                buf.Lock(&mut ptr, None, Some(&mut len))
                    .map_err(|e| e.to_string())?;
                let bytes = std::slice::from_raw_parts(ptr, len as usize);
                if bytes.len() >= 4 {
                    samples.push([bytes[0], bytes[1], bytes[2]]);
                }
                buf.Unlock().map_err(|e| e.to_string())?;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
        let actual = reader
            .GetCurrentMediaType(stream)
            .map_err(|e| e.to_string())?;
        let size = actual
            .GetUINT64(&MF_MT_FRAME_SIZE)
            .map_err(|e| e.to_string())?;
        let mut width = (size >> 32) as u32;
        let mut height = size as u32;
        let mut aperture = MFVideoArea::default();
        if actual
            .GetBlob(
                &MF_MT_MINIMUM_DISPLAY_APERTURE,
                std::slice::from_raw_parts_mut(
                    (&raw mut aperture).cast::<u8>(),
                    size_of::<MFVideoArea>(),
                ),
                None,
            )
            .is_ok()
            && aperture.Area.cx > 0
            && aperture.Area.cy > 0
        {
            width = aperture.Area.cx as u32;
            height = aperture.Area.cy as u32;
        }
        Ok(DecodedMp4 {
            width,
            height,
            frames: samples.len(),
            last_ts,
            pixels: samples,
        })
    }
}
