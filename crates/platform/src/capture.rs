use smithay_client_toolkit::{
    reexports::protocols_wlr::screencopy::v1::client::{
        zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1},
        zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
    },
    shm::slot::{Buffer, SlotPool},
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, protocol::wl_shm};

use crate::{Event, Platform};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CaptureId(pub(crate) u32);

pub struct Capture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub(crate) struct Pending {
    frame: ZwlrScreencopyFrameV1,
    format: Option<(wl_shm::Format, u32, u32, u32)>,
    pool: Option<SlotPool>,
    buffer: Option<Buffer>,
    inverted: bool,
    copied: bool,
}

pub(crate) struct CaptureData {
    pub(crate) id: CaptureId,
}

pub struct ManagerData;

impl Dispatch<ZwlrScreencopyManagerV1, ManagerData> for Platform {
    fn event(
        _: &mut Platform,
        _: &ZwlrScreencopyManagerV1,
        _: <ZwlrScreencopyManagerV1 as wayland_client::Proxy>::Event,
        _: &ManagerData,
        _: &Connection,
        _: &QueueHandle<Platform>,
    ) {
    }
}

fn supported(format: wl_shm::Format) -> bool {
    matches!(
        format,
        wl_shm::Format::Argb8888
            | wl_shm::Format::Xrgb8888
            | wl_shm::Format::Abgr8888
            | wl_shm::Format::Xbgr8888
    )
}

pub(crate) fn convert(
    format: wl_shm::Format,
    width: u32,
    height: u32,
    stride: u32,
    inverted: bool,
    data: &[u8],
) -> Option<Vec<u8>> {
    let (width, height, stride) = (width as usize, height as usize, stride as usize);
    if data.len() < stride * height || stride < width * 4 {
        return None;
    }
    let swap = matches!(format, wl_shm::Format::Argb8888 | wl_shm::Format::Xrgb8888);
    let opaque = matches!(format, wl_shm::Format::Xrgb8888 | wl_shm::Format::Xbgr8888);
    let mut out = vec![0u8; width * height * 4];
    for y in 0..height {
        let source = if inverted { height - 1 - y } else { y };
        let row = &data[source * stride..source * stride + width * 4];
        let target = &mut out[y * width * 4..(y + 1) * width * 4];
        for (pixel, dst) in row
            .as_chunks::<4>()
            .0
            .iter()
            .zip(target.as_chunks_mut::<4>().0.iter_mut())
        {
            let (r, g, b) = if swap {
                (pixel[2], pixel[1], pixel[0])
            } else {
                (pixel[0], pixel[1], pixel[2])
            };
            let a = if opaque { 255 } else { pixel[3] };
            dst.copy_from_slice(&[r.min(a), g.min(a), b.min(a), a]);
        }
    }
    Some(out)
}

impl Platform {
    pub fn can_capture(&self) -> bool {
        self.screencopy.is_some()
    }

    pub fn capture(
        &mut self,
        output: crate::OutputId,
        region: Option<crate::Rect>,
    ) -> Option<CaptureId> {
        let manager = self.screencopy.as_ref()?;
        let output = self.outputs.get(&output)?;
        let id = CaptureId(self.next_capture);
        self.next_capture += 1;
        let data = CaptureData { id };
        let frame = match region {
            Some(rect) => manager.capture_output_region(
                0,
                output,
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                &self.qh,
                data,
            ),
            None => manager.capture_output(0, output, &self.qh, data),
        };
        self.captures.insert(
            id,
            Pending {
                frame,
                format: None,
                pool: None,
                buffer: None,
                inverted: false,
                copied: false,
            },
        );
        Some(id)
    }

    pub fn take_capture(&mut self, id: CaptureId) -> Option<Capture> {
        self.finished.remove(&id)
    }

    fn capture_copy(&mut self, id: CaptureId) {
        let Some(pending) = self.captures.get_mut(&id) else {
            return;
        };
        if pending.copied {
            return;
        }
        let Some((format, width, height, stride)) = pending.format else {
            return;
        };
        let len = (stride * height) as usize;
        let mut pool = match SlotPool::new(len, &self.shm) {
            Ok(pool) => pool,
            Err(err) => {
                log::warn!("capture pool: {err}");
                self.capture_failed(id);
                return;
            }
        };
        let buffer = match pool.create_buffer(width as i32, height as i32, stride as i32, format) {
            Ok((buffer, _)) => buffer,
            Err(err) => {
                log::warn!("capture buffer: {err}");
                self.capture_failed(id);
                return;
            }
        };
        pending.frame.copy(buffer.wl_buffer());
        pending.pool = Some(pool);
        pending.buffer = Some(buffer);
        pending.copied = true;
    }

    fn capture_failed(&mut self, id: CaptureId) {
        if let Some(pending) = self.captures.remove(&id) {
            pending.frame.destroy();
        }
        self.events.push(Event::CaptureFailed(id));
    }

    fn capture_ready(&mut self, id: CaptureId) {
        let Some(mut pending) = self.captures.remove(&id) else {
            return;
        };
        pending.frame.destroy();
        let pixels = match (
            pending.format,
            pending.buffer.as_ref(),
            pending.pool.as_mut(),
        ) {
            (Some((format, width, height, stride)), Some(buffer), Some(pool)) => buffer
                .canvas(pool)
                .and_then(|data| convert(format, width, height, stride, pending.inverted, data))
                .map(|pixels| Capture {
                    width,
                    height,
                    pixels,
                }),
            _ => None,
        };
        match pixels {
            Some(capture) => {
                self.finished.insert(id, capture);
                self.events.push(Event::Captured(id));
            }
            None => self.events.push(Event::CaptureFailed(id)),
        }
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, CaptureData> for Platform {
    fn event(
        state: &mut Platform,
        _: &ZwlrScreencopyFrameV1,
        event: zwlr_screencopy_frame_v1::Event,
        data: &CaptureData,
        _: &Connection,
        _: &QueueHandle<Platform>,
    ) {
        let id = data.id;
        match event {
            zwlr_screencopy_frame_v1::Event::Buffer {
                format: WEnum::Value(format),
                width,
                height,
                stride,
            } => {
                if let Some(pending) = state.captures.get_mut(&id)
                    && supported(format)
                    && pending.format.is_none()
                {
                    pending.format = Some((format, width, height, stride));
                    if pending.frame.version() < 3 {
                        state.capture_copy(id);
                    }
                }
            }
            zwlr_screencopy_frame_v1::Event::BufferDone => {
                if state
                    .captures
                    .get(&id)
                    .is_some_and(|pending| pending.format.is_some())
                {
                    state.capture_copy(id);
                } else {
                    state.capture_failed(id);
                }
            }
            zwlr_screencopy_frame_v1::Event::Flags { flags } => {
                if let Some(pending) = state.captures.get_mut(&id) {
                    pending.inverted = matches!(
                        flags,
                        WEnum::Value(flags) if flags.contains(zwlr_screencopy_frame_v1::Flags::YInvert)
                    );
                }
            }
            zwlr_screencopy_frame_v1::Event::Ready { .. } => state.capture_ready(id),
            zwlr_screencopy_frame_v1::Event::Failed => state.capture_failed(id),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xrgb_is_swapped_and_opaque() {
        let data = [10, 20, 30, 0, 40, 50, 60, 0];
        let out = convert(wl_shm::Format::Xrgb8888, 2, 1, 8, false, &data);
        assert_eq!(out, Some(vec![30, 20, 10, 255, 60, 50, 40, 255]));
    }

    #[test]
    fn inverted_rows_flip_and_short_data_fails() {
        let data = [1, 1, 1, 255, 2, 2, 2, 255];
        let out = convert(wl_shm::Format::Abgr8888, 1, 2, 4, true, &data);
        assert_eq!(out, Some(vec![2, 2, 2, 255, 1, 1, 1, 255]));
        assert_eq!(
            convert(wl_shm::Format::Abgr8888, 2, 2, 8, false, &data),
            None
        );
    }
}
