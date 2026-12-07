//! Extractor de pistas de audio hacia FLAC usando `symphonia` + `hound` con respaldo PCM de `libmpv-2.dll` y
//! codificación final mediante `flacx`.

use std::fs::{self, File, OpenOptions};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use hound::{SampleFormat, WavSpec, WavWriter};
use symphonia::core::audio::{AudioBufferRef, SampleBuffer};
use symphonia::core::codecs::{CODEC_TYPE_NULL, CodecParameters, Decoder, DecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

use crate::core::player::mpv_ffi::{MpvEvent, MpvLibrary};

struct SymphoniaAudio {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    params: CodecParameters,
    spec: WavSpec,
}

struct SliceWindow {
    t0: f64,
    start: f64,
    end: f64,
    sr: f64,
    ch: usize,
}

pub fn unique_flac_path(source_video: &Path) -> Result<PathBuf, String> {
    let parent = source_video.parent().unwrap_or_else(|| Path::new("."));
    let stem = source_video
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("audio_extraido");

    let base = parent.join(format!("{stem}.flac"));
    if !base.exists() {
        return Ok(base);
    }

    for idx in 1..1000 {
        let candidate = parent.join(format!("{stem} ({idx}).flac"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err("No se encontró un nombre disponible para el archivo FLAC".into())
}

pub fn extract_audio_range(
    input: &Path,
    flac_out: &Path,
    start: f64,
    end: f64,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let start_clamped = start.max(0.0);
    let end_clamped = end.max(start_clamped + 0.1);
    let wav_tmp = build_temp_wav_path();

    let wav_res = match extract_with_symphonia(input, &wav_tmp, start_clamped, end_clamped, cancel)
    {
        Ok(()) => Ok(()),
        Err(ref e) if e == "UNSUPPORTED_CODEC" => {
            let _ = fs::remove_file(&wav_tmp);
            extract_with_mpv_pcm(input, &wav_tmp, start_clamped, end_clamped, cancel)
        }
        Err(e) => Err(e),
    };

    if let Err(e) = wav_res {
        let _ = fs::remove_file(&wav_tmp);
        return Err(e);
    }

    if cancel.load(Ordering::Relaxed) {
        let _ = fs::remove_file(&wav_tmp);
        return Err("Extracción cancelada".into());
    }

    let encode_res = flacx::builtin::encode_file(&wav_tmp, flac_out).map_err(|e| e.to_string());
    let _ = fs::remove_file(&wav_tmp);
    match encode_res {
        Ok(_) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(flac_out);
            Err(e)
        }
    }
}

fn build_temp_wav_path() -> PathBuf {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "otterswiss_extract_{}_{millis}.wav",
        std::process::id()
    ))
}

fn extract_with_symphonia(
    input: &Path,
    wav_out: &Path,
    start: f64,
    end: f64,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut audio = open_symphonia_audio(input)?;
    let f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(wav_out)
        .map_err(|e| e.to_string())?;
    let mut wav = WavWriter::new(BufWriter::new(f), audio.spec).map_err(|e| e.to_string())?;

    if start > 0.0 {
        let _ = audio.format.seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time: Time::new(start as u64, start.fract()),
                track_id: Some(audio.track_id),
            },
        );
        audio.decoder.reset();
    }

    decode_symphonia_packets(&mut audio, &mut wav, start, end, cancel)?;
    wav.finalize().map_err(|e| e.to_string())
}

fn open_symphonia_audio(input: &Path) -> Result<SymphoniaAudio, String> {
    let ext = input
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    if !matches!(ext.as_str(), "mp4" | "m4v" | "mov" | "mkv" | "webm") {
        return Err("UNSUPPORTED_CODEC".into());
    }

    let file = File::open(input).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(&ext);

    let format = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|_| "UNSUPPORTED_CODEC".to_string())?
        .format;

    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "El archivo no contiene pista de audio".to_string())?;

    let (track_id, params) = (track.id, track.codec_params.clone());
    let decoder = symphonia::default::get_codecs()
        .make(&params, &DecoderOptions::default())
        .map_err(|_| "UNSUPPORTED_CODEC".to_string())?;

    let channels = params
        .channels
        .ok_or_else(|| "UNSUPPORTED_CODEC".to_string())?
        .count() as u16;
    let sample_rate = params
        .sample_rate
        .ok_or_else(|| "UNSUPPORTED_CODEC".to_string())?;

    Ok(SymphoniaAudio {
        format,
        decoder,
        track_id,
        params,
        spec: WavSpec {
            channels,
            sample_rate,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        },
    })
}

fn decode_symphonia_packets(
    audio: &mut SymphoniaAudio,
    wav: &mut WavWriter<BufWriter<File>>,
    start: f64,
    end: f64,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut sample_buf: Option<SampleBuffer<i16>> = None;
    let sr = audio.spec.sample_rate as f64;
    let ch = audio.spec.channels as usize;

    while !cancel.load(Ordering::Relaxed) {
        let pkt = match audio.format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(_)) => break,
            Err(e) => return Err(e.to_string()),
        };

        if pkt.track_id() != audio.track_id {
            continue;
        }

        let decoded = match audio.decoder.decode(&pkt) {
            Ok(d) => d,
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.to_string()),
        };

        let t0 = audio
            .params
            .time_base
            .map(|tb| {
                let t = tb.calc_time(pkt.ts());
                t.seconds as f64 + t.frac
            })
            .unwrap_or(0.0);

        let frames = decoded.frames();
        if t0 + (frames as f64 / sr) <= start {
            continue;
        }
        if t0 >= end {
            break;
        }

        let win = SliceWindow {
            t0,
            start,
            end,
            sr,
            ch,
        };
        write_decoded_slice(&mut sample_buf, decoded, wav, &win)?;
    }

    Ok(())
}

fn write_decoded_slice(
    sample_buf: &mut Option<SampleBuffer<i16>>,
    decoded: AudioBufferRef<'_>,
    wav: &mut WavWriter<BufWriter<File>>,
    win: &SliceWindow,
) -> Result<(), String> {
    let frames = decoded.frames();
    let needed = decoded.capacity() * decoded.spec().channels.count();
    if sample_buf.as_ref().is_none_or(|b| b.capacity() < needed) {
        *sample_buf = Some(SampleBuffer::new(
            decoded.capacity() as u64,
            *decoded.spec(),
        ));
    }

    if let Some(buf) = sample_buf.as_mut() {
        buf.copy_interleaved_ref(decoded);
        let skip = (((win.start - win.t0).max(0.0) * win.sr) as usize).min(frames);
        let keep = (((win.end - win.t0) * win.sr) as usize)
            .min(frames)
            .max(skip);
        for &sample in &buf.samples()[skip * win.ch..keep * win.ch] {
            wav.write_sample(sample).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn extract_with_mpv_pcm(
    input: &Path,
    wav_out: &Path,
    start: f64,
    end: f64,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let lib = MpvLibrary::load_from_app_dir()?;
    let wav_str = wav_out.to_string_lossy().into_owned();
    let start_str = format!("{start:.3}");
    let end_str = format!("{end:.3}");

    let mpv = lib.create_with_options(&[
        ("vo", "null"),
        ("vid", "no"),
        ("ao", "pcm"),
        ("ao-pcm-waveheader", "yes"),
        ("ao-pcm-file", &wav_str),
        ("audio-format", "s16"),
        ("audio-channels", "stereo"),
        ("start", &start_str),
        ("end", &end_str),
        ("ytdl", "no"),
        ("load-scripts", "no"),
    ])?;

    let input_str = input.to_string_lossy().into_owned();
    mpv.command(&["loadfile", &input_str])?;

    while !cancel.load(Ordering::Relaxed) {
        match mpv.wait_event(0.2) {
            MpvEvent::EndFile(Some(e)) => return Err(e),
            MpvEvent::EndFile(None) | MpvEvent::Shutdown => return Ok(()),
            _ => {}
        }
    }
    Err("Extracción cancelada".into())
}
