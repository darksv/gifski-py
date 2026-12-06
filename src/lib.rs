use std::thread::JoinHandle;

use pyo3::exceptions::{PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes};

// unsendable: the collector and the channel are used from the thread that made them
#[pyclass(unsendable, module = "gifski")]
struct Handle {
    handle: Option<JoinHandle<Result<Box<[u8]>, ()>>>,
    collector: Option<::gifski::Collector>,
    width: u32,
    height: u32,
    pts: f64,
    frames: usize,
}

fn check_quality(name: &str, value: u8) -> PyResult<u8> {
    if (1..=100).contains(&value) {
        Ok(value)
    } else {
        Err(PyValueError::new_err(format!(
            "{name} must be 1-100, got {value}"
        )))
    }
}

/// A new encoder of `width` x `height` frames. `quality` (1-100) is the quality of the colours, `fast` encodes
/// faster at a lower quality; `lossy_quality` and `motion_quality` (1-100, default: `quality`) allow lossy
/// compression and lower the quality of moving parts - both make the file smaller. None when gifski refuses the
/// settings (e.g. a too large size).
#[pyfunction]
#[pyo3(signature = (width, height, quality = 100, fast = false, lossy_quality = None, motion_quality = None))]
#[allow(deprecated)] // gifski's setters of the extra settings, "will be in Settings eventually"
fn new_encoder(
    width: u32,
    height: u32,
    quality: u8,
    fast: bool,
    lossy_quality: Option<u8>,
    motion_quality: Option<u8>,
) -> PyResult<Option<Handle>> {
    let settings = ::gifski::Settings {
        width: Some(width),
        height: Some(height),
        quality: check_quality("quality", quality)?,
        repeat: ::gifski::Repeat::Infinite,
        fast,
    };

    let Ok((collector, mut writer)) = ::gifski::new(settings) else {
        return Ok(None);
    };
    if let Some(value) = lossy_quality {
        writer.set_lossy_quality(check_quality("lossy_quality", value)?);
    }
    if let Some(value) = motion_quality {
        writer.set_motion_quality(check_quality("motion_quality", value)?);
    }
    let handle = std::thread::spawn(move || -> Result<_, ()> {
        let mut reporter = ::gifski::progress::NoProgress {};
        let mut encoded = Vec::new();
        writer.write(&mut encoded, &mut reporter).map_err(|_| ())?;
        Ok(encoded.into_boxed_slice())
    });

    Ok(Some(Handle {
        handle: Some(handle),
        collector: Some(collector),
        width,
        height,
        pts: 0.0,
        frames: 0,
    }))
}

fn already_finished() -> PyErr {
    PyRuntimeError::new_err("the encoder was already finished")
}

/// The GIF the encoding thread made; an error when it failed (or panicked).
fn take_result(py: Python<'_>, handle: &mut Handle, wait: bool) -> PyResult<Py<PyAny>> {
    let thread = handle
        .handle
        .take()
        .ok_or_else(|| PyRuntimeError::new_err("the result was already taken"))?;
    let result = if wait {
        py.detach(move || thread.join())
    } else {
        thread.join()
    };
    match result {
        Ok(Ok(gif)) => Ok(PyBytes::new(py, &gif).into_any().unbind()),
        _ => Err(PyRuntimeError::new_err("encoding failed")),
    }
}

#[pyfunction]
fn add_frame(handle: &mut Handle, data: &Bound<'_, PyBytes>, duration: f64) -> PyResult<()> {
    let data = data.as_bytes();
    let (width, height) = (handle.width as usize, handle.height as usize);
    if data.len() != width * height * 4 {
        return Err(PyValueError::new_err(format!(
            "a {width}x{height} frame takes {} bytes, got {}",
            width * height * 4,
            data.len()
        )));
    }
    if !(duration.is_finite() && duration >= 0.0) {
        return Err(PyValueError::new_err(format!(
            "duration must be a number of seconds >= 0, got {duration}"
        )));
    }
    let collector = handle.collector.as_mut().ok_or_else(already_finished)?;

    let image = data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[r, g, b, a]| rgb::RGBA8::new(r, g, b, a))
        .collect();
    let img = imgref::ImgVec::new(image, width, height);
    collector
        .add_frame_rgba(handle.frames, img, handle.pts)
        .map_err(|e| PyRuntimeError::new_err(format!("encoding failed: {e}")))?;
    handle.pts += duration;
    handle.frames += 1;
    Ok(())
}

#[pyfunction]
fn finish(handle: &mut Handle) -> PyResult<()> {
    handle.collector.take().ok_or_else(already_finished)?;
    Ok(())
}

#[pyfunction]
fn get_result(py: Python<'_>, handle: &mut Handle) -> PyResult<Py<PyAny>> {
    if handle
        .handle
        .as_ref()
        .is_some_and(|thread| !thread.is_finished())
    {
        return Ok(PyBool::new(py, false).to_owned().into_any().unbind());
    }
    take_result(py, handle, false)
}

/// The encoded GIF, waiting for it (after `finish`) without holding the GIL - instead of polling `get_result`.
#[pyfunction]
fn wait_result(py: Python<'_>, handle: &mut Handle) -> PyResult<Py<PyAny>> {
    // the encoder waits for frames until `finish`: waiting for it before would never end
    if handle.collector.is_some() && handle.handle.is_some() {
        return Err(PyRuntimeError::new_err("the encoder is not finished"));
    }
    take_result(py, handle, true)
}

#[pymodule(name = "gifski")]
fn gifski_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Handle>()?;
    m.add_function(wrap_pyfunction!(new_encoder, m)?)?;
    m.add_function(wrap_pyfunction!(add_frame, m)?)?;
    m.add_function(wrap_pyfunction!(finish, m)?)?;
    m.add_function(wrap_pyfunction!(get_result, m)?)?;
    m.add_function(wrap_pyfunction!(wait_result, m)?)?;
    Ok(())
}
