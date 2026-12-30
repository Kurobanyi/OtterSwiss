use super::*;
use std::fs;
use std::time::{Instant, SystemTime};

#[test]
fn cuota_global_sin_desbordamiento() {
    assert_eq!(reserve_bytes(8, 2, 10).unwrap(), 10);
    assert!(reserve_bytes(9, 2, 10).is_err());
    assert!(reserve_bytes(u64::MAX, 1, u64::MAX).is_err());
}

#[test]
fn dos_archivos_comparten_cuota_y_no_se_publican_si_falla_el_crc() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    // RAR5 sin compresión con a.txt ("one") y b.txt ("two").
    let mut bytes = STANDARD.decode("UmFyIRoHAQAzkrXlCgEFBgAFAQGAgACgDR3XIgIDC4MABIMAoEDxhmx6gAAABWEudHh0CgMCWbxyMT+X3QFvbmWc9XERIgIDC4MABIMAoEBmisoRgAAABWIudHh0CgMCEuRyMT+X3QF0d28dd1ZRAwUEAA==").unwrap();
    let root = std::env::temp_dir().join(format!(
        "rar-test-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let input = root.join("pair.rar");
    let dest = root.join("out");
    fs::write(&input, &bytes).unwrap();
    let run =
        |quota| extract_with_workers(&input, &dest, None, quota, &AtomicBool::new(false), None, 2);
    assert!(run(5).is_err());
    assert!(!dest.exists());
    assert_eq!(run(6).unwrap(), 6);
    for (name, value) in [("a.txt", "one"), ("b.txt", "two")] {
        let path = dest.join(name);
        assert_eq!(fs::read_to_string(&path).unwrap(), value);
        fs::remove_file(path).unwrap();
    }
    fs::remove_dir(&dest).unwrap();
    let pos = bytes.windows(3).position(|w| w == b"two").unwrap();
    bytes[pos] ^= 1;
    fs::write(&input, bytes).unwrap();
    assert!(run(6).is_err());
    assert!(!dest.exists());
    fs::remove_file(input).unwrap();
    fs::remove_dir(root).unwrap();
}

#[test]
fn clasifica_errores_de_contrasena_en_apertura_y_rar3_crc() {
    use crate::core::error::ErrorKind;

    assert_eq!(
        classify_open_error("Cabeceras cifradas (-hp): pase -p<contraseña>", false).kind(),
        ErrorKind::PasswordRequired
    );
    assert_eq!(
        classify_open_error(
            "Cabeceras cifradas RAR3/4 (-hp): pase -p<contraseña>",
            false
        )
        .kind(),
        ErrorKind::PasswordRequired
    );
    assert_eq!(
        classify_open_error("contraseña incorrecta para cabeceras (-hp)", true).kind(),
        ErrorKind::InvalidPassword
    );
    assert_eq!(
        classify_open_error("CRC16 de cabecera RAR3/4 inválido en offset 0x20", true).kind(),
        ErrorKind::InvalidPassword
    );
    assert_eq!(
        classify_extract_error("CRC o tamaño inválido en 'secreto.txt'", true, true).kind(),
        ErrorKind::InvalidPassword
    );
    assert_eq!(
        classify_extract_error("CRC o tamaño inválido en 'normal.txt'", false, false).kind(),
        ErrorKind::Archive
    );
    // ERR-35: una entrada sin cifrar corrupta dentro de un RAR mixto con contraseña no debe clasificarse como InvalidPassword.
    assert_eq!(
        classify_extract_error("CRC o tamaño inválido en 'normal.txt'", false, true).kind(),
        ErrorKind::Archive
    );
}

#[test]
fn rar_mixto_no_pide_contrasena_si_falla_crc_en_entrada_sin_cifrar() {
    use crate::core::error::ErrorKind;
    use base64::{Engine, engine::general_purpose::STANDARD};

    // RAR3 mixto:
    // 0) secreto.txt (32 B, cifrado AES-128-CBC con clave "rar3clave" y CRC válido)
    // 1) abierto.txt (24 B, sin cifrar, primer byte alterado para forzar fallo de CRC32)
    let bytes = STANDARD
        .decode("UmFyIRoHAM+QcwAADQAAAAAAAAAmznQEhDMAIAAAACAAAAAC1noOCAAAAAAdMAsAAAAAAHNlY3JldG8udHh0d3d3d3d3d3c2tJfOGAg83Kc/9t5hTklF50+k1Mv+WH6p4ZB8jxFFe4ZFdACAKwAYAAAAGAAAAAJun137AAAAAB0wCwAAAAAAYWJpZXJ0by50eHS6bnRyYWRhIGFiaWVydGEgY29ycnVwdGEEsHsAAAcA")
        .unwrap();

    let root = std::env::temp_dir().join(format!(
        "rar-mixed-err35-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let input = root.join("mixed.rar");
    let dest = root.join("out");
    fs::write(&input, &bytes).unwrap();

    let err_no_pwd =
        extract_with_workers(&input, &dest, None, 1024, &AtomicBool::new(false), None, 2)
            .unwrap_err();
    assert_eq!(err_no_pwd.kind(), ErrorKind::PasswordRequired);
    assert!(!dest.exists());

    // Con workers = 1 se evalúa primero secreto.txt (cifrado) y una clave mala se clasifica como InvalidPassword.
    let err_bad_pwd = extract_with_workers(
        &input,
        &dest,
        Some("incorrecta"),
        1024,
        &AtomicBool::new(false),
        None,
        1,
    )
    .unwrap_err();
    assert_eq!(err_bad_pwd.kind(), ErrorKind::InvalidPassword);
    assert!(!dest.exists());

    // Con la clave válida de secreto.txt, el fallo de CRC ocurre en abierto.txt (sin cifrar) → Archive, no InvalidPassword.
    for workers in [1, 2] {
        let err_corrupt_plain = extract_with_workers(
            &input,
            &dest,
            Some("rar3clave"),
            1024,
            &AtomicBool::new(false),
            None,
            workers,
        )
        .unwrap_err();
        assert_eq!(err_corrupt_plain.kind(), ErrorKind::Archive);
        assert!(!dest.exists());
    }

    fs::remove_file(input).unwrap();
    fs::remove_dir(root).unwrap();
}

#[test]
#[ignore = "Requiere los datos locales de scripts/bench-rar.py"]
#[allow(
    clippy::print_stdout,
    reason = "scripts/bench-rar.py captura las muestras del benchmark"
)]
fn benchmark_rar() {
    let root = Path::new("target/rar-perf").canonicalize().unwrap();
    let cancel = AtomicBool::new(false);
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let work = root.join(format!("run-{stamp}"));
    fs::create_dir(&work).unwrap();
    let dest = work.join("out");
    let total = 256 << 20;
    for case in ["multi", "solid"] {
        let path = root.join(format!("{case}.rar"));
        let configs: &[usize] = if case == "multi" {
            &[1, 4, 6, 8, 12]
        } else {
            &[1, 8]
        };
        for action in ["verify", "extract"] {
            for round in 0..=5 {
                for offset in 0..configs.len() {
                    let workers = configs[(round + offset) % configs.len()];
                    let progress = Arc::new(Mutex::new(ArchiveProgress::default()));
                    let start = Instant::now();
                    let bytes = if action == "verify" {
                        let archive = RarArchive::open(&path, None).unwrap();
                        archive
                            .extract_parallel(workers, || |_: RarEvent<'_>| Ok(false), |msg| msg)
                            .unwrap()
                    } else {
                        extract_with_workers(
                            &path,
                            &dest,
                            None,
                            total,
                            &cancel,
                            Some(&progress),
                            workers,
                        )
                        .unwrap()
                    };
                    let elapsed = start.elapsed().as_secs_f64() * 1000.;
                    assert_eq!(bytes, total);
                    if action == "extract" {
                        let p = progress.lock().unwrap();
                        assert!(p.finished);
                        assert_eq!((p.files_done, p.bytes_processed), (32, total));
                        assert_eq!(fs::read_dir(&dest).unwrap().count(), 32);
                        for i in 0..32 {
                            let name = format!("f{i:02}.bin");
                            let file = dest.join(&name);
                            assert!(
                                fs::read(&file).unwrap()
                                    == fs::read(root.join("src").join(name)).unwrap()
                            );
                            fs::remove_file(file).unwrap();
                        }
                        fs::remove_dir(&dest).unwrap();
                    }
                    println!("RAR {case} {action} {round} {workers} {elapsed:.2}");
                }
            }
        }
        assert!(extract_with_workers(&path, &dest, None, 65536, &cancel, None, 8).is_err());
        assert!(matches!(
            extract_with_workers(&path, &dest, None, total, &AtomicBool::new(true), None, 8),
            Err(CoreError::Cancelled)
        ));
        assert_eq!(fs::read_dir(&work).unwrap().count(), 0);
    }
    fs::remove_dir(work).unwrap();
}
