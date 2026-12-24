//! Imagem do usuário para um periférico (REF-066): validação, conversão e
//! cópias guardadas.
//!
//! O arquivo escolhido nunca é alterado nem servido à interface. Só a cópia
//! produzida aqui é guardada: reduzida, já na orientação certa e sem metadados.

use std::{
    collections::HashSet,
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use alloy_core::{CommandError, ErrorCode, settings::DevicePictureRefusal as Refusal};

use image::{
    DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits,
    codecs::{jpeg::JpegEncoder, png::PngEncoder},
    imageops::FilterType,
    metadata::Orientation,
};

/// Tamanho máximo do arquivo escolhido.
pub const FILE_LIMIT: usize = 20 * 1024 * 1024;
/// Área máxima, conferida antes de decodificar.
const PIXEL_LIMIT: u64 = 64_000_000;
/// Maior lado da cópia.
const SIDE: u32 = 2048;
/// Memória da imagem aberta: 64 megapixels em RGBA de 8 bits. Com 16 bits por
/// canal, a área aceita cai pela metade.
const DECODED_LIMIT: u64 = PIXEL_LIMIT * 4;
const JPEG_QUALITY: u8 = 90;

/// Cópia pronta para guardar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
}

/// Valida o arquivo pelo conteúdo e produz a cópia do Alloy.
pub fn convert(file: &[u8]) -> Result<Picture, Refusal> {
    if file.len() > FILE_LIMIT {
        return Err(Refusal::TooLarge);
    }
    let format = image::guess_format(file).map_err(|_| Refusal::Format)?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return Err(Refusal::Format);
    }
    if format == ImageFormat::Jpeg && !complete_jpeg(file) {
        return Err(Refusal::Unreadable);
    }
    let mut reader = ImageReader::with_format(Cursor::new(file), format);
    let mut limits = Limits::default();
    limits.max_alloc = Some(DECODED_LIMIT);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| Refusal::Unreadable)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > PIXEL_LIMIT || decoder.total_bytes() > DECODED_LIMIT {
        return Err(Refusal::TooLarge);
    }
    // EXIF ilegível não impede o uso da imagem.
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    // Sem o perfil, as cores de uma foto Display P3 mudariam. O decodificador
    // já entrega RGB: um perfil CMYK ou em cinza não descreve mais os pixels.
    let profile = decoder
        .icc_profile()
        .ok()
        .flatten()
        .filter(|profile| profile.get(16..20) == Some(b"RGB "));
    let decoded = DynamicImage::from_decoder(decoder).map_err(|_| Refusal::Unreadable)?;

    // Reduz antes de girar: a cópia girada fica pequena.
    let mut picture = reduce(eight_bits(decoded));
    picture.apply_orientation(orientation);
    encode(&picture, profile)
}

/// O decodificador completa com cinza um JPEG cortado, em vez de recusá-lo. Um
/// arquivo inteiro tem o marcador de fim depois do início dos pixels; antes
/// deles, os segmentos são saltados, porque o EXIF pode trazer uma miniatura.
fn complete_jpeg(file: &[u8]) -> bool {
    let mut at = 2;
    while let Some([0xff, marker]) = file.get(at..at + 2) {
        match marker {
            // Preenchimento permitido antes de um marcador.
            0xff => at += 1,
            0xda => return file[at..].windows(2).any(|pair| pair == [0xff, 0xd9]),
            _ => {
                let Some(length) = file.get(at + 2..at + 4) else {
                    return false;
                };
                at += 2 + usize::from(u16::from_be_bytes([length[0], length[1]]));
            }
        }
    }
    false
}

/// RGBA só quando há transparência de fato.
fn eight_bits(image: DynamicImage) -> DynamicImage {
    if !image.color().has_alpha() {
        return DynamicImage::ImageRgb8(image.into_rgb8());
    }
    let pixels = image.into_rgba8();
    if pixels.pixels().all(|pixel| pixel.0[3] == u8::MAX) {
        DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(pixels).into_rgb8())
    } else {
        DynamicImage::ImageRgba8(pixels)
    }
}

fn reduce(image: DynamicImage) -> DynamicImage {
    let side = image.width().max(image.height());
    if side <= SIDE {
        image
    } else if side >= SIDE * 2 {
        // Média das áreas, sem a cópia intermediária em ponto flutuante.
        image.thumbnail(SIDE, SIDE)
    } else {
        image.resize(SIDE, SIDE, FilterType::CatmullRom)
    }
}

fn encode(image: &DynamicImage, profile: Option<Vec<u8>>) -> Result<Picture, Refusal> {
    fn write(
        mut encoder: impl ImageEncoder,
        image: &DynamicImage,
        profile: Option<Vec<u8>>,
    ) -> Result<(), Refusal> {
        if let Some(profile) = profile {
            let _ = encoder.set_icc_profile(profile);
        }
        image
            .write_with_encoder(encoder)
            .map_err(|_| Refusal::Unreadable)
    }
    let mut bytes = Vec::new();
    let mime = if image.color().has_alpha() {
        write(PngEncoder::new(&mut bytes), image, profile)?;
        "image/png"
    } else {
        let encoder = JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY);
        write(encoder, image, profile)?;
        "image/jpeg"
    };
    Ok(Picture { bytes, mime })
}

/// Tipos das cópias e a extensão de cada um no disco.
const KINDS: [(&str, &str); 2] = [("jpg", "image/jpeg"), ("png", "image/png")];

/// Imagem já convertida que ainda não foi confirmada.
struct Draft {
    id: String,
    name: String,
    picture: Picture,
}

#[derive(Default)]
struct Import {
    /// Muda a cada importação ou descarte: o resultado de uma antiga não vale.
    turn: u64,
    draft: Option<Draft>,
}

/// Cópias confirmadas no disco e o rascunho, que fica só na memória: cancelar
/// não deixa arquivo.
pub struct DeviceImages {
    directory: Option<PathBuf>,
    import: Mutex<Import>,
}

impl DeviceImages {
    pub fn new(data: Option<&Path>) -> Self {
        Self {
            directory: data.map(|data| data.join("device-images")),
            import: Mutex::default(),
        }
    }

    fn import(&self) -> MutexGuard<'_, Import> {
        self.import.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Começa uma importação. O rascunho anterior vale até a nova dar certo.
    pub fn begin(&self) -> u64 {
        let mut import = self.import();
        import.turn += 1;
        import.turn
    }

    pub fn is_current(&self, turn: u64) -> bool {
        self.import().turn == turn
    }

    /// Publica o rascunho, se a importação não foi interrompida.
    pub fn finish(&self, turn: u64, name: String, picture: Picture) -> Option<String> {
        let mut import = self.import();
        if import.turn != turn {
            return None;
        }
        let id = uuid::Uuid::new_v4().to_string();
        import.draft = Some(Draft {
            id: id.clone(),
            name,
            picture,
        });
        Some(id)
    }

    /// Descarta o rascunho e interrompe a importação em andamento.
    pub fn discard(&self) {
        let mut import = self.import();
        import.turn += 1;
        import.draft = None;
    }

    /// Grava o rascunho no disco e devolve o nome do arquivo escolhido.
    pub fn keep(&self, id: &str) -> Result<String, CommandError> {
        let import = self.import();
        let draft = import
            .draft
            .as_ref()
            .filter(|draft| draft.id == id)
            .ok_or(ErrorCode::InvalidValue)?;
        self.write(draft).map_err(|_| ErrorCode::StorageFailure)?;
        Ok(draft.name.clone())
    }

    fn write(&self, draft: &Draft) -> std::io::Result<()> {
        let directory = self
            .directory
            .as_deref()
            .ok_or(std::io::ErrorKind::NotFound)?;
        fs::create_dir_all(directory)?;
        let extension = KINDS
            .iter()
            .find(|(_, mime)| *mime == draft.picture.mime)
            .map(|(extension, _)| extension)
            .ok_or(std::io::ErrorKind::InvalidData)?;
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        file.write_all(&draft.picture.bytes)?;
        file.as_file().sync_all()?;
        file.persist(directory.join(format!("{}.{extension}", draft.id)))?;
        fs::File::open(directory)?.sync_all()
    }

    /// Imagem de um endereço interno. Só aceita um identificador canônico: um
    /// caminho nunca chega ao sistema de arquivos.
    pub fn serve(&self, id: &str) -> Option<Picture> {
        if uuid::Uuid::try_parse(id).ok()?.to_string() != id {
            return None;
        }
        if let Some(draft) = self.import().draft.as_ref().filter(|draft| draft.id == id) {
            return Some(draft.picture.clone());
        }
        let directory = self.directory.as_deref()?;
        KINDS.iter().find_map(|(extension, mime)| {
            let bytes = fs::read(directory.join(format!("{id}.{extension}"))).ok()?;
            Some(Picture { bytes, mime })
        })
    }

    /// Apaga do diretório o que nenhuma preferência usa. Uma falha deixa o
    /// arquivo para a próxima vez.
    pub fn sweep(&self, used: &HashSet<String>) {
        let Some(entries) = self
            .directory
            .as_deref()
            .and_then(|path| fs::read_dir(path).ok())
        else {
            return;
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            let kept = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .is_some_and(|stem| used.contains(stem));
            if !kept {
                let _ = fs::remove_file(path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba, RgbaImage, codecs::webp::WebPEncoder};

    /// Vermelho à esquerda, azul à direita; o canto superior esquerdo é verde.
    fn photo(width: u32, height: u32) -> RgbImage {
        RgbImage::from_fn(width, height, |x, y| {
            if x < width / 4 && y < height / 4 {
                Rgb([0, 255, 0])
            } else if x < width / 2 {
                Rgb([255, 0, 0])
            } else {
                Rgb([0, 0, 255])
            }
        })
    }

    fn file(image: &DynamicImage, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    fn open(picture: &Picture) -> DynamicImage {
        image::load_from_memory(&picture.bytes).unwrap()
    }

    fn exif(orientation: u8) -> Vec<u8> {
        let mut data = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
        data.extend([orientation, 0, 0, 0, 0, 0, 0, 0]);
        data.extend(b"LOCAL-SECRETO");
        data
    }

    #[test]
    fn the_three_formats_are_recognized_by_content() {
        let image = DynamicImage::ImageRgb8(photo(64, 40));
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
            let picture = convert(&file(&image, format)).unwrap();
            assert_eq!(picture.mime, "image/jpeg", "{format:?}");
            let copy = open(&picture);
            assert_eq!((copy.width(), copy.height()), (64, 40), "{format:?}");
        }
        for other in [
            &b"GIF89a\x01\0\x01\0\0\0\0;"[..],
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
            b"BM\0\0\0\0",
            b"texto",
            b"",
        ] {
            assert_eq!(convert(other), Err(Refusal::Format));
        }
    }

    #[test]
    fn transparency_is_kept_and_an_opaque_alpha_is_dropped() {
        let mut image = RgbaImage::from_pixel(32, 32, Rgba([200, 10, 10, 255]));
        let opaque = file(&image.clone().into(), ImageFormat::Png);
        assert_eq!(convert(&opaque).unwrap().mime, "image/jpeg");
        image.put_pixel(3, 4, Rgba([1, 2, 3, 0]));
        for format in [ImageFormat::Png, ImageFormat::WebP] {
            let picture = convert(&file(&image.clone().into(), format)).unwrap();
            assert_eq!(picture.mime, "image/png");
            assert_eq!(open(&picture).into_rgba8().get_pixel(3, 4).0[3], 0);
        }
    }

    #[test]
    fn the_eight_orientations_are_applied_and_the_metadata_removed() {
        let source = photo(64, 32);
        for value in 1..=8 {
            let mut bytes = Vec::new();
            let mut encoder = JpegEncoder::new_with_quality(&mut bytes, 100);
            encoder.set_exif_metadata(exif(value)).unwrap();
            source.write_with_encoder(encoder).unwrap();
            assert!(bytes.windows(13).any(|part| part == b"LOCAL-SECRETO"));

            let picture = convert(&bytes).unwrap();
            assert!(!picture.bytes.windows(4).any(|part| part == b"Exif"));
            assert!(
                !picture
                    .bytes
                    .windows(13)
                    .any(|part| part == b"LOCAL-SECRETO")
            );
            let copy = open(&picture).into_rgb8();
            let size = if value < 5 { (64, 32) } else { (32, 64) };
            assert_eq!(copy.dimensions(), size, "orientação {value}");
            // Onde o canto verde fica depois de aplicar cada orientação.
            let (right, bottom) = [
                (false, false),
                (true, false),
                (true, true),
                (false, true),
                (false, false),
                (true, false),
                (true, true),
                (false, true),
            ][usize::from(value) - 1];
            let x = if right { size.0 - 3 } else { 2 };
            let y = if bottom { size.1 - 3 } else { 2 };
            let Rgb([red, green, blue]) = *copy.get_pixel(x, y);
            assert!(green > 180 && red < 80 && blue < 80, "orientação {value}");
        }
    }

    #[test]
    fn a_large_image_is_reduced_with_its_proportion() {
        for (width, height, expected) in [
            (2048, 10, (2048, 10)),
            (3000, 1500, (2048, 1024)),
            (1024, 5120, (410, 2048)),
        ] {
            let image = DynamicImage::ImageRgb8(photo(width, height));
            let copy = open(&convert(&file(&image, ImageFormat::Png)).unwrap());
            assert_eq!((copy.width(), copy.height()), expected);
        }
    }

    /// PNG de poucos bytes que declara a área pedida.
    fn declared(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = file(&DynamicImage::ImageRgb8(photo(1, 1)), ImageFormat::Png);
        bytes[16..20].copy_from_slice(&width.to_be_bytes());
        bytes[20..24].copy_from_slice(&height.to_be_bytes());
        let mut crc = u32::MAX;
        for byte in &bytes[12..29] {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
            }
        }
        bytes[29..33].copy_from_slice(&(!crc).to_be_bytes());
        bytes
    }

    #[test]
    fn the_limits_are_exact_and_checked_before_decoding() {
        // No limite, a recusa é pela falta dos pixels, não pelo tamanho.
        assert_eq!(convert(&declared(8000, 8000)), Err(Refusal::Unreadable));
        assert_eq!(convert(&declared(8000, 8001)), Err(Refusal::TooLarge));
        assert_eq!(convert(&declared(100_000, 100_000)), Err(Refusal::TooLarge));

        let mut bytes = file(&DynamicImage::ImageRgb8(photo(8, 8)), ImageFormat::Png);
        bytes.resize(FILE_LIMIT, 0);
        assert!(convert(&bytes).is_ok());
        bytes.push(0);
        assert_eq!(convert(&bytes), Err(Refusal::TooLarge));
    }

    #[test]
    fn a_truncated_file_is_refused() {
        let image = DynamicImage::ImageRgb8(photo(300, 200));
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
            let bytes = file(&image, format);
            for kept in [bytes.len() / 2, 40] {
                assert_eq!(
                    convert(&bytes[..kept]),
                    Err(Refusal::Unreadable),
                    "{format:?} {kept}"
                );
            }
        }
    }

    #[test]
    fn an_animation_uses_only_its_first_frame() {
        fn chunk(name: &[u8], data: &[u8]) -> Vec<u8> {
            let mut out = name.to_vec();
            out.extend((data.len() as u32).to_le_bytes());
            out.extend(data);
            out.resize(out.len() + data.len() % 2, 0);
            out
        }
        let frame = |color| {
            let mut bytes = Vec::new();
            RgbImage::from_pixel(16, 16, Rgb(color))
                .write_with_encoder(WebPEncoder::new_lossless(&mut bytes))
                .unwrap();
            let mut data = vec![0; 6];
            data.extend([15, 0, 0, 15, 0, 0, 100, 0, 0, 0]);
            data.extend(&bytes[12..]);
            chunk(b"ANMF", &data)
        };
        let mut body = b"WEBP".to_vec();
        body.extend(chunk(b"VP8X", &[2, 0, 0, 0, 15, 0, 0, 15, 0, 0]));
        body.extend(chunk(b"ANIM", &[0; 6]));
        body.extend(frame([250, 0, 0]));
        body.extend(frame([0, 0, 250]));
        let copy = open(&convert(&chunk(b"RIFF", &body)).unwrap()).into_rgb8();
        assert!(copy.get_pixel(8, 8).0[0] > 200);
    }

    fn files(directory: &Path) -> usize {
        fs::read_dir(directory.join("device-images")).map_or(0, Iterator::count)
    }

    #[test]
    fn a_draft_reaches_the_disk_only_when_kept_and_an_unused_copy_is_swept() {
        let data = tempfile::tempdir().unwrap();
        let images = DeviceImages::new(Some(data.path()));
        let picture = |byte| Picture {
            bytes: vec![byte],
            mime: "image/png",
        };
        let import = |byte| {
            let turn = images.begin();
            images.finish(turn, format!("{byte}.png"), picture(byte))
        };
        let first = import(1).unwrap();
        assert_eq!(images.serve(&first), Some(picture(1)));
        assert_eq!(files(data.path()), 0);
        assert_eq!(images.keep(&first).unwrap(), "1.png");
        images.discard();
        assert_eq!(images.serve(&first), Some(picture(1)));

        let second = import(2).unwrap();
        images.keep(&second).unwrap();
        assert_eq!(files(data.path()), 2);
        images.sweep(&HashSet::from([second.clone()]));
        assert_eq!(files(data.path()), 1);
        assert_eq!(images.serve(&first), None);

        // Reaberto, o Alloy encontra só a cópia guardada.
        let reopened = DeviceImages::new(Some(data.path()));
        assert_eq!(reopened.serve(&second), Some(picture(2)));
        assert!(reopened.keep(&second).is_err());
    }

    #[test]
    fn an_interrupted_import_leaves_nothing_and_a_failed_one_keeps_the_draft() {
        let images = DeviceImages::new(None);
        let picture = convert(&file(&photo(8, 8).into(), ImageFormat::Png)).unwrap();
        let turn = images.begin();
        let id = images.finish(turn, "a".into(), picture.clone()).unwrap();
        // Outra importação começa e falha: o rascunho anterior continua.
        images.begin();
        assert!(images.serve(&id).is_some());
        assert_eq!(images.finish(turn, "b".into(), picture.clone()), None);
        let turn = images.begin();
        images.discard();
        assert_eq!(images.finish(turn, "c".into(), picture), None);
        assert_eq!(images.serve(&id), None);
    }

    #[test]
    fn only_a_canonical_identifier_is_served() {
        let data = tempfile::tempdir().unwrap();
        let images = DeviceImages::new(Some(data.path()));
        let turn = images.begin();
        let id = images
            .finish(
                turn,
                "a".into(),
                Picture {
                    bytes: vec![1],
                    mime: "image/png",
                },
            )
            .unwrap();
        images.keep(&id).unwrap();
        fs::write(data.path().join("preferences.png"), "segredo").unwrap();
        for refused in [
            "",
            "../preferences",
            "..%2Fpreferences",
            "/etc/passwd",
            &id.to_uppercase(),
            &id.replace('-', ""),
            &format!("{{{id}}}"),
            &format!("{id}.png"),
            "00000000-0000-4000-8000-000000000000",
        ] {
            assert_eq!(images.serve(refused), None, "{refused}");
        }
        assert!(images.serve(&id).is_some());
    }

    /// Medição manual do pico de memória: `cargo test -- --ignored --exact`.
    #[test]
    #[ignore = "medição de memória"]
    fn the_largest_image_stays_within_memory() {
        let kind = std::env::var("ALLOY_IMAGE_BENCH").unwrap_or_default();
        let bytes = if kind == "png16" {
            let image = image::ImageBuffer::from_pixel(8000, 4000, Rgba([9u16, 8, 7, 6]));
            file(&DynamicImage::ImageRgba16(image), ImageFormat::Png)
        } else {
            file(
                &DynamicImage::ImageRgb8(photo(8000, 8000)),
                ImageFormat::Jpeg,
            )
        };
        // Zera o pico para não contar a criação da imagem.
        std::fs::write("/proc/self/clear_refs", "5").unwrap();
        let start = std::time::Instant::now();
        convert(&bytes).unwrap();
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let peak = status.lines().find(|line| line.starts_with("VmHWM"));
        println!("{kind} {peak:?} {:?}", start.elapsed());
    }
}
